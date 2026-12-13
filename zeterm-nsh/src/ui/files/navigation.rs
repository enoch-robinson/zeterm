//! Commit the directory, history cursor and address together, only on success.
use super::controls::selection::Selection;
use crate::local::files::{self, Create, Directory, Failure, Kind, Loaded, Operation, Remote};
use nsh_core::prelude::*;

#[derive(Clone)]
struct Visit {
    path: Option<String>,
    cursor: Option<usize>,
}

#[derive(Clone, Copy)]
pub(super) struct Browser {
    remote: Stored<Option<Remote>>,
    pub current: Signal<Option<Directory>>,
    pub addressing: Signal<bool>,
    pub draft: Signal<String>,
    pub busy: Signal<bool>,
    pub picking: Signal<bool>,
    pub picked: Selection,
    pub reviewing: Signal<bool>,
    pub inspecting: Signal<bool>,
    pub editing: Signal<Option<Kind>>,
    pub searching: Signal<bool>,
    pub query: Signal<String>,
    pub creating: Signal<bool>,
    pub failed: Signal<Option<Failure>>,
    pub selection: Signal<Option<zeterm_ssh::DirEntry>>,
    retry: Stored<Option<Visit>>,
    history: Stored<Vec<String>>,
    cursor: Signal<usize>,
    length: Signal<usize>,
    owner: Owner,
}

impl Browser {
    pub fn new(remote: Option<Remote>, initial: Option<String>) -> Self {
        let browser = Self {
            remote: stored(remote),
            current: signal_with(None, SignalEquals::Never),
            addressing: signal(false),
            draft: signal(String::new()),
            busy: signal(false),
            picking: signal(false),
            picked: Selection::new(),
            reviewing: signal(false),
            inspecting: signal(false),
            editing: signal(None),
            searching: signal(false),
            query: signal(String::new()),
            creating: signal(false),
            failed: signal(None),
            selection: signal_with(None, SignalEquals::Never),
            retry: stored(None),
            history: stored(Vec::new()),
            cursor: signal(0),
            length: signal(0),
            owner: Owner::current(),
        };
        browser.open(initial);
        browser
    }

    pub fn path(self) -> Option<String> {
        self.current
            .with(|dir| dir.as_ref().map(|d| d.path.clone()))
    }

    pub fn parent(self) -> Option<String> {
        self.current
            .with(|dir| dir.as_ref().and_then(|d| d.parent.clone()))
    }

    pub fn neighbor(self, delta: isize) -> Option<usize> {
        self.cursor
            .get()
            .checked_add_signed(delta)
            .filter(|&i| i < self.length.get())
    }

    pub fn go(self, delta: isize) {
        if let Some(i) = self.neighbor(delta) {
            let path = self.history.with(|h| h[i].clone());
            self.visit(Visit {
                path: Some(path),
                cursor: Some(i),
            });
        }
    }

    pub fn open(self, path: Option<String>) {
        self.visit(Visit { path, cursor: None });
    }

    pub fn retry(self) {
        if let Some(visit) = self.retry.get() {
            self.visit(visit);
        } else {
            self.open(self.path());
        }
    }

    pub fn refresh_only(self) -> bool {
        self.retry.get().is_none()
    }

    pub fn finish_selection(self) {
        self.reviewing.set(false);
        self.picking.set(false);
        self.picked.clear();
    }

    pub fn toggle_search(self) {
        self.finish_selection();
        if self.searching.get_untracked() {
            self.close_search();
        } else {
            self.searching.set(true);
        }
    }

    pub fn close_search(self) {
        self.searching.set(false);
        self.query.set(String::new());
    }

    pub fn entry(self, visible: Memo<Vec<usize>>, row: usize) -> Option<zeterm_ssh::DirEntry> {
        let index = visible.with(|ids| ids.get(row).copied())?;
        self.current
            .with(|d| d.as_ref()?.entries.get(index).cloned())
    }

    pub fn activate(self, entry: zeterm_ssh::DirEntry) {
        if self.blocked() {
            return;
        }
        if entry.entry_type == zeterm_ssh::EntryType::Unknown {
            self.close_search();
            self.run(
                Visit {
                    path: self.path(),
                    cursor: None,
                },
                Operation::Inspect(entry.path),
            );
        } else if entry.is_dir() {
            self.open(Some(entry.path));
        } else {
            self.selection.set(Some(entry));
        }
    }

    pub fn available(self) -> bool {
        !self.blocked()
            && !self.addressing.get()
            && self.failed.get().is_none()
            && self.path().is_some_and(|p| p == self.draft.get())
    }

    pub fn blocked(self) -> bool {
        self.busy.get() || self.editing.get().is_some()
    }

    pub fn create(self, name: String) {
        let Some(parent) = self.path() else { return };
        let Some(kind) = self.editing.get_untracked() else {
            return;
        };
        if !files::valid_name(&name) {
            return;
        }
        if self.current.with(|d| {
            d.as_ref()
                .is_some_and(|d| d.entries.iter().any(|e| e.name == name))
        }) {
            self.failed.set(Some(Failure::Exists));
            return;
        }
        self.editing.set(None);
        self.run(
            Visit {
                path: Some(parent.clone()),
                cursor: None,
            },
            Operation::Create(parent, Create { kind, name }),
        );
    }

    fn visit(self, visit: Visit) {
        if self.editing.get_untracked().is_none() {
            let operation = Operation::List(visit.path.clone());
            self.run(visit, operation);
        }
    }

    fn run(self, visit: Visit, operation: Operation) {
        if self.busy.get_untracked() {
            return;
        }
        self.finish_selection();
        self.creating
            .set(matches!(operation, Operation::Create(..)));
        self.busy.set(true);
        self.failed.set(None);
        let refresh_only = !matches!(operation, Operation::List(_));
        let remote = self.remote.get();
        self.owner.run(move || {
            drop(spawn(async move {
                let result = if let Some(tx) = remote {
                    let result = files::request(&tx, operation).await;
                    if matches!(result, Ok(Loaded::Created)) {
                        // Never turn a failed refresh into an unconfirmed write.
                        self.creating.set(false);
                        files::request(&tx, Operation::List(visit.path.clone()))
                            .await
                            .map_err(|_| Failure::Created)
                    } else {
                        result
                    }
                } else {
                    let lost = if self.creating.get_untracked() {
                        Failure::Unconfirmed
                    } else {
                        Failure::Read
                    };
                    blocking(move || files::local(operation))
                        .await
                        .unwrap_or(Err(lost))
                        .map(Loaded::Folder)
                };
                batch(|| {
                    self.creating.set(false);
                    self.busy.set(false);
                    match result {
                        Ok(Loaded::Folder(dir)) => self.commit(visit, dir),
                        Ok(Loaded::Item(entry)) => {
                            self.current.update(|dir| {
                                if let Some(item) = dir.as_mut().and_then(|d| {
                                    d.entries.iter_mut().find(|e| e.path == entry.path)
                                }) {
                                    *item = entry.clone();
                                }
                            });
                            self.activate(entry);
                        },
                        Ok(Loaded::Created) => unreachable!("refresh only returns a directory"),
                        Err(error) => {
                            self.retry.replace((!refresh_only).then_some(visit));
                            self.draft.set(self.path().unwrap_or_default());
                            self.failed.set(Some(error));
                        },
                    }
                });
            }));
        });
    }

    fn commit(self, visit: Visit, dir: Directory) {
        if let Some(cursor) = visit.cursor {
            self.cursor.set(cursor);
        } else if self.path().as_ref() != Some(&dir.path) {
            let len = self.history.with(|h| {
                h.truncate(self.cursor.get_untracked() + 1);
                if h.len() == 64 {
                    h.remove(0);
                }
                h.push(dir.path.clone());
                h.len()
            });
            self.length.set(len);
            self.cursor.set(len - 1);
        }
        self.close_search();
        self.retry.replace(None);
        self.addressing.set(false);
        self.draft.set(dir.path.clone());
        let selection = self.selection.with_untracked(|s| {
            let path = &s.as_ref()?.path;
            dir.entries
                .iter()
                .find(|e| &e.path == path && !e.is_dir())
                .cloned()
        });
        self.selection.set(selection);
        self.current.set(Some(dir));
    }
}

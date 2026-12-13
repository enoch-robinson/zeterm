mod batch;
mod change;
mod connect;
mod directory;
mod groups;
mod hosts;
mod identities;
mod inspector;
mod review;
mod tree;
mod worker;

use super::controls::{self, ActionStyle, field, secondary, tr};
use change::Change;
use directory::Directory;
use hosts::Entry;
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;
use worker::{Notice, Operation, Request, Status};
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Page {
    Overview,
    Groups,
    Group(Uuid),
    NewGroup(Option<Uuid>),
    Identities,
    Identity(Option<Uuid>),
    Hosts,
    Connect(Uuid),
    Editor,
}

#[derive(Clone, Copy)]
pub struct Vault {
    status: Signal<Status>,
    entries: Signal<Vec<Entry>>,
    recent: Signal<Vec<Uuid>>,
    session_hosts: Signal<std::collections::BTreeMap<u64, Uuid>>,
    directory: Signal<Directory>,
    draft: Signal<Entry>,
    page: Signal<Page>,
    after_unlock: Signal<Page>,
    pending_ssh: Stored<Option<async_channel::WeakSender<crate::local::remote::Event>>>,
    busy: Signal<bool>,
    dismissed: Stored<bool>,
    operation: Signal<Operation>,
    path: Signal<String>,
    commands: Stored<async_channel::Sender<worker::Command>>,
    start: Stored<Option<Box<dyn FnOnce()>>>,
}

impl Vault {
    pub fn new() -> Self {
        let (send, receive) = async_channel::bounded(1);
        let (events, responses) = async_channel::bounded::<worker::Event>(2);
        let vault = Self {
            status: signal(Status::LOCKED),
            entries: signal(Vec::new()),
            recent: signal(Vec::new()),
            session_hosts: signal(Default::default()),
            directory: signal_with(Directory::default(), SignalEquals::Never),
            draft: signal(Entry::default()),
            page: signal(Page::Overview),
            after_unlock: signal(Page::Overview),
            pending_ssh: stored(None),
            busy: signal(false),
            dismissed: stored(false),
            operation: signal(Operation::Unlock),
            path: signal(String::new()),
            commands: stored(send),
            start: stored(Some(
                Box::new(move || worker::start(receive, events)) as Box<dyn FnOnce()>
            )),
        };
        let _listener = spawn(async move {
            while let Ok(event) = responses.recv().await {
                let worker::Event::Reply(status, entries, directory) = event else {
                    // An expiry can race with a submitted backup. Only its reply ends busy.
                    vault.clear_hosts();
                    vault.status.set(Status {
                        notice: Notice::Expired,
                        ..Status::LOCKED
                    });
                    continue;
                };
                if vault.dismissed.replace(false) && status.count.is_some() {
                    vault.busy.set(false);
                    vault.submit(Request::lock());
                    continue;
                }
                batch(|| {
                    vault.directory.set(*directory);
                    vault.entries.set(entries);
                    if status.count.is_none() {
                        vault.clear_hosts();
                    }
                    if status.count.is_some() && vault.status.get_untracked().count.is_none() {
                        vault.page.set(vault.after_unlock.get_untracked());
                        vault.after_unlock.set(Page::Overview);
                    }
                    if status.notice == Notice::Updated {
                        vault.draft.set(Entry::default());
                        vault.page.set(match vault.page.get_untracked() {
                            Page::Group(_) | Page::NewGroup(_) => Page::Groups,
                            Page::Identity(_) => Page::Identities,
                            _ => Page::Hosts,
                        });
                    }
                    vault.status.set(status);
                    if status.count.is_some() || status.notice == Notice::Expired {
                        vault.operation.set(Operation::Unlock);
                    }
                    vault.busy.set(false);
                });
            }
            vault.clear_hosts();
            vault.status.set(Status {
                notice: Notice::Failed,
                ..Status::LOCKED
            });
            vault.busy.set(false);
        });
        vault
    }

    // Signal the transport synchronously, before NSH disposes the page owner.
    // Weak ownership lets a stopped worker close the listener on its own.
    fn cancel_pending_ssh(self) {
        if let Some(events) = self.pending_ssh.replace(None).and_then(|tx| tx.upgrade()) {
            events.close();
        }
    }

    fn clear_hosts(self) {
        self.cancel_pending_ssh();
        self.directory.set(Directory::default());
        self.entries.set(Vec::new());
        self.recent.set(Vec::new());
        self.session_hosts.update(|by_pane| by_pane.clear());
        self.draft.set(Entry::default());
        self.page.set(Page::Overview);
    }

    /// Only offer a fresh review for a host still in this unlock epoch.
    pub(super) fn reconnect_page(self, pane: u64) -> Option<Page> {
        let id = self
            .session_hosts
            .with(|by_pane| by_pane.get(&pane).copied())?;
        self.entries
            .with(|entries| entries.iter().any(|entry| entry.id == Some(id)))
            .then_some(Page::Connect(id))
    }

    pub(super) fn choose_section(self, target: Page) {
        let current = if self.status.get_untracked().count.is_some() {
            self.page.get_untracked()
        } else {
            self.after_unlock.get_untracked()
        };
        if !self.busy.get_untracked()
            && (current != target
                || (target == Page::Editor && self.draft.with_untracked(|h| h.id.is_some())))
        {
            self.operation.set(Operation::Unlock);
            self.show_page(target);
        }
    }

    pub(super) fn section(self) -> Page {
        if self.status.get().count.is_none() {
            return self.after_unlock.get();
        }
        match self.page.get() {
            Page::Group(_) | Page::NewGroup(_) => Page::Groups,
            Page::Identity(_) => Page::Identities,
            Page::Connect(_) => Page::Hosts,
            Page::Editor if self.draft.with(|h| h.id.is_some()) => Page::Hosts,
            page => page,
        }
    }

    pub(super) fn section_title(self) -> &'static str {
        if self.status.get().count.is_none() {
            return tr("Local vault", "本地保险库");
        }
        match self.page.get() {
            Page::Overview => tr("Local vault", "本地保险库"),
            Page::Hosts => tr("Hosts", "主机"),
            Page::Connect(_) => tr("Review connection", "核对连接"),
            Page::Editor if self.draft.with(|h| h.id.is_some()) => tr("Edit host", "编辑主机"),
            Page::Editor => tr("Add host", "添加主机"),
            Page::Group(_) => tr("Edit group", "编辑组"),
            Page::NewGroup(Some(_)) => tr("Add subgroup", "添加子组"),
            Page::NewGroup(None) => tr("Add group", "添加组"),
            Page::Groups => tr("Groups", "主机组"),
            Page::Identity(_) | Page::Identities => tr("Identities", "身份"),
        }
    }

    pub(super) fn status_icon(self) -> impl IntoElement {
        view()
            .size(px(16.))
            .flex_shrink_0()
            .child(super::icon::Icon::Vault.view())
            .child(when(
                move || self.status.get().count.is_some(),
                || {
                    view()
                        .absolute()
                        .right(px(-2.))
                        .bottom(px(-1.))
                        .size(px(6.))
                        .rounded_full()
                        .bg(|| theme().color("success").unwrap_or(theme().foreground))
                },
            ))
    }

    pub(super) fn summary(self, compact: bool) -> String {
        match self.status.get().count {
            Some(_) if compact => tr("Unlocked", "已解锁").into(),
            None if compact => tr("Locked", "已锁定").into(),
            Some(n) => format!(
                "{} · {n} {}",
                tr("Unlocked", "已解锁"),
                tr(if n == 1 { "credential" } else { "credentials" }, "项凭据")
            ),
            None => tr("Locked · Unlock or restore", "已锁定 · 解锁、创建或恢复").into(),
        }
    }

    pub(super) fn shortcuts(self, open: impl Fn(Page) + Copy + 'static) -> impl IntoElement {
        use super::icon::Icon;
        let picks = computed(move || {
            let recent = self.recent.get();
            self.entries.with(|entries| {
                let mut rows = Vec::new();
                for id in recent {
                    if let Some(e) = entries.iter().find(|e| e.id == Some(id)) {
                        rows.push((id, e.name.clone(), e.favorite));
                    }
                }
                for entry in entries.iter().filter(|e| e.favorite) {
                    if rows.len() >= 6 {
                        break;
                    }
                    if let Some(id) = entry.id
                        && !rows.iter().any(|(key, _, _)| *key == id)
                    {
                        rows.push((id, entry.name.clone(), true));
                    }
                }
                rows
            })
        });
        view()
            .gap_1()
            .child(each(
                picks,
                |row| row.0,
                move |item, _| {
                    let id = item.get_untracked().0;
                    controls::detail_row(
                        Some(format!("home-host-{id}")),
                        Icon::Hosts.view(),
                        move || item.get().1,
                        move || {
                            if item.get().2 {
                                tr("Favorite · SSH", "收藏 · SSH")
                            } else {
                                tr("Recent · SSH", "最近 · SSH")
                            }
                            .into()
                        },
                        || false,
                        move || {
                            if self
                                .entries
                                .with_untracked(|v| v.iter().any(|e| e.id == Some(id)))
                            {
                                open(Page::Connect(id));
                            }
                        },
                    )
                },
            ))
            .child(when(
                move || picks.with(Vec::is_empty),
                move || {
                    controls::detail_row(
                        Some("home-connect".into()),
                        Icon::Vault.view(),
                        || tr("Saved hosts", "已保存的主机").into(),
                        move || {
                            if self.status.get().count.is_some() {
                                tr("Star a host to keep it here", "收藏主机后会在这里显示")
                            } else {
                                tr("Unlock to view favorites", "解锁后查看收藏")
                            }
                            .into()
                        },
                        || false,
                        move || open(Page::Hosts),
                    )
                },
            ))
    }
    fn navigate(self, page: Page, viewport: ElementRef) {
        self.cancel_pending_ssh();
        self.error(Notice::None);
        self.page.set(page);
        viewport.scroll_to(Default::default(), false);
    }

    pub fn show_page(self, target: Page) {
        self.cancel_pending_ssh();
        self.error(Notice::None);
        self.draft.set(Entry::default());
        if self.status.get_untracked().count.is_some() {
            self.page.set(target);
        } else {
            self.after_unlock.set(target);
        }
    }

    pub fn dismiss(self) {
        self.cancel_pending_ssh();
        self.after_unlock.set(Page::Overview);
        self.draft.set(Entry::default());
        self.page.set(Page::Overview);
        // Closing while a KDF or OS prompt is pending must not leave a
        // newly unlocked vault behind a dismissed dialog.
        self.dismissed.replace(self.busy.get_untracked());
        self.operation.set(Operation::Unlock);
    }

    fn error(self, notice: Notice) {
        self.status.update(|s| s.notice = notice);
    }

    fn switch(self, op: Operation, viewport: ElementRef) {
        self.error(Notice::None);
        self.operation.set(op);
        viewport.scroll_to(Default::default(), false);
    }

    fn save_change(self, change: Change, pass: Stored<Zeroizing<String>>) {
        if pass.with(|s| s.is_empty()) {
            self.error(Notice::Incorrect);
            return;
        }
        self.submit(Request {
            operation: Operation::Edit,
            change: Some(change),
            passphrase: pass.with(|s| std::mem::take(&mut **s)).into(),
            ..Request::lock()
        });
    }

    // Quick connect can be the first action, before any vault has been opened.
    fn dispatch(self, command: worker::Command) -> bool {
        if let Some(start) = self.start.replace(None) {
            start();
        }
        self.commands.with(|tx| tx.try_send(command).is_ok())
    }

    fn submit(self, request: Request) {
        if self.busy.get_untracked() {
            return;
        }
        if self.dispatch(worker::Command::Vault(Box::new(request))) {
            self.busy.set(true);
        } else {
            self.error(Notice::Failed);
        }
    }

    pub fn content(
        self,
        viewport: ElementRef,
        desk: super::workspace::Desk,
        tabs: super::sessions::Sessions,
        dismiss: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        let open = move || self.status.get().count.is_some();
        view()
            .p_2()
            .gap_3()
            .child(when(
                move || self.busy.get(),
                || hint(tr("Working…", "正在处理…")),
            ))
            .child(when(
                move || !self.busy.get(),
                move || {
                    view()
                        .gap_3()
                        .child(when(open, move || {
                            // Keep filters on review/cancel, but never across locks or vault changes.
                            let filters = hosts::HostFilters::new();
                            let closed = signal(Default::default());
                            each(
                                move || {
                                    let page = self.page.get();
                                    // Edit → Add must remount the editor even on the same route.
                                    let host = if page == Page::Editor {
                                        self.draft.with(|h| h.id)
                                    } else {
                                        None
                                    };
                                    vec![(page, host)]
                                },
                                |key| *key,
                                move |page, _| {
                                    viewport.scroll_to(Default::default(), false);
                                    match page.get_untracked().0 {
                                        Page::Overview => self.unlocked(viewport).into_element(),
                                        Page::Hosts => self
                                            .hosts(viewport, desk.in_library(), filters)
                                            .into_element(),
                                        Page::Connect(id) => self
                                            .connect(id, viewport, desk, tabs, dismiss)
                                            .into_element(),
                                        Page::Editor => self.editor(viewport).into_element(),
                                        Page::Groups => self
                                            .groups(viewport, filters, closed, desk.in_library())
                                            .into_element(),
                                        Page::NewGroup(parent) => {
                                            self.group_editor(None, parent, viewport).into_element()
                                        },
                                        Page::Group(id) => self
                                            .group_editor(Some(id), None, viewport)
                                            .into_element(),
                                        Page::Identities => {
                                            self.identities(viewport).into_element()
                                        },
                                        Page::Identity(id) => {
                                            self.identity_editor(id, viewport).into_element()
                                        },
                                    }
                                },
                            )
                        }))
                        .child(when(
                            move || !open(),
                            move || {
                                view()
                                    .child(when(
                                        move || self.operation.get() == Operation::Unlock,
                                        move || self.form(Operation::Unlock, viewport),
                                    ))
                                    .child(when(
                                        move || self.operation.get() == Operation::Create,
                                        move || self.form(Operation::Create, viewport),
                                    ))
                                    .child(when(
                                        move || self.operation.get() == Operation::Restore,
                                        move || self.form(Operation::Restore, viewport),
                                    ))
                            },
                        ))
                        .child(when(
                            move || self.status.get().unsaved,
                            || {
                                message(
                                    || {
                                        tr(
                                            "This time only. Keychain save not confirmed.",
                                            "仅本次使用，系统未确认保存口令。",
                                        )
                                    },
                                    true,
                                )
                            },
                        ))
                        .child(when(
                            move || {
                                !matches!(self.status.get().notice, Notice::None | Notice::Once)
                            },
                            move || {
                                message(
                                    move || self.status.get().notice.label(),
                                    !matches!(
                                        self.status.get_untracked().notice,
                                        Notice::BackedUp | Notice::Remembered | Notice::Updated
                                    ),
                                )
                            },
                        ))
                },
            ))
    }

    fn form(self, op: Operation, viewport: ElementRef) -> impl IntoElement {
        let create = op == Operation::Create;
        let restore = op == Operation::Restore;
        let pass = stored(Zeroizing::new(String::new()));
        let repeat = stored(Zeroizing::new(String::new()));
        let credential = stored(Zeroizing::new(String::new()));
        let backup = signal(String::new());
        let send = move |remember, keychain: bool| {
            if !keychain {
                if pass.with(|s| s.is_empty() || (create && s.chars().count() < 12)) {
                    self.error(if create {
                        Notice::Short
                    } else {
                        Notice::Incorrect
                    });
                    return;
                }
                if create && !pass.with(|a| repeat.with(|b| a == b)) {
                    self.error(Notice::Mismatch);
                    return;
                }
            }
            self.submit(Request {
                operation: op,
                change: None,
                path: self.path.get_untracked(),
                backup: backup.get_untracked(),
                passphrase: pass.with(|s| std::mem::take(&mut **s)).into(),
                credential: credential.replace(Zeroizing::new(String::new())),
                remember,
                keychain,
            });
        };
        let submit = move || send(false, false);
        let title = match op {
            Operation::Create => tr("Create vault", "创建保险库"),
            Operation::Restore => tr("Restore as new vault", "恢复为新保险库"),
            _ => tr("Unlock", "解锁"),
        };
        view()
            .gap_3()
            .child(message(
                move || {
                    if restore {
                        tr(
                            "Choose a new file. Existing vaults are never replaced.",
                            "请指定新文件，不会覆盖已有保险库。",
                        )
                    } else if create {
                        tr(
                            "Use at least 12 characters. A lost passphrase cannot be reset.",
                            "至少 12 个字符。口令丢失后无法重置。",
                        )
                    } else {
                        match self.after_unlock.get() {
                            Page::Hosts | Page::Connect(_) => tr(
                                "Unlock or create a vault to manage hosts.",
                                "解锁或创建保险库后管理主机。",
                            ),
                            Page::Editor => tr(
                                "Unlock or create a vault to add a host.",
                                "解锁或创建保险库后添加主机。",
                            ),
                            Page::Groups | Page::Group(_) | Page::NewGroup(_) => tr(
                                "Unlock or create a vault to manage groups.",
                                "解锁或创建保险库后管理主机组。",
                            ),
                            Page::Identities | Page::Identity(_) => tr(
                                "Unlock or create a vault to manage identities.",
                                "解锁或创建保险库后管理身份。",
                            ),
                            Page::Overview => tr(
                                "Leave the file blank to open the default vault.",
                                "文件留空时打开默认保险库。",
                            ),
                        }
                    }
                },
                false,
            ))
            .when(restore, move |v| {
                v.child(field(
                    "restore-file",
                    tr("Backup · full path", "备份文件 · 完整路径"),
                    false,
                    true,
                    String::new(),
                    move |s| backup.set(s.into()),
                    || {},
                ))
            })
            .child(field(
                "vault-file",
                tr(
                    "Vault file · optional full path",
                    "保险库文件 · 可选完整路径",
                ),
                false,
                create,
                self.path.get_untracked(),
                move |s| self.path.set(s.into()),
                || {},
            ))
            .child(secret(
                self,
                "vault-pass",
                tr("Passphrase", "口令"),
                pass,
                submit,
            ))
            .when(create, move |v| {
                v.child(secret(
                    self,
                    "vault-confirm",
                    tr("Repeat passphrase", "再次输入口令"),
                    repeat,
                    submit,
                ))
                .child(secret(
                    self,
                    "vault-credential",
                    tr("First SSH password · optional", "首个 SSH 密码 · 可选"),
                    credential,
                    submit,
                ))
            })
            .child(primary("vault-submit", title, submit))
            .when(!create && !restore, move |v| {
                v.child(secondary(
                    "vault-remember",
                    tr(
                        "Unlock and save passphrase in keychain",
                        "解锁并将口令保存到系统钥匙串",
                    ),
                    move || send(true, false),
                ))
                .child(secondary(
                    "vault-device",
                    tr("Unlock with keychain", "使用系统钥匙串解锁"),
                    move || send(false, true),
                ))
                .child(
                    view()
                        .flex_row()
                        .justify_between()
                        .child(secondary(
                            "vault-create",
                            tr("Create vault", "创建保险库"),
                            move || self.switch(Operation::Create, viewport),
                        ))
                        .child(secondary(
                            "vault-restore",
                            tr("Restore backup", "恢复备份"),
                            move || self.switch(Operation::Restore, viewport),
                        )),
                )
            })
            .when(create || restore, move |v| {
                v.child(secondary(
                    "vault-back",
                    tr("Back to unlock", "返回解锁"),
                    move || self.switch(Operation::Unlock, viewport),
                ))
            })
    }

    fn unlocked(self, viewport: ElementRef) -> impl IntoElement {
        let backup = signal(String::new());
        let send = move |operation| {
            self.submit(Request {
                operation,
                backup: backup.get_untracked(),
                ..Request::lock()
            })
        };
        let save = move || send(Operation::Backup);
        view()
            .gap_3()
            .child(
                text(move || {
                    let count = self.status.get().count.unwrap_or(0);
                    format!(
                        "{} · {} {}",
                        tr("Unlocked", "已解锁"),
                        count,
                        tr(
                            if count == 1 {
                                "credential"
                            } else {
                                "credentials"
                            },
                            "项凭据"
                        )
                    )
                })
                .text_base()
                .text_color(|| theme().foreground),
            )
            .child(hint(tr(
                "Locks after 1 minute of vault inactivity.",
                "保险库闲置 1 分钟后自动锁定。",
            )))
            .child(primary(
                "vault-lock",
                tr("Lock now", "立即锁定"),
                move || send(Operation::Lock),
            ))
            .child(field(
                "backup-file",
                tr("New backup file · full path", "新备份文件 · 完整路径"),
                false,
                false,
                String::new(),
                move |s| backup.set(s.into()),
                save,
            ))
            .child(secondary(
                "vault-backup",
                tr("Save encrypted backup", "保存加密备份"),
                save,
            ))
            .child(secondary(
                "vault-hosts",
                tr("Manage hosts", "管理主机"),
                move || self.navigate(Page::Hosts, viewport),
            ))
            .child(
                view()
                    .flex_row()
                    .justify_between()
                    .child(secondary(
                        "vault-groups",
                        tr("Groups", "主机组"),
                        move || self.navigate(Page::Groups, viewport),
                    ))
                    .child(secondary(
                        "vault-identities",
                        tr("Identities", "身份"),
                        move || self.navigate(Page::Identities, viewport),
                    )),
            )
    }
}

fn primary(id: &'static str, label: &'static str, press: impl Fn() + 'static) -> impl IntoElement {
    controls::action(id, move || label, || ActionStyle::Primary, || false, press)
}

fn secret(
    vault: Vault,
    id: &'static str,
    label: &'static str,
    value: Stored<Zeroizing<String>>,
    submit: impl Fn() + 'static,
) -> impl IntoElement {
    field(
        id,
        label,
        true,
        false,
        String::new(),
        move |s| {
            value.replace(Zeroizing::new(s.into()));
            if matches!(
                vault.status.get_untracked().notice,
                Notice::Short | Notice::Mismatch | Notice::Incorrect
            ) {
                vault.error(Notice::None);
            }
        },
        submit,
    )
}

fn hint(label: &'static str) -> impl IntoElement {
    text(label)
        .text_sm()
        .text_color(|| theme().muted_foreground)
}

fn message(label: impl Fn() -> &'static str + 'static, error: bool) -> impl IntoElement {
    text(label).text_sm().text_color(move || {
        if error {
            theme().destructive
        } else {
            theme().foreground
        }
    })
}

impl Notice {
    fn label(self) -> &'static str {
        match self {
            Self::None | Self::Once => "",
            Self::Mismatch => tr("Passphrases do not match.", "两次输入的口令不一致。"),
            Self::Short => tr("Enter at least 12 characters.", "请输入至少 12 个字符。"),
            Self::Incorrect => tr(
                "Check the passphrase and vault file.",
                "请检查口令和保险库文件。",
            ),
            Self::Exists => tr(
                "File already exists. Choose a new path.",
                "文件已存在，请换一个路径。",
            ),
            Self::Path => tr("Enter a full file path.", "请输入完整文件路径。"),
            Self::Io => tr(
                "Cannot access the file. Check the path and permissions.",
                "无法访问文件，请检查路径和权限。",
            ),
            Self::Keychain => tr(
                "No saved passphrase available. Enter it to unlock.",
                "无法取得已保存的口令，请输入口令解锁。",
            ),
            Self::Remembered => tr("Passphrase saved in keychain.", "口令已保存到系统钥匙串。"),
            Self::BackedUp => tr("Encrypted backup saved.", "加密备份已保存。"),
            Self::Updated => tr("Vault updated.", "保险库已更新。"),
            Self::Conflict => tr(
                "Vault changed. Lock and reopen before editing.",
                "保险库已变更，请锁定后重新打开。",
            ),
            Self::InvalidAsset => tr(
                "Cannot save. Check the fields and linked items.",
                "无法保存，请检查字段及关联项。",
            ),
            Self::Expired => tr("Locked after inactivity.", "闲置超时，已锁定。"),
            Self::Failed => tr("Vault unavailable. Try again.", "保险库不可用，请重试。"),
        }
    }
}

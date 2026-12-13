//! A pane owns one FIFO and one SSH copy lane. Only the head reaches the worker.
use super::{Browser, Pane, controls, tr};
use crate::local::transfer::{Job, Plan, State};
use nsh_core::prelude::*;
use std::rc::Rc;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use zeterm_ssh::TransferDirection::Upload;

const LIMIT: usize = 8;

#[derive(Clone, PartialEq)]
struct Entry {
    id: u64,
    plan: Rc<Plan>,
    state: State,
}

#[derive(Clone, Copy)]
pub(in crate::ui) struct Transfer {
    entries: Signal<Vec<Entry>>,
    next: Signal<u64>,
    stop: Stored<Option<CancellationToken>>,
    stopping: Signal<bool>,
    hold: Signal<bool>,
    gate: Stored<Option<watch::Sender<bool>>>,
    location: Stored<Option<u64>>,
}

#[derive(Clone, Copy)]
pub(super) struct Item {
    pub id: u64,
    pub queue: Transfer,
}

impl Transfer {
    pub fn new() -> Self {
        Self {
            entries: signal(Vec::new()),
            next: signal(1),
            stop: stored(None),
            stopping: signal(false),
            hold: signal(false),
            gate: stored(None),
            location: stored(None),
        }
    }

    fn item(self, id: u64) -> Item {
        Item { id, queue: self }
    }

    fn current(self) -> Option<Item> {
        self.entries.with(|entries| {
            entries
                .iter()
                .find(|e| e.state.active())
                .or_else(|| entries.last())
                .map(|e| self.item(e.id))
        })
    }

    pub fn present(self) -> bool {
        self.len() != 0
    }
    pub fn active(self) -> bool {
        self.entries.with(|v| {
            v.iter()
                .any(|e| e.state.active() || e.state == State::Waiting)
        })
    }
    pub(super) fn len(self) -> usize {
        self.entries.with(Vec::len)
    }
    pub(super) fn remaining(self) -> usize {
        LIMIT - self.len()
    }

    pub fn attention(self) -> usize {
        self.entries
            .with(|v| v.iter().filter(|e| e.state.needs_attention()).count())
    }

    pub(super) fn capacity_hint(self) -> &'static str {
        if self.entries.with(|v| {
            v.iter()
                .any(|e| !e.state.active() && e.state != State::Waiting)
        }) {
            tr("Full · Dismiss a result", "已满，请关闭结果")
        } else {
            tr("Full · Wait for a result", "已满，请等待任务结束")
        }
    }

    pub(super) fn full(self) -> bool {
        self.len() >= LIMIT
    }

    pub fn summary(self, details: bool) -> Option<String> {
        if self.len() > 1 && !self.active() {
            let (verified, cancelled) = self.entries.with(|v| {
                (
                    v.iter()
                        .filter(|e| matches!(e.state, State::Complete(_)))
                        .count(),
                    v.iter()
                        .filter(|e| matches!(e.state, State::Cancelled | State::Withdrawn))
                        .count(),
                )
            });
            return Some(format!(
                "{verified} {} · {cancelled} {}",
                tr("verified", "已校验"),
                tr("cancelled", "已取消")
            ));
        }
        let mut label = self.current()?.summary(details)?;
        let waiting = self
            .entries
            .with(|v| v.iter().filter(|e| e.state == State::Waiting).count());
        if waiting > 0 {
            label = format!("{waiting} {} · {label}", tr("queued", "项等待"));
        }
        Some(label)
    }

    pub(super) fn folders(self) -> (Option<String>, Option<String>) {
        let selected = self
            .location
            .replace(None)
            .map(|id| self.item(id))
            .or_else(|| self.current());
        selected.map(Item::folders).unwrap_or_default()
    }

    /// Admit all reviewed paths in one UI update, or leave the queue untouched.
    pub(super) fn enqueue(self, pane: Pane, plans: Vec<Plan>) -> bool {
        let Some((_, remote)) = pane.files() else {
            return false;
        };
        if plans.is_empty()
            || plans.len() > self.remaining()
            || !pane.ready()
            || remote.jobs.is_closed()
        {
            return false;
        }
        let busy = self.active();
        let first = self.next.get_untracked();
        self.next.set(first + plans.len() as u64);
        self.entries.update(|v| {
            v.extend(plans.into_iter().enumerate().map(|(offset, plan)| Entry {
                id: first + offset as u64,
                plan: Rc::new(plan),
                state: State::Waiting,
            }));
        });
        if !busy {
            pane.owner.run(move || {
                drop(spawn(async move {
                    while let Some(entry) = self
                        .entries
                        .with_untracked(|v| v.iter().find(|e| e.state == State::Waiting).cloned())
                    {
                        if !pane.ready() || remote.jobs.is_closed() {
                            self.entries.update(|v| {
                                for e in v {
                                    if e.state == State::Waiting {
                                        e.state = State::NotStarted;
                                    }
                                }
                            });
                            break;
                        }
                        self.item(entry.id)
                            .run(&remote.jobs, (*entry.plan).clone())
                            .await;
                    }
                }));
            });
        }
        true
    }

    pub fn activity(self, pane: Pane, open: impl Fn() + Copy + 'static) -> impl IntoElement {
        each(
            move || {
                self.entries
                    .with(|v| v.iter().map(|e| e.id).collect::<Vec<_>>())
            },
            |id| *id,
            move |id, _| {
                let item = self.item(id.get_untracked());
                item.activity(pane, move || {
                    self.location.replace(Some(item.id));
                    open();
                })
            },
        )
    }

    pub(super) fn footer(
        self,
        pane: Pane,
        local: Browser,
        remote: Browser,
        show: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        // Detect completion by ID even when the next file starts in the same frame.
        let completed = move || {
            self.entries.with(|v| {
                v.iter()
                    .filter(|e| matches!(e.state, State::Complete(_)))
                    .map(|e| e.id)
                    .collect::<Vec<_>>()
            })
        };
        let previous = stored(completed());
        effect(move || {
            let now = completed();
            let was = previous.replace(now.clone());
            for id in now {
                if !was.contains(&id)
                    && let Some(plan) = self.item(id).plan()
                {
                    let target = if plan.direction == Upload {
                        remote
                    } else {
                        local
                    };
                    if target.available()
                        && target.path().as_ref() == Some(&plan.destination_folder)
                        && !target.searching.get()
                        && !target.inspecting.get()
                        && !target.picking.get()
                    {
                        target.open(Some(plan.destination_folder.clone()));
                    }
                }
            }
        });
        view()
            .flex_row()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .gap_1()
            .child(when(
                move || self.len() > 1,
                move || controls::secondary("copy-queue", tr("Queue", "队列"), show),
            ))
            .child(each(
                move || self.current().map(|i| i.id).into_iter().collect::<Vec<_>>(),
                |id| *id,
                move |id, _| self.item(id.get_untracked()).footer(pane),
            ))
    }
}

impl Item {
    pub fn plan(self) -> Option<Rc<Plan>> {
        self.queue
            .entries
            .with(|v| v.iter().find(|e| e.id == self.id).map(|e| e.plan.clone()))
    }
    pub fn state(self) -> Option<State> {
        self.queue
            .entries
            .with(|v| v.iter().find(|e| e.id == self.id).map(|e| e.state))
    }
    pub fn active(self) -> bool {
        self.state().is_some_and(State::active)
    }
    fn set(self, state: State) {
        self.queue.entries.update(|v| {
            if let Some(e) = v.iter_mut().find(|e| e.id == self.id) {
                e.state = state;
            }
        });
    }

    async fn run(self, jobs: &async_channel::Sender<Job>, plan: Plan) {
        let stop = CancellationToken::new();
        let (events, stream) = async_channel::bounded(1);
        let (gate, pause) = watch::channel(false);
        if jobs
            .try_send(Job {
                plan,
                stop: stop.clone(),
                events,
                pause,
            })
            .is_err()
        {
            self.set(State::NotStarted);
            return;
        }
        let q = self.queue;
        q.stop.replace(Some(stop));
        q.gate.replace(Some(gate));
        q.hold.set(false);
        q.stopping.set(false);
        self.set(State::Active(Default::default()));
        loop {
            let next = stream.recv().await.unwrap_or(State::Interrupted);
            self.set(next);
            if !next.active() {
                q.stop.replace(None);
                q.gate.replace(None);
                break;
            }
        }
    }

    pub fn cancel(self) {
        if self.state() == Some(State::Waiting) {
            self.set(State::Withdrawn);
        } else if self.active()
            && let Some(token) = self.queue.stop.get()
        {
            self.queue.stopping.set(true);
            token.cancel();
        }
    }

    pub fn dismiss(self) {
        self.queue.entries.update(|v| {
            v.retain(|e| e.id != self.id || e.state.active() || e.state == State::Waiting)
        });
    }

    pub fn paused(self) -> bool {
        self.queue.hold.get()
    }
    pub fn stopping(self) -> bool {
        self.queue.stopping.get()
    }
    pub fn toggle(self) {
        if self.active()
            && let Some(gate) = self.queue.gate.get()
        {
            let pause = !self.paused();
            if gate.send(pause).is_ok() {
                self.queue.hold.set(pause);
            }
        }
    }
}

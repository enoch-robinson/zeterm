//! Tab order is independent of split geometry and terminal identity.
use super::{Pane, Sessions};
use crate::ui::split::Zone;
use nsh_core::{
    element::{ResponderEvent, TouchClaim},
    prelude::*,
};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Gap {
    start: f32,
    end: f32,
    distance: f32,
    target: Pane,
}

impl Gap {
    fn shift(self, x: f32) -> f32 {
        if self.start < x && x <= self.end {
            -self.distance
        } else if self.end <= x && x < self.start {
            self.distance
        } else {
            0.
        }
    }
}

impl Sessions {
    // Keep the preview and the drop calculation inside the same pin group.
    fn drag_offset(self, source: Pane, dx: Points) -> Points {
        let frame = source.tab_frame.get_untracked();
        let pinned = source.pinned.get_untracked();
        self.panes.with_untracked(|panes| {
            let boundary = panes.partition_point(|p| p.pinned.get_untracked());
            let group = if pinned {
                &panes[..boundary]
            } else {
                &panes[boundary..]
            };
            let (Some(first), Some(last)) = (group.first(), group.last()) else {
                return px(0.);
            };
            let left = first.tab_frame.get_untracked().origin.x - frame.origin.x;
            let end = last.tab_frame.get_untracked();
            let right = end.origin.x + end.size.width - frame.origin.x - frame.size.width;
            px(dx.0.clamp(left.0.min(0.), right.0.max(0.)))
        })
    }

    fn gap_at(self, source: Pane, delta: Point<Points>) -> Option<Gap> {
        let frame = source.tab_frame.get_untracked();
        if delta.y.0.abs() > frame.size.height.0 {
            return None;
        }
        let start = frame.origin.x.0;
        // Use the leading edge so even a wide label can pass a narrow neighbor.
        let dx = self.drag_offset(source, delta.x).0;
        let edge = start + dx + if dx > 0. { frame.size.width.0 } else { 0. };
        self.panes.with_untracked(|panes| {
            let crossed = |p: &&Pane| {
                let b = p.tab_frame.get_untracked();
                let mid = b.origin.x.0 + b.size.width.0 / 2.;
                p.pinned.get_untracked() == source.pinned.get_untracked()
                    && if dx > 0. {
                        b.origin.x.0 > start && mid <= edge
                    } else {
                        b.origin.x.0 < start && mid >= edge
                    }
            };
            let target = *if dx > 0. {
                panes.iter().rfind(crossed)
            } else {
                panes.iter().find(crossed)
            }?;
            Some(Gap {
                start,
                end: target.tab_frame.get_untracked().origin.x.0,
                distance: frame.size.width.0 + 4.,
                target,
            })
        })
    }

    pub(in crate::ui) fn move_target(self, right: bool) -> Option<Pane> {
        let active = self.active.get();
        self.panes.with(|panes| {
            let index = panes.iter().position(|p| *p == active)?;
            panes
                .get(if right {
                    index + 1
                } else {
                    index.checked_sub(1)?
                })
                .copied()
                .filter(|p| p.pinned.get() == active.pinned.get())
        })
    }

    pub(in crate::ui) fn reorder(self, source: Pane, target: Pane) {
        if self.modal()
            || source == target
            || source.pinned.get_untracked() != target.pinned.get_untracked()
        {
            return;
        }
        let positions = self.panes.with_untracked(|panes| {
            Some((
                panes.iter().position(|p| *p == source)?,
                panes.iter().position(|p| *p == target)?,
            ))
        });
        if let Some((from, to)) = positions {
            self.panes.update(|panes| {
                let pane = panes.remove(from);
                panes.insert(to, pane);
            });
            self.save();
        }
    }

    pub(in crate::ui) fn swap(self, source: u64, target: u64) {
        if !self.modal() && self.splits.swap(source, target) {
            self.save();
        }
    }

    fn drop_target(self, source: u64, e: &ResponderEvent) -> Option<(u64, Zone)> {
        if !self.splits.visible(source) {
            return None;
        }
        let bounds = self.surface.get_untracked();
        // The terminal region is bottom-aligned, after the optional sidebar.
        let x = (e.page.x.0 - bounds.origin.x.0) / bounds.size.width.0;
        let y = 1. - (window().height.0 - e.page.y.0) / bounds.size.height.0;
        let target = self.splits.pane_at(x, y).filter(|id| *id != source)?;
        let rect = self.splits.rect(target);
        Some((
            target,
            Zone::at((x - rect.x) / rect.w, (y - rect.y) / rect.h),
        ))
    }

    pub(super) fn draggable_tab(self, pane: Pane, tab: impl IntoElement) -> View {
        let offset = signal(px(0.));
        let dragging = signal(false);
        let cancel = move || {
            dragging.set(false);
            self.gap.set(None);
            self.drop_preview.set(None);
            offset.set(px(0.));
        };
        effect(move || {
            if dragging.get() {
                on_key_with(
                    "escape",
                    KeyOptions {
                        when: nsh_core::keymap::When::Always,
                        ..Default::default()
                    },
                    move |_| cancel(),
                );
            }
        });
        view()
            .on_layout(move |b: &Bounds<Points>| pane.tab_frame.set(*b))
            .claim_touches(TouchClaim::on_pan(nsh_core::PanActivation::default()))
            .on_responder_grant(move |_: &ResponderEvent| dragging.set(true))
            .on_responder_move(move |e: &ResponderEvent| {
                if !dragging.get_untracked() {
                    return;
                }
                let target = self.drop_target(pane.id, e);
                self.drop_preview.set(target);
                self.gap.set(if target.is_none() {
                    self.gap_at(pane, e.gesture.delta)
                } else {
                    None
                });
                offset.set(if target.is_some() {
                    px(0.)
                } else {
                    self.drag_offset(pane, e.gesture.delta.x)
                });
            })
            .on_responder_terminate(move |_: &ResponderEvent| cancel())
            .on_responder_release(move |e: &ResponderEvent| {
                if !dragging.get_untracked() {
                    return;
                }
                let preview = self.drop_preview.get_untracked();
                let gap = self.gap.get_untracked();
                cancel();
                if let Some((target, zone)) = preview {
                    if !self.modal() && self.drop_target(pane.id, e) == preview {
                        if zone == Zone::Center {
                            self.swap(pane.id, target);
                        } else if self.splits.redock(pane.id, target, zone) {
                            self.save();
                        }
                    }
                    return;
                }
                if let Some(gap) = gap
                    && self.gap_at(pane, e.gesture.delta) == Some(gap)
                {
                    self.reorder(pane, gap.target);
                }
            })
            .transition_transform()
            .ease_out()
            .duration(move || {
                if dragging.get() || self.gap.get().is_none() {
                    0.
                } else {
                    crate::ui::controls::fast()
                }
            })
            .translate_x(move || {
                if dragging.get() {
                    offset.get()
                } else {
                    px(self
                        .gap
                        .get()
                        .map_or(0., |gap| gap.shift(pane.tab_frame.get().origin.x.0)))
                }
            })
            .z_index(move || i32::from(dragging.get()))
            .style_when(
                move || dragging.get(),
                |s| s.bg(|| nsh_base::theme().popover).rounded_full(),
            )
            .child(tab)
    }
}

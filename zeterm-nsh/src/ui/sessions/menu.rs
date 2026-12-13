//! Commands target the tab that opened the native menu, even for background tabs.
use super::{Desk, Pane, Sessions, tr};
use nsh_core::{
    ContextMenuEvent,
    element::desktop::{MenuItem, popup_menu_at},
    geometry::Axis,
};

impl Sessions {
    pub(super) fn tab_menu(self, pane: Pane, desk: Desk, event: &ContextMenuEvent) {
        if self.modal() || desk.panel_open() {
            return;
        }
        let command = move |title: &'static str, action: fn(Sessions, Pane, Desk)| {
            MenuItem::new(title).on_select(move || {
                if self.modal()
                    || desk.panel_open()
                    || !self.panes.with_untracked(|v| v.contains(&pane))
                {
                    return;
                }
                self.select(pane);
                action(self, pane, desk);
            })
        };
        let mut items = vec![
            command(tr("Find in terminal", "在终端中查找"), |s, _, _| {
                s.finding.set(true)
            }),
            command(tr("Focus pane", "专注当前窗格"), |_, _, d| {
                d.focus_mode.set(true)
            }),
            MenuItem::separator(),
            command(tr("Rename tab", "重命名标签"), |s, _, _| s.rename()),
            command(pane.pin_label(), |s, p, _| s.toggle_pin(p)),
            MenuItem::separator(),
            command(tr("Split right", "向右分屏"), |s, _, d| {
                s.add(d, Some(Axis::Horizontal))
            }),
            command(tr("Split down", "向下分屏"), |s, _, d| {
                s.add(d, Some(Axis::Vertical))
            }),
        ];
        items.push(MenuItem::separator());
        if !pane.action_disabled() {
            items.push(command(tr("Close tab", "关闭标签"), |s, p, d| {
                s.close_tab(d, p)
            }));
        }
        if self.can_reopen() {
            items.push(
                MenuItem::new(tr("Reopen closed tab", "重新打开已关闭标签"))
                    .on_select(move || self.reopen(desk)),
            );
        }
        drop(popup_menu_at(items, event.page_position));
    }
}

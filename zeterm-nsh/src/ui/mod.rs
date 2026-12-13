mod appearance;
pub(crate) mod chrome;
mod controls;
mod files;
#[cfg(target_os = "linux")]
pub(crate) mod gtk_dialog;
mod guide;
mod icon;
mod onboarding;
mod palette;
mod paste;
mod quick_open;
mod sessions;
mod settings;
mod split;
mod terminal;
mod vault;
mod workspace;
mod zoom;

use self::sessions::{Pane, Sessions, launch};
use self::terminal::{TerminalApi, TerminalEvent, terminal};
use nsh_base::theme;
use nsh_core::prelude::*;
use portable_pty::PtySize;

use self::controls::tr;
use crate::local::Input;

pub fn terminal_window() -> impl IntoElement {
    let preference = appearance::Preference::load();
    terminal::fonts::load();
    palette::load();
    let zoom = zoom::Zoom::load();
    let quick = signal(false);
    let desk = workspace::Desk::new(zoom, preference);
    let tabs = Sessions::new(desk);
    let frame = tabs.surface;
    let connected = move || tabs.active.get().connected();
    let start = move || launch(tabs.active.get_untracked(), desk, tabs);
    let focus = move || tabs.active.get_untracked().focus();
    effect(move || {
        if quick.get() || desk.panel_open() || tabs.active.get().dialog.get().is_some() {
            tabs.finding.set(false);
        }
    });
    let blocked = move || quick.get_untracked() || desk.panel_open() || tabs.modal();
    view()
        .flex_1()
        .font_family(|| {
            theme()
                .font_sans
                .clone()
                .unwrap_or_else(|| "system-ui".into())
        })
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(chrome::header(desk, tabs, quick, preference))
        .child(onboarding::tour(desk, quick, connected, start, focus))
        .child(when(
            move || desk.tour_unsaved.get(),
            || {
                text(tr("Could not save welcome preference", "未能保存引导偏好"))
                    .text_sm()
                    .text_color(|| theme().destructive)
            },
        ))
        .child(tabs.bar(desk, blocked))
        .child(tabs.editor())
        .child(desk.overlay(tabs, connected, start, focus))
        .child(quick_open::palette(
            quick, preference, desk, connected, start, focus, tabs,
        ))
        .child(
            view()
                .flex_row()
                .flex_1()
                .min_h(px(0.0))
                .child(desk.sidebar(connected, start, focus))
                .child(
                    view()
                        .flex_1()
                        .bg(palette::background)
                        .on_layout(move |b: &Bounds<Points>| frame.set(*b))
                        .child(each(
                            tabs.panes,
                            |p| p.id,
                            move |p, _| surface(p.get_untracked(), desk, tabs),
                        ))
                        .child(tabs.splits.handles(frame, move || tabs.save()))
                        .child(desk.welcome(start, blocked)),
                )
                .child(when(
                    move || tabs.finding.get(),
                    move || {
                        let pane = tabs.active.get_untracked();
                        pane.handle.api::<terminal::TerminalApi>().map(move |api| {
                            api.find_panel(move || {
                                tabs.finding.set(false);
                                focus();
                            })
                        })
                    },
                )),
        )
}

fn surface(pane: Pane, desk: workspace::Desk, tabs: Sessions) -> impl IntoElement {
    let handle = pane.handle;
    let zoom = desk.zoom;
    let active = move || tabs.active.get() == pane;
    let visible = computed(move || tabs.splits.visible(pane.id));
    effect(move || {
        if visible.get()
            && let Some(api) = handle.api::<TerminalApi>()
        {
            api.reveal();
        }
    });
    // The keyed surface owns the session root, including its pending reader.
    cleanup(move || pane.owner.dispose());
    view()
        .absolute()
        .left(move || Length::from(relative(tabs.splits.rect(pane.id).x)))
        .top(move || Length::from(relative(tabs.splits.rect(pane.id).y)))
        .w(move || Length::from(relative(tabs.splits.rect(pane.id).w)))
        .h(move || Length::from(relative(tabs.splits.rect(pane.id).h)))
        .overflow_hidden()
        .p_3()
        .style_when(move || !visible.get(), |s| s.invisible())
        .child(
            terminal()
                .component_ref(&handle)
                .on_activated(move || tabs.receive_focus(pane))
                .on_surface_pressed(move || tabs.finding.set(false))
                .cursor_style(move |s| {
                    s.bg(move || {
                        palette::foreground().opacity(if active() && pane.connected() {
                            0.45
                        } else {
                            0.0
                        })
                    })
                })
                .font_size(move || px(zoom.points()))
                .line_height(move || zoom.line_height())
                .scrollback(10_000u32)
                .flex_1()
                .accessibility_label(tr("Terminal", "终端"))
                .on_data(move |data: &SharedString| {
                    if active() {
                        pane.send(Input::Data(data.as_bytes().to_vec()));
                    }
                })
                .on_reply(move |bytes: &Vec<u8>| {
                    pane.send(Input::Data(bytes.clone()));
                })
                .on_split_request(move |axis: &nsh_core::geometry::Axis| {
                    tabs.receive_focus(pane);
                    if active() && !desk.panel_open() {
                        tabs.add(desk, Some(*axis));
                    }
                })
                .on_find_request(move || {
                    tabs.receive_focus(pane);
                    if active() && !desk.panel_open() && !tabs.modal() {
                        tabs.finding.set(true);
                    }
                })
                .on_paste_request(paste::handler(pane, tabs))
                .on_resize(move |event: &TerminalEvent| {
                    if let TerminalEvent::Resize(cols, rows) = event {
                        let next = PtySize {
                            cols: (*cols).clamp(2, u16::MAX.into()) as u16,
                            rows: (*rows).clamp(1, u16::MAX.into()) as u16,
                            ..PtySize::default()
                        };
                        pane.resized(next, desk, tabs);
                    }
                }),
        )
        .child(tabs.prompt(pane, desk))
        .child(dynamic(move || {
            let Some((_, zone)) = tabs.drop_preview.get().filter(|(id, _)| *id == pane.id) else {
                return view().hidden();
            };
            let (x, y, w, h, label) = zone.preview();
            view()
                .absolute()
                .left(relative(x))
                .top(relative(y))
                .w(relative(w))
                .h(relative(h))
                .pointer_events(PointerEvents::None)
                .items_center()
                .justify_center()
                .bg(controls::scrim)
                .child(controls::hint(label))
        }))
}

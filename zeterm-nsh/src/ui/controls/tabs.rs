//! One native follower per strip: selection changes never resize the triggers.
use super::{Control, Material, focus_surface, instant};
use nsh_base::{tab, tabs, theme};
use nsh_core::{geometry::Axis, prelude::*};

fn strip(label: &'static str) -> nsh_base::TabsElement {
    tabs()
        .orientation(Axis::Horizontal)
        .accessibility_label(label)
        .flex_row()
        .self_start()
        .gap_1()
        .p_1()
        .rounded_full()
        .lit("rail-top", "tab-track")
        .indicator_style(|s| {
            s.top_1()
                .bottom_1()
                .rounded_full()
                .lit("tab-light", "tab-surface")
        })
}

pub(in crate::ui) fn item(
    selected: impl Fn() -> bool + Copy + 'static,
    icon: impl IntoElement,
    title: impl Fn() -> String + 'static,
) -> nsh_base::TabElement {
    tab()
        .selected(selected)
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .compact()
        .py_1()
        .px_3()
        .rounded_full()
        .transition_colors()
        .duration(instant)
        .hover(move |s| {
            s.bg(move || {
                theme()
                    .foreground
                    .opacity(if selected() { 0.0 } else { 0.045 })
            })
        })
        .active(|s| s.bg(|| theme().foreground.opacity(0.09)))
        .focus_visible(|s| s.bg(focus_surface))
        .child(icon)
        .child(
            text(title)
                .max_w(px(220.))
                .truncate()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .transition_colors()
                .duration(instant)
                .text_color(move || {
                    if selected() {
                        theme().foreground
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
}

/// Scroll only when the selected tab would be clipped. Manual scrolling must
/// not retrigger reveal, so read the offset without tracking it.
#[derive(Clone, Copy)]
pub(in crate::ui) struct Viewport {
    strip: ElementRef,
    offset: Signal<Points>,
    width: Signal<Points>,
}

impl Viewport {
    pub fn new() -> Self {
        Self {
            strip: element_ref(),
            offset: signal(px(0.)),
            width: signal(px(0.)),
        }
    }

    // Limit reflow to the strip. Never request a window-wide transition:
    // split geometry and the PTY cell grid must update immediately.
    pub fn animate_count(self, count: impl Fn() -> usize + 'static) {
        use nsh_core::element::{LayoutCurve, LayoutTransition};
        let previous = std::cell::Cell::new(untracked(&count));
        effect(move || {
            let n = count();
            if previous.replace(n) != n && !reduce_motion() {
                self.strip
                    .animate_layout(LayoutTransition::new(LayoutCurve::EaseOut, super::fast()));
            }
        });
    }

    pub fn reveal(self, bounds: Bounds<Points>) {
        let width = self.width.get().0;
        if width <= 0. || bounds.size.width.0 <= 0. {
            return;
        }
        let start = (bounds.origin.x.0 - 4.).max(0.);
        let end = bounds.origin.x.0 + bounds.size.width.0 + 4.;
        let offset = self.offset.get_untracked().0;
        let target = offset.clamp((end - width).min(start), start);
        if (offset - target).abs() > 0.5 {
            self.strip.scroll_to_offset(px(target), false);
        }
    }

    pub fn render(
        self,
        label: &'static str,
        items: impl IntoElement,
        previous: impl IntoElement,
        next: impl IntoElement,
    ) -> impl IntoElement {
        let available = signal(px(0.));
        let content = signal(px(0.));
        let overflow = computed(move || available.get().0 > 0. && content.get() > available.get());
        view()
            .flex_row()
            .items_center()
            .flex_1()
            .min_w(px(0.))
            .gap_1()
            .on_layout(move |b: &Bounds<Points>| available.set(b.size.width))
            .child(
                scroll()
                    .horizontal()
                    .scrollbar(nsh_core::ScrollbarSetting::Hidden)
                    .rounded_full()
                    .overflow_hidden()
                    .element_ref(&self.strip)
                    .on_layout(move |b: &Bounds<Points>| self.width.set(b.size.width))
                    .on_scroll(move |e: &nsh_core::element::ScrollEvent| {
                        self.offset.set(e.offset.x)
                    })
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        strip(label)
                            .on_layout(move |b: &Bounds<Points>| content.set(b.size.width))
                            .child(items),
                    ),
            )
            .child(
                view()
                    .flex_row()
                    .gap_1()
                    .style_when(move || !overflow.get(), |s| s.hidden())
                    .child(previous)
                    .child(next),
            )
    }
}

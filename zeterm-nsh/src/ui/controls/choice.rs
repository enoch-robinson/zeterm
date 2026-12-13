use super::{field_surface, instant, tr};
use crate::ui::icon::Icon;
use nsh_base::{SelectEntry, SelectItem, select, theme};
use nsh_core::prelude::*;
use std::collections::HashMap;
use uuid::Uuid;

// A native null means no selection. Inheritance is a selectable, named row.
const INHERIT: &str = "inherit";

pub(in crate::ui) fn choice(
    id: &'static str,
    label: &'static str,
    options: Vec<(Option<Uuid>, String)>,
    selected: Signal<Option<Uuid>>,
) -> impl IntoElement {
    select_field(
        id,
        label,
        options,
        move || selected.get(),
        move |v| selected.set(v),
        |v| v.map_or_else(|| INHERIT.into(), |id| id.to_string().into()),
    )
}

pub(in crate::ui) fn select_field<T: Clone + Eq + std::hash::Hash + 'static>(
    id: &'static str,
    label: &'static str,
    options: Vec<(T, String)>,
    selected: impl Fn() -> T + Copy + 'static,
    change: impl Fn(T) + 'static,
    key: impl Fn(T) -> SharedString + Copy + 'static,
) -> impl IntoElement {
    let mut values = HashMap::new();
    let (items, titles): (Vec<_>, HashMap<_, _>) = options
        .into_iter()
        .map(|(value, title)| {
            let k = key(value.clone());
            values.insert(k.clone(), value.clone());
            let item = SelectItem::new(k, title);
            let title = item.title.clone();
            (item, (value, title))
        })
        .unzip();
    let unavailable = tr("Unavailable", "不可用");
    let trigger = view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_w(px(0.0))
        .min_h(|| px(theme().number("control-field").unwrap_or(36.0)))
        .px_3()
        .py_2()
        .border_1()
        .border_color(|| theme().border)
        .rounded(|| theme().radius)
        .transition_colors()
        .duration(instant)
        .hover(|s| s.bg(|| theme().color("control-hover").unwrap_or(theme().background)))
        .active(|s| s.bg(|| theme().color("control-pressed").unwrap_or(theme().border)))
        .child(
            text(move || {
                titles
                    .get(&selected())
                    .cloned()
                    .unwrap_or_else(|| unavailable.into())
            })
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_sm()
            .text_color(|| theme().foreground),
        )
        .child(
            Icon::Chevron
                .view()
                .flex_shrink_0()
                .rotate(deg(90.0))
                .text_color(|| theme().muted_foreground),
        );

    view()
        .gap_1()
        .child(
            text(label)
                .text_xs()
                .text_color(|| theme().muted_foreground),
        )
        .child(
            select()
                .test_id(id)
                .accessibility_label(label)
                .placeholder(unavailable)
                .disabled(items.is_empty())
                .items(items)
                .value(move || Some(key(selected())))
                .on_change(move |next: &Option<SharedString>| {
                    if let Some(value) = next.as_ref().and_then(|key| values.get(key)) {
                        change(value.clone());
                    }
                })
                .rounded(|| theme().radius)
                .bg(||theme().background).focus_within(|s|s.bg(field_surface))
                .trigger(trigger)
                .offset(px(4.0))
                .popup_style(|s| {
                    // One point of border plus four of padding around the option.
                    s.p_1()
                        .rounded(|| px(theme().number("radius-small").unwrap_or(4.) + 5.))
                        .border_1()
                        .border_color(|| theme().border)
                        .bg(|| theme().popover)
                        .shadow_md()
                })
                .item_class(
                    "flex-row items-center rounded-(--radius-small) px-2 py-2 text-popover-foreground \
                     focus:bg-accent focus:text-accent-foreground selected:font-semibold",
                )
                .render_item(move |item: &SelectEntry| {
                    let value = item.value.clone();
                    view()
                        .flex_1()
                        .min_w(px(0.))
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text(item.title.clone())
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .text_sm(),
                        )
                        .child(Icon::Check.view().flex_shrink_0().opacity(move || {
                            if key(selected()) == value {
                                1.0_f32
                            } else {
                                0.0_f32
                            }
                        }))
                }),
        )
}

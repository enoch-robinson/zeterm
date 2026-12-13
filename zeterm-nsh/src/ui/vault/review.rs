//! Shared per-field preview for host moves and group inheritance changes.
use super::{directory::describe_fields, tr};
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;
use zeterm_core::entities::catalog::{Catalog, Effective, Source};

#[derive(PartialEq)]
pub(super) struct Impact {
    pub(super) host: Uuid,
    pub(super) before: Effective,
    pub(super) after: Effective,
}

impl Impact {
    pub(super) fn comparison(&self, current: &Catalog, next: &Catalog) -> [String; 2] {
        let [port, identity] = self.distinguish(
            describe_fields(current, self.before),
            describe_fields(next, self.after),
        );
        [port, identity].map(|[before, after]| comparison(before, after))
    }

    fn distinguish(
        &self,
        [mut port, mut identity]: [String; 2],
        [mut new_port, mut new_identity]: [String; 2],
    ) -> [[String; 2]; 2] {
        // Disambiguate each field independently even when both fields change.
        let qualify = |label: &mut String, source| {
            if let Source::Group(id) = source {
                label.push_str(&format!(" · {id}"));
            }
        };
        if port == new_port && self.before.port != self.after.port {
            qualify(&mut port, self.before.port.1);
            qualify(&mut new_port, self.after.port.1);
        }
        if identity == new_identity && self.before.identity != self.after.identity {
            for (label, value) in [
                (&mut identity, self.before),
                (&mut new_identity, self.after),
            ] {
                if let Some((id, source)) = value.identity {
                    label.push_str(&format!(" · {id}"));
                    qualify(label, source);
                }
            }
        }
        [[port, new_port], [identity, new_identity]]
    }
}

pub(super) fn comparison(before: String, after: String) -> String {
    if before == after {
        format!("{before} · {}", tr("Unchanged", "不变"))
    } else {
        format!("{before} → {after}")
    }
}

#[derive(Default, PartialEq)]
pub(super) struct ReviewRow {
    pub title: String,
    pub route: Option<String>,
    pub settings: Option<[String; 2]>,
}

pub(super) fn review_row(read: impl Fn() -> ReviewRow + 'static) -> impl IntoElement {
    let row = computed(read);
    let field = move |label: &'static str, value: fn(&ReviewRow) -> Option<&String>| {
        when(
            move || row.with(|r| value(r).is_some()),
            move || {
                super::controls::property(label, move || {
                    row.with(|r| value(r).cloned().unwrap_or_default())
                })
            },
        )
    };
    view()
        .py_2()
        .gap_1()
        .child(
            text(move || row.with(|r| r.title.clone()))
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(|| theme().foreground),
        )
        .child(field(tr("Group", "分组"), |r| r.route.as_ref()))
        .child(field(tr("Port", "端口"), |r| {
            r.settings.as_ref().map(|s| &s[0])
        }))
        .child(field(tr("Identity", "身份"), |r| {
            r.settings.as_ref().map(|s| &s[1])
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguish_same_named_identities_even_if_port_also_changes() {
        let [a, b, host] = [1, 2, 3].map(Uuid::from_u128);
        let settings = |port, id| Effective {
            port: (port, Source::Global),
            identity: Some((id, Source::Host(host))),
        };
        let change = Impact {
            host,
            before: settings(22, a),
            after: settings(2222, b),
        };
        let [_, [old, new]] =
            change.distinguish(["22".into(), "Ops".into()], ["2222".into(), "Ops".into()]);
        assert!(old.contains(&a.to_string()) && new.contains(&b.to_string()));
    }
}

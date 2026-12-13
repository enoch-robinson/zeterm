//! One read-only inspection per mounted directory. Never request a credential.
use super::{Entry, Vault, controls, tr};
use nsh_core::prelude::*;

impl Vault {
    pub(super) fn inspect_host(
        self,
        host: Entry,
        edit: impl Fn(Entry) + Copy + 'static,
        close: impl Fn() + 'static,
    ) -> impl IntoElement {
        let endpoint = host.endpoint();
        let (group, settings) = self.directory.with_untracked(|d| {
            let group = host
                .group
                .map(|id| d.group_path(id))
                .unwrap_or_else(|| tr("No group", "不分组").into());
            let settings = host
                .id
                .and_then(|id| d.catalog.effective(id).ok())
                .map(|s| super::directory::describe_fields(&d.catalog, s));
            (group, settings)
        });
        let tags = host.tags.join(" · ");
        let name = host.name.clone();
        let entry = stored(host);
        let actions = view()
            .flex_row()
            .gap_1()
            .child(controls::actions::compact(
                "host-edit",
                tr("Edit", "编辑"),
                move || edit(entry.get()),
            ))
            .child(controls::actions::compact(
                "host-duplicate",
                tr("Duplicate", "创建副本"),
                move || edit(entry.get().duplicate(tr(" (copy)", "（副本）"))),
            ));
        let address = view()
            .flex_row()
            .gap_2()
            .items_center()
            .child(
                controls::property(tr("Endpoint", "地址"), endpoint.clone())
                    .flex_1()
                    .min_w(px(0.)),
            )
            .child(controls::actions::copy_value(
                "host-copy",
                tr("Copy", "复制"),
                endpoint,
            ));
        let fields = view()
            .gap_1()
            .child(controls::property(tr("Group", "分组"), group))
            .child(match settings {
                Some([port, identity]) => view()
                    .gap_1()
                    .child(controls::property(tr("Port", "端口"), port))
                    .child(controls::property(tr("Identity", "身份"), identity)),
                None => view().child(super::hint(tr("Configuration unavailable", "无法读取配置"))),
            })
            .when(!tags.is_empty(), |v| {
                v.child(controls::property(tr("Tags", "标签"), tags))
            });
        controls::inspector(name, actions, close)
            .child(address)
            .child(fields)
    }
}

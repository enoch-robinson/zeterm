use super::{Change, Page, Vault, hint, primary, secret};
use crate::ui::{
    controls::{self, ActionStyle, choice, field, secondary, tr},
    icon::Icon,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use uuid::Uuid;
use zeroize::Zeroizing;
use zeterm_core::entities::catalog::{Credential, Identity, Source};

fn method(c: Credential) -> &'static str {
    match c {
        Credential::Agent => "SSH Agent",
        Credential::Password(_) => tr("Password", "密码"),
        Credential::PrivateKey(_) => tr("Private key", "私钥"),
    }
}

impl Vault {
    pub(super) fn identities(self, viewport: ElementRef) -> impl IntoElement {
        let ids = self.directory.with_untracked(|d| {
            let items = d.catalog.identities();
            let mut ids: Vec<_> = items.keys().copied().collect();
            ids.sort_unstable_by_key(|id| (&items[id].name, *id));
            ids
        });
        let refs = stored(super::directory::references(ids.iter().copied()));
        let count = ids.len();
        let ids = stored(ids);
        view()
            .gap_3()
            .when(count == 0, |v| {
                v.child(hint(tr(
                    "Add an SSH identity to reuse it across hosts and groups.",
                    "添加 SSH 身份后，可在主机和组之间复用。",
                )))
            })
            .child(primary(
                "identity-add",
                tr("Add identity", "添加身份"),
                move || self.navigate(Page::Identity(None), viewport),
            ))
            .when(count > 0, move |v| {
                v.child(
                    list(
                        move || count,
                        move |at| {
                            let key = move || ids.with(|ids| ids.get(at.index()).copied());
                            let row = move || {
                                let id = key()?;
                                self.directory
                                    .with(|d| d.catalog.identities().get(&id).cloned())
                            };
                            controls::detail_row(
                                None,
                                Icon::Identity.view(),
                                move || row().map(|item| item.name).unwrap_or_default(),
                                move || {
                                    row()
                                        .zip(key())
                                        .map(|(item, id)| {
                                            format!(
                                                "{} · {} · {}",
                                                item.username,
                                                method(item.credential),
                                                refs.with(|r| r[&id].clone())
                                            )
                                        })
                                        .unwrap_or_default()
                                },
                                || false,
                                move || {
                                    if let Some(id) = key() {
                                        self.navigate(Page::Identity(Some(id)), viewport)
                                    }
                                },
                            )
                        },
                    )
                    .keys(move || ids.get())
                    .estimated_item_size(px(56.0))
                    .h(move || {
                        let height = 20.0 + 36.0 * nsh_core::element::font_scale();
                        let rows = (window().height.0 * 0.4 / height).floor().clamp(1.0, 5.0);
                        px(height * rows.min(count as f32))
                    }),
                )
            })
            .child(secondary(
                "identities-back",
                tr("Back to vault", "返回保险库"),
                move || self.navigate(Page::Overview, viewport),
            ))
    }

    fn identity_references(self, uses: Vec<Source>) -> impl IntoElement {
        let count = uses.len();
        let uses = stored(uses);
        view()
            .gap_1()
            .child(
                text(format!("{}: {count}", tr("Direct references", "直接引用")))
                    .text_sm()
                    .text_color(|| theme().foreground),
            )
            .when(count > 0, move |v| {
                v.child(
                    list(
                        move || count,
                        move |at| {
                            text(move || {
                                let source = uses.with(|items| items.get(at.index()).copied());
                                self.directory.with(|d| match source {
                                    Some(Source::Global) => {
                                        tr("Vault defaults", "保险库默认设置").to_owned()
                                    },
                                    Some(Source::Group(id)) => d
                                        .catalog
                                        .groups()
                                        .get(&id)
                                        .map(|g| format!("{} · {}", tr("Group", "组"), g.name))
                                        .unwrap_or_default(),
                                    Some(Source::Host(id)) => d
                                        .catalog
                                        .hosts()
                                        .get(&id)
                                        .map(|h| {
                                            format!(
                                                "{} · {} · {} · {id}",
                                                tr("Host", "主机"),
                                                h.name,
                                                h.address
                                            )
                                        })
                                        .unwrap_or_default(),
                                    None => String::new(),
                                })
                            })
                            .text_sm()
                            .text_color(|| theme().muted_foreground)
                        },
                    )
                    .estimated_item_size(px(40.0))
                    .h(move || px(40.0 * nsh_core::element::font_scale() * count.min(3) as f32)),
                )
                .child(hint(tr(
                    "Change these references before removing this identity.",
                    "请先更改以上引用，再移除此身份。",
                )))
            })
    }

    fn authentication(
        self,
        selected: Signal<Option<Uuid>>,
        fresh: Uuid,
        password: Stored<Zeroizing<String>>,
    ) -> impl IntoElement {
        let mut options = vec![
            (None, "SSH Agent".to_owned()),
            (
                Some(fresh),
                tr("New SSH password", "新建 SSH 密码").to_owned(),
            ),
        ];
        // Directory::new excludes known private keys from the password choices.
        self.directory.with_untracked(|d| {
            let labels = super::directory::references(d.credentials.iter().copied());
            let mut owners = std::collections::BTreeMap::new();
            for item in d.catalog.identities().values() {
                if let Credential::Password(key) = item.credential {
                    owners.entry(key).or_insert(&item.name);
                }
            }
            options.extend(d.credentials.iter().map(|&id| {
                (
                    Some(id),
                    format!(
                        "{} · {} · {}",
                        labels[&id],
                        tr("Vault password", "库内密码"),
                        owners
                            .get(&id)
                            .map(|s| s.as_str())
                            .unwrap_or(tr("Unassigned", "未关联"))
                    ),
                )
            }))
        });
        view()
            .gap_2()
            .child(choice(
                "identity-credential",
                tr("Authentication", "认证方式"),
                options,
                selected,
            ))
            .child(when(
                move || selected.get() == Some(fresh),
                move || {
                    cleanup(move || {
                        password.try_with(|value| *value = Zeroizing::new(String::new()));
                    });
                    secret(
                        self,
                        "identity-password",
                        tr("New SSH password", "新建 SSH 密码"),
                        password,
                        || {},
                    )
                },
            ))
    }
    pub(super) fn identity_editor(
        self,
        id: Option<Uuid>,
        viewport: ElementRef,
    ) -> impl IntoElement {
        let original = self
            .directory
            .with_untracked(|d| id.and_then(|id| d.catalog.identities().get(&id).cloned()));
        let back = move || self.navigate(Page::Identities, viewport);
        let form = view().gap_3();
        if id.is_some() && original.is_none() {
            return form
                .child(hint(tr("Identity no longer exists.", "该身份已不存在。")))
                .child(secondary(
                    "identity-back",
                    tr("Back to identities", "返回身份列表"),
                    back,
                ));
        }
        let uses = self
            .directory
            .with_untracked(|d| id.map(|id| d.catalog.identity_uses(id)).unwrap_or_default());
        let key_bound = original
            .as_ref()
            .is_some_and(|i| matches!(i.credential, Credential::PrivateKey(_)));
        let removable = id.is_some() && uses.is_empty() && !key_bound;
        let item = original.unwrap_or(Identity {
            name: String::new(),
            username: String::new(),
            credential: Credential::Agent,
        });
        let saved = stored(format!(
            "{} · {} · {}",
            item.name,
            item.username,
            method(item.credential)
        ));
        let name = signal(item.name);
        let username = signal(item.username);
        let selected = signal(match item.credential {
            Credential::Password(key) => Some(key),
            _ => None,
        });
        let fresh = Uuid::new_v4();
        let password = stored(Zeroizing::new(String::new()));
        let pass = stored(Zeroizing::new(String::new()));
        let confirm = signal(false);
        let error = signal("");
        let submit = move || {
            if pass.with(|s| s.is_empty()) {
                error.set(tr("Enter the vault passphrase.", "请输入保险库口令。"));
                return;
            }
            if confirm.get_untracked() {
                let Some(id) = id else { return };
                if self
                    .directory
                    .with_untracked(|d| !d.catalog.identity_uses(id).is_empty())
                {
                    error.set(tr("This identity is in use.", "此身份仍在使用中。"));
                    return;
                }
                self.save_change(Change::RemoveIdentity(id), pass);
                return;
            }
            let name = name.get_untracked().trim().to_owned();
            let username = username.get_untracked().trim().to_owned();
            if name.is_empty() || username.is_empty() {
                error.set(tr(
                    "Enter a name and SSH username.",
                    "请填写身份名称和 SSH 用户名。",
                ));
                return;
            }
            if [&name, &username]
                .iter()
                .any(|s| s.len() > 1024 || s.contains(char::is_control))
            {
                error.set(tr(
                    "Use at most 1024 bytes per field and no control characters.",
                    "每项最多 1024 字节，不能含控制字符。",
                ));
                return;
            }
            let credential = match item.credential {
                Credential::PrivateKey(key) => Credential::PrivateKey(key),
                _ => selected
                    .get_untracked()
                    .map_or(Credential::Agent, Credential::Password),
            };
            let new_password = match credential {
                Credential::Password(key) if key == fresh => {
                    if password.with(|s| s.is_empty()) {
                        error.set(tr("Enter a new SSH password.", "请输入新的 SSH 密码。"));
                        return;
                    }
                    Some(password.replace(Zeroizing::new(String::new())))
                },
                Credential::Password(key)
                    if !self
                        .directory
                        .with_untracked(|d| d.credentials.contains(&key)) =>
                {
                    error.set(tr(
                        "Select an available password or SSH Agent.",
                        "请选择可用密码或 SSH Agent。",
                    ));
                    return;
                },
                _ => None,
            };
            self.save_change(
                Change::Identity(
                    id.unwrap_or_else(Uuid::new_v4),
                    Identity {
                        name,
                        username,
                        credential,
                    },
                    new_password,
                ),
                pass,
            );
        };
        form.child(when(
            move || !confirm.get(),
            move || {
                let fields = view()
                    .gap_2()
                    .child(field(
                        "identity-name",
                        tr("Identity name", "身份名称"),
                        false,
                        true,
                        name.get_untracked(),
                        move |s| name.set(s.into()),
                        || {},
                    ))
                    .child(field(
                        "identity-username",
                        tr("SSH username", "SSH 用户名"),
                        false,
                        false,
                        username.get_untracked(),
                        move |s| username.set(s.into()),
                        || {},
                    ));
                match item.credential {
                    Credential::PrivateKey(key) => fields.child(
                        text(format!(
                            "{} · {key}",
                            tr("Private key (retained)", "保留原私钥引用")
                        ))
                        .text_sm()
                        .text_color(|| theme().muted_foreground),
                    ),
                    _ => fields.child(self.authentication(selected, fresh, password)),
                }
            },
        ))
        .when_some(id, move |v, id| {
            v.child(
                text(format!("{} · {id}", tr("Identity", "身份")))
                    .text_xs()
                    .text_color(|| theme().muted_foreground),
            )
            .when(key_bound, |v| {
                v.child(hint(tr(
                    "Keep this identity linked to preserve the private key type.",
                    "此身份保留私钥类型关联，暂不支持移除。",
                )))
            })
            .child(self.identity_references(uses))
            .child(when(
                move || confirm.get(),
                move || {
                    text(move || format!("{} {}?", tr("Remove identity", "移除身份"), saved.get()))
                        .text_base()
                        .text_color(|| theme().foreground)
                },
            ))
        })
        .child(hint(tr(
            "Saving encrypts the vault again. Set up keychain unlock again afterward.",
            "保存会重新加密保险库，之后需重新设置钥匙串解锁。",
        )))
        .child(secret(
            self,
            "identity-pass",
            tr("Vault passphrase", "保险库口令"),
            pass,
            || {},
        ))
        .child(when(
            move || !error.get().is_empty(),
            move || {
                text(move || error.get())
                    .text_sm()
                    .text_color(|| theme().destructive)
            },
        ))
        .child(controls::action(
            "identity-save",
            move || {
                if confirm.get() {
                    tr("Confirm removal", "确认移除")
                } else {
                    tr("Save identity", "保存身份")
                }
            },
            move || {
                if confirm.get() {
                    ActionStyle::Danger
                } else {
                    ActionStyle::Primary
                }
            },
            || false,
            submit,
        ))
        .child(
            view()
                .flex_row()
                .justify_between()
                .child(secondary("identity-cancel", tr("Cancel", "取消"), back))
                .child(when(
                    move || removable && !confirm.get(),
                    move || {
                        secondary(
                            "identity-remove",
                            tr("Remove identity", "移除身份"),
                            move || {
                                error.set("");
                                confirm.set(true);
                                viewport.scroll_to(Default::default(), false);
                            },
                        )
                    },
                )),
        )
    }
}

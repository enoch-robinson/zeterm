//! One mounted page owns one attempt. Leaving it closes the event receiver;
//! no approval or terminal can be delivered to a later visit.
use super::{Page, Vault, hint, primary, worker::Command};
use crate::{
    local::remote::{Attempt, Event, Failure, Target},
    ui::{
        controls::{secondary, tr},
        icon::Icon,
        sessions::Sessions,
        workspace::Desk,
    },
};
use nsh_base::theme;
use nsh_core::prelude::*;
use tokio::sync::oneshot;
use uuid::Uuid;
use zeroize::Zeroizing;
use zeterm_core::entities::catalog::Credential;

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Review,
    Connecting,
    Authenticating { save: bool },
    Verify,
    Changed,
    Failed(Failure),
}

fn explain(error: Failure) -> &'static str {
    match error {
        Failure::Identity => tr(
            "Assign an identity to the host or its group before connecting.",
            "请先为主机或所属组指定身份。",
        ),
        Failure::Key => tr(
            "This private key cannot be used here yet. Choose a password or SSH Agent identity.",
            "暂不支持此私钥，请选择密码或 SSH Agent 身份。",
        ),
        Failure::Address => tr(
            "Check the host address. Enter the port separately.",
            "请检查主机地址，端口应单独填写。",
        ),
        Failure::Unavailable => tr(
            "Host or credential unavailable. Unlock the vault again.",
            "主机或凭据不可用，请重新解锁保险库。",
        ),
        Failure::Authentication => tr(
            "Sign-in failed. Check the SSH username and authentication method.",
            "认证失败，请检查 SSH 用户名和认证方式。",
        ),
        Failure::Blocked => tr(
            "Host key verification failed. The key may have changed or been revoked. Check the saved record with your administrator.",
            "主机密钥核验失败。密钥可能已更换或撤销，请与管理员核对已保存的记录。",
        ),
        Failure::Timeout => tr(
            "Connection timed out. Check the network and try again.",
            "连接超时，请检查网络后重试。",
        ),
        Failure::Transport => tr(
            "Could not open an SSH terminal. Check the address, port and server settings.",
            "无法打开 SSH 终端，请检查地址、端口和服务器设置。",
        ),
    }
}

impl Vault {
    pub(super) fn connect(
        self,
        id: Uuid,
        viewport: ElementRef,
        desk: Desk,
        tabs: Sessions,
        dismiss: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        let back = move || self.navigate(Page::Hosts, viewport);
        let target = self
            .directory
            .with_untracked(|d| Target::resolve(&d.catalog, id));
        let card = view().gap_3();
        let target = match target {
            Err(reason) => {
                return card
                    .child(hint(explain(reason)))
                    .child(primary(
                        "ssh-edit",
                        tr("Edit host", "编辑主机"),
                        move || {
                            if let Some(entry) = self
                                .entries
                                .with_untracked(|v| v.iter().find(|e| e.id == Some(id)).cloned())
                            {
                                self.draft.set(entry);
                                self.navigate(Page::Editor, viewport);
                            }
                        },
                    ))
                    .child(secondary("ssh-back", tr("Back to hosts", "返回主机"), back))
                    .into_element();
            },
            Ok(target) => target,
        };
        self.review(target, viewport, desk, tabs, dismiss, back)
            .into_element()
    }

    pub(in crate::ui) fn review(
        self,
        target: Target,
        viewport: ElementRef,
        desk: Desk,
        tabs: Sessions,
        dismiss: impl Fn() + Copy + 'static,
        back: impl Fn() + Copy + 'static,
    ) -> impl IntoElement {
        let card = view().gap_3();
        let saved = target.saved;
        let password = stored(Zeroizing::new(String::new()));
        let empty = signal(true);
        let using_agent = signal(matches!(saved, None | Some((_, Credential::Agent))));
        let endpoint = if target.host.contains(':') {
            format!("[{}]:{}", target.host, target.port)
        } else {
            format!("{}:{}", target.host, target.port)
        };
        let stage = signal(Stage::Review);
        let form_height = signal(px(0.));
        let reply = stored(None::<oneshot::Sender<Option<bool>>>);
        let previous = signal(String::new());
        let key = signal(String::new());
        let algorithm = signal(String::new());
        let name = target.name.clone();
        let account = format!("{}@{endpoint}", target.username);
        let connected_account = stored(account.clone());
        let auth = match saved {
            Some((_, Credential::Agent)) => format!("{} · SSH Agent", target.identity),
            Some(_) => format!("{} · {}", target.identity, tr("Vault password", "库内密码")),
            None => tr(
                "Temporary session · No vault entry",
                "临时会话 · 不写入保险库",
            )
            .to_owned(),
        };
        let target = stored(target);
        let owner = Owner::current();
        let begin = move || {
            if !matches!(stage.get_untracked(), Stage::Review | Stage::Failed(_)) {
                return;
            }
            if saved.is_none() && !using_agent.get_untracked() && empty.get_untracked() {
                return;
            }
            let (events, updates) = async_channel::bounded(2);
            let pending = events.downgrade();
            let attempt = Attempt {
                target: target.get(),
                password: if saved.is_none() && !using_agent.get_untracked() {
                    empty.set(true);
                    Some(password.replace(Zeroizing::new(String::new())))
                } else {
                    None
                },
                size: desk.size.get_untracked(),
                events,
            };
            if !self.dispatch(Command::Connect(attempt)) {
                stage.set(Stage::Failed(Failure::Unavailable));
                return;
            }
            if saved.is_some() {
                self.pending_ssh.replace(Some(pending));
            } else {
                owner.run(move || {
                    nsh_core::element::cleanup(move || {
                        if let Some(tx) = pending.upgrade() {
                            tx.close();
                        }
                    })
                });
            }
            stage.set(Stage::Connecting);
            owner.run(move || {
                let _listener = spawn(async move {
                    while let Ok(event) = updates.recv().await {
                        if let Some((id, _)) = saved
                            && (self.page.get_untracked() != Page::Connect(id)
                                || self.status.get_untracked().count.is_none())
                        {
                            return;
                        }
                        viewport.scroll_to(Default::default(), false);
                        match event {
                            Event::Verify {
                                algorithm: kind,
                                fingerprint,
                                reply: answer,
                            } => {
                                algorithm.set(kind);
                                key.set(fingerprint);
                                reply.replace(Some(answer));
                                stage.set(Stage::Verify);
                            },
                            Event::Connected(session, output) => {
                                let label = target.with(|t| t.name.clone());
                                // Closing the vault disposes the connection page's stored values.
                                let account = connected_account.get();
                                if let Some((id, _)) = saved {
                                    self.recent.update(|ids| {
                                        ids.retain(|key| *key != id);
                                        ids.insert(0, id);
                                        ids.truncate(3);
                                    });
                                }
                                dismiss();
                                let pane = tabs.attach_ssh(desk, session, output, label, account);
                                if let Some((id, _)) = saved {
                                    self.session_hosts.update(|by_pane| {
                                        tabs.panes.with_untracked(|live| {
                                            by_pane
                                                .retain(|key, _| live.iter().any(|p| p.id == *key))
                                        });
                                        by_pane.insert(pane, id);
                                    });
                                }
                                return;
                            },
                            Event::Changed { saved, received } => {
                                reply.replace(None);
                                previous.set(saved);
                                key.set(received);
                                stage.set(Stage::Changed);
                                return;
                            },
                            Event::Failed(reason) => {
                                reply.replace(None);
                                stage.set(Stage::Failed(reason));
                                return;
                            },
                        }
                    }
                    stage.set(Stage::Failed(Failure::Unavailable));
                });
            });
        };
        let accept = move |save| {
            if let Some(answer) = reply.replace(None) {
                stage.set(Stage::Authenticating { save });
                let _ = answer.send(Some(save));
            }
        };
        let heading = view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(Icon::Hosts.view().text_color(|| theme().primary))
            .child(
                text(name)
                    .flex_1()
                    .text_base()
                    .text_color(|| theme().foreground),
            );
        let account = view()
            .gap_1()
            .rounded(|| theme().radius)
            .p_3()
            .bg(|| theme().background)
            .child(text(account).text_sm().text_color(|| theme().foreground))
            .child(text(auth).text_xs().text_color(|| theme().muted_foreground));

        card.child(heading)
            .child(account)
            .child(when(
                move || stage.get() == Stage::Connecting,
                move || {
                    let caption = tr("Connecting…", "正在连接…");
                    view()
                        .gap_3()
                        .justify_end()
                        .min_h(move || form_height.get())
                        .when(saved.is_none(), |v| {
                            v.child(hint(if using_agent.get_untracked() {
                                tr("Authentication · SSH Agent", "认证方式 · SSH Agent")
                            } else {
                                tr("Authentication · Password", "认证方式 · 密码")
                            }))
                        })
                        .child(super::controls::actions::live_action(
                            "ssh-pending",
                            move || caption,
                            || super::ActionStyle::Primary,
                            || true,
                            move || Some(caption),
                            || {},
                        ))
                },
            ))
            .child(when(
                move || matches!(stage.get(), Stage::Verify | Stage::Authenticating { .. }),
                move || {
                    verification(
                        algorithm.get_untracked(),
                        key.get_untracked(),
                        stage,
                        back,
                        accept,
                    )
                },
            ))
            .child(when(
                move || stage.get() == Stage::Changed,
                move || {
                    view()
                        .gap_3()
                        .child(
                            text(tr(
                                "Host key changed · connection blocked",
                                "主机密钥已变更，连接被阻止",
                            ))
                            .text_base()
                            .text_color(|| theme().destructive),
                        )
                        .child(hint(tr(
                            "Check with the server administrator before changing the saved key.",
                            "更改已保存的密钥前，请先向服务器管理员核实。",
                        )))
                        .child(fingerprint(
                            tr("Saved key", "已保存密钥"),
                            previous.get_untracked(),
                        ))
                        .child(fingerprint(
                            tr("Received key", "本次收到的密钥"),
                            key.get_untracked(),
                        ))
                },
            ))
            .child(when(
                move || matches!(stage.get(), Stage::Failed(_)),
                move || {
                    text(move || match stage.get() {
                        Stage::Failed(Failure::Authentication) if using_agent.get() => tr(
                            "Check that SSH Agent is running and the right key is loaded.",
                            "请检查 SSH Agent 是否运行，并确认已加载对应密钥。",
                        ),
                        Stage::Failed(Failure::Unavailable) if saved.is_none() => tr(
                            "SSH is unavailable. Return and try again.",
                            "SSH 暂不可用，请返回后重试。",
                        ),
                        Stage::Failed(reason) => explain(reason),
                        _ => "",
                    })
                    .text_sm()
                    .text_color(|| theme().destructive)
                },
            ))
            .child(when(
                move || {
                    matches!(
                        stage.get(),
                        Stage::Review
                            | Stage::Failed(
                                Failure::Authentication | Failure::Timeout | Failure::Transport
                            )
                    )
                },
                move || {
                    let label = if stage.get_untracked() == Stage::Review {
                        tr("Connect via SSH", "通过 SSH 连接")
                    } else {
                        tr("Retry", "重试")
                    };
                    view()
                        .on_layout(move |bounds: &Bounds<Points>| {
                            form_height.set(bounds.size.height)
                        })
                        .gap_3()
                        .when(saved.is_none(), move |v| {
                            v.child(crate::ui::controls::select_field(
                                "quick-method",
                                tr("Authentication", "认证方式"),
                                vec![
                                    (true, "SSH Agent".into()),
                                    (false, tr("Password", "密码").into()),
                                ],
                                move || using_agent.get(),
                                move |agent| {
                                    if agent != using_agent.get_untracked() {
                                        empty.set(true);
                                        password.replace(Zeroizing::new(String::new()));
                                        using_agent.set(agent);
                                    }
                                },
                                |agent| {
                                    if agent {
                                        "agent".into()
                                    } else {
                                        "password".into()
                                    }
                                },
                            ))
                            .child(when(
                                move || !using_agent.get(),
                                move || {
                                    crate::ui::controls::field(
                                        "quick-password",
                                        tr("Password", "密码"),
                                        true,
                                        true,
                                        String::new(),
                                        move |s| {
                                            empty.set(s.is_empty());
                                            password.replace(Zeroizing::new(s.to_owned()));
                                        },
                                        begin,
                                    )
                                },
                            ))
                        })
                        .child(super::controls::action(
                            "ssh-start",
                            move || label,
                            || super::ActionStyle::Primary,
                            move || saved.is_none() && !using_agent.get() && empty.get(),
                            begin,
                        ))
                },
            ))
            .child(when(
                move || !matches!(stage.get(), Stage::Verify | Stage::Authenticating { .. }),
                move || secondary("ssh-back", tr("Cancel", "取消"), back),
            ))
            .into_element()
    }
}

fn fingerprint(label: &str, value: String) -> impl IntoElement {
    view()
        .p_3()
        .rounded(|| theme().radius)
        .bg(|| theme().background)
        .gap_1()
        .child(
            text(label.to_owned())
                .text_xs()
                .text_color(|| theme().muted_foreground),
        )
        .child(text(value).text_xs().text_color(|| theme().foreground))
}

fn verification(
    algorithm: String,
    key: String,
    stage: Signal<Stage>,
    reject: impl Fn() + 'static,
    accept: impl Fn(bool) + Copy + 'static,
) -> impl IntoElement {
    let pending = move || matches!(stage.get(), Stage::Authenticating { .. });
    let trust = move |save, id, label, style| {
        super::controls::actions::live_action(
            id,
            move || label,
            move || style,
            pending,
            move || {
                (stage.get() == Stage::Authenticating { save })
                    .then(|| tr("Authenticating…", "正在认证…"))
            },
            move || accept(save),
        )
    };
    let title = view()
        .flex_row()
        .gap_2()
        .items_center()
        .child(Icon::KnownHosts.view().text_color(|| theme().primary))
        .child(
            text(tr("Verify host key", "核对主机密钥"))
                .text_base()
                .text_color(|| theme().foreground),
        );
    view()
        .gap_3()
        .child(title)
        .child(hint(tr(
            "Confirm this fingerprint with the server administrator before trusting this host.",
            "请先向服务器管理员核实以下指纹，再信任此主机。",
        )))
        .child(fingerprint(&algorithm, key))
        .child(hint(tr(
            "Saving adds the address and public key to Zeterm’s local known_hosts file.",
            "保存后会将地址和公钥写入 Zeterm 的本机 known_hosts 文件。",
        )))
        .child(super::controls::actions::live_secondary(
            "ssh-reject",
            move || {
                if pending() {
                    tr("Cancel", "取消")
                } else {
                    tr("Reject", "拒绝")
                }
            },
            reject,
        ))
        .child(trust(
            false,
            "ssh-once",
            tr("Trust once", "仅本次信任"),
            super::ActionStyle::Secondary,
        ))
        .child(trust(
            true,
            "ssh-save",
            tr("Trust and save", "信任并保存"),
            super::ActionStyle::Primary,
        ))
}

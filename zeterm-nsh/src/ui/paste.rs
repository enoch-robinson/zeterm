use nsh_core::prelude::*;

use super::{
    controls::{PendingDialog, confirm_destructive, tr},
    sessions::{Pane, Sessions},
    terminal::TerminalApi,
};

pub(super) fn handler(pane: Pane, tabs: Sessions) -> impl Fn(&Option<SharedString>) {
    let Pane {
        confirming,
        status,
        handle,
        dialog,
        ..
    } = pane;
    let selected = move || tabs.active.get_untracked() == pane;
    let generation = tabs.generation;
    let pasting = signal(false);
    move |content| {
        let Some(current) = pane.current() else {
            return;
        };
        if !selected() || confirming.get_untracked() || pasting.get_untracked() {
            return;
        }
        let origin = generation.get_untracked();
        pasting.set(true);
        let content = content.clone();
        let _decision = spawn(async move {
            let active = || {
                generation.get_untracked() == origin
                    && selected()
                    && !confirming.get_untracked()
                    && pane.owns(&current)
            };
            let text: SharedString = match content {
                Some(text) => text,
                None => nsh_core::element::clipboard_text().await.into(),
            };
            if !active() {
                pasting.set(false);
                return;
            }
            let approved = authorize(&text, dialog, pane.remote()).await;
            pasting.set(false);
            if !active() {
                return;
            }
            if let Some(api) = handle.api::<TerminalApi>() {
                match approved {
                    Ok(true) => api.paste(&text),
                    Ok(false) => {},
                    Err(reason) => status.set(reason.into()),
                }
                api.focus();
            }
        });
    }
}

#[derive(Debug, PartialEq)]
enum Policy {
    Send,
    Confirm,
    Block,
    TooLarge,
}

fn policy(text: &str) -> Policy {
    if text.len() > 1024 * 1024 {
        return Policy::TooLarge;
    }
    let mut decision = Policy::Send;
    for c in text.chars() {
        match c {
            '\r'
            | '\n'
            | '\t'
            | '\u{061c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => decision = Policy::Confirm,
            c if c.is_control() => return Policy::Block,
            _ => {},
        }
    }
    decision
}

async fn authorize(text: &str, dialog: PendingDialog, remote: bool) -> Result<bool, &'static str> {
    match policy(text) {
        Policy::Send => Ok(!text.is_empty()),
        Policy::Block => Err(tr(
            "Paste blocked · remove control characters",
            "未粘贴，请移除控制字符",
        )),
        Policy::TooLarge => Err(tr(
            "Paste blocked · limit is 1 MiB",
            "未粘贴，内容不能超过 1 MiB",
        )),
        Policy::Confirm => Ok(confirm_destructive(
            dialog,
            if remote {
                tr("Paste into SSH session?", "粘贴到 SSH 会话？")
            } else {
                tr("Paste into local shell?", "粘贴到本地终端？")
            },
            tr(
                "Line breaks, tabs or hidden text may change or run commands.",
                "换行、制表符或隐藏格式可能改变或执行命令。",
            ),
            tr("Paste", "粘贴"),
        )
        .await),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_checks_the_entire_payload_before_sending() {
        assert_eq!(policy("中文 e\u{301} 👩‍💻"), Policy::Send);
        for s in ["ls\n", "\r", "a\r\nb", "a\tb", "x\u{202e}y", "\u{2028}"] {
            assert_eq!(policy(s), Policy::Confirm);
        }
        for s in ["a\nb\x1b[201~", "a\0b", "\u{009b}201~", "\x7f", "\x03"] {
            assert_eq!(policy(s), Policy::Block);
        }
        assert_eq!(policy(&"a".repeat(1024 * 1024)), Policy::Send);
        assert_eq!(policy(&"中".repeat(350_000)), Policy::TooLarge);
    }
}

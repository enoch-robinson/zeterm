use nsh_base::CommandItem;
use nsh_core::{keymap::When, prelude::*, storage::Storage};

use super::controls::tr;

const KEY: &str = "terminalFontSize";
const MIN: u8 = 10;
const DEFAULT: u8 = 14;
const MAX: u8 = 32;

#[derive(Clone, Copy)]
pub struct Zoom {
    size: Signal<u8>,
    pub unsaved: Signal<bool>,
}

impl Zoom {
    pub fn load() -> Self {
        let saved = Storage::get_item(KEY)
            .and_then(|v| v.parse::<u8>().ok())
            .filter(|v| (MIN..=MAX).contains(v))
            .unwrap_or(DEFAULT);
        let zoom = Self {
            size: signal(saved),
            unsaved: signal(false),
        };
        for (key, action) in [
            ("mod+=", "larger"),
            ("mod+shift+=", "larger"),
            ("mod+-", "smaller"),
            ("mod+0", "reset-size"),
        ] {
            on_key_with(
                key,
                KeyOptions {
                    when: When::Always,
                    repeat: true,
                    ..Default::default()
                },
                move |_| zoom.apply(action),
            );
        }
        zoom
    }

    pub fn points(self) -> f32 {
        f32::from(self.size.get())
    }

    pub fn line_height(self) -> Points {
        px((self.points() * 20.0 / 14.0).round())
    }

    fn target(self, action: &str) -> Option<u8> {
        let size = self.size.get();
        match action {
            "larger" => Some((size + 1).min(MAX)),
            "smaller" => Some((size - 1).max(MIN)),
            "reset-size" => Some(DEFAULT),
            _ => None,
        }
    }

    pub fn can_apply(self, action: &str) -> bool {
        self.target(action).is_some_and(|n| n != self.size.get())
    }

    pub fn apply(self, action: &str) {
        if let Some(next) = self.target(action) {
            self.size.set(next);
            self.unsaved
                .set(Storage::set_item(KEY, next.to_string()).is_err());
        }
    }

    pub fn actions(self) -> [CommandItem; 3] {
        [
            ("larger", tr("Increase font size", "增大字号"), "mod+="),
            ("smaller", tr("Decrease font size", "减小字号"), "mod+-"),
            ("reset-size", tr("Reset font size", "还原字号"), "mod+0"),
        ]
        .map(|(id, label, key)| {
            let next = self.target(id).unwrap_or(DEFAULT);
            CommandItem::new(id, format!("{label} · {next} pt"))
                .shortcut(key)
                .keywords(["zoom", "font", "字号", "字体"])
                .disabled(!self.can_apply(id))
        })
    }
}

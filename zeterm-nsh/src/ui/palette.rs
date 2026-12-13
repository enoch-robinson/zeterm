//! One palette for text, reverse video and the PTY's OSC 4/10/11 queries.
use alacritty_terminal::vte::ansi::{NamedColor, Rgb};
use nsh_base::{TerminalColor, theme};
use nsh_core::{prelude::*, storage::Storage};

mod presets;
#[cfg(test)]
mod tests;
use presets::BUILTINS;

const KEY: &str = "terminalPalette";
pub(super) const PRESETS: &[&str] = &[
    "",
    BUILTINS[0].name,
    BUILTINS[1].name,
    BUILTINS[2].name,
    BUILTINS[3].name,
];

#[derive(Clone, Copy, Default)]
struct Selection(Option<&'static presets::Preset>);

impl Selection {
    fn named(name: &str) -> Self {
        Self(BUILTINS.iter().find(|p| p.name == name))
    }

    fn color(self, index: usize) -> AdaptiveColor {
        if let Some(preset) = self.0 {
            let value = match index {
                0..=15 => preset.ansi[index],
                17 => preset.background,
                _ => preset.foreground,
            };
            return nsh_core::color::rgb(value).into();
        }
        const ANSI: [&str; 16] = [
            "ansi-0", "ansi-1", "ansi-2", "ansi-3", "ansi-4", "ansi-5", "ansi-6", "ansi-7",
            "ansi-8", "ansi-9", "ansi-10", "ansi-11", "ansi-12", "ansi-13", "ansi-14", "ansi-15",
        ];
        let theme = theme();
        if index == 17 {
            return theme.color("terminal").unwrap_or(theme.background);
        }
        ANSI.get(index)
            .and_then(|token| theme.color(token))
            .or_else(|| theme.color("terminal-text"))
            .unwrap_or(theme.foreground)
    }
}

pub(super) fn current() -> String {
    global::<Selection>()
        .get()
        .0
        .map_or("", |p| p.name)
        .to_owned()
}

pub(super) fn load() {
    let saved = Storage::get_item(KEY).unwrap_or_default();
    global::<Selection>().set(Selection::named(&saved));
}

/// Keep the choice active for this session even if storage refuses it.
pub(super) fn apply(name: String) -> bool {
    if !PRESETS.contains(&name.as_str()) {
        return false;
    }
    global::<Selection>().set(Selection::named(&name));
    Storage::set_item(KEY, name).is_ok()
}

/// ANSI 0–15, followed by the default foreground and background.
pub(super) fn preview(name: &str, index: usize) -> AdaptiveColor {
    Selection::named(name).color(index)
}

pub(super) fn foreground() -> AdaptiveColor {
    global::<Selection>().get().color(16)
}

pub(super) fn background() -> AdaptiveColor {
    global::<Selection>().get().color(17)
}

pub(super) fn query(index: usize) -> Option<Rgb> {
    let token = if index == NamedColor::Foreground as usize {
        foreground()
    } else if index == NamedColor::Background as usize {
        background()
    } else {
        indexed(u8::try_from(index).ok()?)
    };
    let color = if token.light == token.dark {
        token.light
    } else {
        nsh_core::element::color(token)
    };
    let [r, g, b, _] = u32::from(color.to_rgb()).to_be_bytes();
    Some(Rgb { r, g, b })
}

pub(super) fn resolve(color: TerminalColor) -> AdaptiveColor {
    match color {
        TerminalColor::Rgb(r, g, b) => rgb(r, g, b),
        TerminalColor::Indexed(n) => indexed(n),
    }
}

fn rgb(r: u8, g: u8, b: u8) -> AdaptiveColor {
    nsh_core::color::rgb(u32::from_be_bytes([0, r, g, b])).into()
}

fn indexed(n: u8) -> AdaptiveColor {
    match n {
        0..=15 => global::<Selection>().get().color(n as usize),
        16..=231 => {
            let n = n - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            rgb(level(n / 36), level(n / 6 % 6), level(n % 6))
        },
        _ => {
            let v = 8 + (n - 232) * 10;
            rgb(v, v, v)
        },
    }
}

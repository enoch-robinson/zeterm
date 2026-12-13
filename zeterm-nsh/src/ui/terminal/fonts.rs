//! Terminal font preferences, scoped to the NSH surface.
use nsh_core::{element::measure_text, prelude::*, storage::Storage};

const KEY: &str = "terminalFontFamily";
const CANDIDATES: &[&str] = &[
    "JetBrains Mono",
    "Cascadia Mono",
    // NSH on Windows aliases missing Apple families to Consolas.
    #[cfg(not(target_os = "windows"))]
    "Menlo",
    "Consolas",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Source Code Pro",
    "Fira Code",
    "Cascadia Code",
    "IBM Plex Mono",
    "Noto Sans Mono",
    "Ubuntu Mono",
    "Iosevka",
    "Adwaita Mono",
    "JetBrainsMono Nerd Font Mono",
    "Hack",
    #[cfg(target_os = "macos")]
    "SF Mono",
    #[cfg(target_os = "macos")]
    "Monaco",
    #[cfg(target_os = "windows")]
    "Courier New",
];

#[derive(Default)]
struct Families(Option<Vec<String>>);

#[derive(Default)]
struct Selected(String);

// A missing family resolves to the next entry in the native stack. Use a
// proportional fallback for the probe, never the terminal's mono fallback.
fn available(name: &str) -> bool {
    let font = super::font_css(&format!("{name}, sans-serif"), px(24.0));
    let width = measure_text(&font, "iiii").0;
    width > 0.0
        && ["WWWW", "0000"]
            .iter()
            .all(|sample| (measure_text(&font, sample).0 - width).abs() < 0.1)
}

// Fontconfig may substitute an unrelated monospace family even before
// reaching the explicit fallback. Check Pango's real family names first.
#[cfg(target_os = "linux")]
fn installed() -> Vec<String> {
    use pangocairo::pango::{self, prelude::*};

    let map = pangocairo::FontMap::default();
    let context = map.create_context();
    let mut desc = pango::FontDescription::new();
    desc.set_size(14 * pango::SCALE);
    let mut names: Vec<_> = map
        .list_families()
        .into_iter()
        .filter(|family| family.is_monospace())
        .map(|family| family.name().to_string())
        .filter(|name| {
            !name.eq_ignore_ascii_case("monospace") && !name.contains([',', '\'', '"', '\\'])
        })
        // Some emoji and symbol fonts are marked fixed-pitch. Verify ASCII
        // on the face itself, before text shaping can substitute glyphs.
        .filter(|name| {
            desc.set_family(name);
            map.load_font(&context, &desc).is_some_and(|font| {
                font.describe().family().as_deref() == Some(name.as_str())
                    && "iW0".chars().all(|ch| font.has_char(ch))
            })
        })
        .collect();
    names.sort_by_cached_key(|name| {
        (
            CANDIDATES
                .iter()
                .position(|&n| n == name)
                .unwrap_or(usize::MAX),
            name.clone(),
        )
    });
    names
}

pub fn load() {
    #[cfg(target_os = "linux")]
    drop(spawn(async {
        restore(blocking(installed).await.unwrap_or_default());
    }));
    #[cfg(not(target_os = "linux"))]
    restore(CANDIDATES.iter().copied().map(str::to_owned).collect());
}

fn restore(mut names: Vec<String>) {
    names.retain(|name| available(name));
    let saved = Storage::get_item(KEY)
        .filter(|name| names.contains(name))
        .unwrap_or_default();
    global::<Selected>().set(Selected(saved));
    global::<Families>().set(Families(Some(names)));
}

pub fn loaded() -> bool {
    global::<Families>().with(|names| names.0.is_some())
}

pub fn families() -> Vec<String> {
    global::<Families>().with(|names| names.0.clone().unwrap_or_default())
}

pub fn current() -> String {
    global::<Selected>().with(|selected| selected.0.clone())
}

pub fn apply(name: String) -> bool {
    if !name.is_empty()
        && !global::<Families>()
            .with_untracked(|names| names.0.as_ref().is_some_and(|v| v.contains(&name)))
    {
        return false;
    }
    global::<Selected>().set(Selected(name.clone()));
    Storage::set_item(KEY, name).is_ok()
}

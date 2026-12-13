//! Toolbar glyphs share a 20-unit grid, round caps and currentColor.
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

const SUN: &str = r#"<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><circle cx="10" cy="10" r="4"/><path d="M10 1v2M10 17v2M1 10h2M17 10h2M3.6 3.6L5 5M15 15l1.4 1.4M3.6 16.4L5 15M15 5l1.4-1.4"/></svg>"#;
const MOON: &str = r#"<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><path d="M17.6 12.4A8 8 0 0 1 7.6 2.4a8 8 0 1 0 10 10Z"/></svg>"#;
const SYSTEM: &str = r#"<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"><rect x="1.5" y="3" width="17" height="11.5" rx="2"/><path d="M10 14.5v3m-4 0h8"/></svg>"#;
const SEARCH: &str = r#"<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><circle cx="8.5" cy="8.5" r="5.5"/><path d="M13 13l4 4"/></svg>"#;

macro_rules! glyph {
    ($path:literal) => {
        concat!(r#"<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d=""#, $path, r#""/></svg>"#)
    };
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Expand,
    Collapse,
    MatchCase,
    Regex,
    Check,
    Waiting,
    Copy,
    Pin,
    Brand,
    Power,
    Paste,
    SplitRight,
    SplitDown,
    Plus,
    Sun,
    Moon,
    System,
    Search,
    Sidebar,
    Settings,
    Comments,
    Favorites,
    Group,
    Hosts,
    Identity,
    Keychain,
    KnownHosts,
    Notes,
    PortForwarding,
    Recent,
    Sftp,
    Snippets,
    Tags,
    Terminal,
    Prompt,
    Cursor,
    Vault,
    Workspace,
    Back,
    Chevron,
    Sort,
    Refresh,
    Up,
    Edit,
    Cancel,
    MultiSelect,
    NewFile,
    NewFolder,
    Hidden,
    Compact,
    Standard,
}

impl Icon {
    fn source(self) -> ImageSrc {
        ImageSrc::svg_markup(match self {
            Self::Home => glyph!("M2 9 10 2l8 7v8q0 1-1 1h-5v-6H8v6H3q-1 0-1-1Z"),
            Self::Expand => glyph!("M3 8V3h5m4 0h5v5m0 4v5h-5m-4 0H3v-5"),
            Self::Collapse => glyph!("M8 3v5H3m14 0h-5V3m0 14v-5h5M3 12h5v5"),
            Self::MatchCase => {
                glyph!("M1.5 15 6 4l4.5 11M3 11.5h6M17.8 9v6m0-3a3 3 0 1 1-6 0 3 3 0 0 1 6 0")
            },
            Self::Regex => {
                glyph!("M12 2v12M6.8 5l10.4 6M6.8 11l10.4-6M4 15a1 1 0 1 0 0 2 1 1 0 1 0 0-2")
            },
            Self::Copy => glyph!("M7 7h10v10H7zM4 13H3V3h10v1"),
            Self::Waiting => glyph!("M10 2a8 8 0 1 1-8 8"),
            Self::Check => glyph!("M3.5 10.5 8 15 16.5 5.5"),
            Self::Pin => glyph!("M6 3h8l-1 2v4l3 3v1H4v-1l3-3V5ZM10 13v5"),
            Self::Brand => glyph!("M4 4.5h12L4 15.5h12M4 9h3m6 2h3"),
            Self::Power => glyph!("M10 2v7M6 4.8a7 7 0 1 0 8 0"),
            Self::Paste => glyph!("M7 4H4v13h12V4h-3M7 2h6v4H7ZM7 10h6m-6 3h4"),
            Self::SplitRight => glyph!("M4 3h12q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V5q0-2 2-2ZM10 3v14"),
            Self::SplitDown => glyph!("M4 3h12q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V5q0-2 2-2ZM2 10h16"),
            Self::Plus => glyph!("M10 3v14M3 10h14"),
            Self::Sun => SUN,
            Self::Moon => MOON,
            Self::System => SYSTEM,
            Self::Settings => glyph!(
                "M2 6h3m5 0h8M2 14h8m5 0h3M5 6a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0M10 14a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0"
            ),
            Self::Sidebar => {
                glyph!("M4 3h12q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V5q0-2 2-2ZM8 3v14M5 7h.1M5 10h.1")
            },
            Self::Search => SEARCH,
            Self::MultiSelect => glyph!("M2 5l2 2 4-4M2 14l2 2 4-4M11 5h7M11 14h7"),
            Self::Comments => {
                glyph!("M5 3h10q3 0 3 3v6q0 3-3 3H9l-5 3v-3q-2 0-2-3V6q0-3 3-3ZM6 7h8M6 11h5")
            },
            Self::Favorites => {
                glyph!("M10 2l2.5 5 5.5.8-4 4 .9 5.7-4.9-2.7-4.9 2.7.9-5.7-4-4L7.5 7Z")
            },
            Self::Group => glyph!("M2 15V5q0-2 2-2h4l2 2h6q2 0 2 2v8q0 2-2 2H4q-2 0-2-2ZM2 8h16"),
            Self::Hosts => {
                glyph!("M4 3h12q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V5q0-2 2-2ZM2 10h16M5 6.5h2M5 13.5h2")
            },
            Self::Identity => {
                glyph!("M13.5 6a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0ZM3 17q.5-5 7-5t7 5")
            },
            Self::Keychain => glyph!("M9 11a5 5 0 1 1 3 2L7 18H2v-4h3v-3Z M13.5 6.5h.1"),
            Self::KnownHosts => glyph!("M10 2l7 3v5q0 5-7 8-7-3-7-8V5ZM7 10l2 2 4-4"),
            Self::Notes => {
                glyph!("M3 4q0-2 2-2h10q2 0 2 2v9l-5 5H5q-2 0-2-2ZM12 18v-5h5M6 6h8M6 10h4")
            },
            Self::PortForwarding => glyph!("M2 5h13l-3-3m3 3-3 3M18 15H5l3-3m-3 3 3 3"),
            Self::Recent => glyph!("M2 9a8 8 0 1 1 2 6M2 4v5h5M10 6v5l3 2"),
            Self::Sftp => glyph!("M6 14V2L2 6m4-4 4 4m4 0v12l-4-4m4 4 4-4"),
            Self::Snippets => glyph!("M6 5l-4 5 4 5m8-10 4 5-4 5M12 2 8 18"),
            Self::Tags => glyph!("M2 3h8l8 8-7 7-9-9ZM6.5 6.5h.1"),
            Self::Prompt => glyph!("M3 4l6 6-6 6"),
            Self::Cursor => glyph!("M10 16h7"),
            Self::Terminal => glyph!("M3 4l6 6-6 6m7 0h7"),
            Self::Vault => glyph!(
                "M5 8V6a5 5 0 0 1 10 0v2M4 8h12q1 0 1 1v7q0 2-2 2H5q-2 0-2-2V9q0-1 1-1ZM10 12v2"
            ),
            Self::Workspace => {
                glyph!("M4 3h12q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V5q0-2 2-2ZM8 3v14m0-7h10")
            },
            Self::Back => glyph!("M13 4l-6 6 6 6"),
            Self::Chevron => glyph!("M7 4l6 6-6 6"),
            Self::Refresh => glyph!("M17 8a7 7 0 1 0 0 4m0-9v5h-5"),
            Self::Edit => glyph!("M3 17l4-1L17 6l-3-3L4 13zM12 5l3 3"),
            Self::Cancel => glyph!("M5 5l10 10M15 5L5 15"),
            Self::Up => glyph!("M10 17V3M4 9l6-6 6 6"),
            Self::NewFile => glyph!("M9 18H5q-2 0-2-2V4q0-2 2-2h6l5 5v3M11 2v5h5M12 15h6m-3-3v6"),
            Self::NewFolder => {
                glyph!("M9 16H4q-2 0-2-2V5q0-2 2-2h4l2 2h6q2 0 2 2v3M2 8h16M12 15h6m-3-3v6")
            },
            Self::Hidden => {
                glyph!("M2 10Q10-2 18 10Q10 22 2 10ZM13 10a3 3 0 1 1-6 0 3 3 0 1 1 6 0")
            },
            Self::Sort => glyph!("M10 2v16m-6-6 6 6 6-6"),
            Self::Compact => glyph!("M2 4h16M2 8h16M2 12h16M2 16h16"),
            Self::Standard => glyph!("M2 4h16M2 7h9M2 13h16M2 16h9"),
        })
    }

    pub fn view(self) -> Svg {
        svg(self.source()).size(px(16.0))
    }

    pub fn disclosure(self, expanded: Signal<bool>) -> impl IntoElement {
        view()
            .size(px(20.0))
            .flex_shrink_0()
            .text_color(move || {
                if expanded.get() {
                    nsh_base::theme().primary
                } else {
                    nsh_base::theme().muted_foreground
                }
            })
            .when(self != Self::Group, |v| v.child(self.view().size(px(20.0))))
            .when(self == Self::Group, |v| {
                v.child(
                    svg(ImageSrc::svg_markup(glyph!(
                        "M2 14V5q0-2 2-2h4l2 2h6q2 0 2 2v7"
                    )))
                    .size(px(20.0)),
                )
                .child(
                    svg(ImageSrc::svg_markup(glyph!("M6 8h8")))
                        .size(px(20.0))
                        .absolute()
                        .top_0()
                        .left_0()
                        .opacity(move || if expanded.get() { 1.0_f32 } else { 0.0 }),
                )
                .child(
                    svg(ImageSrc::svg_markup(glyph!(
                        "M2 8h16v7q0 2-2 2H4q-2 0-2-2Z"
                    )))
                    .size(px(20.0))
                    .absolute()
                    .top_0()
                    .left_0()
                    .transition_transform()
                    .duration(super::controls::fast)
                    .ease_out()
                    .scale_y(move || if expanded.get() { 0.7_f32 } else { 1.0 })
                    .translate_y(move || px(if expanded.get() { 2.0 } else { 0.0 })),
                )
            })
    }

    pub fn prompt(ready: impl Fn() -> bool + 'static) -> impl IntoElement {
        view()
            .size(px(20.0))
            .flex_shrink_0()
            .child(
                Self::Prompt
                    .view()
                    .size(px(20.0))
                    .text_color(move || nsh_base::theme().foreground),
            )
            .child(
                Self::Cursor
                    .view()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(px(20.0))
                    .text_color(move || {
                        nsh_base::theme()
                            .color("success")
                            .unwrap_or(nsh_base::theme().foreground)
                    })
                    .transition_transform()
                    .duration(super::controls::fast)
                    .ease_out()
                    .scale_x(move || if ready() { 1.0_f32 } else { 0.0 }),
            )
    }

    pub fn file(folder: impl Fn() -> bool + 'static) -> Svg {
        svg(move || {
            if folder() {
                Self::Group.source()
            } else {
                Self::Notes.source()
            }
        })
        .size(px(16.))
    }

    pub fn favorite(active: Signal<bool>) -> Svg {
        Self::favorite_when(move || active.get(), Self::Favorites)
    }

    pub fn favorite_when(active: impl Fn() -> bool + 'static, inactive: Self) -> Svg {
        svg(move || if active() {
            ImageSrc::svg_markup(r#"<svg viewBox="0 0 20 20" fill="currentColor"><path d="M10 1l3 6 6 1-4.5 4.5 1 6L10 15.5l-5.5 3 1-6L1 8l6-1Z"/></svg>"#)
        }else{inactive.source()}).size(px(16.0))
    }

    pub fn density(compact: Signal<bool>) -> Svg {
        svg(move || {
            if compact.get() {
                Self::Compact
            } else {
                Self::Standard
            }
            .source()
        })
        .size(px(16.0))
    }

    pub fn system_indicator() -> Svg {
        svg(|| if dark() { Self::Moon } else { Self::Sun }.source()).size(px(12.0))
    }
}

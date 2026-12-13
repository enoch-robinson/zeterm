//! Diffuse top light. Interactive surfaces keep their native state styles.
use nsh_base::{Theme, theme};
use nsh_core::prelude::*;

/// Distance between the outside edges of a surface and its corner control.
/// GTK includes its one-point card border in this distance.
#[derive(Clone, Copy)]
pub(in crate::ui) enum Frame {
    Segment,
    Overlay,
    Dialog,
}

impl Frame {
    pub fn inset(self, theme: &Theme) -> Points {
        let (token, fallback) = match self {
            Self::Segment => ("inset-segment", 4.),
            Self::Overlay => ("inset-overlay", 8.),
            Self::Dialog => ("inset-dialog", 16.),
        };
        px(theme.number(token).unwrap_or(fallback))
    }

    pub fn radius(self, theme: &Theme) -> Points {
        theme.radius + self.inset(theme)
    }
}

pub(in crate::ui) trait Material: Styled {
    fn frame(self, frame: Frame) -> Self {
        self.px(move || frame.inset(&theme()))
            .py(move || frame.inset(&theme()))
            .rounded(move || frame.radius(&theme()))
    }

    fn lit(self, top: &'static str, bottom: &'static str) -> Self {
        self.bg_linear_to_b()
            .gradient_from(move || theme().color(top).unwrap_or(theme().card))
            .gradient_to(move || theme().color(bottom).unwrap_or(theme().background))
    }
}

impl<T: Styled> Material for T {}

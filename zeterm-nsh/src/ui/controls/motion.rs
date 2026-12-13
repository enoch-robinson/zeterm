//! Unitless NSH theme numbers are milliseconds. Read within duration bindings.
use nsh_base::theme;
use nsh_core::prelude::reduce_motion;

fn duration(key: &str, fallback: f32) -> f32 {
    if reduce_motion() {
        0.0
    } else {
        theme().number(key).unwrap_or(fallback)
    }
}

pub fn instant() -> f32 {
    duration("motion-instant-ms", 120.0)
}
pub fn fast() -> f32 {
    duration("motion-fast-ms", 180.0)
}
pub fn base() -> f32 {
    duration("motion-base-ms", 240.0)
}

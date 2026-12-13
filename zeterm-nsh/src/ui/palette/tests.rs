use super::*;
use crate::grid::Grid;
use nsh_base::{TerminalEmulator, TerminalEmulatorEvent, TerminalSize};
use nsh_core::element::Runtime;

#[test]
fn retained_ink_preview_and_osc_agree_across_palette_changes() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    assert!(apply("Dracula".into()));
    let mut grid = Grid::with_palette(TerminalSize::default(), 0, query);
    let ink = computed(|| resolve(TerminalColor::Indexed(1)));
    for &name in &PRESETS[1..] {
        assert!(apply(name.into()));
        assert_eq!(ink.get(), preview(name, 1));
        for i in 0..18 {
            let code = match i {
                16 => "10".to_string(),
                17 => "11".to_string(),
                _ => format!("4;{i}"),
            };
            grid.feed(format!("\x1b]{code};?\x07").as_bytes());
            let swatch = preview(name, i);
            assert_eq!(swatch.light, swatch.dark);
            let [r, g, b, _] = u32::from(swatch.light.to_rgb()).to_be_bytes();
            let reply = format!("\x1b]{code};rgb:{r:02x}{r:02x}/{g:02x}{g:02x}/{b:02x}{b:02x}\x07");
            assert!(
                matches!(grid.take_events().as_slice(), [TerminalEmulatorEvent::Reply(bytes)] if bytes == reply.as_bytes())
            );
        }
        // OSC 4 indices 16 and 17 are cube entries, not OSC 10/11.
        assert_eq!(query(16), Some(Rgb { r: 0, g: 0, b: 0 }));
        assert_eq!(query(17), Some(Rgb { r: 0, g: 0, b: 95 }));
        assert_eq!(
            query(255),
            Some(Rgb {
                r: 238,
                g: 238,
                b: 238
            })
        );
    }
}

#[test]
fn full_storage_keeps_unsaved_choice_for_this_session() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    Storage::set_item("k", "x".repeat(nsh_core::storage::QUOTA - 1)).unwrap();
    assert!(!apply("Nord".into()));
    assert_eq!(current(), "Nord");
    load();
    assert_eq!(current(), "");
}

#[test]
fn preference_round_trip_reset_and_unknown_values() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    load();
    assert_eq!(current(), "");
    assert!(apply("Nord".into()));
    assert!(!apply("unknown".into()));
    assert_eq!(current(), "Nord");
    global::<Selection>().set(Selection::default());
    load();
    assert_eq!(current(), "Nord");
    assert!(apply(String::new()));
    load();
    assert_eq!(current(), "");
    assert!(apply("Tokyo Night".into()));
    Storage::set_item(KEY, "removed").unwrap();
    load();
    assert_eq!(current(), "");
}

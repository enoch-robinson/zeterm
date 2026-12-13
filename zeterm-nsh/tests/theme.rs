use nsh_base::Theme;

#[test]
fn both_appearances_have_readable_text_and_focus() {
    let (theme, ignored) = Theme::from_json_lenient(include_str!("../theme.json")).unwrap();
    assert!(ignored.is_empty(), "invalid NSH theme tokens: {ignored:?}");
    for (ink, surface, minimum) in [
        ("foreground", "background", 4.5),
        ("foreground", "tab-light", 4.5),
        ("muted-foreground", "tab-light", 4.5),
        ("muted-foreground", "tab-track", 4.5),
        ("muted-foreground", "rail-top", 4.5),
        ("muted-foreground", "panel-base", 4.5),
        ("foreground", "island-light", 4.5),
        ("primary-foreground", "key-light", 4.5),
        ("foreground", "control-hover", 4.5),
        ("foreground", "control-pressed", 4.5),
        ("destructive", "control-hover", 4.5),
        ("destructive", "control-pressed", 4.5),
        ("muted-foreground", "control-pressed", 4.5),
        ("muted-foreground", "control-hover", 4.5),
        ("accent", "card", 3.0),
        ("primary", "control-pressed", 3.0),
        ("primary-foreground", "primary-hover", 4.5),
        ("primary-foreground", "primary-pressed", 4.5),
        ("muted-foreground", "background", 4.5),
        ("card-foreground", "card", 4.5),
        ("popover-foreground", "popover", 4.5),
        ("primary-foreground", "primary", 4.5),
        ("accent-foreground", "accent", 4.5),
        ("terminal-text", "terminal", 4.5),
        ("success", "card", 4.5),
        ("warning", "card", 4.5),
        ("destructive", "card", 4.5),
        ("destructive-foreground", "destructive", 4.5),
        ("destructive-foreground", "destructive-hover", 4.5),
        ("destructive-foreground", "destructive-pressed", 4.5),
        ("muted-foreground", "popover", 4.5),
        ("foreground", "field-focus", 4.5),
        ("foreground", "control-focus", 4.5),
        ("destructive", "control-focus", 4.5),
    ] {
        let fg = theme.color(ink).unwrap();
        let bg = theme.color(surface).unwrap();
        let light = fg.light.contrast_ratio(bg.light);
        let dark = fg.dark.contrast_ratio(bg.dark);
        assert!(
            light >= minimum && dark >= minimum,
            "{ink} on {surface}: light {light}, dark {dark}, minimum {minimum}"
        );
    }
}

#[test]
fn ansi_accents_and_neutral_pairs_are_readable_in_both_appearances() {
    let theme = Theme::from_json(include_str!("../theme.json")).unwrap();
    let terminal = theme.color("terminal").unwrap();
    let black = theme.color("ansi-0").unwrap();
    for index in 1..=15 {
        let ink = theme.color(&format!("ansi-{index}")).unwrap();
        // Explicit whites on black retain their conventional VT meaning.
        let surface = if matches!(index, 7 | 15) {
            black
        } else {
            terminal
        };
        for (fg, bg) in [(ink.light, surface.light), (ink.dark, surface.dark)] {
            assert!(fg.contrast_ratio(bg) >= 4.5, "ANSI {index}");
        }
    }
}

#[test]
fn native_control_metrics_keep_density_order() {
    let theme = Theme::from_json(include_str!("../theme.json")).unwrap();
    let segment = theme.number("inset-segment").unwrap();
    let overlay = theme.number("inset-overlay").unwrap();
    let dialog = theme.number("inset-dialog").unwrap();
    assert!(segment > 0. && segment < overlay && overlay < dialog);
    let compact = theme.number("control-compact").unwrap();
    let standard = theme.number("control-standard").unwrap();
    let row = theme.number("control-row").unwrap();
    assert!(theme.number("control-field").unwrap() >= standard);
    let feedback = theme.number("motion-instant-ms").unwrap();
    let selection = theme.number("motion-fast-ms").unwrap();
    let transition = theme.number("motion-base-ms").unwrap();
    assert!(
        feedback > 0.0 && feedback < selection && selection < transition && transition <= 360.0
    );
    assert!(compact >= 32.0 && compact <= standard && standard <= row);
}

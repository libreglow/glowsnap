use std::fs;

use tempfile::TempDir;

use super::model::*;
use super::storage::*;

#[test]
fn supported_resolutions_match_spec() {
    let want = [
        (RESOLUTION_360P, "360p", 640, 360),
        (RESOLUTION_480P, "480p", 854, 480),
        (RESOLUTION_720P, "720p", 1280, 720),
        (RESOLUTION_1080P, "1080p", 1920, 1080),
        (RESOLUTION_1440P, "1440p", 2560, 1440),
        (RESOLUTION_2160P, "2160p (4K)", 3840, 2160),
    ];

    let got = supported_resolutions();
    assert_eq!(got.len(), want.len());
    for (g, (val, label, w, h)) in got.iter().zip(want.iter()) {
        assert_eq!(g.value, *val);
        assert_eq!(g.label, *label);
        assert_eq!(g.width, *w);
        assert_eq!(g.height, *h);
    }
}

#[test]
fn valid_and_preset_resolutions() {
    for v in [
        RESOLUTION_360P,
        RESOLUTION_480P,
        RESOLUTION_720P,
        RESOLUTION_1080P,
        RESOLUTION_1440P,
        RESOLUTION_2160P,
        RESOLUTION_CUSTOM,
    ] {
        assert!(is_valid_resolution(v), "expected {v} to be valid");
    }

    for v in ["", "1080", "4k", "4K", "medium", "high", "low", "custom "] {
        assert!(!is_valid_resolution(v), "expected {v} to be invalid");
    }

    assert!(is_preset_resolution(RESOLUTION_1080P));
    assert!(!is_preset_resolution(RESOLUTION_CUSTOM));
}

#[test]
fn output_dimensions_work_for_presets_and_custom() {
    assert_eq!(
        output_dimensions(RESOLUTION_1440P, 0, 0),
        Some((2560, 1440))
    );
    assert_eq!(
        output_dimensions(RESOLUTION_CUSTOM, 2560, 1080),
        Some((2560, 1080))
    );
    assert_eq!(output_dimensions(RESOLUTION_CUSTOM, 0, 1080), None);
    assert_eq!(output_dimensions("nope", 0, 0), None);
}

#[test]
fn validate_custom_resolution_checks_bounds_and_parity() {
    for (w, h) in [
        (640, 360),
        (1920, 1080),
        (2560, 1440),
        (3840, 2160),
        (16, 16),
    ] {
        assert!(
            validate_custom_resolution(w, h).is_ok(),
            "{w}x{h} should be valid"
        );
    }

    for (w, h) in [
        (0, 1080),
        (1920, 0),
        (-1920, 1080),
        (1920, -1080),
        (1921, 1080),
        (1920, 1081),
        (8, 8),
        (3842, 2160),
        (3840, 2162),
    ] {
        assert!(
            validate_custom_resolution(w, h).is_err(),
            "{w}x{h} should be invalid"
        );
    }
}

#[test]
fn custom_resolution_limits_and_normalize() {
    let limits = custom_resolution_limits();
    assert_eq!(limits.min_width, MIN_CUSTOM_WIDTH);
    assert_eq!(limits.min_height, MIN_CUSTOM_HEIGHT);
    assert_eq!(limits.max_width, MAX_CUSTOM_WIDTH);
    assert_eq!(limits.max_height, MAX_CUSTOM_HEIGHT);

    assert_eq!(normalize_custom_resolution(2560, 1080), (2560, 1080));
    assert_eq!(
        normalize_custom_resolution(0, -5),
        (DEFAULT_CUSTOM_WIDTH, DEFAULT_CUSTOM_HEIGHT)
    );
}

#[test]
fn defaults_are_valid() {
    let def = defaults();
    assert!(def.general.confirm_delete);
    assert_eq!(def.screenshot.filename_pattern, "screenshot_{date}");
    assert!(def.screenshot.hide_panel_before_capture);
    assert!(def.screenshot.show_mouse_by_default);
    assert!(is_valid_resolution(&def.recording.resolution));
    assert!(
        validate_custom_resolution(def.recording.custom_width, def.recording.custom_height).is_ok()
    );
    assert_eq!(def.editor.default_tool, "select");
    assert_eq!(def.editor.default_font, "Inter");
    assert_eq!(def.editor.default_font_size, 24);
    assert_eq!(def.editor.default_color, "#ff3b30");
    assert_eq!(def.editor.default_stroke_width, 3);
    assert_eq!(def.editor.default_opacity, 1.0);
    assert_eq!(def.shortcuts.take_screenshot, "Ctrl+Shift+S");
}

#[test]
fn normalize_clamps_and_trims() {
    let mut s = defaults();
    s.recording.resolution = "medium".to_string();
    s.recording.custom_width = -100;
    s.recording.custom_height = 0;
    s.screenshot.delay_seconds = 120;
    s.screenshot.filename_pattern = "   ".to_string();
    s.editor.default_font_size = 1;
    s.editor.default_stroke_width = 999;
    s.editor.default_opacity = 2.5;
    s.editor.default_color = "  ".to_string();
    s.shortcuts.take_screenshot = "  Ctrl+Alt+S  ".to_string();
    s.custom_shortcuts
        .insert("act".to_string(), "  Ctrl+K  ".to_string());

    let n = normalize(s);
    assert_eq!(n.recording.resolution, DEFAULT_RESOLUTION);
    assert_eq!(n.recording.custom_width, DEFAULT_CUSTOM_WIDTH);
    assert_eq!(n.recording.custom_height, DEFAULT_CUSTOM_HEIGHT);
    assert_eq!(n.screenshot.delay_seconds, 60);
    assert_eq!(n.screenshot.filename_pattern, "screenshot_{date}");
    assert_eq!(n.editor.default_font_size, 4);
    assert_eq!(n.editor.default_stroke_width, 50);
    assert_eq!(n.editor.default_opacity, 1.0);
    assert_eq!(n.editor.default_color, "#ff3b30");
    assert_eq!(n.shortcuts.take_screenshot, "Ctrl+Alt+S");
    assert_eq!(
        n.custom_shortcuts.get("act").map(String::as_str),
        Some("Ctrl+K")
    );
}

#[test]
fn save_and_load_round_trip_in_temp_dir() {
    let dir = TempDir::new().unwrap();
    let mut s = defaults();
    s.recording.resolution = RESOLUTION_CUSTOM.to_string();
    s.recording.custom_width = 2560;
    s.recording.custom_height = 1080;
    s.general.confirm_delete = false;

    save_to_dir(dir.path(), s).unwrap();
    assert!(!dir.path().join("settings.json.tmp").exists());
    assert!(dir.path().join("settings.json").exists());

    let loaded = load_from_dir(dir.path());
    assert_eq!(loaded.recording.resolution, RESOLUTION_CUSTOM);
    assert_eq!(loaded.recording.custom_width, 2560);
    assert_eq!(loaded.recording.custom_height, 1080);
    assert!(!loaded.general.confirm_delete);
}

#[test]
fn load_missing_or_invalid_json_returns_defaults() {
    let dir = TempDir::new().unwrap();
    assert_eq!(load_from_dir(dir.path()), defaults());

    fs::write(dir.path().join("settings.json"), b"{not valid json").unwrap();
    assert_eq!(load_from_dir(dir.path()), defaults());
}

#[test]
fn load_missing_fields_merges_defaults_and_migrates_legacy() {
    let dir = TempDir::new().unwrap();

    fs::write(
        dir.path().join("settings.json"),
        r#"{"recording":{"quality":"high"},"microphone":"usb-mic"}"#,
    )
    .unwrap();
    let loaded = load_from_dir(dir.path());
    assert_eq!(loaded.recording.resolution, RESOLUTION_1080P);
    assert_eq!(loaded.recording.microphone, "usb-mic");
    assert!(loaded.general.confirm_delete);

    fs::write(
        dir.path().join("settings.json"),
        r#"{"recording":{"quality":"low","resolution":"720p"}}"#,
    )
    .unwrap();
    assert_eq!(
        load_from_dir(dir.path()).recording.resolution,
        RESOLUTION_720P
    );

    fs::write(
        dir.path().join("settings.json"),
        r#"{"recording":{"resolution":"custom"}}"#,
    )
    .unwrap();
    let loaded = load_from_dir(dir.path());
    assert_eq!(loaded.recording.resolution, RESOLUTION_CUSTOM);
    assert_eq!(loaded.recording.custom_width, DEFAULT_CUSTOM_WIDTH);
    assert_eq!(loaded.recording.custom_height, DEFAULT_CUSTOM_HEIGHT);
}

#[test]
fn reset_to_defaults_removes_file() {
    let dir = TempDir::new().unwrap();
    let mut s = defaults();
    s.general.confirm_delete = false;
    save_to_dir(dir.path(), s).unwrap();
    assert!(dir.path().join("settings.json").exists());

    let reset = reset_to_defaults_in_dir(dir.path());
    assert!(reset.general.confirm_delete);
    assert!(!dir.path().join("settings.json").exists());
}

#[test]
fn xdg_videos_dir_resolution() {
    let home = TempDir::new().unwrap();
    let config = home.path().join(".config");
    fs::create_dir_all(&config).unwrap();
    fs::write(
        config.join("user-dirs.dirs"),
        "XDG_VIDEOS_DIR=\"$HOME/MyVideos\"\n",
    )
    .unwrap();

    let resolved = xdg_videos_from_user_dirs(home.path());
    assert_eq!(resolved, Some(home.path().join("MyVideos")));
}

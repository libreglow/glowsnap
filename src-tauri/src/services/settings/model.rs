use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const APP_NAME: &str = "glowsnap";

pub const RESOLUTION_360P: &str = "360p";
pub const RESOLUTION_480P: &str = "480p";
pub const RESOLUTION_720P: &str = "720p";
pub const RESOLUTION_1080P: &str = "1080p";
pub const RESOLUTION_1440P: &str = "1440p";
pub const RESOLUTION_2160P: &str = "2160p";
pub const RESOLUTION_CUSTOM: &str = "custom";

pub const DEFAULT_RESOLUTION: &str = RESOLUTION_1080P;
pub const DEFAULT_CUSTOM_WIDTH: i32 = 1920;
pub const DEFAULT_CUSTOM_HEIGHT: i32 = 1080;

pub const MIN_CUSTOM_WIDTH: i32 = 16;
pub const MIN_CUSTOM_HEIGHT: i32 = 16;
pub const MAX_CUSTOM_WIDTH: i32 = 3840;
pub const MAX_CUSTOM_HEIGHT: i32 = 2160;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionPreset {
    pub value: String,
    pub label: String,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionLimits {
    pub min_width: i32,
    pub min_height: i32,
    pub max_width: i32,
    pub max_height: i32,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ResolutionError {
    #[error("width and height must be greater than zero")]
    NonPositive,
    #[error("width and height must be even numbers")]
    OddDimensions,
    #[error("minimum resolution is {MIN_CUSTOM_WIDTH}×{MIN_CUSTOM_HEIGHT}")]
    BelowMinimum,
    #[error("maximum resolution is {MAX_CUSTOM_WIDTH}×{MAX_CUSTOM_HEIGHT}")]
    AboveMaximum,
}

pub fn custom_resolution_limits() -> ResolutionLimits {
    ResolutionLimits {
        min_width: MIN_CUSTOM_WIDTH,
        min_height: MIN_CUSTOM_HEIGHT,
        max_width: MAX_CUSTOM_WIDTH,
        max_height: MAX_CUSTOM_HEIGHT,
    }
}

pub fn supported_resolutions() -> Vec<ResolutionPreset> {
    vec![
        ResolutionPreset {
            value: RESOLUTION_360P.to_string(),
            label: "360p".to_string(),
            width: 640,
            height: 360,
        },
        ResolutionPreset {
            value: RESOLUTION_480P.to_string(),
            label: "480p".to_string(),
            width: 854,
            height: 480,
        },
        ResolutionPreset {
            value: RESOLUTION_720P.to_string(),
            label: "720p".to_string(),
            width: 1280,
            height: 720,
        },
        ResolutionPreset {
            value: RESOLUTION_1080P.to_string(),
            label: "1080p".to_string(),
            width: 1920,
            height: 1080,
        },
        ResolutionPreset {
            value: RESOLUTION_1440P.to_string(),
            label: "1440p".to_string(),
            width: 2560,
            height: 1440,
        },
        ResolutionPreset {
            value: RESOLUTION_2160P.to_string(),
            label: "2160p (4K)".to_string(),
            width: 3840,
            height: 2160,
        },
    ]
}

pub fn is_custom_resolution(value: &str) -> bool {
    value == RESOLUTION_CUSTOM
}

pub fn is_preset_resolution(value: &str) -> bool {
    resolution_dimensions(value).is_some()
}

pub fn is_valid_resolution(value: &str) -> bool {
    is_custom_resolution(value) || is_preset_resolution(value)
}

pub fn resolution_dimensions(value: &str) -> Option<(i32, i32)> {
    match value {
        RESOLUTION_360P => Some((640, 360)),
        RESOLUTION_480P => Some((854, 480)),
        RESOLUTION_720P => Some((1280, 720)),
        RESOLUTION_1080P => Some((1920, 1080)),
        RESOLUTION_1440P => Some((2560, 1440)),
        RESOLUTION_2160P => Some((3840, 2160)),
        _ => None,
    }
}

pub fn output_dimensions(value: &str, custom_width: i32, custom_height: i32) -> Option<(i32, i32)> {
    if is_custom_resolution(value) {
        if validate_custom_resolution(custom_width, custom_height).is_err() {
            return None;
        }
        return Some((custom_width, custom_height));
    }
    resolution_dimensions(value)
}

pub fn validate_custom_resolution(width: i32, height: i32) -> Result<(), ResolutionError> {
    if width <= 0 || height <= 0 {
        return Err(ResolutionError::NonPositive);
    }
    if width % 2 != 0 || height % 2 != 0 {
        return Err(ResolutionError::OddDimensions);
    }
    if width < MIN_CUSTOM_WIDTH || height < MIN_CUSTOM_HEIGHT {
        return Err(ResolutionError::BelowMinimum);
    }
    if width > MAX_CUSTOM_WIDTH || height > MAX_CUSTOM_HEIGHT {
        return Err(ResolutionError::AboveMaximum);
    }
    Ok(())
}

pub fn normalize_custom_resolution(width: i32, height: i32) -> (i32, i32) {
    if validate_custom_resolution(width, height).is_err() {
        return (DEFAULT_CUSTOM_WIDTH, DEFAULT_CUSTOM_HEIGHT);
    }
    (width, height)
}

pub(crate) fn legacy_quality_resolution(quality: &str) -> Option<&'static str> {
    match quality {
        "high" => Some(RESOLUTION_1080P),
        "medium" => Some(RESOLUTION_720P),
        "low" => Some(RESOLUTION_480P),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct General {
    pub confirm_delete: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            confirm_delete: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Screenshot {
    pub save_dir: String,
    pub filename_pattern: String,
    pub delay_seconds: i32,
    pub copy_to_clipboard: bool,
    pub open_after_capture: bool,
    pub notify_on_capture: bool,
    pub hide_panel_before_capture: bool,
    pub show_mouse_by_default: bool,
}

impl Default for Screenshot {
    fn default() -> Self {
        Self {
            save_dir: default_screenshot_save_dir(),
            filename_pattern: "screenshot_{date}".to_string(),
            delay_seconds: 0,
            copy_to_clipboard: false,
            open_after_capture: false,
            notify_on_capture: false,
            hide_panel_before_capture: true,
            show_mouse_by_default: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Recording {
    pub save_dir: String,
    pub microphone: String,
    pub mic_enabled_by_default: bool,
    pub system_enabled_by_default: bool,
    pub show_mouse_by_default: bool,
    pub resolution: String,
    pub custom_width: i32,
    pub custom_height: i32,
    pub notify_on_recording_end: bool,
}

impl Default for Recording {
    fn default() -> Self {
        Self {
            save_dir: default_recording_save_dir(),
            microphone: String::new(),
            mic_enabled_by_default: true,
            system_enabled_by_default: true,
            show_mouse_by_default: true,
            resolution: DEFAULT_RESOLUTION.to_string(),
            custom_width: DEFAULT_CUSTOM_WIDTH,
            custom_height: DEFAULT_CUSTOM_HEIGHT,
            notify_on_recording_end: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Editor {
    pub default_tool: String,
    pub default_font: String,
    pub default_font_size: i32,
    pub default_color: String,
    pub default_stroke_width: i32,
    pub default_opacity: f64,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            default_tool: "select".to_string(),
            default_font: "Inter".to_string(),
            default_font_size: 24,
            default_color: "#ff3b30".to_string(),
            default_stroke_width: 3,
            default_opacity: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Advanced {
    pub verbose_logging: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Shortcuts {
    pub take_screenshot: String,
    pub start_recording: String,
    pub stop_recording: String,
    pub open_palette: String,
    pub open_editor: String,
    pub cancel: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            take_screenshot: "Ctrl+Shift+S".to_string(),
            start_recording: "Ctrl+Shift+R".to_string(),
            stop_recording: "Ctrl+Shift+X".to_string(),
            open_palette: "Ctrl+Space".to_string(),
            open_editor: "Ctrl+Alt+E".to_string(),
            cancel: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Favorites {
    pub recordings: Vec<String>,
    pub screenshots: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub general: General,
    pub screenshot: Screenshot,
    pub recording: Recording,
    pub editor: Editor,
    pub advanced: Advanced,
    pub shortcuts: Shortcuts,
    pub custom_shortcuts: HashMap<String, String>,
    pub favorites: Favorites,
}

impl Settings {
    pub fn screenshot_save_dir(&self) -> String {
        if self.screenshot.save_dir.is_empty() {
            default_screenshot_save_dir()
        } else {
            self.screenshot.save_dir.clone()
        }
    }

    pub fn recording_save_dir(&self) -> String {
        if self.recording.save_dir.is_empty() {
            default_recording_save_dir()
        } else {
            self.recording.save_dir.clone()
        }
    }
}

pub fn defaults() -> Settings {
    Settings::default()
}

pub fn default_shortcuts() -> Shortcuts {
    Shortcuts::default()
}

pub(crate) fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub fn default_screenshot_save_dir() -> String {
    let home = user_home_dir().unwrap_or_default();
    home.join("Pictures")
        .join("Screenshots")
        .to_string_lossy()
        .into_owned()
}

pub fn default_recording_save_dir() -> String {
    let Some(home) = user_home_dir() else {
        return "Videos".to_string();
    };
    let videos = xdg_videos_from_user_dirs(&home).unwrap_or_else(|| home.join("Videos"));
    videos.join("Screencasts").to_string_lossy().into_owned()
}

pub(crate) fn xdg_videos_from_user_dirs(home: &Path) -> Option<PathBuf> {
    let content = std::fs::read_to_string(home.join(".config").join("user-dirs.dirs")).ok()?;
    for line in content.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("XDG_VIDEOS_DIR=") else {
            continue;
        };
        let val = rest.trim().trim_matches('"');
        if val.is_empty() {
            return None;
        }
        if let Some(suffix) = val.strip_prefix("$HOME") {
            let suffix = suffix.trim_start_matches('/');
            return Some(if suffix.is_empty() {
                home.to_path_buf()
            } else {
                home.join(suffix)
            });
        }
        return Some(PathBuf::from(val));
    }
    None
}

pub fn normalize(mut s: Settings) -> Settings {
    for combo in s.custom_shortcuts.values_mut() {
        *combo = combo.trim().to_string();
    }

    s.screenshot.save_dir = normalize_dir(&s.screenshot.save_dir, &default_screenshot_save_dir());
    s.recording.save_dir = normalize_dir(&s.recording.save_dir, &default_recording_save_dir());

    if s.screenshot.filename_pattern.trim().is_empty() {
        s.screenshot.filename_pattern = Screenshot::default().filename_pattern;
    }

    s.screenshot.delay_seconds = s.screenshot.delay_seconds.clamp(0, 60);

    if !is_valid_resolution(&s.recording.resolution) {
        s.recording.resolution = DEFAULT_RESOLUTION.to_string();
    }
    let (cw, ch) = normalize_custom_resolution(s.recording.custom_width, s.recording.custom_height);
    s.recording.custom_width = cw;
    s.recording.custom_height = ch;

    s.editor.default_font_size = s.editor.default_font_size.clamp(4, 200);
    s.editor.default_stroke_width = s.editor.default_stroke_width.clamp(1, 50);
    s.editor.default_opacity = s.editor.default_opacity.clamp(0.0, 1.0);
    if s.editor.default_color.trim().is_empty() {
        s.editor.default_color = Editor::default().default_color;
    }

    s.shortcuts.take_screenshot = s.shortcuts.take_screenshot.trim().to_string();
    s.shortcuts.start_recording = s.shortcuts.start_recording.trim().to_string();
    s.shortcuts.stop_recording = s.shortcuts.stop_recording.trim().to_string();
    s.shortcuts.open_palette = s.shortcuts.open_palette.trim().to_string();
    s.shortcuts.open_editor = s.shortcuts.open_editor.trim().to_string();
    s.shortcuts.cancel = s.shortcuts.cancel.trim().to_string();

    s
}

fn normalize_dir(dir: &str, fallback: &str) -> String {
    if dir.is_empty() {
        return fallback.to_string();
    }
    if dir == "~" {
        return user_home_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    let expanded = if let Some(rest) = dir.strip_prefix("~/") {
        let home = user_home_dir().unwrap_or_default();
        home.join(rest)
    } else {
        PathBuf::from(dir)
    };
    if expanded.is_absolute() {
        expanded.to_string_lossy().into_owned()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(&expanded).to_string_lossy().into_owned())
            .unwrap_or_else(|_| fallback.to_string())
    }
}

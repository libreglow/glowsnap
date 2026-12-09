use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::model::{
    defaults, legacy_quality_resolution, normalize, user_home_dir, Settings, APP_NAME,
};

#[derive(Debug, Deserialize)]
struct LegacySettings {
    #[serde(default)]
    microphone: String,
}

fn config_dir() -> io::Result<PathBuf> {
    let home =
        user_home_dir().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME not set"))?;
    let dir = home.join(".config").join(APP_NAME);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn load() -> Settings {
    match config_dir() {
        Ok(dir) => load_from_dir(&dir),
        Err(_) => defaults(),
    }
}

pub fn load_from_dir(dir: &Path) -> Settings {
    let def = defaults();
    let path = dir.join("settings.json");
    let Ok(data) = fs::read(&path) else {
        return def;
    };

    let Ok(mut stored) = serde_json::from_slice::<Settings>(&data) else {
        return def;
    };

    if let Ok(Value::Object(groups)) = serde_json::from_slice::<Value>(&data) {
        let has_resolution = groups
            .get("recording")
            .and_then(|v| v.as_object())
            .is_some_and(|r| r.contains_key("resolution"));

        if !has_resolution {
            if let Some(res) = legacy_or_default_resolution(&groups) {
                stored.recording.resolution = res.to_string();
            }
        }
    }

    if stored.recording.microphone.is_empty() {
        if let Ok(legacy) = serde_json::from_slice::<LegacySettings>(&data) {
            if !legacy.microphone.is_empty() {
                stored.recording.microphone = legacy.microphone;
            }
        }
    }

    normalize(stored)
}

pub(crate) fn legacy_or_default_resolution(
    groups: &serde_json::Map<String, Value>,
) -> Option<&'static str> {
    let quality = groups
        .get("recording")?
        .as_object()?
        .get("quality")?
        .as_str()?;
    legacy_quality_resolution(quality)
}

pub fn save(s: Settings) -> io::Result<()> {
    let dir = config_dir()?;
    save_to_dir(&dir, s)
}

pub fn save_to_dir(dir: &Path, s: Settings) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let s = normalize(s);
    let path = dir.join("settings.json");
    let data =
        serde_json::to_vec_pretty(&s).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let tmp = dir.join("settings.json.tmp");
    fs::write(&tmp, data)?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

pub fn reset_to_defaults() -> Settings {
    let def = defaults();
    if let Ok(dir) = config_dir() {
        let _ = fs::remove_file(dir.join("settings.json"));
    }
    def
}

pub fn reset_to_defaults_in_dir(dir: &Path) -> Settings {
    let def = defaults();
    let _ = fs::remove_file(dir.join("settings.json"));
    def
}

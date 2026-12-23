use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "auto", "hu" or "en"
    pub language: String,
    /// "auto", "light" or "dark"
    pub theme: String,
    /// Start with the system and tell about updates in the background. None: not asked yet.
    pub watch: Option<bool>,
    /// The language in use, for the tray and the notifications.
    pub hungarian: bool,
    /// The versions already notified about.
    pub told: HashMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { language: "auto".into(), theme: "auto".into(), watch: None, hungarian: false, told: HashMap::new() }
    }
}

pub fn file(folder: &Path) -> PathBuf {
    folder.join("settings.json")
}

pub fn load(file: &Path) -> Settings {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save(file: &Path, s: &Settings) -> std::io::Result<()> {
    write(file, &serde_json::to_vec_pretty(s)?)
}

/// The old file stays whole until the new one is.
pub fn write(file: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let part = file.with_extension("part");
    std::fs::write(&part, data)?;
    std::fs::rename(part, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_and_forgiving() {
        let folder = std::env::temp_dir().join(format!("perecix-settings-{}", std::process::id()));
        let f = file(&folder);
        assert_eq!(load(&f), Settings::default());
        let s = Settings { language: "hu".into(), watch: Some(true), ..Default::default() };
        save(&f, &s).unwrap();
        assert_eq!(load(&f), s);
        std::fs::write(&f, r#"{"theme":"dark","unknown":1}"#).unwrap();
        assert_eq!(load(&f).theme, "dark");
        std::fs::write(&f, "{").unwrap();
        assert_eq!(load(&f), Settings::default());
        std::fs::remove_dir_all(folder).unwrap();
    }
}

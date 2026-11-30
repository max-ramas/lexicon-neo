//! User preferences (`~/.config/lexn/config.json`).

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::session::Session;

/// Key chord profile — same `Action` registry, different F/Alt bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeymapProfile {
    /// Ctrl+C/V/X-style + F7/F8/F9 pocket (default for newcomers).
    #[default]
    Modern,
    /// Lexicon muscle memory: F3 select, Ctrl+F3/F4 pocket, Alt+F1…F4 markup.
    Classic,
}

impl KeymapProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Modern => "modern",
            Self::Classic => "classic",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "modern" => Some(Self::Modern),
            "classic" | "lexicon" => Some(Self::Classic),
            _ => None,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Modern => "keymap.modern",
            Self::Classic => "keymap.classic",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    #[serde(default)]
    pub keymap: KeymapProfile,
    /// Soft wrap / center column width (F8 / Ctrl+F8).
    #[serde(default = "default_wrap")]
    pub wrap_width: usize,
    /// Soft-wrap long lines in the editor and Markdown view.
    #[serde(default)]
    pub soft_wrap: bool,
}

fn default_wrap() -> usize {
    80
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            keymap: KeymapProfile::Modern,
            wrap_width: 80,
            soft_wrap: false,
        }
    }
}

impl UserConfig {
    pub fn path() -> PathBuf {
        Session::config_dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::path();
        let Ok(data) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&data).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_profile() {
        let c = UserConfig {
            keymap: KeymapProfile::Classic,
            wrap_width: 72,
            soft_wrap: true,
        };
        let t = serde_json::to_string(&c).unwrap();
        let back: UserConfig = serde_json::from_str(&t).unwrap();
        assert_eq!(back.keymap, KeymapProfile::Classic);
        assert_eq!(back.wrap_width, 72);
    }
}

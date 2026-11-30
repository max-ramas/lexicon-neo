//! Persist / restore editor session (open files, cursors, scroll, chrome).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionFile {
    pub path: PathBuf,
    #[serde(default)]
    pub cursor_byte: usize,
    #[serde(default)]
    pub scroll_y: usize,
    /// Per-buffer Markdown rendered view.
    #[serde(default)]
    pub md_render: bool,
    /// Per-buffer hex view.
    #[serde(default)]
    pub hex: bool,
    #[serde(default = "default_true")]
    pub gutter_visible: bool,
    /// When `None` (legacy sessions), keep whatever `load_path` set.
    #[serde(default)]
    pub syntax_enabled: Option<bool>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Session {
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub active: usize,
    #[serde(default)]
    pub files: Vec<SessionFile>,
    /// Explorer dual-panel split 0.2‥0.8 (left width fraction).
    #[serde(default = "default_split")]
    pub explorer_split: f32,
    /// Legacy app-global MD view (pre per-file). Used as restore fallback only.
    #[serde(default)]
    pub md_render_view: bool,
}

fn default_split() -> f32 {
    0.5
}

impl Session {
    pub fn config_dir() -> PathBuf {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        home.join(".config").join("lexn")
    }

    pub fn path_global() -> PathBuf {
        Self::config_dir().join("session.json")
    }

    /// One session per project, kept in the user's config directory so that
    /// nothing is written into the project itself.
    pub fn resolve_path(project_root: Option<&Path>) -> PathBuf {
        let Some(root) = project_root else {
            return Self::path_global();
        };
        let absolute = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
        let key = lexn_core::stable_hash(absolute.to_string_lossy().as_bytes());
        Self::config_dir()
            .join("sessions")
            .join(format!("{key:016x}.json"))
    }

    /// The session at `path`, or one that an earlier version stored inside the
    /// project. The latter comes with the repository, so only files within the
    /// project are taken from it.
    pub fn load_for(path: &Path, project_root: &Path) -> Option<Self> {
        if path.exists() {
            return Self::load(path);
        }
        let mut session = Self::load(&project_root.join(".lexn").join("session.json"))?;
        let root = fs::canonicalize(project_root).ok()?;
        session
            .files
            .retain(|file| fs::canonicalize(&file.path).is_ok_and(|real| real.starts_with(&root)));
        session.theme.clear();
        Some(session)
    }

    pub fn load(path: &Path) -> Option<Self> {
        let data = fs::read_to_string(path).ok()?;
        serde_json::from_str(&data).ok()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, data)
    }

    pub fn themes_dir() -> PathBuf {
        Self::config_dir().join("themes")
    }

    pub fn list_user_themes() -> Vec<(String, PathBuf)> {
        let dir = Self::themes_dir();
        let Ok(rd) = fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for ent in rd.flatten() {
            let path = ent.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("theme")
                .to_string();
            out.push((name, path));
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_lives_outside_the_project() {
        let root = std::env::temp_dir().join("lexn-session-project");
        let path = Session::resolve_path(Some(&root));
        assert!(path.starts_with(Session::config_dir().join("sessions")));
        assert_eq!(path, Session::resolve_path(Some(&root)));
        assert_ne!(path, Session::resolve_path(Some(&root.join("other"))));
    }

    #[test]
    fn roundtrip_session_json_per_file_views() {
        let s = Session {
            theme: "nord".into(),
            lang: "en".into(),
            active: 1,
            files: vec![
                SessionFile {
                    path: PathBuf::from("a.rs"),
                    cursor_byte: 10,
                    scroll_y: 2,
                    md_render: false,
                    hex: false,
                    gutter_visible: false,
                    syntax_enabled: Some(true),
                },
                SessionFile {
                    path: PathBuf::from("b.md"),
                    cursor_byte: 0,
                    scroll_y: 5,
                    md_render: true,
                    hex: false,
                    gutter_visible: true,
                    syntax_enabled: Some(true),
                },
            ],
            explorer_split: 0.45,
            md_render_view: true,
        };
        let t = serde_json::to_string(&s).unwrap();
        let back: Session = serde_json::from_str(&t).unwrap();
        assert_eq!(back.active, 1);
        assert!(back.files[1].md_render);
        assert!(!back.files[0].gutter_visible);
        assert_eq!(back.files[0].syntax_enabled, Some(true));
    }

    #[test]
    fn legacy_session_without_per_file_views() {
        let raw = r#"{
            "theme": "lexicon-blue",
            "lang": "en",
            "active": 0,
            "files": [{"path": "a.md", "cursor_byte": 0, "scroll_y": 0}],
            "explorer_split": 0.5,
            "md_render_view": true
        }"#;
        let s: Session = serde_json::from_str(raw).unwrap();
        assert!(s.md_render_view);
        assert!(!s.files[0].md_render); // default; restore applies legacy fallback
        assert!(s.files[0].gutter_visible);
        assert_eq!(s.files[0].syntax_enabled, None);
    }
}

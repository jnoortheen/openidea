use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

const MAX_CLIPBOARD_HISTORY: usize = 30;
const MAX_RECENT_PROJECTS: usize = 20;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct PersistedClientState {
    pub theme: Option<String>,
    pub locale: Option<String>,
    pub zoom: Option<f32>,
    pub recent_projects: Vec<String>,
    pub kv: HashMap<String, JsonValue>,
}

pub struct ClientStateStore {
    path: Option<PathBuf>,
    data: PersistedClientState,
    clipboard_history: VecDeque<String>,
}

impl ClientStateStore {
    pub fn new() -> Self {
        let path = default_state_path();
        let data = path
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<PersistedClientState>(&s).ok())
            .unwrap_or_default();
        Self { path, data, clipboard_history: VecDeque::with_capacity(MAX_CLIPBOARD_HISTORY) }
    }

    pub fn theme(&self) -> Option<&str> {
        self.data.theme.as_deref()
    }

    pub fn set_theme(&mut self, theme: &str) {
        self.data.theme = Some(theme.to_owned());
        self.save();
    }

    pub fn locale(&self) -> Option<&str> {
        self.data.locale.as_deref()
    }

    pub fn set_locale(&mut self, locale: &str) {
        self.data.locale = Some(locale.to_owned());
        self.save();
    }

    pub fn zoom(&self) -> Option<f32> {
        self.data.zoom
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.data.zoom = Some(zoom);
        self.save();
    }

    pub fn get_kv(&self, key: &str) -> Option<&JsonValue> {
        self.data.kv.get(key)
    }

    pub fn set_kv(&mut self, key: impl Into<String>, value: JsonValue) {
        self.data.kv.insert(key.into(), value);
        self.save();
    }

    pub fn record_recent_project(&mut self, project_path: &str) {
        self.data.recent_projects.retain(|p| p != project_path);
        self.data.recent_projects.insert(0, project_path.to_owned());
        self.data.recent_projects.truncate(MAX_RECENT_PROJECTS);
        self.save();
    }

    pub fn recent_projects(&self) -> &[String] {
        &self.data.recent_projects
    }

    pub fn push_clipboard(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.clipboard_history.retain(|s| s != text);
        self.clipboard_history.push_front(text.to_owned());
        while self.clipboard_history.len() > MAX_CLIPBOARD_HISTORY {
            self.clipboard_history.pop_back();
        }
    }

    pub fn clipboard_history(&self) -> Vec<String> {
        self.clipboard_history.iter().cloned().collect()
    }

    pub fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.data) {
            let _ = std::fs::write(path, json);
        }
    }
}

fn default_state_path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".openidea-metal/client_state.json"))
}

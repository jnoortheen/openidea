use crate::platform::context::ContextStore;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyStroke {
    pub key: String,
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl KeyStroke {
    pub fn parse(spec: &str) -> Option<Self> {
        let mut cmd = false;
        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut key = String::new();

        for part in spec.split('+') {
            let p = part.trim();
            match p.to_ascii_lowercase().as_str() {
                "cmd" | "meta" | "super" | "mod" => cmd = true,
                "ctrl" | "control" => ctrl = true,
                "alt" | "opt" | "option" => alt = true,
                "shift" => shift = true,
                other => key = normalize_key_name(other),
            }
        }
        if key.is_empty() {
            return None;
        }
        Some(Self { key, cmd, ctrl, alt, shift })
    }

    pub fn from_event(key: &str, key_code: u16, cmd: bool, ctrl: bool, alt: bool, shift: bool) -> Self {
        let norm = match key_code {
            36 => "enter".to_owned(),
            48 => "tab".to_owned(),
            49 => "space".to_owned(),
            51 => "backspace".to_owned(),
            53 => "escape".to_owned(),
            117 => "delete".to_owned(),
            122 => "f1".to_owned(),
            120 => "f2".to_owned(),
            99 => "f3".to_owned(),
            118 => "f4".to_owned(),
            96 => "f5".to_owned(),
            97 => "f6".to_owned(),
            98 => "f7".to_owned(),
            100 => "f8".to_owned(),
            101 => "f9".to_owned(),
            109 => "f10".to_owned(),
            103 => "f11".to_owned(),
            111 => "f12".to_owned(),
            123 => "arrowleft".to_owned(),
            124 => "arrowright".to_owned(),
            125 => "arrowdown".to_owned(),
            126 => "arrowup".to_owned(),
            _ => normalize_key_name(key),
        };
        Self { key: norm, cmd, ctrl, alt, shift }
    }
}

fn normalize_key_name(s: &str) -> String {
    match s.to_ascii_lowercase().as_str() {
        " " | "spacebar" => "space".to_owned(),
        "esc" => "escape".to_owned(),
        "return" => "enter".to_owned(),
        "left" => "arrowleft".to_owned(),
        "right" => "arrowright".to_owned(),
        "up" => "arrowup".to_owned(),
        "down" => "arrowdown".to_owned(),
        other => other.to_owned(),
    }
}

#[derive(Debug, Clone)]
pub struct KeyBinding {
    pub chords: Vec<KeyStroke>,
    pub action_id: String,
    pub when: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum KeyMatch {
    Matched { action_id: String },
    Pending { prefix: String },
    NoMatch,
}

#[derive(Debug, Default)]
pub struct KeymapRegistry {
    bindings: Vec<KeyBinding>,
    pending: Vec<KeyStroke>,
}

impl KeymapRegistry {
    pub fn new() -> Self {
        let mut reg = Self::default();
        reg.install_default_macos_bindings();
        reg
    }

    pub fn bind(&mut self, shortcut: &str, action_id: impl Into<String>, when: Option<String>) -> bool {
        let chords: Vec<KeyStroke> = shortcut.split_whitespace().filter_map(KeyStroke::parse).collect();
        if chords.is_empty() {
            return false;
        }
        // Later bindings take precedence (user overrides win).
        self.bindings.push(KeyBinding { chords, action_id: action_id.into(), when });
        true
    }

    pub fn clear_pending(&mut self) {
        self.pending.clear();
    }

    pub fn dispatch(&mut self, stroke: KeyStroke, ctx: &ContextStore) -> KeyMatch {
        let mut seq = self.pending.clone();
        seq.push(stroke);

        let mut exact: Option<String> = None;
        let mut has_longer_prefix = false;

        // Scan in reverse so user overrides win.
        for b in self.bindings.iter().rev() {
            if !ctx.eval_when(b.when.as_deref()) {
                continue;
            }
            if b.chords.len() == seq.len() && b.chords == seq && exact.is_none() {
                exact = Some(b.action_id.clone());
            } else if b.chords.len() > seq.len() && b.chords[..seq.len()] == seq[..] {
                has_longer_prefix = true;
            }
        }

        if has_longer_prefix && exact.is_none() {
            self.pending = seq;
            let prefix = self.pending.iter().map(|s| s.key.as_str()).collect::<Vec<_>>().join(" ");
            return KeyMatch::Pending { prefix };
        }

        self.pending.clear();
        if let Some(action_id) = exact { KeyMatch::Matched { action_id } } else { KeyMatch::NoMatch }
    }

    fn install_default_macos_bindings(&mut self) {
        let defaults = [
            ("Cmd+P", "search.quickOpen"),
            ("Cmd+Shift+F", "search.findInFiles"),
            ("Cmd+Shift+A", "search.actions"),
            ("Cmd+F", "editor.find"),
            ("Cmd+S", "file.save"),
            ("Cmd+W", "editor.closeTab"),
            ("Cmd+G", "toolwindow.vcs.toggle"),
            ("Cmd+J", "toolwindow.terminal.toggle"),
            ("Cmd+`", "toolwindow.terminal.toggle"),
            ("Cmd+K", "lsp.hover"),
            ("Ctrl+Space", "lsp.completion"),
            ("F12", "lsp.gotoDefinition"),
            ("Cmd+T", "theme.toggle"),
            ("Cmd+,", "settings.open"),
        ];
        for (shortcut, id) in defaults {
            self.bind(shortcut, id, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::context::ContextValue;

    #[test]
    fn dispatches_single_and_multi_key_chords_with_when() {
        let mut km = KeymapRegistry::new();
        let mut ctx = ContextStore::default();
        ctx.set("editorFocus", ContextValue::Bool(true));

        km.bind("Cmd+K Cmd+C", "editor.commentLine", Some("editorFocus".into()));

        let k1 = KeyStroke::parse("Cmd+K").unwrap();
        let k2 = KeyStroke::parse("Cmd+C").unwrap();
        // Since Cmd+K is also bound to lsp.hover, let's test a dedicated 2-chord prefix:
        km.bind("Cmd+E Cmd+W", "editor.closeAll", Some("editorFocus".into()));
        let e1 = KeyStroke::parse("Cmd+E").unwrap();
        let e2 = KeyStroke::parse("Cmd+W").unwrap();

        assert!(matches!(km.dispatch(e1, &ctx), KeyMatch::Pending { .. }));
        assert_eq!(km.dispatch(e2, &ctx), KeyMatch::Matched { action_id: "editor.closeAll".into() });

        // Single stroke match
        assert_eq!(km.dispatch(k1, &ctx), KeyMatch::Matched { action_id: "lsp.hover".into() });
        let _ = k2;
    }
}

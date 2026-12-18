use ide_core::{ChangeSet, Pos, TextChange};
use ide_text::Document;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub anchor: Pos,
    pub head: Pos,
}

impl Cursor {
    pub fn collapsed(pos: Pos) -> Self {
        Self { anchor: pos, head: pos }
    }

    pub fn ordered(self) -> (Pos, Pos) {
        if self.anchor <= self.head { (self.anchor, self.head) } else { (self.head, self.anchor) }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorDiagnostic {
    pub line: u32,
    pub start_col: u32,
    pub end_col: u32,
    pub severity: String, // "error" | "warning" | "info" | "hint"
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TokenSpan {
    pub start_col: u32,
    pub end_col: u32,
    pub kind: &'static str, // "keyword" | "string" | "comment" | "number" | "type" | "attr" | "plain"
}

#[derive(Debug, Clone, Serialize)]
pub struct VisibleLine {
    pub line: u32,
    pub text: String,
    pub tokens: Vec<TokenSpan>,
    pub has_breakpoint: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold_state: Option<&'static str>, // "open" | "closed"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_mark: Option<String>, // "added" | "modified" | "deleted"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diag_severity: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FindMatch {
    pub line: u32,
    pub start_col: u32,
    pub end_col: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct EditorInfo {
    pub id: String,
    pub path: String,
    pub language: String,
    pub line_count: u32,
    pub line_ending: String,
    pub dirty: bool,
    pub version: u32,
    pub cursors: Vec<Cursor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_bracket: Option<Pos>,
    pub diagnostic_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
}

struct UndoSnapshot {
    text: String,
    cursors: Vec<Cursor>,
}

pub struct EditorBuffer {
    pub id: String,
    pub path: String,
    pub language: String,
    doc: Document,
    saved_text: String,
    pub cursors: Vec<Cursor>,
    undo_stack: Vec<UndoSnapshot>,
    redo_stack: Vec<UndoSnapshot>,
    pub diagnostics: Vec<EditorDiagnostic>,
    pub breakpoints: HashSet<u32>,
    pub folded_lines: HashSet<u32>,
    pub git_marks: HashMap<u32, String>,
}

impl EditorBuffer {
    pub fn new(id: String, path: String, text: &str) -> Self {
        let language = detect_language(&path).to_owned();
        let doc = Document::new(text);
        let saved_text = doc.text();
        Self {
            id,
            path,
            language,
            doc,
            saved_text,
            cursors: vec![Cursor::collapsed(Pos::new(0, 0))],
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            diagnostics: Vec::new(),
            breakpoints: HashSet::new(),
            folded_lines: HashSet::new(),
            git_marks: HashMap::new(),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.doc.text() != self.saved_text
    }

    pub fn text_for_save(&self) -> String {
        self.doc.text_for_save()
    }

    pub fn mark_saved(&mut self) {
        self.saved_text = self.doc.text();
    }

    pub fn line_text(&self, line: u32) -> String {
        self.doc.line(line).unwrap_or_default()
    }

    pub fn info(&self) -> EditorInfo {
        let primary = self.cursors.first().copied().unwrap_or_else(|| Cursor::collapsed(Pos::new(0, 0)));
        let matched_bracket = self.find_matching_bracket(primary.head);
        EditorInfo {
            id: self.id.clone(),
            path: self.path.clone(),
            language: self.language.clone(),
            line_count: self.doc.line_count(),
            line_ending: self.doc.line_ending().name().to_owned(),
            dirty: self.is_dirty(),
            version: self.doc.version(),
            cursors: self.cursors.clone(),
            matched_bracket,
            diagnostic_count: self.diagnostics.len(),
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
        }
    }

    fn push_undo(&mut self) {
        self.undo_stack.push(UndoSnapshot { text: self.doc.text(), cursors: self.cursors.clone() });
        if self.undo_stack.len() > 200 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(snap) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(UndoSnapshot { text: self.doc.text(), cursors: self.cursors.clone() });
        self.doc.replace_all(&snap.text);
        self.cursors = snap.cursors;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(snap) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(UndoSnapshot { text: self.doc.text(), cursors: self.cursors.clone() });
        self.doc.replace_all(&snap.text);
        self.cursors = snap.cursors;
        true
    }

    pub fn set_cursor(&mut self, pos: Pos, extend_selection: bool) {
        let clamped = self.clamp_pos(pos);
        if extend_selection && let Some(first) = self.cursors.first_mut() {
            first.head = clamped;
            self.cursors.truncate(1);
        } else {
            self.cursors = vec![Cursor::collapsed(clamped)];
        }
    }

    pub fn add_cursor(&mut self, pos: Pos) {
        let clamped = self.clamp_pos(pos);
        if !self.cursors.iter().any(|c| c.head == clamped) {
            self.cursors.push(Cursor::collapsed(clamped));
        }
    }

    pub fn select_all(&mut self) {
        let last_line = self.doc.line_count().saturating_sub(1);
        let last_col = self.line_utf16_len(last_line);
        self.cursors = vec![Cursor { anchor: Pos::new(0, 0), head: Pos::new(last_line, last_col) }];
    }

    pub fn selected_text(&self) -> String {
        let mut parts = Vec::new();
        for c in &self.cursors {
            let (s, e) = c.ordered();
            if s < e {
                let from = self.doc.pos_to_offset(s);
                let to = self.doc.pos_to_offset(e);
                parts.push(self.doc.slice(from, to));
            }
        }
        parts.join("\n")
    }

    pub fn move_cursor(&mut self, dir: &str, extend: bool) {
        let line_count = self.doc.line_count().max(1);
        let mut updated = Vec::with_capacity(self.cursors.len());
        for c in &self.cursors {
            let mut pos = c.head;
            match dir {
                "left" => {
                    if !extend && c.anchor != c.head {
                        pos = c.ordered().0;
                    } else if pos.col > 0 {
                        pos.col -= 1;
                    } else if pos.line > 0 {
                        pos.line -= 1;
                        pos.col = self.line_utf16_len(pos.line);
                    }
                }
                "right" => {
                    if !extend && c.anchor != c.head {
                        pos = c.ordered().1;
                    } else {
                        let len = self.line_utf16_len(pos.line);
                        if pos.col < len {
                            pos.col += 1;
                        } else if pos.line + 1 < line_count {
                            pos.line += 1;
                            pos.col = 0;
                        }
                    }
                }
                "up" => {
                    if pos.line > 0 {
                        pos.line -= 1;
                        pos.col = pos.col.min(self.line_utf16_len(pos.line));
                    } else {
                        pos.col = 0;
                    }
                }
                "down" => {
                    if pos.line + 1 < line_count {
                        pos.line += 1;
                        pos.col = pos.col.min(self.line_utf16_len(pos.line));
                    } else {
                        pos.col = self.line_utf16_len(pos.line);
                    }
                }
                "home" => pos.col = 0,
                "end" => pos.col = self.line_utf16_len(pos.line),
                "doc_start" => pos = Pos::new(0, 0),
                "doc_end" => {
                    let last = line_count - 1;
                    pos = Pos::new(last, self.line_utf16_len(last));
                }
                _ => {}
            }
            let anchor = if extend { c.anchor } else { pos };
            updated.push(Cursor { anchor, head: pos });
        }
        if !updated.is_empty() {
            self.cursors = updated;
        }
    }

    pub fn delete_forward(&mut self) {
        self.push_undo();
        let mut asc = self.cursors.clone();
        asc.sort_by_key(|c| c.ordered().0);
        let total = self.doc.len_utf16();
        let mut changes = Vec::new();
        let mut next_offsets = Vec::new();
        let mut removed: u32 = 0;

        for c in asc {
            let (s, e) = c.ordered();
            let from = self.doc.pos_to_offset(s);
            let to = self.doc.pos_to_offset(e);
            if from < to {
                changes.push(TextChange { from, to, insert: String::new() });
                next_offsets.push(from.saturating_sub(removed));
                removed += to - from;
            } else if from < total {
                changes.push(TextChange { from, to: from + 1, insert: String::new() });
                next_offsets.push(from.saturating_sub(removed));
                removed += 1;
            } else {
                next_offsets.push(from.saturating_sub(removed));
            }
        }
        if !changes.is_empty() {
            let ver = self.doc.version();
            let _ = self.doc.apply(ver, &ChangeSet { changes });
        }
        self.cursors = next_offsets
            .into_iter()
            .map(|o| Cursor::collapsed(self.doc.offset_to_pos(o.min(self.doc.len_utf16()))))
            .collect();
    }

    pub fn insert_text(&mut self, text: &str) {
        self.push_undo();
        // Sort cursors back-to-front so earlier offsets stay valid as we apply edits.
        let mut sorted = self.cursors.clone();
        sorted.sort_by_key(|a| std::cmp::Reverse(a.ordered().0));

        let mut changes = Vec::with_capacity(sorted.len());
        for c in &sorted {
            let (s, e) = c.ordered();
            let from = self.doc.pos_to_offset(s);
            let to = self.doc.pos_to_offset(e);
            changes.push(TextChange { from, to, insert: text.to_owned() });
        }
        // `Document::apply` expects ascending non-overlapping ranges.
        changes.reverse();
        let ver = self.doc.version();
        let _ = self.doc.apply(ver, &ChangeSet { changes });

        // Advance cursors to end of inserted text.
        let inserted_u16 = text.encode_utf16().count() as u32;
        let mut delta: i64 = 0;
        let mut new_cursors = Vec::with_capacity(self.cursors.len());
        let mut asc = self.cursors.clone();
        asc.sort_by_key(|c| c.ordered().0);
        for c in asc {
            let (s, e) = c.ordered();
            let from = self.doc.pos_to_offset(s) as i64 + delta;
            let old_len = (self.doc.pos_to_offset(e) as i64) - (self.doc.pos_to_offset(s) as i64);
            let new_off = (from + inserted_u16 as i64).max(0) as u32;
            let new_pos = self.doc.offset_to_pos(new_off.min(self.doc.len_utf16()));
            new_cursors.push(Cursor::collapsed(new_pos));
            delta += inserted_u16 as i64 - old_len;
        }
        if !new_cursors.is_empty() {
            self.cursors = new_cursors;
        }
    }

    pub fn insert_newline_auto_indent(&mut self) {
        let primary = self.cursors.first().copied().unwrap_or_else(|| Cursor::collapsed(Pos::new(0, 0)));
        let line = self.line_text(primary.head.line);
        let indent: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let trimmed = line.trim_end();
        let extra =
            if trimmed.ends_with('{') || trimmed.ends_with(':') || trimmed.ends_with('(') { "    " } else { "" };
        self.insert_text(&format!("\n{indent}{extra}"));
    }

    pub fn backspace(&mut self) {
        self.push_undo();
        let mut asc = self.cursors.clone();
        asc.sort_by_key(|c| c.ordered().0);
        let mut changes = Vec::new();
        let mut next_offsets = Vec::new();
        let mut removed_so_far: u32 = 0;

        for c in asc {
            let (s, e) = c.ordered();
            let from = self.doc.pos_to_offset(s);
            let to = self.doc.pos_to_offset(e);
            if from < to {
                changes.push(TextChange { from, to, insert: String::new() });
                next_offsets.push(from.saturating_sub(removed_so_far));
                removed_so_far += to - from;
            } else if from > 0 {
                let del_from = from - 1;
                changes.push(TextChange { from: del_from, to: from, insert: String::new() });
                next_offsets.push(del_from.saturating_sub(removed_so_far));
                removed_so_far += 1;
            } else {
                next_offsets.push(0);
            }
        }
        if !changes.is_empty() {
            let ver = self.doc.version();
            let _ = self.doc.apply(ver, &ChangeSet { changes });
        }
        self.cursors = next_offsets
            .into_iter()
            .map(|o| Cursor::collapsed(self.doc.offset_to_pos(o.min(self.doc.len_utf16()))))
            .collect();
    }

    pub fn toggle_line_comment(&mut self) {
        let prefix = comment_prefix(&self.language);
        let primary = self.cursors.first().copied().unwrap_or_else(|| Cursor::collapsed(Pos::new(0, 0)));
        let (s, e) = primary.ordered();
        self.push_undo();

        let mut lines: Vec<String> = (0..self.doc.line_count()).map(|i| self.line_text(i)).collect();
        let all_commented = (s.line..=e.line).all(|l| {
            let t = lines[l as usize].trim_start();
            t.is_empty() || t.starts_with(prefix)
        });
        for l in s.line..=e.line {
            let idx = l as usize;
            if all_commented {
                if let Some(pos) = lines[idx].find(prefix) {
                    let remove_len =
                        if lines[idx][pos + prefix.len()..].starts_with(' ') { prefix.len() + 1 } else { prefix.len() };
                    lines[idx].replace_range(pos..pos + remove_len, "");
                }
            } else {
                let indent = lines[idx].len() - lines[idx].trim_start().len();
                lines[idx].insert_str(indent, &format!("{prefix} "));
            }
        }
        self.doc.replace_all(&lines.join("\n"));
    }

    pub fn duplicate_line(&mut self) {
        let primary = self.cursors.first().copied().unwrap_or_else(|| Cursor::collapsed(Pos::new(0, 0)));
        let line_idx = primary.head.line as usize;
        self.push_undo();
        let mut lines: Vec<String> = (0..self.doc.line_count()).map(|i| self.line_text(i)).collect();
        if line_idx < lines.len() {
            let dup = lines[line_idx].clone();
            lines.insert(line_idx + 1, dup);
            self.doc.replace_all(&lines.join("\n"));
            self.set_cursor(Pos::new(primary.head.line + 1, primary.head.col), false);
        }
    }

    pub fn toggle_breakpoint(&mut self, line: u32) -> bool {
        if !self.breakpoints.remove(&line) {
            self.breakpoints.insert(line);
            true
        } else {
            false
        }
    }

    pub fn toggle_fold(&mut self, line: u32) -> bool {
        if !self.folded_lines.remove(&line) {
            self.folded_lines.insert(line);
            true
        } else {
            false
        }
    }

    pub fn find_all(&self, query: &str, case_sensitive: bool) -> Vec<FindMatch> {
        if query.is_empty() {
            return Vec::new();
        }
        let needle = if case_sensitive { query.to_owned() } else { query.to_ascii_lowercase() };
        let needle_u16 = query.encode_utf16().count() as u32;
        let mut matches = Vec::new();
        for line_idx in 0..self.doc.line_count() {
            let raw = self.line_text(line_idx);
            let hay = if case_sensitive { raw.clone() } else { raw.to_ascii_lowercase() };
            let mut offset = 0usize;
            while let Some(found) = hay[offset..].find(&needle) {
                let byte_pos = offset + found;
                let start_col = raw[..byte_pos].encode_utf16().count() as u32;
                matches.push(FindMatch { line: line_idx, start_col, end_col: start_col + needle_u16 });
                offset = byte_pos + needle.len().max(1);
                if matches.len() >= 2000 {
                    return matches;
                }
            }
        }
        matches
    }

    pub fn visible_lines(&self, start_line: u32, end_line: u32) -> Vec<VisibleLine> {
        let total = self.doc.line_count();
        let s = start_line.min(total);
        let e = end_line.min(total);
        let mut out = Vec::with_capacity((e.saturating_sub(s)) as usize);
        for line_idx in s..e {
            let text = self.line_text(line_idx);
            let tokens = tokenize_line(&text, &self.language);
            let fold_state = if is_fold_start(&text) {
                Some(if self.folded_lines.contains(&line_idx) { "closed" } else { "open" })
            } else {
                None
            };
            let diag_severity =
                self.diagnostics.iter().filter(|d| d.line == line_idx).map(|d| d.severity.clone()).min_by_key(|sev| {
                    match sev.as_str() {
                        "error" => 0,
                        "warning" => 1,
                        "info" => 2,
                        _ => 3,
                    }
                });
            out.push(VisibleLine {
                line: line_idx,
                text,
                tokens,
                has_breakpoint: self.breakpoints.contains(&line_idx),
                fold_state,
                git_mark: self.git_marks.get(&line_idx).cloned(),
                diag_severity,
            });
        }
        out
    }

    fn line_utf16_len(&self, line: u32) -> u32 {
        self.line_text(line).encode_utf16().count() as u32
    }

    fn clamp_pos(&self, pos: Pos) -> Pos {
        let max_line = self.doc.line_count().saturating_sub(1);
        let line = pos.line.min(max_line);
        let col = pos.col.min(self.line_utf16_len(line));
        Pos::new(line, col)
    }

    fn find_matching_bracket(&self, pos: Pos) -> Option<Pos> {
        let line_str = self.line_text(pos.line);
        let chars: Vec<char> = line_str.chars().collect();
        let idx = (pos.col as usize).min(chars.len());
        let check_at = |i: usize| -> Option<(char, char, i32)> {
            match *chars.get(i)? {
                '(' => Some(('(', ')', 1)),
                '[' => Some(('[', ']', 1)),
                '{' => Some(('{', '}', 1)),
                ')' => Some((')', '(', -1)),
                ']' => Some((']', '[', -1)),
                '}' => Some(('}', '{', -1)),
                _ => None,
            }
        };
        let (start_i, (open, close, dir)) = if let Some(b) = check_at(idx) {
            (idx, b)
        } else if idx > 0
            && let Some(b) = check_at(idx - 1)
        {
            (idx - 1, b)
        } else {
            return None;
        };

        let mut depth = 0i32;
        let max_scan = 200u32;
        if dir > 0 {
            for l in pos.line..(pos.line + max_scan).min(self.doc.line_count()) {
                let s = self.line_text(l);
                let skip = if l == pos.line { start_i } else { 0 };
                for (ci, ch) in s.chars().enumerate().skip(skip) {
                    if ch == open {
                        depth += 1;
                    } else if ch == close {
                        depth -= 1;
                        if depth == 0 {
                            return Some(Pos::new(l, ci as u32));
                        }
                    }
                }
            }
        } else {
            let min_line = pos.line.saturating_sub(max_scan);
            for l in (min_line..=pos.line).rev() {
                let s = self.line_text(l);
                let v: Vec<char> = s.chars().collect();
                let end = if l == pos.line { start_i + 1 } else { v.len() };
                for ci in (0..end).rev() {
                    let ch = v[ci];
                    if ch == open {
                        depth += 1;
                    } else if ch == close {
                        depth -= 1;
                        if depth == 0 {
                            return Some(Pos::new(l, ci as u32));
                        }
                    }
                }
            }
        }
        None
    }
}

#[derive(Default)]
pub struct EditorManager {
    buffers: HashMap<String, EditorBuffer>,
}

impl EditorManager {
    pub fn open(&mut self, id: String, path: String, text: &str) -> EditorInfo {
        let buf = EditorBuffer::new(id.clone(), path, text);
        let info = buf.info();
        self.buffers.insert(id, buf);
        info
    }

    pub fn get(&self, id: &str) -> Option<&EditorBuffer> {
        self.buffers.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut EditorBuffer> {
        self.buffers.get_mut(id)
    }

    pub fn close(&mut self, id: &str) -> bool {
        self.buffers.remove(id).is_some()
    }
}

fn detect_language(path: &str) -> &'static str {
    match Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("") {
        "rs" => "rust",
        "ts" | "tsx" => "typescript",
        "js" | "jsx" | "mjs" => "javascript",
        "py" => "python",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "go" => "go",
        "lua" | "luau" => "luau",
        "c" | "h" | "cpp" | "hpp" | "cc" => "cpp",
        "json" => "json",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "md" | "mdx" => "markdown",
        "css" => "css",
        "html" | "xml" | "svg" => "html",
        "sh" | "zsh" | "bash" => "shell",
        "sql" => "sql",
        _ => "plaintext",
    }
}

fn comment_prefix(lang: &str) -> &'static str {
    match lang {
        "python" | "toml" | "yaml" | "shell" => "#",
        "luau" | "sql" => "--",
        _ => "//",
    }
}

fn is_fold_start(line: &str) -> bool {
    let t = line.trim_end();
    t.ends_with('{') || t.ends_with("then") || t.ends_with("do") || t.ends_with(':')
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "fn" | "let"
            | "mut"
            | "pub"
            | "struct"
            | "enum"
            | "impl"
            | "trait"
            | "use"
            | "mod"
            | "match"
            | "if"
            | "else"
            | "for"
            | "while"
            | "loop"
            | "return"
            | "async"
            | "await"
            | "unsafe"
            | "const"
            | "static"
            | "type"
            | "where"
            | "ref"
            | "true"
            | "false"
            | "nil"
            | "null"
            | "self"
            | "Self"
            | "local"
            | "function"
            | "end"
            | "then"
            | "do"
            | "and"
            | "or"
            | "not"
            | "in"
            | "import"
            | "export"
            | "from"
            | "class"
            | "interface"
            | "extends"
            | "implements"
            | "new"
            | "public"
            | "private"
            | "protected"
            | "void"
            | "def"
            | "elif"
            | "pass"
            | "with"
            | "as"
            | "package"
            | "func"
            | "defer"
            | "go"
    )
}

pub fn tokenize_line(line: &str, lang: &str) -> Vec<TokenSpan> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    let c_prefix = comment_prefix(lang);

    while i < n {
        // Line comment
        if (c_prefix == "//" && i + 1 < n && chars[i] == '/' && chars[i + 1] == '/')
            || (c_prefix == "--" && i + 1 < n && chars[i] == '-' && chars[i + 1] == '-')
            || (c_prefix == "#" && chars[i] == '#')
        {
            out.push(TokenSpan { start_col: i as u32, end_col: n as u32, kind: "comment" });
            break;
        }

        // String literal
        if chars[i] == '"' || chars[i] == '\'' {
            let q = chars[i];
            let start = i;
            i += 1;
            while i < n {
                if chars[i] == '\\' && i + 1 < n {
                    i += 2;
                } else if chars[i] == q {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            out.push(TokenSpan { start_col: start as u32, end_col: i as u32, kind: "string" });
            continue;
        }

        // Number literal
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_') {
                i += 1;
            }
            out.push(TokenSpan { start_col: start as u32, end_col: i as u32, kind: "number" });
            continue;
        }

        // Attribute / annotation (@foo)
        if chars[i] == '@' && i + 1 < n && (chars[i + 1].is_ascii_alphabetic() || chars[i + 1] == '_') {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            out.push(TokenSpan { start_col: start as u32, end_col: i as u32, kind: "attr" });
            continue;
        }

        // Identifier / keyword / type
        if chars[i].is_ascii_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let kind = if is_keyword(&word) {
                "keyword"
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                "type"
            } else {
                "plain"
            };
            out.push(TokenSpan { start_col: start as u32, end_col: i as u32, kind });
            continue;
        }

        // Punctuation / whitespace run
        let start = i;
        i += 1;
        while i < n
            && !chars[i].is_ascii_alphanumeric()
            && chars[i] != '_'
            && chars[i] != '"'
            && chars[i] != '\''
            && chars[i] != '/'
            && chars[i] != '-'
            && chars[i] != '#'
            && chars[i] != '@'
        {
            i += 1;
        }
        out.push(TokenSpan { start_col: start as u32, end_col: i as u32, kind: "plain" });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rope_editor_supports_multicursor_undo_redo_comment_find_and_brackets() {
        let mut ed = EditorBuffer::new("main".into(), "src/main.rs".into(), "fn main() {\n    let x = 1;\n}\n");
        assert_eq!(ed.language, "rust");
        assert!(!ed.is_dirty());

        // Bracket matching
        ed.set_cursor(Pos::new(0, 10), false); // '{'
        assert_eq!(ed.info().matched_bracket, Some(Pos::new(2, 0)));

        // Multi-cursor insert + undo/redo
        ed.set_cursor(Pos::new(1, 4), false);
        ed.add_cursor(Pos::new(1, 14));
        ed.insert_text("/*a*/");
        assert!(ed.is_dirty());
        assert!(ed.line_text(1).contains("/*a*/let x = 1;/*a*/"));
        assert!(ed.undo());
        assert_eq!(ed.line_text(1), "    let x = 1;");
        assert!(ed.redo());
        assert!(ed.line_text(1).contains("/*a*/"));

        // Undo back, then comment toggle + find
        assert!(ed.undo());
        ed.set_cursor(Pos::new(1, 4), false);
        ed.toggle_line_comment();
        assert_eq!(ed.line_text(1), "    // let x = 1;");
        ed.toggle_line_comment();
        assert_eq!(ed.line_text(1), "    let x = 1;");

        let hits = ed.find_all("main", true);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, 0);
        assert_eq!(hits[0].start_col, 3);
    }
}

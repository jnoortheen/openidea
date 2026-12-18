use serde_json::Value as JsonValue;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum ContextValue {
    Bool(bool),
    Number(f64),
    String(String),
    Null,
}

impl ContextValue {
    pub fn from_json(v: &JsonValue) -> Self {
        match v {
            JsonValue::Bool(b) => Self::Bool(*b),
            JsonValue::Number(n) => Self::Number(n.as_f64().unwrap_or(0.0)),
            JsonValue::String(s) => Self::String(s.clone()),
            _ => Self::Null,
        }
    }

    pub fn to_json(&self) -> JsonValue {
        match self {
            Self::Bool(b) => JsonValue::Bool(*b),
            Self::Number(n) => serde_json::Number::from_f64(*n).map(JsonValue::Number).unwrap_or(JsonValue::Null),
            Self::String(s) => JsonValue::String(s.clone()),
            Self::Null => JsonValue::Null,
        }
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Number(n) => *n != 0.0 && !n.is_nan(),
            Self::String(s) => !s.is_empty(),
            Self::Null => false,
        }
    }

    fn eq_literal(&self, lit: &str) -> bool {
        match self {
            Self::Bool(b) => (*b && lit == "true") || (!*b && lit == "false"),
            Self::Number(n) => lit.parse::<f64>().is_ok_and(|x| (*n - x).abs() < 1e-9),
            Self::String(s) => s == lit,
            Self::Null => lit == "null" || lit == "undefined" || lit == "false",
        }
    }
}

#[derive(Debug, Default)]
pub struct ContextStore {
    values: HashMap<String, ContextValue>,
}

impl ContextStore {
    pub fn set(&mut self, key: impl Into<String>, value: ContextValue) {
        self.values.insert(key.into(), value);
    }

    pub fn clear(&mut self, key: &str) {
        self.values.remove(key);
    }

    pub fn get(&self, key: &str) -> Option<&ContextValue> {
        self.values.get(key)
    }

    pub fn eval_when(&self, expr: Option<&str>) -> bool {
        let Some(src) = expr.map(str::trim).filter(|s| !s.is_empty()) else {
            return true;
        };
        let Ok(toks) = tokenize(src) else {
            return false;
        };
        let mut parser = Parser { toks: &toks, pos: 0, ctx: self };
        parser.parse_or()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Id(String),
    Str(String),
    And,
    Or,
    Eq,
    Ne,
    Not,
    LParen,
    RParen,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
        } else if src[i..].starts_with("&&") {
            out.push(Tok::And);
            i += 2;
        } else if src[i..].starts_with("||") {
            out.push(Tok::Or);
            i += 2;
        } else if src[i..].starts_with("==") {
            out.push(Tok::Eq);
            i += 2;
        } else if src[i..].starts_with("!=") {
            out.push(Tok::Ne);
            i += 2;
        } else if b == b'!' {
            out.push(Tok::Not);
            i += 1;
        } else if b == b'(' {
            out.push(Tok::LParen);
            i += 1;
        } else if b == b')' {
            out.push(Tok::RParen);
            i += 1;
        } else if b == b'\'' || b == b'"' {
            let quote = b;
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            if i >= bytes.len() {
                return Err(format!("unterminated string in when clause: {src}"));
            }
            out.push(Tok::Str(src[start..i].to_owned()));
            i += 1;
        } else {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'.' | b'-' | b':' | b'/'))
            {
                i += 1;
            }
            if i == start {
                return Err(format!("unexpected char '{}' in when clause", b as char));
            }
            out.push(Tok::Id(src[start..i].to_owned()));
        }
    }
    Ok(out)
}

struct Parser<'a> {
    toks: &'a [Tok],
    pos: usize,
    ctx: &'a ContextStore,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn parse_or(&mut self) -> bool {
        let mut lhs = self.parse_and();
        while matches!(self.peek(), Some(Tok::Or)) {
            self.pos += 1;
            let rhs = self.parse_and();
            lhs = lhs || rhs;
        }
        lhs
    }

    fn parse_and(&mut self) -> bool {
        let mut lhs = self.parse_unary();
        while matches!(self.peek(), Some(Tok::And)) {
            self.pos += 1;
            let rhs = self.parse_unary();
            lhs = lhs && rhs;
        }
        lhs
    }

    fn parse_unary(&mut self) -> bool {
        if matches!(self.peek(), Some(Tok::Not)) {
            self.pos += 1;
            return !self.parse_unary();
        }
        if matches!(self.peek(), Some(Tok::LParen)) {
            self.pos += 1;
            let v = self.parse_or();
            if matches!(self.peek(), Some(Tok::RParen)) {
                self.pos += 1;
            }
            return v;
        }
        self.parse_cmp()
    }

    fn parse_cmp(&mut self) -> bool {
        let key = match self.peek() {
            Some(Tok::Id(s)) => {
                let s = s.clone();
                self.pos += 1;
                s
            }
            _ => return false,
        };
        let val = self.ctx.get(&key);
        match self.peek() {
            Some(Tok::Eq) => {
                self.pos += 1;
                let rhs = self.parse_rhs();
                val.is_some_and(|v| v.eq_literal(&rhs))
            }
            Some(Tok::Ne) => {
                self.pos += 1;
                let rhs = self.parse_rhs();
                !val.is_some_and(|v| v.eq_literal(&rhs))
            }
            _ => val.is_some_and(ContextValue::is_truthy),
        }
    }

    fn parse_rhs(&mut self) -> String {
        match self.peek() {
            Some(Tok::Str(s)) | Some(Tok::Id(s)) => {
                let s = s.clone();
                self.pos += 1;
                s
            }
            _ => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_when_clauses() {
        let mut ctx = ContextStore::default();
        ctx.set("editorFocus", ContextValue::Bool(true));
        ctx.set("editorLang", ContextValue::String("rust".into()));
        ctx.set("debugPaused", ContextValue::Bool(false));

        assert!(ctx.eval_when(None));
        assert!(ctx.eval_when(Some("editorFocus && !debugPaused")));
        assert!(ctx.eval_when(Some("editorLang == 'rust' || debugPaused")));
        assert!(!ctx.eval_when(Some("editorLang != 'rust'")));
        assert!(ctx.eval_when(Some("(debugPaused || editorFocus) && editorLang == \"rust\"")));
    }
}

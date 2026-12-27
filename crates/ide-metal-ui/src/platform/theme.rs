use crate::draw::Rgba;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ThemeStore {
    active_theme: String,
    zoom: f32,
    background_image: Option<String>,
    background_opacity: f32,
    palettes: HashMap<String, HashMap<String, String>>,
    overrides: HashMap<String, String>,
}

impl ThemeStore {
    pub fn new() -> Self {
        let mut palettes = HashMap::new();
        if let Some(path) = discover_tokens_css()
            && let Ok(css) = std::fs::read_to_string(path)
        {
            palettes = parse_tokens_css(&css);
        }
        Self {
            active_theme: "light".to_owned(),
            zoom: 1.0,
            background_image: None,
            background_opacity: 0.15,
            palettes,
            overrides: HashMap::new(),
        }
    }

    pub fn active_theme(&self) -> &str {
        &self.active_theme
    }

    pub fn is_dark(&self) -> bool {
        self.active_theme != "light"
    }

    pub fn set_theme(&mut self, name: &str) {
        self.active_theme = name.to_owned();
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.5, 2.5);
    }

    pub fn set_override(&mut self, token: impl Into<String>, value: impl Into<String>) {
        self.overrides.insert(token.into(), value.into());
    }

    pub fn clear_overrides(&mut self) {
        self.overrides.clear();
    }

    pub fn set_background_image(&mut self, path: Option<String>, opacity: Option<f32>) {
        self.background_image = path;
        if let Some(op) = opacity {
            self.background_opacity = op.clamp(0.0, 1.0);
        }
    }

    pub fn background_image(&self) -> (Option<&str>, f32) {
        (self.background_image.as_deref(), self.background_opacity)
    }

    pub fn raw_token(&self, name: &str) -> Option<String> {
        let key = if name.starts_with("--") { name.to_owned() } else { format!("--{name}") };
        self.resolve_token(&key, 0)
    }

    pub fn color(&self, name: &str) -> Option<Rgba> {
        let val = self.raw_token(name)?;
        self.resolve_css_color(&val, 0)
    }

    pub fn metric(&self, name: &str) -> Option<f32> {
        let val = self.raw_token(name)?;
        let trimmed = val.trim();
        let px = if let Some(s) = trimmed.strip_suffix("px") {
            s.trim().parse::<f32>().ok()?
        } else if let Some(s) = trimmed.strip_suffix("rem").or_else(|| trimmed.strip_suffix("em")) {
            s.trim().parse::<f32>().ok()? * 16.0
        } else {
            trimmed.parse::<f32>().ok()?
        };
        Some(px * self.zoom)
    }

    fn resolve_css_color(&self, val: &str, depth: u8) -> Option<Rgba> {
        if depth > 8 {
            return None;
        }
        let s = val.trim();
        if let Some(inner) = s.strip_prefix("var(").and_then(|x| x.strip_suffix(')')) {
            let mut parts = inner.splitn(2, ',');
            let target = parts.next().unwrap_or("").trim();
            if let Some(resolved) = self.resolve_token(target, depth + 1)
                && let Some(c) = self.resolve_css_color(&resolved, depth + 1)
            {
                return Some(c);
            }
            return parts.next().and_then(|fb| self.resolve_css_color(fb.trim(), depth + 1));
        }
        if let Some(inner) = s.strip_prefix("color-mix(").and_then(|x| x.strip_suffix(')')) {
            return self.eval_color_mix(inner, depth + 1);
        }
        parse_css_color(s)
    }

    fn eval_color_mix(&self, inner: &str, depth: u8) -> Option<Rgba> {
        let args = split_top_level_commas(inner);
        if args.len() != 3 {
            return None;
        }
        let (c1_str, p1) = split_color_and_percent(args[1].trim());
        let (c2_str, p2) = split_color_and_percent(args[2].trim());
        let c1 = self.resolve_css_color(c1_str, depth)?;
        let c2 = self.resolve_css_color(c2_str, depth)?;
        let (w1, w2) = match (p1, p2) {
            (Some(a), Some(b)) => {
                let sum = a + b;
                if sum <= 0.0 { (0.5, 0.5) } else { (a / sum, b / sum) }
            }
            (Some(a), None) => (a.clamp(0.0, 1.0), (1.0 - a).clamp(0.0, 1.0)),
            (None, Some(b)) => ((1.0 - b).clamp(0.0, 1.0), b.clamp(0.0, 1.0)),
            (None, None) => (0.5, 0.5),
        };
        let a = c1.a * w1 + c2.a * w2;
        if a <= 0.0001 {
            return Some(Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 });
        }
        Some(Rgba {
            r: (c1.r * c1.a * w1 + c2.r * c2.a * w2) / a,
            g: (c1.g * c1.a * w1 + c2.g * c2.a * w2) / a,
            b: (c1.b * c1.a * w1 + c2.b * c2.a * w2) / a,
            a,
        })
    }

    fn resolve_token(&self, key: &str, depth: u8) -> Option<String> {
        if depth > 8 {
            return None;
        }
        let val = self
            .overrides
            .get(key)
            .or_else(|| self.palettes.get(&self.active_theme).and_then(|m| m.get(key)))
            .or_else(|| self.palettes.get("dark").and_then(|m| m.get(key)))?;

        let trimmed = val.trim();
        if let Some(inner) = trimmed.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
            let mut parts = inner.splitn(2, ',');
            let target = parts.next().unwrap_or("").trim();
            if let Some(resolved) = self.resolve_token(target, depth + 1) {
                return Some(resolved);
            }
            return parts.next().map(|fb| fb.trim().to_owned());
        }
        Some(trimmed.to_owned())
    }
}

fn discover_tokens_css() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let bundled = dir.join("../Resources/tokens.css");
        if bundled.is_file() {
            return Some(bundled);
        }
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/styles/tokens.css");
    if manifest.is_file() {
        return Some(manifest);
    }
    if let Ok(cwd) = std::env::current_dir() {
        let cand = cwd.join("src/styles/tokens.css");
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn strip_css_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 2..].find("*/") {
            rest = &rest[start + 2 + end + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn parse_tokens_css(css: &str) -> HashMap<String, HashMap<String, String>> {
    let clean = strip_css_comments(css);
    let mut palettes: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut rest = clean.as_str();

    while let Some(open) = rest.find('{') {
        let selector = rest[..open].trim();
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('}') else {
            break;
        };
        let body = &after_open[..close];
        rest = &after_open[close + 1..];

        let mut target_themes: Vec<&str> = Vec::new();
        for part in selector.split(',') {
            let sel = part.trim();
            if sel == ":root" {
                target_themes.push("dark");
            } else if sel.contains("[data-theme=\"light\"]") {
                target_themes.push("light");
            } else if sel.contains("[data-theme=\"dark-hc\"]") {
                target_themes.push("dark-hc");
            }
        }
        if target_themes.is_empty() {
            continue;
        }
        let decls: Vec<(&str, &str)> = body
            .split(';')
            .filter_map(|decl| {
                let (k, v) = decl.split_once(':')?;
                let k = k.trim();
                if k.starts_with("--") { Some((k, v.trim())) } else { None }
            })
            .collect();
        for theme_name in target_themes {
            let entry = palettes.entry(theme_name.to_owned()).or_default();
            for (k, v) in &decls {
                entry.insert((*k).to_owned(), (*v).to_owned());
            }
        }
    }

    palettes
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&s[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}

fn split_color_and_percent(part: &str) -> (&str, Option<f32>) {
    if let Some(last_space) = part.rfind(char::is_whitespace) {
        let tail = part[last_space + 1..].trim();
        if let Some(num_str) = tail.strip_suffix('%')
            && let Ok(pct) = num_str.parse::<f32>()
        {
            return (part[..last_space].trim(), Some(pct / 100.0));
        }
    }
    (part, None)
}

pub fn parse_css_color(val: &str) -> Option<Rgba> {
    let s = val.trim();
    if s.eq_ignore_ascii_case("transparent") {
        return Some(Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 });
    }
    if let Some(hex) = s.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some(Rgba { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 })
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Rgba { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 })
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(Rgba { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: a as f32 / 255.0 })
            }
            _ => None,
        };
    }

    if let Some(inner) = s.strip_prefix("rgba(").or_else(|| s.strip_prefix("rgb(")).and_then(|x| x.strip_suffix(')')) {
        let parts: Vec<f32> = inner.split([',', '/']).filter_map(|t| t.trim().parse::<f32>().ok()).collect();
        if parts.len() >= 3 {
            let a = parts.get(3).copied().unwrap_or(1.0);
            return Some(Rgba { r: parts[0] / 255.0, g: parts[1] / 255.0, b: parts[2] / 255.0, a });
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_islands_light_and_dark_tokens_from_real_css() {
        let mut store = ThemeStore::new();
        assert_eq!(store.active_theme(), "light");
        let light_bg = store.color("--bg-app").expect("light --bg-app");
        let space2 = store.metric("--space-2").expect("--space-2");
        assert!((space2 - 8.0).abs() < 0.01);

        store.set_theme("dark");
        let dark_bg = store.color("--bg-app").expect("dark --bg-app");
        assert!(light_bg.r > 0.8 && dark_bg.r < 0.2);

        store.set_override("--accent", "#ff0088");
        let accent = store.color("--accent").expect("overridden accent");
        assert!((accent.r - 1.0).abs() < 0.01 && accent.g < 0.01);

        // Verify transparent and color-mix() tokens resolve cleanly.
        let bg_btn = store.color("--bg-button").expect("--bg-button transparent");
        assert_eq!(bg_btn.a, 0.0);
        let accent_soft = store.color("--accent-soft").expect("--accent-soft color-mix");
        assert!(accent_soft.a > 0.1 && accent_soft.a < 0.25);

        // Verify dark-hc combined selectors populate properly.
        store.set_theme("dark-hc");
        assert!(store.color("--bg-app").is_some());
        assert!(store.color("--accent-hover").is_some());
    }
}

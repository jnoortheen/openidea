use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, CGLineCap, CGLineJoin, CGMutablePath,
    CGPathDrawingMode,
};
use objc2_metal::{
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLSize, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::LazyLock;

const ICON_ATLAS_SIZE: usize = 1024;
const PADDING: usize = 2;

static CUSTOM_SVGS: LazyLock<RwLock<HashMap<String, String>>> = LazyLock::new(|| RwLock::new(HashMap::new()));

pub fn register_svg(name: String, svg_xml: String) {
    CUSTOM_SVGS.write().insert(name, svg_xml);
}

#[derive(Debug, Clone, Copy)]
pub struct IconEntry {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub monochrome: bool,
    pub valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct IconKey {
    name: String,
    size_px: u32,
    dark: bool,
}

pub struct IconAtlas {
    texture: Retained<ProtocolObject<dyn MTLTexture>>,
    ui_asset_root: Option<PathBuf>,
    entries: HashMap<IconKey, IconEntry>,
    cursor_x: usize,
    cursor_y: usize,
    row_height: usize,
}

impl IconAtlas {
    pub fn new(device: &ProtocolObject<dyn MTLDevice>) -> Self {
        let desc = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::RGBA8Unorm,
                ICON_ATLAS_SIZE,
                ICON_ATLAS_SIZE,
                false,
            )
        };
        desc.setUsage(MTLTextureUsage::ShaderRead);
        let texture = device.newTextureWithDescriptor(&desc).expect("create Metal icon atlas texture");

        let zeros = vec![0u8; ICON_ATLAS_SIZE * ICON_ATLAS_SIZE * 4];
        let region = MTLRegion {
            origin: MTLOrigin { x: 0, y: 0, z: 0 },
            size: MTLSize { width: ICON_ATLAS_SIZE, height: ICON_ATLAS_SIZE, depth: 1 },
        };
        unsafe {
            texture.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
                region,
                0,
                NonNull::new(zeros.as_ptr() as *mut c_void).unwrap(),
                ICON_ATLAS_SIZE * 4,
            );
        }

        Self {
            texture,
            ui_asset_root: discover_ui_asset_root(),
            entries: HashMap::new(),
            cursor_x: PADDING,
            cursor_y: PADDING,
            row_height: 0,
        }
    }

    pub fn texture(&self) -> &ProtocolObject<dyn MTLTexture> {
        &self.texture
    }

    pub fn get_or_rasterize(&mut self, name: &str, size_pt: f32, scale: f32, dark: bool) -> IconEntry {
        let size_px = (size_pt.max(8.0) * scale).round().clamp(8.0, 128.0) as u32;
        let key = IconKey { name: name.to_owned(), size_px, dark };
        if let Some(&entry) = self.entries.get(&key) {
            return entry;
        }

        let entry = self
            .load_svg_source(name, size_pt, dark)
            .and_then(|svg| self.rasterize_svg(&svg, size_px as usize))
            .unwrap_or(IconEntry { u0: 0.0, v0: 0.0, u1: 0.0, v1: 0.0, monochrome: false, valid: false });
        self.entries.insert(key, entry);
        entry
    }

    fn load_svg_source(&self, name: &str, size_pt: f32, dark: bool) -> Option<String> {
        if let Some(svg) = CUSTOM_SVGS.read().get(name) {
            return Some(svg.clone());
        }
        let root = self.ui_asset_root.as_deref()?;
        let base = name.trim_end_matches(".svg");
        let prefixes: &[&str] =
            if base.starts_with("expui/") || base.starts_with("openidea/") || base.starts_with("brands/") {
                &[""]
            } else {
                &["expui/", "openidea/", "brands/"]
            };

        let large = size_pt >= 18.0;
        let mut candidates: Vec<PathBuf> = Vec::new();
        for prefix in prefixes {
            let p = format!("{prefix}{base}");
            if large && dark {
                candidates.push(root.join(format!("{p}@20x20_dark.svg")));
            }
            if large {
                candidates.push(root.join(format!("{p}@20x20.svg")));
            }
            if dark {
                candidates.push(root.join(format!("{p}_dark.svg")));
            }
            candidates.push(root.join(format!("{p}.svg")));
        }

        for cand in candidates {
            if cand.is_file()
                && let Ok(src) = std::fs::read_to_string(&cand)
            {
                return Some(src);
            }
        }
        None
    }

    fn rasterize_svg(&mut self, svg_xml: &str, size_px: usize) -> Option<IconEntry> {
        let (bitmap, monochrome) = rasterize_svg_to_rgba(svg_xml, size_px)?;

        if self.cursor_x + size_px + PADDING > ICON_ATLAS_SIZE {
            self.cursor_x = PADDING;
            self.cursor_y += self.row_height + PADDING;
            self.row_height = 0;
        }
        if self.cursor_y + size_px + PADDING > ICON_ATLAS_SIZE {
            return None;
        }

        let atlas_x = self.cursor_x;
        let atlas_y = self.cursor_y;
        self.cursor_x += size_px + PADDING;
        self.row_height = self.row_height.max(size_px);

        let region = MTLRegion {
            origin: MTLOrigin { x: atlas_x, y: atlas_y, z: 0 },
            size: MTLSize { width: size_px, height: size_px, depth: 1 },
        };
        unsafe {
            self.texture.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
                region,
                0,
                NonNull::new(bitmap.as_ptr() as *mut c_void).unwrap(),
                size_px * 4,
            );
        }

        let inv = 1.0 / (ICON_ATLAS_SIZE as f32);
        Some(IconEntry {
            u0: atlas_x as f32 * inv,
            v0: atlas_y as f32 * inv,
            u1: (atlas_x + size_px) as f32 * inv,
            v1: (atlas_y + size_px) as f32 * inv,
            monochrome,
            valid: true,
        })
    }
}

fn discover_ui_asset_root() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let bundled = dir.join("../Resources/icons");
        if bundled.join("expui").is_dir() {
            return Some(bundled);
        }
    }
    let manifest_ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ui");
    if manifest_ui.join("expui").is_dir() {
        return Some(manifest_ui);
    }
    if let Ok(cwd) = std::env::current_dir() {
        let cand = cwd.join("src/ui");
        if cand.join("expui").is_dir() {
            return Some(cand);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Lightweight SVG -> CoreGraphics RGBA8 rasterizer
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct SvgColor {
    r: f64,
    g: f64,
    b: f64,
    a: f64,
    is_mono_token: bool,
}

fn is_monochrome_hex(hex: &str) -> bool {
    matches!(
        hex.to_ascii_uppercase().as_str(),
        "#6C707E" | "#CED0D6" | "#818594" | "#6E6E6E" | "#AFB1B3" | "#8C8C8C" | "#DFE1E5"
    )
}

fn parse_color(val: &str) -> Option<SvgColor> {
    let v = val.trim();
    if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") || v.starts_with("url(") {
        return None;
    }
    if v.eq_ignore_ascii_case("currentColor") {
        return Some(SvgColor { r: 1.0, g: 1.0, b: 1.0, a: 1.0, is_mono_token: true });
    }
    if v.eq_ignore_ascii_case("white") {
        return Some(SvgColor { r: 1.0, g: 1.0, b: 1.0, a: 1.0, is_mono_token: false });
    }
    if v.eq_ignore_ascii_case("black") {
        return Some(SvgColor { r: 0.0, g: 0.0, b: 0.0, a: 1.0, is_mono_token: false });
    }
    if let Some(hex) = v.strip_prefix('#') {
        let is_mono = is_monochrome_hex(v);
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                return Some(SvgColor {
                    r: r as f64 / 255.0,
                    g: g as f64 / 255.0,
                    b: b as f64 / 255.0,
                    a: 1.0,
                    is_mono_token: is_mono,
                });
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                return Some(SvgColor {
                    r: r as f64 / 255.0,
                    g: g as f64 / 255.0,
                    b: b as f64 / 255.0,
                    a: 1.0,
                    is_mono_token: is_mono,
                });
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                return Some(SvgColor {
                    r: r as f64 / 255.0,
                    g: g as f64 / 255.0,
                    b: b as f64 / 255.0,
                    a: a as f64 / 255.0,
                    is_mono_token: is_mono,
                });
            }
            _ => return None,
        }
    }
    None
}

struct SvgElement<'a> {
    tag: &'a str,
    attrs: HashMap<&'a str, &'a str>,
}

fn parse_svg_elements(xml: &str) -> Vec<SvgElement<'_>> {
    let mut out = Vec::new();
    let bytes = xml.as_bytes();
    let mut i = 0;
    let mut in_defs = false;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        if xml[i..].starts_with("<!--") {
            if let Some(end) = xml[i + 4..].find("-->") {
                i = i + 4 + end + 3;
                continue;
            }
            break;
        }
        let Some(end_rel) = xml[i + 1..].find('>') else {
            break;
        };
        let inside = xml[i + 1..i + 1 + end_rel].trim();
        i = i + 1 + end_rel + 1;

        if inside.starts_with('?') || inside.starts_with('!') {
            continue;
        }
        if let Some(close) = inside.strip_prefix('/') {
            let tag = close.split_whitespace().next().unwrap_or("");
            if tag == "defs" || tag == "clipPath" {
                in_defs = false;
            }
            continue;
        }

        let trimmed = inside.trim_end_matches('/').trim();
        let mut parts = trimmed.splitn(2, |c: char| c.is_whitespace());
        let tag = parts.next().unwrap_or("");
        if tag == "defs" || tag == "clipPath" {
            if !inside.ends_with('/') {
                in_defs = true;
            }
            continue;
        }
        if in_defs {
            continue;
        }

        let attr_str = parts.next().unwrap_or("");
        let attrs = parse_attrs(attr_str);
        out.push(SvgElement { tag, attrs });
    }
    out
}

fn parse_attrs(s: &str) -> HashMap<&str, &str> {
    let mut map = HashMap::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key = &s[key_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote != b'"' && quote != b'\'' {
            continue;
        }
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        let val = &s[val_start..i];
        if i < bytes.len() {
            i += 1;
        }
        if !key.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

fn parse_f64_attr(attrs: &HashMap<&str, &str>, key: &str, default: f64) -> f64 {
    attrs.get(key).and_then(|v| v.trim().trim_end_matches("px").parse::<f64>().ok()).unwrap_or(default)
}

pub fn rasterize_svg_to_rgba(svg_xml: &str, size_px: usize) -> Option<(Vec<u8>, bool)> {
    let elements = parse_svg_elements(svg_xml);
    let mut vb = (0.0f64, 0.0f64, 16.0f64, 16.0f64);
    let mut default_fill: Option<SvgColor> = None;

    for el in &elements {
        if el.tag == "svg" {
            if let Some(vb_str) = el.attrs.get("viewBox") {
                let nums: Vec<f64> =
                    vb_str.split(|c: char| c.is_whitespace() || c == ',').filter_map(|t| t.parse().ok()).collect();
                if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
                    vb = (nums[0], nums[1], nums[2], nums[3]);
                }
            } else {
                let w = parse_f64_attr(&el.attrs, "width", 16.0);
                let h = parse_f64_attr(&el.attrs, "height", 16.0);
                if w > 0.0 && h > 0.0 {
                    vb = (0.0, 0.0, w, h);
                }
            }
            if let Some(fill) = el.attrs.get("fill") {
                default_fill = parse_color(fill);
            }
            break;
        }
    }

    // Determine if all colors in this SVG are monochrome tokens (so we can tint dynamically).
    let mut saw_color = false;
    let mut all_mono = true;
    for el in &elements {
        if el.tag == "svg" || el.tag == "g" {
            continue;
        }
        for key in ["fill", "stroke"] {
            if let Some(val) = el.attrs.get(key)
                && let Some(c) = parse_color(val)
            {
                saw_color = true;
                if !c.is_mono_token {
                    all_mono = false;
                }
            }
        }
    }
    let monochrome = saw_color && all_mono;

    let mut bitmap = vec![0u8; size_px * size_px * 4];
    let color_space = CGColorSpace::new_device_rgb()?;
    let ctx = unsafe {
        CGBitmapContextCreate(
            bitmap.as_mut_ptr() as *mut c_void,
            size_px,
            size_px,
            8,
            size_px * 4,
            Some(&color_space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }?;

    CGContext::set_allows_antialiasing(Some(&ctx), true);
    CGContext::set_should_antialias(Some(&ctx), true);

    // Flip Y so SVG top-down coordinates map to CoreGraphics bottom-up bitmap.
    let sx = size_px as f64 / vb.2;
    let sy = size_px as f64 / vb.3;
    CGContext::translate_ctm(Some(&ctx), 0.0, size_px as f64);
    CGContext::scale_ctm(Some(&ctx), sx, -sy);
    if vb.0 != 0.0 || vb.1 != 0.0 {
        CGContext::translate_ctm(Some(&ctx), -vb.0, -vb.1);
    }

    for el in &elements {
        let Some(path) = build_element_path(el) else {
            continue;
        };

        let opacity = parse_f64_attr(&el.attrs, "opacity", 1.0);
        let fill_color = match el.attrs.get("fill") {
            Some(v) => parse_color(v),
            None => default_fill.or(if el.attrs.contains_key("stroke") {
                None
            } else {
                Some(SvgColor { r: 0.0, g: 0.0, b: 0.0, a: 1.0, is_mono_token: false })
            }),
        };
        let stroke_color = el.attrs.get("stroke").and_then(|v| parse_color(v));

        CGContext::save_g_state(Some(&ctx));

        if let Some(fc) = fill_color {
            let fill_opacity = parse_f64_attr(&el.attrs, "fill-opacity", 1.0) * opacity * fc.a;
            let (r, g, b) = if monochrome { (1.0, 1.0, 1.0) } else { (fc.r, fc.g, fc.b) };
            CGContext::set_rgb_fill_color(Some(&ctx), r, g, b, fill_opacity);
            CGContext::add_path(Some(&ctx), Some(&path));
            let even_odd = el.attrs.get("fill-rule").is_some_and(|r| *r == "evenodd");
            let mode = if even_odd { CGPathDrawingMode::EOFill } else { CGPathDrawingMode::Fill };
            CGContext::draw_path(Some(&ctx), mode);
        }

        if let Some(sc) = stroke_color {
            let stroke_opacity = parse_f64_attr(&el.attrs, "stroke-opacity", 1.0) * opacity * sc.a;
            let (r, g, b) = if monochrome { (1.0, 1.0, 1.0) } else { (sc.r, sc.g, sc.b) };
            let width = parse_f64_attr(&el.attrs, "stroke-width", 1.0);
            CGContext::set_rgb_stroke_color(Some(&ctx), r, g, b, stroke_opacity);
            CGContext::set_line_width(Some(&ctx), width);
            if let Some(cap) = el.attrs.get("stroke-linecap") {
                let cg_cap = match *cap {
                    "round" => CGLineCap::Round,
                    "square" => CGLineCap::Square,
                    _ => CGLineCap::Butt,
                };
                CGContext::set_line_cap(Some(&ctx), cg_cap);
            }
            if let Some(join) = el.attrs.get("stroke-linejoin") {
                let cg_join = match *join {
                    "round" => CGLineJoin::Round,
                    "bevel" => CGLineJoin::Bevel,
                    _ => CGLineJoin::Miter,
                };
                CGContext::set_line_join(Some(&ctx), cg_join);
            }
            CGContext::add_path(Some(&ctx), Some(&path));
            CGContext::stroke_path(Some(&ctx));
        }

        CGContext::restore_g_state(Some(&ctx));
    }

    Some((bitmap, monochrome))
}

fn build_element_path(el: &SvgElement<'_>) -> Option<objc2_core_foundation::CFRetained<CGMutablePath>> {
    let path = CGMutablePath::new();
    match el.tag {
        "path" => {
            let d = el.attrs.get("d")?;
            append_svg_path(&path, d);
            Some(path)
        }
        "rect" => {
            let x = parse_f64_attr(&el.attrs, "x", 0.0);
            let y = parse_f64_attr(&el.attrs, "y", 0.0);
            let w = parse_f64_attr(&el.attrs, "width", 0.0);
            let h = parse_f64_attr(&el.attrs, "height", 0.0);
            if w <= 0.0 || h <= 0.0 {
                return None;
            }
            let rx = parse_f64_attr(&el.attrs, "rx", 0.0).min(w * 0.5);
            let ry = parse_f64_attr(&el.attrs, "ry", rx).min(h * 0.5);
            let rect = CGRect { origin: CGPoint { x, y }, size: CGSize { width: w, height: h } };
            unsafe {
                if rx > 0.0 || ry > 0.0 {
                    CGMutablePath::add_rounded_rect(Some(&path), std::ptr::null(), rect, rx, ry);
                } else {
                    CGMutablePath::add_rect(Some(&path), std::ptr::null(), rect);
                }
            }
            Some(path)
        }
        "circle" => {
            let cx = parse_f64_attr(&el.attrs, "cx", 0.0);
            let cy = parse_f64_attr(&el.attrs, "cy", 0.0);
            let r = parse_f64_attr(&el.attrs, "r", 0.0);
            if r <= 0.0 {
                return None;
            }
            let rect =
                CGRect { origin: CGPoint { x: cx - r, y: cy - r }, size: CGSize { width: r * 2.0, height: r * 2.0 } };
            unsafe {
                CGMutablePath::add_ellipse_in_rect(Some(&path), std::ptr::null(), rect);
            }
            Some(path)
        }
        "ellipse" => {
            let cx = parse_f64_attr(&el.attrs, "cx", 0.0);
            let cy = parse_f64_attr(&el.attrs, "cy", 0.0);
            let rx = parse_f64_attr(&el.attrs, "rx", 0.0);
            let ry = parse_f64_attr(&el.attrs, "ry", 0.0);
            if rx <= 0.0 || ry <= 0.0 {
                return None;
            }
            let rect = CGRect {
                origin: CGPoint { x: cx - rx, y: cy - ry },
                size: CGSize { width: rx * 2.0, height: ry * 2.0 },
            };
            unsafe {
                CGMutablePath::add_ellipse_in_rect(Some(&path), std::ptr::null(), rect);
            }
            Some(path)
        }
        "line" => {
            let x1 = parse_f64_attr(&el.attrs, "x1", 0.0);
            let y1 = parse_f64_attr(&el.attrs, "y1", 0.0);
            let x2 = parse_f64_attr(&el.attrs, "x2", 0.0);
            let y2 = parse_f64_attr(&el.attrs, "y2", 0.0);
            unsafe {
                CGMutablePath::move_to_point(Some(&path), std::ptr::null(), x1, y1);
                CGMutablePath::add_line_to_point(Some(&path), std::ptr::null(), x2, y2);
            }
            Some(path)
        }
        "polygon" | "polyline" => {
            let pts_str = el.attrs.get("points")?;
            let nums: Vec<f64> =
                pts_str.split(|c: char| c.is_whitespace() || c == ',').filter_map(|t| t.parse().ok()).collect();
            if nums.len() < 4 {
                return None;
            }
            unsafe {
                CGMutablePath::move_to_point(Some(&path), std::ptr::null(), nums[0], nums[1]);
                for pair in nums[2..].as_chunks::<2>().0 {
                    CGMutablePath::add_line_to_point(Some(&path), std::ptr::null(), pair[0], pair[1]);
                }
                if el.tag == "polygon" {
                    CGMutablePath::close_subpath(Some(&path));
                }
            }
            Some(path)
        }
        _ => None,
    }
}

struct PathScanner<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> PathScanner<'a> {
    fn new(s: &'a str) -> Self {
        Self { bytes: s.as_bytes(), pos: 0 }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_whitespace() || self.bytes[self.pos] == b',')
        {
            self.pos += 1;
        }
    }

    fn peek_cmd(&mut self) -> Option<u8> {
        self.skip_ws();
        let b = *self.bytes.get(self.pos)?;
        if b.is_ascii_alphabetic() { Some(b) } else { None }
    }

    fn next_number(&mut self) -> Option<f64> {
        self.skip_ws();
        let start = self.pos;
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
            self.pos += 1;
        }
        let mut has_dot = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() {
                self.pos += 1;
            } else if b == b'.' && !has_dot {
                has_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'e' | b'E') {
            self.pos += 1;
            if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
                self.pos += 1;
            }
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        if self.pos == start {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.pos]).ok()?.parse().ok()
    }

    fn next_flag(&mut self) -> Option<bool> {
        self.skip_ws();
        let b = *self.bytes.get(self.pos)?;
        match b {
            b'0' => {
                self.pos += 1;
                Some(false)
            }
            b'1' => {
                self.pos += 1;
                Some(true)
            }
            _ => None,
        }
    }
}

fn append_svg_path(path: &CGMutablePath, d: &str) {
    let mut sc = PathScanner::new(d);
    let mut cmd = 0u8;
    let mut cx = 0.0f64;
    let mut cy = 0.0f64;
    let mut sx = 0.0f64;
    let mut sy = 0.0f64;
    let mut last_ctrl: Option<(f64, f64)> = None;
    let mut last_cmd = 0u8;

    loop {
        if let Some(c) = sc.peek_cmd() {
            sc.pos += 1;
            cmd = c;
        } else if cmd == 0 {
            break;
        }

        match cmd {
            b'M' | b'm' => {
                let (Some(x), Some(y)) = (sc.next_number(), sc.next_number()) else { break };
                if cmd == b'm' {
                    cx += x;
                    cy += y;
                } else {
                    cx = x;
                    cy = y;
                }
                sx = cx;
                sy = cy;
                unsafe { CGMutablePath::move_to_point(Some(path), std::ptr::null(), cx, cy) };
                cmd = if cmd == b'm' { b'l' } else { b'L' };
                last_ctrl = None;
            }
            b'L' | b'l' => {
                let (Some(x), Some(y)) = (sc.next_number(), sc.next_number()) else { break };
                if cmd == b'l' {
                    cx += x;
                    cy += y;
                } else {
                    cx = x;
                    cy = y;
                }
                unsafe { CGMutablePath::add_line_to_point(Some(path), std::ptr::null(), cx, cy) };
                last_ctrl = None;
            }
            b'H' | b'h' => {
                let Some(x) = sc.next_number() else { break };
                cx = if cmd == b'h' { cx + x } else { x };
                unsafe { CGMutablePath::add_line_to_point(Some(path), std::ptr::null(), cx, cy) };
                last_ctrl = None;
            }
            b'V' | b'v' => {
                let Some(y) = sc.next_number() else { break };
                cy = if cmd == b'v' { cy + y } else { y };
                unsafe { CGMutablePath::add_line_to_point(Some(path), std::ptr::null(), cx, cy) };
                last_ctrl = None;
            }
            b'C' | b'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    sc.next_number(),
                    sc.next_number(),
                    sc.next_number(),
                    sc.next_number(),
                    sc.next_number(),
                    sc.next_number(),
                ) else {
                    break;
                };
                let (ax1, ay1, ax2, ay2, ax, ay) = if cmd == b'c' {
                    (cx + x1, cy + y1, cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x1, y1, x2, y2, x, y)
                };
                unsafe { CGMutablePath::add_curve_to_point(Some(path), std::ptr::null(), ax1, ay1, ax2, ay2, ax, ay) };
                last_ctrl = Some((ax2, ay2));
                cx = ax;
                cy = ay;
            }
            b'S' | b's' => {
                let (Some(x2), Some(y2), Some(x), Some(y)) =
                    (sc.next_number(), sc.next_number(), sc.next_number(), sc.next_number())
                else {
                    break;
                };
                let (ax1, ay1) = if matches!(last_cmd, b'C' | b'c' | b'S' | b's') {
                    last_ctrl.map(|(lx, ly)| (2.0 * cx - lx, 2.0 * cy - ly)).unwrap_or((cx, cy))
                } else {
                    (cx, cy)
                };
                let (ax2, ay2, ax, ay) = if cmd == b's' { (cx + x2, cy + y2, cx + x, cy + y) } else { (x2, y2, x, y) };
                unsafe { CGMutablePath::add_curve_to_point(Some(path), std::ptr::null(), ax1, ay1, ax2, ay2, ax, ay) };
                last_ctrl = Some((ax2, ay2));
                cx = ax;
                cy = ay;
            }
            b'Q' | b'q' => {
                let (Some(x1), Some(y1), Some(x), Some(y)) =
                    (sc.next_number(), sc.next_number(), sc.next_number(), sc.next_number())
                else {
                    break;
                };
                let (ax1, ay1, ax, ay) = if cmd == b'q' { (cx + x1, cy + y1, cx + x, cy + y) } else { (x1, y1, x, y) };
                unsafe { CGMutablePath::add_quad_curve_to_point(Some(path), std::ptr::null(), ax1, ay1, ax, ay) };
                last_ctrl = Some((ax1, ay1));
                cx = ax;
                cy = ay;
            }
            b'T' | b't' => {
                let (Some(x), Some(y)) = (sc.next_number(), sc.next_number()) else { break };
                let (ax1, ay1) = if matches!(last_cmd, b'Q' | b'q' | b'T' | b't') {
                    last_ctrl.map(|(lx, ly)| (2.0 * cx - lx, 2.0 * cy - ly)).unwrap_or((cx, cy))
                } else {
                    (cx, cy)
                };
                let (ax, ay) = if cmd == b't' { (cx + x, cy + y) } else { (x, y) };
                unsafe { CGMutablePath::add_quad_curve_to_point(Some(path), std::ptr::null(), ax1, ay1, ax, ay) };
                last_ctrl = Some((ax1, ay1));
                cx = ax;
                cy = ay;
            }
            b'A' | b'a' => {
                let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some(x), Some(y)) = (
                    sc.next_number(),
                    sc.next_number(),
                    sc.next_number(),
                    sc.next_flag(),
                    sc.next_flag(),
                    sc.next_number(),
                    sc.next_number(),
                ) else {
                    break;
                };
                let (ax, ay) = if cmd == b'a' { (cx + x, cy + y) } else { (x, y) };
                append_arc_as_cubics(path, cx, cy, rx.abs(), ry.abs(), rot, large, sweep, ax, ay);
                cx = ax;
                cy = ay;
                last_ctrl = None;
            }
            b'Z' | b'z' => {
                CGMutablePath::close_subpath(Some(path));
                cx = sx;
                cy = sy;
                last_ctrl = None;
                cmd = 0;
            }
            _ => break,
        }
        last_cmd = cmd;
    }
}

#[allow(clippy::too_many_arguments)]
fn append_arc_as_cubics(
    path: &CGMutablePath,
    x1: f64,
    y1: f64,
    mut rx: f64,
    mut ry: f64,
    x_rot_deg: f64,
    large_arc: bool,
    sweep: bool,
    x2: f64,
    y2: f64,
) {
    if (x1 - x2).abs() < 1e-6 && (y1 - y2).abs() < 1e-6 {
        return;
    }
    if rx < 1e-6 || ry < 1e-6 {
        unsafe { CGMutablePath::add_line_to_point(Some(path), std::ptr::null(), x2, y2) };
        return;
    }
    let phi = x_rot_deg.to_radians();
    let cos_phi = phi.cos();
    let sin_phi = phi.sin();

    let dx2 = (x1 - x2) * 0.5;
    let dy2 = (y1 - y2) * 0.5;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;

    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let num = (rx2 * ry2 - rx2 * y1p * y1p - ry2 * x1p * x1p).max(0.0);
    let den = (rx2 * y1p * y1p + ry2 * x1p * x1p).max(1e-12);
    let factor = (num / den).sqrt() * if large_arc == sweep { -1.0 } else { 1.0 };
    let cxp = factor * (rx * y1p / ry);
    let cyp = factor * (-ry * x1p / rx);

    let cx = cos_phi * cxp - sin_phi * cyp + (x1 + x2) * 0.5;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1 + y2) * 0.5;

    let vec_angle = |ux: f64, uy: f64, vx: f64, vy: f64| -> f64 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-12);
        let sign = if ux * vy - uy * vx < 0.0 { -1.0 } else { 1.0 };
        sign * (dot / len).clamp(-1.0, 1.0).acos()
    };

    let theta1 = vec_angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dtheta = vec_angle((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry);
    if !sweep && dtheta > 0.0 {
        dtheta -= 2.0 * PI;
    } else if sweep && dtheta < 0.0 {
        dtheta += 2.0 * PI;
    }

    let segs = (dtheta.abs() / FRAC_PI_2).ceil().max(1.0) as usize;
    let delta = dtheta / segs as f64;
    let alpha = (4.0 / 3.0) * (delta * 0.25).tan();

    for i in 0..segs {
        let t1 = theta1 + i as f64 * delta;
        let t2 = t1 + delta;
        let (c1, s1) = (t1.cos(), t1.sin());
        let (c2, s2) = (t2.cos(), t2.sin());

        let map_pt = |px: f64, py: f64| -> (f64, f64) {
            (cx + cos_phi * rx * px - sin_phi * ry * py, cy + sin_phi * rx * px + cos_phi * ry * py)
        };

        let (cp1x, cp1y) = map_pt(c1 - alpha * s1, s1 + alpha * c1);
        let (cp2x, cp2y) = map_pt(c2 + alpha * s2, s2 - alpha * c2);
        let (ex, ey) = map_pt(c2, s2);
        unsafe { CGMutablePath::add_curve_to_point(Some(path), std::ptr::null(), cp1x, cp1y, cp2x, cp2y, ex, ey) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rasterizes_monochrome_expui_svg() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none">
            <circle cx="7" cy="7" r="5" stroke="#6C707E" stroke-width="1.2"/>
            <path d="M11 11L14 14" stroke="#6C707E" stroke-width="1.2" stroke-linecap="round"/>
        </svg>"##;
        let (bitmap, mono) = rasterize_svg_to_rgba(svg, 32).expect("rasterize");
        assert!(mono);
        assert_eq!(bitmap.len(), 32 * 32 * 4);
        assert!(bitmap.iter().skip(3).step_by(4).any(|&a| a > 128));
    }

    #[test]
    fn rasterizes_colored_svg_preserving_color() {
        let svg =
            r##"<svg viewBox="0 0 16 16"><rect x="2" y="2" width="12" height="12" rx="2" fill="#E05555"/></svg>"##;
        let (bitmap, mono) = rasterize_svg_to_rgba(svg, 16).expect("rasterize");
        assert!(!mono);
        // Center pixel (8, 8) should be red-dominant.
        let idx = (8 * 16 + 8) * 4;
        assert!(bitmap[idx] > 200);
        assert!(bitmap[idx + 1] < 120);
        assert!(bitmap[idx + 3] > 240);
    }

    #[test]
    fn discovers_and_rasterizes_real_expui_asset() {
        let root = discover_ui_asset_root().expect("src/ui asset root");
        let svg = std::fs::read_to_string(root.join("expui/general/search.svg")).expect("read search.svg");
        let (bitmap, mono) = rasterize_svg_to_rgba(&svg, 32).expect("rasterize search.svg");
        assert!(mono);
        assert!(bitmap.iter().skip(3).step_by(4).any(|&a| a > 128));
    }
}

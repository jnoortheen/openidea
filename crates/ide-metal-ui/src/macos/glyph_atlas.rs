use crate::draw::{FontFamily, FontStyle};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::{CFRetained, CFString, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo};
use objc2_core_text::{CTFont, CTFontOrientation};
use objc2_metal::{
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLSize, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;

const ATLAS_SIZE: usize = 2048;
const PADDING: usize = 2;

#[derive(Debug, Clone, Copy)]
pub struct GlyphEntry {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub width_px: f32,
    pub height_px: f32,
    pub bearing_x_px: f32,
    pub bearing_y_px: f32,
    pub advance_px: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FontKey {
    size_px_x2: u32,
    style: FontStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    ch: char,
    font: FontKey,
}

fn postscript_name(style: FontStyle) -> &'static str {
    match (style.family, style.bold, style.italic) {
        (FontFamily::Mono, false, false) => "Menlo-Regular",
        (FontFamily::Mono, true, false) => "Menlo-Bold",
        (FontFamily::Mono, false, true) => "Menlo-Italic",
        (FontFamily::Mono, true, true) => "Menlo-BoldItalic",
        (FontFamily::Ui, false, false) => "HelveticaNeue",
        (FontFamily::Ui, true, false) => "HelveticaNeue-Bold",
        (FontFamily::Ui, false, true) => "HelveticaNeue-Italic",
        (FontFamily::Ui, true, true) => "HelveticaNeue-BoldItalic",
    }
}

fn create_ct_font(key: FontKey) -> CFRetained<CTFont> {
    let size = (key.size_px_x2 as f64) * 0.5;
    let name = CFString::from_static_str(postscript_name(key.style));
    unsafe { CTFont::with_name(&name, size, std::ptr::null()) }
}

thread_local! {
    static MEASURE_FONTS: RefCell<HashMap<FontKey, CFRetained<CTFont>>> = RefCell::new(HashMap::new());
}

/// Measure horizontal advance width of `text` in logical points using CoreText.
pub fn measure_text(text: &str, size_pt: f32, style: FontStyle) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let key = FontKey { size_px_x2: (size_pt.max(6.0) * 2.0).round() as u32, style };
    MEASURE_FONTS.with(|cache| {
        let mut map = cache.borrow_mut();
        let font = map.entry(key).or_insert_with(|| create_ct_font(key));
        let mut total = 0.0f64;
        for ch in text.chars() {
            let mut utf16 = [0u16; 2];
            let slice = ch.encode_utf16(&mut utf16);
            let mut glyphs = [0u16; 2];
            let found = unsafe {
                font.glyphs_for_characters(
                    NonNull::new(slice.as_ptr() as *mut u16).unwrap(),
                    NonNull::new(glyphs.as_mut_ptr()).unwrap(),
                    slice.len() as isize,
                )
            };
            let glyph = if found { glyphs[0] } else { 0 };
            let mut advance = CGSize { width: 0.0, height: 0.0 };
            unsafe {
                font.advances_for_glyphs(
                    CTFontOrientation::Horizontal,
                    NonNull::new(&glyph as *const u16 as *mut u16).unwrap(),
                    &mut advance,
                    1,
                );
            }
            total += advance.width;
        }
        total as f32
    })
}

pub struct GlyphAtlas {
    texture: Retained<ProtocolObject<dyn MTLTexture>>,
    fonts: HashMap<FontKey, CFRetained<CTFont>>,
    entries: HashMap<GlyphKey, GlyphEntry>,
    cursor_x: usize,
    cursor_y: usize,
    row_height: usize,
}

impl GlyphAtlas {
    pub fn new(device: &ProtocolObject<dyn MTLDevice>) -> Self {
        let desc = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::R8Unorm,
                ATLAS_SIZE,
                ATLAS_SIZE,
                false,
            )
        };
        desc.setUsage(MTLTextureUsage::ShaderRead);
        let texture = device.newTextureWithDescriptor(&desc).expect("create Metal glyph atlas texture");

        // Zero-initialize the atlas texture.
        let zeros = vec![0u8; ATLAS_SIZE * ATLAS_SIZE];
        let region = MTLRegion {
            origin: MTLOrigin { x: 0, y: 0, z: 0 },
            size: MTLSize { width: ATLAS_SIZE, height: ATLAS_SIZE, depth: 1 },
        };
        unsafe {
            texture.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
                region,
                0,
                NonNull::new(zeros.as_ptr() as *mut c_void).unwrap(),
                ATLAS_SIZE,
            );
        }

        Self {
            texture,
            fonts: HashMap::new(),
            entries: HashMap::new(),
            cursor_x: PADDING,
            cursor_y: PADDING,
            row_height: 0,
        }
    }

    pub fn texture(&self) -> &ProtocolObject<dyn MTLTexture> {
        &self.texture
    }

    fn font_for_key(&mut self, key: FontKey) -> CFRetained<CTFont> {
        if let Some(f) = self.fonts.get(&key) {
            return f.clone();
        }
        let font = create_ct_font(key);
        self.fonts.insert(key, font.clone());
        font
    }

    pub fn get_or_rasterize(&mut self, ch: char, size_px: f32, style: FontStyle) -> GlyphEntry {
        let font_key = FontKey { size_px_x2: (size_px.max(6.0) * 2.0).round() as u32, style };
        let key = GlyphKey { ch, font: font_key };
        if let Some(&entry) = self.entries.get(&key) {
            return entry;
        }

        let font = self.font_for_key(font_key);
        let entry = self.rasterize_glyph(&font, ch);
        self.entries.insert(key, entry);
        entry
    }

    fn rasterize_glyph(&mut self, font: &CTFont, ch: char) -> GlyphEntry {
        let mut utf16 = [0u16; 2];
        let slice = ch.encode_utf16(&mut utf16);
        let mut glyphs = [0u16; 2];
        let found = unsafe {
            font.glyphs_for_characters(
                NonNull::new(slice.as_ptr() as *mut u16).unwrap(),
                NonNull::new(glyphs.as_mut_ptr()).unwrap(),
                slice.len() as isize,
            )
        };
        let glyph = if found { glyphs[0] } else { 0 };

        let mut advance = CGSize { width: 0.0, height: 0.0 };
        unsafe {
            font.advances_for_glyphs(
                CTFontOrientation::Horizontal,
                NonNull::new(&glyph as *const u16 as *mut u16).unwrap(),
                &mut advance,
                1,
            );
        }

        let mut bbox = CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: 0.0, height: 0.0 } };
        unsafe {
            font.bounding_rects_for_glyphs(
                CTFontOrientation::Horizontal,
                NonNull::new(&glyph as *const u16 as *mut u16).unwrap(),
                &mut bbox,
                1,
            );
        }

        let w = (bbox.size.width.ceil() as usize).saturating_add(2);
        let h = (bbox.size.height.ceil() as usize).saturating_add(2);

        if bbox.size.width <= 0.0 || bbox.size.height <= 0.0 || w > 256 || h > 256 {
            return GlyphEntry {
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                width_px: 0.0,
                height_px: 0.0,
                bearing_x_px: 0.0,
                bearing_y_px: 0.0,
                advance_px: advance.width as f32,
            };
        }

        // Advance shelf packer if needed.
        if self.cursor_x + w + PADDING > ATLAS_SIZE {
            self.cursor_x = PADDING;
            self.cursor_y += self.row_height + PADDING;
            self.row_height = 0;
        }
        if self.cursor_y + h + PADDING > ATLAS_SIZE {
            // Atlas full: return advance-only fallback.
            return GlyphEntry {
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                width_px: 0.0,
                height_px: 0.0,
                bearing_x_px: 0.0,
                bearing_y_px: 0.0,
                advance_px: advance.width as f32,
            };
        }

        let mut bitmap = vec![0u8; w * h];
        let color_space = CGColorSpace::new_device_gray();
        let ctx = unsafe {
            CGBitmapContextCreate(
                bitmap.as_mut_ptr() as *mut c_void,
                w,
                h,
                8,
                w,
                color_space.as_deref(),
                CGImageAlphaInfo::None.0,
            )
        };

        if let Some(ctx) = ctx {
            CGContext::set_allows_antialiasing(Some(&ctx), true);
            CGContext::set_should_antialias(Some(&ctx), true);
            CGContext::set_allows_font_smoothing(Some(&ctx), true);
            CGContext::set_should_smooth_fonts(Some(&ctx), true);
            CGContext::set_gray_fill_color(Some(&ctx), 1.0, 1.0);

            let pos = CGPoint { x: 1.0 - bbox.origin.x.floor(), y: 1.0 - bbox.origin.y.floor() };
            unsafe {
                font.draw_glyphs(
                    NonNull::new(&glyph as *const u16 as *mut u16).unwrap(),
                    NonNull::new(&pos as *const CGPoint as *mut CGPoint).unwrap(),
                    1,
                    &ctx,
                );
            }
        }

        let atlas_x = self.cursor_x;
        let atlas_y = self.cursor_y;
        self.cursor_x += w + PADDING;
        self.row_height = self.row_height.max(h);

        let region = MTLRegion {
            origin: MTLOrigin { x: atlas_x, y: atlas_y, z: 0 },
            size: MTLSize { width: w, height: h, depth: 1 },
        };
        unsafe {
            self.texture.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
                region,
                0,
                NonNull::new(bitmap.as_ptr() as *mut c_void).unwrap(),
                w,
            );
        }

        let inv = 1.0 / (ATLAS_SIZE as f32);
        GlyphEntry {
            u0: atlas_x as f32 * inv,
            v0: atlas_y as f32 * inv,
            u1: (atlas_x + w) as f32 * inv,
            v1: (atlas_y + h) as f32 * inv,
            width_px: w as f32,
            height_px: h as f32,
            bearing_x_px: bbox.origin.x.floor() as f32 - 1.0,
            bearing_y_px: (bbox.origin.y.floor() + h as f64 - 1.0) as f32,
            advance_px: advance.width as f32,
        }
    }
}

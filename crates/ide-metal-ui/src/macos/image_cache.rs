use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLSize, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::time::{Duration, Instant, SystemTime};

const MAX_CACHE_BYTES: usize = 32 * 1024 * 1024; // 32 MB GPU texture budget
const MAX_CACHE_ENTRIES: usize = 24;
const MTIME_RECHECK_INTERVAL: Duration = Duration::from_secs(2);

pub struct CachedImage {
    pub texture: Retained<ProtocolObject<dyn MTLTexture>>,
    byte_size: usize,
    mtime: Option<SystemTime>,
    last_checked: Instant,
    last_used: u64,
}

pub struct ImageCache {
    entries: HashMap<String, Option<CachedImage>>,
    total_bytes: usize,
    tick: u64,
}

impl ImageCache {
    pub fn new() -> Self {
        Self { entries: HashMap::new(), total_bytes: 0, tick: 0 }
    }

    pub fn get_or_load(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        path: &str,
    ) -> Option<Retained<ProtocolObject<dyn MTLTexture>>> {
        self.tick += 1;
        let now = Instant::now();
        if let Some(slot) = self.entries.get_mut(path) {
            let cached = slot.as_mut()?;
            if now.duration_since(cached.last_checked) < MTIME_RECHECK_INTERVAL {
                cached.last_used = self.tick;
                return Some(cached.texture.clone());
            }
            let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
            if cached.mtime == mtime {
                cached.last_checked = now;
                cached.last_used = self.tick;
                return Some(cached.texture.clone());
            }
        }

        let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let loaded = load_image_texture(device, path, mtime, now, self.tick);
        if let Some(prev) = self.entries.remove(path).flatten() {
            self.total_bytes = self.total_bytes.saturating_sub(prev.byte_size);
        }
        let tex = loaded.as_ref().map(|c| c.texture.clone());
        if let Some(ref c) = loaded {
            self.total_bytes += c.byte_size;
        }
        self.entries.insert(path.to_owned(), loaded);
        self.evict_if_needed();
        tex
    }

    fn evict_if_needed(&mut self) {
        while self.total_bytes > MAX_CACHE_BYTES || self.entries.len() > MAX_CACHE_ENTRIES {
            let victim = self
                .entries
                .iter()
                .min_by_key(|(_, v)| v.as_ref().map(|c| c.last_used).unwrap_or(0))
                .map(|(k, _)| k.clone());
            let Some(key) = victim else {
                break;
            };
            if let Some(removed) = self.entries.remove(&key).flatten() {
                self.total_bytes = self.total_bytes.saturating_sub(removed.byte_size);
            }
        }
    }
}

pub fn image_dimensions(path: &str) -> Option<(u32, u32)> {
    image::image_dimensions(path).ok()
}

fn load_image_texture(
    device: &ProtocolObject<dyn MTLDevice>,
    path: &str,
    mtime: Option<SystemTime>,
    now: Instant,
    tick: u64,
) -> Option<CachedImage> {
    let img = image::open(path).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return None;
    }

    let desc = unsafe {
        MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
            MTLPixelFormat::RGBA8Unorm,
            w as usize,
            h as usize,
            false,
        )
    };
    desc.setUsage(MTLTextureUsage::ShaderRead);
    let texture = device.newTextureWithDescriptor(&desc)?;

    let region = MTLRegion {
        origin: MTLOrigin { x: 0, y: 0, z: 0 },
        size: MTLSize { width: w as usize, height: h as usize, depth: 1 },
    };
    unsafe {
        texture.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
            region,
            0,
            NonNull::new(rgba.as_raw().as_ptr() as *mut c_void).unwrap(),
            w as usize * 4,
        );
    }

    Some(CachedImage { texture, byte_size: (w as usize) * (h as usize) * 4, mtime, last_checked: now, last_used: tick })
}

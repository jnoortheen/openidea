use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLSize, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::time::SystemTime;

pub struct CachedImage {
    pub texture: Retained<ProtocolObject<dyn MTLTexture>>,
    mtime: Option<SystemTime>,
}

pub struct ImageCache {
    entries: HashMap<String, Option<CachedImage>>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self { entries: HashMap::new() }
    }

    pub fn get_or_load(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        path: &str,
    ) -> Option<Retained<ProtocolObject<dyn MTLTexture>>> {
        let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if let Some(slot) = self.entries.get(path) {
            match slot {
                Some(cached) if cached.mtime == mtime => return Some(cached.texture.clone()),
                None if mtime.is_none() => return None,
                _ => {}
            }
        }

        let loaded = load_image_texture(device, path, mtime);
        let tex = loaded.as_ref().map(|c| c.texture.clone());
        self.entries.insert(path.to_owned(), loaded);
        tex
    }
}

pub fn image_dimensions(path: &str) -> Option<(u32, u32)> {
    image::image_dimensions(path).ok()
}

fn load_image_texture(
    device: &ProtocolObject<dyn MTLDevice>,
    path: &str,
    mtime: Option<SystemTime>,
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

    Some(CachedImage { texture, mtime })
}

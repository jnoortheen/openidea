use crate::draw::{DrawCmd, DrawList, Rgba};
use crate::macos::glyph_atlas::GlyphAtlas;
use crate::macos::icon_atlas::IconAtlas;
use crate::macos::image_cache::ImageCache;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::{
    MTLBlendFactor, MTLBlendOperation, MTLClearColor, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLCreateSystemDefaultDevice, MTLDevice, MTLLibrary, MTLLoadAction, MTLOrigin, MTLPixelFormat, MTLPrimitiveType,
    MTLRegion, MTLRenderCommandEncoder, MTLRenderPassDescriptor, MTLRenderPipelineDescriptor, MTLRenderPipelineState,
    MTLResourceOptions, MTLScissorRect, MTLSize, MTLStoreAction, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};
use std::ffi::c_void;
use std::path::Path;
use std::ptr::NonNull;

const SHADER_SOURCE: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct Vertex {
    float2 pos;
    float2 uv;
    float4 color;
    float4 rect_info; // xy = local pos in rect, zw = rect size
    float radius;
    uint mode; // 0 = filled rounded rect, 1 = textured glyph, 2 = stroked rounded rect
    float thickness;
    uint _pad;
};

struct VertexOut {
    float4 position [[position]];
    float2 uv;
    float4 color;
    float4 rect_info;
    float radius;
    uint mode;
    float thickness;
};

vertex VertexOut vs_main(
    const device Vertex* vertices [[buffer(0)]],
    constant float2& viewport [[buffer(1)]],
    uint vid [[vertex_id]]
) {
    Vertex v = vertices[vid];
    float2 ndc;
    ndc.x = (v.pos.x / viewport.x) * 2.0 - 1.0;
    ndc.y = 1.0 - (v.pos.y / viewport.y) * 2.0;

    VertexOut out;
    out.position = float4(ndc, 0.0, 1.0);
    out.uv = v.uv;
    out.color = v.color;
    out.rect_info = v.rect_info;
    out.radius = v.radius;
    out.mode = v.mode;
    out.thickness = v.thickness;
    return out;
}

fragment float4 fs_main(
    VertexOut in [[stage_in]],
    texture2d<float> atlas [[texture(0)]],
    texture2d<float> icons [[texture(1)]],
    texture2d<float> img [[texture(2)]]
) {
    if (in.mode == 1) {
        constexpr sampler s(mag_filter::nearest, min_filter::nearest);
        float alpha = atlas.sample(s, in.uv).r;
        return float4(in.color.rgb, in.color.a * alpha);
    }

    if (in.mode == 3) {
        constexpr sampler s(mag_filter::linear, min_filter::linear);
        float4 tex = icons.sample(s, in.uv);
        float a = tex.a;
        float3 rgb = a > 1e-4 ? (tex.rgb / a) : float3(0.0);
        return float4(rgb * in.color.rgb, a * in.color.a);
    }

    if (in.mode == 4) {
        constexpr sampler s(mag_filter::linear, min_filter::linear);
        float4 tex = img.sample(s, in.uv);
        float mask = 1.0;
        if (in.radius > 0.0) {
            float2 half_size = in.rect_info.zw * 0.5;
            float r = min(in.radius, min(half_size.x, half_size.y));
            float2 p = abs(in.rect_info.xy - half_size) - (half_size - float2(r));
            float dist = length(max(p, 0.0)) + min(max(p.x, p.y), 0.0) - r;
            mask = 1.0 - smoothstep(-0.75, 0.75, dist);
        }
        return float4(tex.rgb, tex.a * in.color.a * mask);
    }

    if (in.mode == 2) {
        float2 half_size = in.rect_info.zw * 0.5;
        float r = min(in.radius, min(half_size.x, half_size.y));
        float2 p = abs(in.rect_info.xy - half_size) - (half_size - float2(r));
        float dist = length(max(p, 0.0)) + min(max(p.x, p.y), 0.0) - r;
        float half_t = in.thickness * 0.5;
        float ring = abs(dist + half_t) - half_t;
        float alpha = 1.0 - smoothstep(-0.6, 0.6, ring);
        return float4(in.color.rgb, in.color.a * alpha);
    }

    if (in.radius <= 0.0) {
        return in.color;
    }

    float2 half_size = in.rect_info.zw * 0.5;
    float r = min(in.radius, min(half_size.x, half_size.y));
    float2 p = abs(in.rect_info.xy - half_size) - (half_size - float2(r));
    float dist = length(max(p, 0.0)) + min(max(p.x, p.y), 0.0) - r;
    float alpha = 1.0 - smoothstep(-0.75, 0.75, dist);
    return float4(in.color.rgb, in.color.a * alpha);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    rect_info: [f32; 4],
    radius: f32,
    mode: u32,
    thickness: f32,
    _pad: u32,
}

pub struct MetalRenderer {
    device: Retained<ProtocolObject<dyn MTLDevice>>,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    pipeline: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    atlas: GlyphAtlas,
    icons: IconAtlas,
    images: ImageCache,
}

impl MetalRenderer {
    pub fn new() -> Self {
        let device = MTLCreateSystemDefaultDevice().expect("Metal device unavailable");
        let queue = device.newCommandQueue().expect("create Metal command queue");

        let source = NSString::from_str(SHADER_SOURCE);
        let library = device.newLibraryWithSource_options_error(&source, None).expect("compile Metal shaders");

        let vs_name = NSString::from_str("vs_main");
        let fs_name = NSString::from_str("fs_main");
        let vs = library.newFunctionWithName(&vs_name).expect("vs_main");
        let fs = library.newFunctionWithName(&fs_name).expect("fs_main");

        let desc = MTLRenderPipelineDescriptor::new();
        desc.setVertexFunction(Some(&vs));
        desc.setFragmentFunction(Some(&fs));
        let att = unsafe { desc.colorAttachments().objectAtIndexedSubscript(0) };
        att.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        att.setBlendingEnabled(true);
        att.setRgbBlendOperation(MTLBlendOperation::Add);
        att.setAlphaBlendOperation(MTLBlendOperation::Add);
        att.setSourceRGBBlendFactor(MTLBlendFactor::SourceAlpha);
        att.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
        att.setSourceAlphaBlendFactor(MTLBlendFactor::One);
        att.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);

        let pipeline = device.newRenderPipelineStateWithDescriptor_error(&desc).expect("create Metal render pipeline");

        let atlas = GlyphAtlas::new(&device);
        let icons = IconAtlas::new(&device);
        let images = ImageCache::new();
        Self { device, queue, pipeline, atlas, icons, images }
    }

    pub fn device(&self) -> &ProtocolObject<dyn MTLDevice> {
        &self.device
    }

    pub fn render(&mut self, layer: &CAMetalLayer, draw_list: &DrawList, width_pt: f32, height_pt: f32, scale: f32) {
        let Some(drawable) = layer.nextDrawable() else {
            return;
        };
        let tex = drawable.texture();
        let Some(cmd_buf) = self.encode_to_texture(&tex, draw_list, width_pt, height_pt, scale) else {
            return;
        };
        cmd_buf.presentDrawable(ProtocolObject::from_ref(&*drawable));
        cmd_buf.commit();
    }

    pub fn render_to_png(
        &mut self,
        draw_list: &DrawList,
        width_pt: f32,
        height_pt: f32,
        scale: f32,
        out_path: &Path,
    ) -> Result<(), String> {
        let fb_w = (width_pt * scale).max(1.0).round() as usize;
        let fb_h = (height_pt * scale).max(1.0).round() as usize;

        let desc = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::BGRA8Unorm,
                fb_w,
                fb_h,
                false,
            )
        };
        desc.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
        desc.setResourceOptions(MTLResourceOptions::StorageModeShared);
        let tex = self.device.newTextureWithDescriptor(&desc).ok_or("create offscreen Metal texture")?;

        let cmd_buf = self
            .encode_to_texture(&tex, draw_list, width_pt, height_pt, scale)
            .ok_or("encode offscreen Metal draw list")?;
        cmd_buf.commit();
        cmd_buf.waitUntilCompleted();

        let bytes_per_row = fb_w * 4;
        let mut bgra = vec![0u8; bytes_per_row * fb_h];
        let region =
            MTLRegion { origin: MTLOrigin { x: 0, y: 0, z: 0 }, size: MTLSize { width: fb_w, height: fb_h, depth: 1 } };
        unsafe {
            tex.getBytes_bytesPerRow_fromRegion_mipmapLevel(
                NonNull::new(bgra.as_mut_ptr() as *mut c_void).unwrap(),
                bytes_per_row,
                region,
                0,
            );
        }

        // Convert BGRA8 -> RGBA8 for PNG output.
        for px in bgra.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let img = image::RgbaImage::from_raw(fb_w as u32, fb_h as u32, bgra).ok_or("build RgbaImage")?;
        img.save(out_path).map_err(|e| format!("save PNG {}: {e}", out_path.display()))
    }

    fn encode_to_texture(
        &mut self,
        tex: &ProtocolObject<dyn MTLTexture>,
        draw_list: &DrawList,
        width_pt: f32,
        height_pt: f32,
        scale: f32,
    ) -> Option<Retained<ProtocolObject<dyn MTLCommandBuffer>>> {
        let width_px = (width_pt * scale).max(1.0);
        let height_px = (height_pt * scale).max(1.0);
        let fb_w = width_px.round() as usize;
        let fb_h = height_px.round() as usize;
        let full_scissor = MTLScissorRect { x: 0, y: 0, width: fb_w, height: fb_h };

        struct Batch {
            scissor: MTLScissorRect,
            start: usize,
            count: usize,
            image: Option<Retained<ProtocolObject<dyn MTLTexture>>>,
        }

        let mut vertices: Vec<Vertex> = Vec::with_capacity(draw_list.commands.len() * 6);
        let mut batches: Vec<Batch> = Vec::new();
        let mut clip_stack: Vec<MTLScissorRect> = vec![full_scissor];
        let mut batch_start = 0usize;

        let flush_batch =
            |batches: &mut Vec<Batch>, clip_stack: &[MTLScissorRect], batch_start: &mut usize, vlen: usize| {
                if vlen > *batch_start {
                    let scissor = *clip_stack.last().unwrap_or(&full_scissor);
                    batches.push(Batch { scissor, start: *batch_start, count: vlen - *batch_start, image: None });
                    *batch_start = vlen;
                }
            };

        for cmd in &draw_list.commands {
            match cmd {
                DrawCmd::PushClip { x, y, w, h } => {
                    flush_batch(&mut batches, &clip_stack, &mut batch_start, vertices.len());
                    let cur = *clip_stack.last().unwrap_or(&full_scissor);
                    let next = intersect_scissor(cur, *x * scale, *y * scale, *w * scale, *h * scale, fb_w, fb_h);
                    clip_stack.push(next);
                }
                DrawCmd::PopClip => {
                    flush_batch(&mut batches, &clip_stack, &mut batch_start, vertices.len());
                    if clip_stack.len() > 1 {
                        clip_stack.pop();
                    }
                }
                DrawCmd::Rect { x, y, w, h, color, radius } => {
                    push_rect(
                        &mut vertices,
                        *x * scale,
                        *y * scale,
                        *w * scale,
                        *h * scale,
                        *color,
                        *radius * scale,
                        0,
                        0.0,
                    );
                }
                DrawCmd::RectStroke { x, y, w, h, thickness, color, radius } => {
                    push_rect(
                        &mut vertices,
                        *x * scale,
                        *y * scale,
                        *w * scale,
                        *h * scale,
                        *color,
                        *radius * scale,
                        2,
                        (*thickness * scale).max(1.0),
                    );
                }
                DrawCmd::Line { x1, y1, x2, y2, thickness, color } => {
                    push_line(
                        &mut vertices,
                        *x1 * scale,
                        *y1 * scale,
                        *x2 * scale,
                        *y2 * scale,
                        (*thickness * scale).max(1.0),
                        *color,
                    );
                }
                DrawCmd::Squiggle { x, y, w, color } => {
                    let x0 = *x * scale;
                    let y0 = *y * scale;
                    let total_w = (*w * scale).max(0.0);
                    let step = 3.0 * scale;
                    let amp = 1.5 * scale;
                    let thickness = (1.1 * scale).max(1.0);
                    let mut cur_x = x0;
                    let mut up = true;
                    while cur_x < x0 + total_w {
                        let next_x = (cur_x + step).min(x0 + total_w);
                        let y_a = if up { y0 - amp } else { y0 + amp };
                        let y_b = if up { y0 + amp } else { y0 - amp };
                        push_line(&mut vertices, cur_x, y_a, next_x, y_b, thickness, *color);
                        cur_x = next_x;
                        up = !up;
                    }
                }
                DrawCmd::Image { x, y, w, h, path, opacity, radius } => {
                    if let Some(tex) = self.images.get_or_load(&self.device, path) {
                        flush_batch(&mut batches, &clip_stack, &mut batch_start, vertices.len());
                        let start = vertices.len();
                        push_image_quad(
                            &mut vertices,
                            *x * scale,
                            *y * scale,
                            *w * scale,
                            *h * scale,
                            *opacity,
                            *radius * scale,
                        );
                        let scissor = *clip_stack.last().unwrap_or(&full_scissor);
                        batches.push(Batch { scissor, start, count: vertices.len() - start, image: Some(tex) });
                        batch_start = vertices.len();
                    }
                }
                DrawCmd::Icon { x, y, size, name, tint, dark } => {
                    let entry = self.icons.get_or_rasterize(name, *size, scale, *dark);
                    if entry.valid {
                        let color = if entry.monochrome {
                            tint.unwrap_or(Rgba { r: 0.42, g: 0.44, b: 0.49, a: 1.0 })
                        } else {
                            let alpha = tint.map(|t| t.a).unwrap_or(1.0);
                            Rgba { r: 1.0, g: 1.0, b: 1.0, a: alpha }
                        };
                        let sz = *size * scale;
                        push_textured_quad(
                            &mut vertices,
                            *x * scale,
                            *y * scale,
                            sz,
                            sz,
                            entry.u0,
                            entry.v0,
                            entry.u1,
                            entry.v1,
                            color,
                            3,
                        );
                    }
                }
                DrawCmd::Text { x, y, text, size, color, style } => {
                    let size_px = *size * scale;
                    // Baseline positioned ~0.82 * font size below top y.
                    let baseline_y = (*y * scale) + size_px * 0.82;
                    let mut pen_x = *x * scale;
                    for ch in text.chars() {
                        let g = self.atlas.get_or_rasterize(ch, size_px, *style);
                        if g.width_px > 0.0 && g.height_px > 0.0 {
                            let gx = pen_x + g.bearing_x_px;
                            let gy = baseline_y - g.bearing_y_px;
                            push_glyph(&mut vertices, gx, gy, g.width_px, g.height_px, g.u0, g.v0, g.u1, g.v1, *color);
                        }
                        pen_x += g.advance_px;
                    }
                }
            }
        }
        flush_batch(&mut batches, &clip_stack, &mut batch_start, vertices.len());

        let clear = draw_list.clear_color.unwrap_or(Rgba { r: 0.94, g: 0.94, b: 0.95, a: 1.0 });

        let pass = MTLRenderPassDescriptor::renderPassDescriptor();
        let att = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
        att.setTexture(Some(tex));
        att.setLoadAction(MTLLoadAction::Clear);
        att.setStoreAction(MTLStoreAction::Store);
        att.setClearColor(MTLClearColor {
            red: clear.r as f64,
            green: clear.g as f64,
            blue: clear.b as f64,
            alpha: clear.a as f64,
        });

        let cmd_buf = self.queue.commandBuffer()?;
        let encoder = cmd_buf.renderCommandEncoderWithDescriptor(&pass)?;

        if !vertices.is_empty() {
            let byte_len = std::mem::size_of_val(vertices.as_slice());
            let vbuf = unsafe {
                self.device.newBufferWithBytes_length_options(
                    NonNull::new(vertices.as_ptr() as *mut c_void).unwrap(),
                    byte_len,
                    MTLResourceOptions::StorageModeShared,
                )
            };
            if let Some(vbuf) = vbuf {
                let viewport = [width_px, height_px];
                encoder.setRenderPipelineState(&self.pipeline);
                unsafe {
                    encoder.setVertexBuffer_offset_atIndex(Some(&vbuf), 0, 0);
                    encoder.setVertexBytes_length_atIndex(
                        NonNull::new(viewport.as_ptr() as *mut c_void).unwrap(),
                        std::mem::size_of_val(&viewport),
                        1,
                    );
                    encoder.setFragmentTexture_atIndex(Some(self.atlas.texture()), 0);
                    encoder.setFragmentTexture_atIndex(Some(self.icons.texture()), 1);
                    encoder.setFragmentTexture_atIndex(Some(self.icons.texture()), 2);
                    for batch in batches {
                        if batch.scissor.width == 0 || batch.scissor.height == 0 {
                            continue;
                        }
                        if let Some(img_tex) = &batch.image {
                            encoder.setFragmentTexture_atIndex(Some(&**img_tex), 2);
                        }
                        encoder.setScissorRect(batch.scissor);
                        encoder.drawPrimitives_vertexStart_vertexCount(
                            MTLPrimitiveType::Triangle,
                            batch.start,
                            batch.count,
                        );
                    }
                }
            }
        }

        encoder.endEncoding();
        Some(cmd_buf)
    }
}

fn intersect_scissor(cur: MTLScissorRect, x: f32, y: f32, w: f32, h: f32, fb_w: usize, fb_h: usize) -> MTLScissorRect {
    let x0 = (x.floor().max(0.0) as usize).max(cur.x).min(fb_w);
    let y0 = (y.floor().max(0.0) as usize).max(cur.y).min(fb_h);
    let x1 = ((x + w).ceil().max(0.0) as usize).min(cur.x + cur.width).min(fb_w);
    let y1 = ((y + h).ceil().max(0.0) as usize).min(cur.y + cur.height).min(fb_h);
    MTLScissorRect { x: x0, y: y0, width: x1.saturating_sub(x0), height: y1.saturating_sub(y0) }
}

#[allow(clippy::too_many_arguments)]
fn push_rect(out: &mut Vec<Vertex>, x: f32, y: f32, w: f32, h: f32, c: Rgba, radius: f32, mode: u32, thickness: f32) {
    let color = [c.r, c.g, c.b, c.a];
    let v = |px, py, lx, ly| Vertex {
        pos: [px, py],
        uv: [0.0, 0.0],
        color,
        rect_info: [lx, ly, w, h],
        radius,
        mode,
        thickness,
        _pad: 0,
    };
    let tl = v(x, y, 0.0, 0.0);
    let tr = v(x + w, y, w, 0.0);
    let bl = v(x, y + h, 0.0, h);
    let br = v(x + w, y + h, w, h);
    out.extend_from_slice(&[tl, tr, br, tl, br, bl]);
}

fn push_line(out: &mut Vec<Vertex>, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, c: Rgba) {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-4 {
        return;
    }
    let nx = -dy / len * (thickness * 0.5);
    let ny = dx / len * (thickness * 0.5);
    let color = [c.r, c.g, c.b, c.a];
    let v = |px, py| Vertex {
        pos: [px, py],
        uv: [0.0, 0.0],
        color,
        rect_info: [0.0, 0.0, 0.0, 0.0],
        radius: 0.0,
        mode: 0,
        thickness: 0.0,
        _pad: 0,
    };
    let a = v(x1 + nx, y1 + ny);
    let b = v(x2 + nx, y2 + ny);
    let c_pt = v(x2 - nx, y2 - ny);
    let d = v(x1 - nx, y1 - ny);
    out.extend_from_slice(&[a, b, c_pt, a, c_pt, d]);
}

fn push_image_quad(out: &mut Vec<Vertex>, x: f32, y: f32, w: f32, h: f32, opacity: f32, radius: f32) {
    let color = [1.0, 1.0, 1.0, opacity];
    let v = |px, py, u, v_coord, lx, ly| Vertex {
        pos: [px, py],
        uv: [u, v_coord],
        color,
        rect_info: [lx, ly, w, h],
        radius,
        mode: 4,
        thickness: 0.0,
        _pad: 0,
    };
    let tl = v(x, y, 0.0, 0.0, 0.0, 0.0);
    let tr = v(x + w, y, 1.0, 0.0, w, 0.0);
    let bl = v(x, y + h, 0.0, 1.0, 0.0, h);
    let br = v(x + w, y + h, 1.0, 1.0, w, h);
    out.extend_from_slice(&[tl, tr, br, tl, br, bl]);
}

#[allow(clippy::too_many_arguments)]
fn push_glyph(out: &mut Vec<Vertex>, x: f32, y: f32, w: f32, h: f32, u0: f32, v0: f32, u1: f32, v1: f32, c: Rgba) {
    push_textured_quad(out, x, y, w, h, u0, v0, u1, v1, c, 1);
}

#[allow(clippy::too_many_arguments)]
fn push_textured_quad(
    out: &mut Vec<Vertex>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    c: Rgba,
    mode: u32,
) {
    let color = [c.r, c.g, c.b, c.a];
    let v = |px, py, u, v_coord| Vertex {
        pos: [px, py],
        uv: [u, v_coord],
        color,
        rect_info: [0.0, 0.0, 0.0, 0.0],
        radius: 0.0,
        mode,
        thickness: 0.0,
        _pad: 0,
    };
    let tl = v(x, y, u0, v0);
    let tr = v(x + w, y, u1, v0);
    let bl = v(x, y + h, u0, v1);
    let br = v(x + w, y + h, u1, v1);
    out.extend_from_slice(&[tl, tr, br, tl, br, bl]);
}

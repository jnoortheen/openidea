use crate::draw::{DrawCmd, DrawList, Rgba};
use crate::macos::glyph_atlas::GlyphAtlas;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::{
    MTLBlendFactor, MTLBlendOperation, MTLClearColor, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLCreateSystemDefaultDevice, MTLDevice, MTLLibrary, MTLLoadAction, MTLPixelFormat, MTLPrimitiveType,
    MTLRenderCommandEncoder, MTLRenderPassDescriptor, MTLRenderPipelineDescriptor, MTLRenderPipelineState,
    MTLResourceOptions, MTLScissorRect, MTLStoreAction,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};
use std::ffi::c_void;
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
    uint mode; // 0 = rounded rect, 1 = textured glyph
};

struct VertexOut {
    float4 position [[position]];
    float2 uv;
    float4 color;
    float4 rect_info;
    float radius;
    uint mode;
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
    return out;
}

fragment float4 fs_main(
    VertexOut in [[stage_in]],
    texture2d<float> atlas [[texture(0)]]
) {
    if (in.mode == 1) {
        constexpr sampler s(mag_filter::nearest, min_filter::nearest);
        float alpha = atlas.sample(s, in.uv).r;
        return float4(in.color.rgb, in.color.a * alpha);
    }

    if (in.radius <= 0.0) {
        return in.color;
    }

    float2 half_size = in.rect_info.zw * 0.5;
    float2 p = abs(in.rect_info.xy - half_size) - (half_size - float2(in.radius));
    float dist = length(max(p, 0.0)) + min(max(p.x, p.y), 0.0) - in.radius;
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
    _pad: [u32; 2],
}

pub struct MetalRenderer {
    device: Retained<ProtocolObject<dyn MTLDevice>>,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    pipeline: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    atlas: GlyphAtlas,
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
        Self { device, queue, pipeline, atlas }
    }

    pub fn device(&self) -> &ProtocolObject<dyn MTLDevice> {
        &self.device
    }

    pub fn render(&mut self, layer: &CAMetalLayer, draw_list: &DrawList, width_pt: f32, height_pt: f32, scale: f32) {
        let Some(drawable) = layer.nextDrawable() else {
            return;
        };

        let width_px = (width_pt * scale).max(1.0);
        let height_px = (height_pt * scale).max(1.0);
        let fb_w = width_px.round() as usize;
        let fb_h = height_px.round() as usize;
        let full_scissor = MTLScissorRect { x: 0, y: 0, width: fb_w, height: fb_h };

        let mut vertices: Vec<Vertex> = Vec::with_capacity(draw_list.commands.len() * 6);
        let mut batches: Vec<(MTLScissorRect, usize, usize)> = Vec::new();
        let mut clip_stack: Vec<MTLScissorRect> = vec![full_scissor];
        let mut batch_start = 0usize;

        let flush_batch = |batches: &mut Vec<(MTLScissorRect, usize, usize)>,
                           clip_stack: &[MTLScissorRect],
                           batch_start: &mut usize,
                           vlen: usize| {
            if vlen > *batch_start {
                let scissor = *clip_stack.last().unwrap_or(&full_scissor);
                batches.push((scissor, *batch_start, vlen - *batch_start));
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
                    push_rect(&mut vertices, *x * scale, *y * scale, *w * scale, *h * scale, *color, *radius * scale);
                }
                DrawCmd::Text { x, y, text, size, color } => {
                    let size_px = *size * scale;
                    // Baseline positioned ~0.82 * font size below top y.
                    let baseline_y = (*y * scale) + size_px * 0.82;
                    let mut pen_x = *x * scale;
                    for ch in text.chars() {
                        let g = self.atlas.get_or_rasterize(ch, size_px);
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
        let tex = drawable.texture();
        att.setTexture(Some(&tex));
        att.setLoadAction(MTLLoadAction::Clear);
        att.setStoreAction(MTLStoreAction::Store);
        att.setClearColor(MTLClearColor {
            red: clear.r as f64,
            green: clear.g as f64,
            blue: clear.b as f64,
            alpha: clear.a as f64,
        });

        let Some(cmd_buf) = self.queue.commandBuffer() else {
            return;
        };
        let Some(encoder) = cmd_buf.renderCommandEncoderWithDescriptor(&pass) else {
            return;
        };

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
                    for (scissor, start, count) in batches {
                        if scissor.width == 0 || scissor.height == 0 {
                            continue;
                        }
                        encoder.setScissorRect(scissor);
                        encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, start, count);
                    }
                }
            }
        }

        encoder.endEncoding();
        cmd_buf.presentDrawable(ProtocolObject::from_ref(&*drawable));
        cmd_buf.commit();
    }
}

fn intersect_scissor(cur: MTLScissorRect, x: f32, y: f32, w: f32, h: f32, fb_w: usize, fb_h: usize) -> MTLScissorRect {
    let x0 = (x.floor().max(0.0) as usize).max(cur.x).min(fb_w);
    let y0 = (y.floor().max(0.0) as usize).max(cur.y).min(fb_h);
    let x1 = ((x + w).ceil().max(0.0) as usize).min(cur.x + cur.width).min(fb_w);
    let y1 = ((y + h).ceil().max(0.0) as usize).min(cur.y + cur.height).min(fb_h);
    MTLScissorRect { x: x0, y: y0, width: x1.saturating_sub(x0), height: y1.saturating_sub(y0) }
}

fn push_rect(out: &mut Vec<Vertex>, x: f32, y: f32, w: f32, h: f32, c: Rgba, radius: f32) {
    let color = [c.r, c.g, c.b, c.a];
    let v = |px, py, lx, ly| Vertex {
        pos: [px, py],
        uv: [0.0, 0.0],
        color,
        rect_info: [lx, ly, w, h],
        radius,
        mode: 0,
        _pad: [0, 0],
    };
    let tl = v(x, y, 0.0, 0.0);
    let tr = v(x + w, y, w, 0.0);
    let bl = v(x, y + h, 0.0, h);
    let br = v(x + w, y + h, w, h);
    out.extend_from_slice(&[tl, tr, br, tl, br, bl]);
}

#[allow(clippy::too_many_arguments)]
fn push_glyph(out: &mut Vec<Vertex>, x: f32, y: f32, w: f32, h: f32, u0: f32, v0: f32, u1: f32, v1: f32, c: Rgba) {
    let color = [c.r, c.g, c.b, c.a];
    let v = |px, py, u, v_coord| Vertex {
        pos: [px, py],
        uv: [u, v_coord],
        color,
        rect_info: [0.0, 0.0, 0.0, 0.0],
        radius: 0.0,
        mode: 1,
        _pad: [0, 0],
    };
    let tl = v(x, y, u0, v0);
    let tr = v(x + w, y, u1, v0);
    let bl = v(x, y + h, u0, v1);
    let br = v(x + w, y + h, u1, v1);
    out.extend_from_slice(&[tl, tr, br, tl, br, bl]);
}

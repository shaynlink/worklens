//! CoreText/AppKit CPU+GPU glyph atlas rasterizer backed by `aurora_render::GlyphAtlas` & `MTLTexture`.

use std::ffi::c_void;
use std::ptr::NonNull;

use aurora_render::{GlyphAtlas, GlyphKey, GlyphUv};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSColor, NSFont, NSFontAttributeName, NSFontWeightBold, NSForegroundColorAttributeName,
    NSGraphicsContext, NSStringDrawing,
};
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo};
use objc2_foundation::{NSDictionary, NSPoint, NSString};
use objc2_metal::{
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLSize, MTLTexture, MTLTextureDescriptor,
};

const ATLAS_DIM: u32 = 1024;

/// Manages rasterized monospace glyph regions uploaded lazily into a Metal texture.
pub struct MetalGlyphAtlas {
    atlas: GlyphAtlas,
    texture: Retained<ProtocolObject<dyn MTLTexture>>,
    cell_w: u32,
    cell_h: u32,
    scale: f64,
    base_uv_bg: GlyphUv,
    base_uv_solid: GlyphUv,
}

impl MetalGlyphAtlas {
    #[must_use]
    pub fn new(device: &ProtocolObject<dyn MTLDevice>, font_size: f64, scale: f64) -> Option<Self> {
        let desc = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::RGBA8Unorm,
                ATLAS_DIM as usize,
                ATLAS_DIM as usize,
                false,
            )
        };
        let texture = device.newTextureWithDescriptor(&desc)?;
        let mut atlas = GlyphAtlas::new(ATLAS_DIM, ATLAS_DIM);

        // Reserve [0..2, 0..2] empty (r = 0 -> pure bg_color) and [2..4, 0..2] white (r = 1 -> pure fg_color).
        let bg_key = GlyphKey {
            c: '\0',
            font_size: 1,
            bold: false,
            italic: false,
        };
        let solid_key = GlyphKey {
            c: '\u{0001}',
            font_size: 1,
            bold: false,
            italic: false,
        };
        let base_uv_bg = atlas.allocate(bg_key, 2, 2)?;
        let base_uv_solid = atlas.allocate(solid_key, 2, 2)?;

        let zero = [0_u8; 4 * 4 * 4];
        upload_patch(&texture, 0, 0, 4, 4, &zero);
        let solid = [255_u8; 4 * 4 * 4];
        let sx = (base_uv_solid.u0 * ATLAS_DIM as f32).round() as usize;
        let sy = (base_uv_solid.v0 * ATLAS_DIM as f32).round() as usize;
        upload_patch(&texture, sx, sy, 2, 2, &solid);

        let scale = scale.clamp(1.0, 3.0);
        let cell_w = ((font_size * 0.62) * scale).ceil().max(8.0) as u32;
        let cell_h = ((font_size * 1.38) * scale).ceil().max(14.0) as u32;

        Some(Self {
            atlas,
            texture,
            cell_w,
            cell_h,
            scale,
            base_uv_bg,
            base_uv_solid,
        })
    }

    #[must_use]
    pub fn texture(&self) -> &ProtocolObject<dyn MTLTexture> {
        &self.texture
    }

    #[must_use]
    pub fn bg_uv(&self) -> (f32, f32) {
        (
            (self.base_uv_bg.u0 + self.base_uv_bg.u1) * 0.5,
            (self.base_uv_bg.v0 + self.base_uv_bg.v1) * 0.5,
        )
    }

    #[must_use]
    pub fn solid_uv(&self) -> (f32, f32) {
        (
            (self.base_uv_solid.u0 + self.base_uv_solid.u1) * 0.5,
            (self.base_uv_solid.v0 + self.base_uv_solid.v1) * 0.5,
        )
    }

    #[must_use]
    pub fn cell_points(&self) -> (f32, f32) {
        (
            self.cell_w as f32 / self.scale as f32,
            self.cell_h as f32 / self.scale as f32,
        )
    }

    pub fn ensure_glyph(&mut self, key: GlyphKey) -> GlyphUv {
        if let Some(uv) = self.atlas.get(&key) {
            return *uv;
        }
        let w = self.cell_w;
        let h = self.cell_h;
        let Some(uv) = self.atlas.allocate(key.clone(), w, h) else {
            self.atlas.clear();
            return self.base_uv_solid;
        };

        let mut pixels = vec![0_u8; (w as usize) * (h as usize) * 4];
        rasterize_char(
            key.c,
            key.font_size as f64,
            key.bold,
            self.scale,
            w as usize,
            h as usize,
            &mut pixels,
        );

        let x = (uv.u0 * ATLAS_DIM as f32).round() as usize;
        let y = (uv.v0 * ATLAS_DIM as f32).round() as usize;
        upload_patch(&self.texture, x, y, w as usize, h as usize, &pixels);
        uv
    }
}

fn upload_patch(
    texture: &ProtocolObject<dyn MTLTexture>,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    bytes: &[u8],
) {
    let Some(ptr) = NonNull::new(bytes.as_ptr().cast_mut().cast::<c_void>()) else {
        return;
    };
    let region = MTLRegion {
        origin: MTLOrigin { x, y, z: 0 },
        size: MTLSize {
            width,
            height,
            depth: 1,
        },
    };
    // SAFETY: `bytes` buffer has at least `width * height * 4` bytes matching `RGBA8Unorm`.
    unsafe {
        texture.replaceRegion_mipmapLevel_withBytes_bytesPerRow(region, 0, ptr, width * 4);
    }
}

fn rasterize_char(
    ch: char,
    point_size: f64,
    bold: bool,
    scale: f64,
    width: usize,
    height: usize,
    pixels: &mut [u8],
) {
    let Some(cs) = CGColorSpace::new_device_rgb() else {
        return;
    };
    let bitmap_info = CGImageAlphaInfo::PremultipliedLast.0;
    // SAFETY: `pixels` stays alive and exclusively borrowed for the synchronous CG draw pass.
    let Some(cg) = (unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast::<c_void>(),
            width,
            height,
            8,
            width * 4,
            Some(&cs),
            bitmap_info,
        )
    }) else {
        return;
    };
    CGContext::scale_ctm(Some(&cg), scale, scale);

    let prev = NSGraphicsContext::currentContext();
    let gc = NSGraphicsContext::graphicsContextWithCGContext_flipped(&cg, false);
    NSGraphicsContext::setCurrentContext(Some(&gc));

    let weight = if bold {
        unsafe { NSFontWeightBold }
    } else {
        0.0
    };
    let font: Retained<NSFont> = NSFont::monospacedSystemFontOfSize_weight(point_size, weight);
    let white = NSColor::whiteColor();
    // SAFETY: Valid NSFontAttributeName & NSForegroundColorAttributeName values.
    let attrs = unsafe {
        NSDictionary::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[&*font as &objc2::runtime::AnyObject, &*white],
        )
    };
    let mut buf = [0_u8; 4];
    let text = ch.encode_utf8(&mut buf);
    let ns_str = NSString::from_str(text);
    // SAFETY: Drawing inside bound CG context on current thread.
    unsafe {
        ns_str.drawAtPoint_withAttributes(NSPoint::new(0.5, 1.5), Some(&attrs));
    }
    NSGraphicsContext::setCurrentContext(prev.as_deref());
}

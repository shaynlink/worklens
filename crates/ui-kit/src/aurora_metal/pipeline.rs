//! 120Hz `CAMetalLayer` Metal render pipeline compiling `aurora_render::METAL_TERMINAL_SHADER`.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::NonNull;

use aurora_core::{Cell, CellFlags, Color, TerminalGrid, UnderlineStyle};
use aurora_render::{GlyphKey, METAL_TERMINAL_SHADER, UnderlineRenderer};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::{
    MTLBlendFactor, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLCreateSystemDefaultDevice, MTLDevice, MTLLibrary, MTLLoadAction, MTLPixelFormat,
    MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPassDescriptor,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLResourceOptions, MTLSamplerAddressMode,
    MTLSamplerDescriptor, MTLSamplerMinMagFilter, MTLSamplerState, MTLStoreAction,
    MTLVertexDescriptor, MTLVertexFormat, MTLVertexStepFunction,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};
use worklens_desktop_core::theme::{RgbaColor, ThemePalette};

use crate::aurora_metal::atlas::MetalGlyphAtlas;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TerminalVertex {
    pub position: [f32; 2],
    pub texcoord: [f32; 2],
    pub fg_color: [f32; 4],
    pub bg_color: [f32; 4],
}

/// Parameters configuring one GPU render pass of the terminal grid.
pub struct RenderFrameParams<'a> {
    pub palette: &'a ThemePalette,
    pub crt_mode: bool,
    pub search_query: &'a str,
    pub scroll_offset_lines: usize,
    pub width_px: f32,
    pub height_px: f32,
}

/// GPU Metal renderer driving quads, underlines, cursor, and CoreText glyph textures.
pub struct MetalTerminalPipeline {
    device: Retained<ProtocolObject<dyn MTLDevice>>,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    pipeline: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    sampler: Retained<ProtocolObject<dyn MTLSamplerState>>,
    atlas: MetalGlyphAtlas,
    scale: f64,
    font_size: f64,
}

impl MetalTerminalPipeline {
    #[must_use]
    pub fn new(font_size: f64, scale: f64) -> Option<Self> {
        let device = MTLCreateSystemDefaultDevice()?;
        let queue = device.newCommandQueue()?;
        let source = NSString::from_str(METAL_TERMINAL_SHADER);
        let library = device
            .newLibraryWithSource_options_error(&source, None)
            .ok()?;
        let v_fn = library.newFunctionWithName(&NSString::from_str("terminal_vertex"))?;
        let f_fn = library.newFunctionWithName(&NSString::from_str("terminal_fragment"))?;

        let v_desc = MTLVertexDescriptor::vertexDescriptor();
        let attrs = v_desc.attributes();
        unsafe {
            let a0 = attrs.objectAtIndexedSubscript(0);
            a0.setFormat(MTLVertexFormat::Float2);
            a0.setOffset(0);
            a0.setBufferIndex(0);

            let a1 = attrs.objectAtIndexedSubscript(1);
            a1.setFormat(MTLVertexFormat::Float2);
            a1.setOffset(8);
            a1.setBufferIndex(0);

            let a2 = attrs.objectAtIndexedSubscript(2);
            a2.setFormat(MTLVertexFormat::Float4);
            a2.setOffset(16);
            a2.setBufferIndex(0);

            let a3 = attrs.objectAtIndexedSubscript(3);
            a3.setFormat(MTLVertexFormat::Float4);
            a3.setOffset(32);
            a3.setBufferIndex(0);

            let layout0 = v_desc.layouts().objectAtIndexedSubscript(0);
            layout0.setStride(size_of::<TerminalVertex>());
            layout0.setStepFunction(MTLVertexStepFunction::PerVertex);
        }

        let rp = MTLRenderPipelineDescriptor::new();
        rp.setVertexFunction(Some(&v_fn));
        rp.setFragmentFunction(Some(&f_fn));
        rp.setVertexDescriptor(Some(&v_desc));
        unsafe {
            let att0 = rp.colorAttachments().objectAtIndexedSubscript(0);
            att0.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            att0.setBlendingEnabled(true);
            att0.setSourceRGBBlendFactor(MTLBlendFactor::SourceAlpha);
            att0.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            att0.setSourceAlphaBlendFactor(MTLBlendFactor::SourceAlpha);
            att0.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
        }
        let pipeline = device
            .newRenderPipelineStateWithDescriptor_error(&rp)
            .ok()?;

        let samp_desc = MTLSamplerDescriptor::new();
        samp_desc.setMinFilter(MTLSamplerMinMagFilter::Linear);
        samp_desc.setMagFilter(MTLSamplerMinMagFilter::Linear);
        samp_desc.setSAddressMode(MTLSamplerAddressMode::ClampToEdge);
        samp_desc.setTAddressMode(MTLSamplerAddressMode::ClampToEdge);
        let sampler = device.newSamplerStateWithDescriptor(&samp_desc)?;
        let atlas = MetalGlyphAtlas::new(&device, font_size, scale)?;

        Some(Self {
            device,
            queue,
            pipeline,
            sampler,
            atlas,
            scale,
            font_size,
        })
    }

    pub fn configure_layer(&self, layer: &CAMetalLayer, scale: f64) {
        layer.setDevice(Some(&self.device));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        layer.setMaximumDrawableCount(3);
        layer.setDisplaySyncEnabled(true);
        let _ = scale;
    }

    #[must_use]
    pub fn cell_points(&self) -> (f32, f32) {
        self.atlas.cell_points()
    }

    pub fn render_grid(
        &mut self,
        layer: &CAMetalLayer,
        grid: &TerminalGrid,
        params: RenderFrameParams<'_>,
    ) {
        let palette = params.palette;
        let crt_mode = params.crt_mode;
        let search_query = params.search_query;
        let scroll_offset_lines = params.scroll_offset_lines;
        let width_px = params.width_px;
        let height_px = params.height_px;
        let Some(drawable) = layer.nextDrawable() else {
            return;
        };
        let Some(cmd_buf) = self.queue.commandBuffer() else {
            return;
        };

        let mut verts =
            self.build_vertices(grid, palette, crt_mode, search_query, scroll_offset_lines);
        if verts.is_empty() {
            verts.push(TerminalVertex {
                position: [0.0, 0.0],
                texcoord: [0.0, 0.0],
                fg_color: [0.0; 4],
                bg_color: [0.0; 4],
            });
        }
        let Some(vbuf_ptr) = NonNull::new(verts.as_ptr().cast_mut().cast::<c_void>()) else {
            return;
        };
        let byte_len = verts.len() * size_of::<TerminalVertex>();
        let Some(vbuf) = (unsafe {
            self.device.newBufferWithBytes_length_options(
                vbuf_ptr,
                byte_len,
                MTLResourceOptions::StorageModeShared,
            )
        }) else {
            return;
        };

        let pass = MTLRenderPassDescriptor::renderPassDescriptor();
        unsafe {
            let ca = pass.colorAttachments().objectAtIndexedSubscript(0);
            ca.setTexture(Some(&drawable.texture()));
            ca.setLoadAction(MTLLoadAction::Clear);
            ca.setStoreAction(MTLStoreAction::Store);
            let bg = if palette.is_dark {
                objc2_metal::MTLClearColor {
                    red: 0.04,
                    green: 0.05,
                    blue: 0.07,
                    alpha: 1.0,
                }
            } else {
                rgba_clear(palette.surface_default)
            };
            ca.setClearColor(bg);
        }

        let Some(enc) = cmd_buf.renderCommandEncoderWithDescriptor(&pass) else {
            return;
        };
        enc.setRenderPipelineState(&self.pipeline);
        let viewport = [width_px.max(1.0), height_px.max(1.0)];
        let Some(vp_ptr) = NonNull::new(viewport.as_ptr().cast_mut().cast::<c_void>()) else {
            return;
        };
        unsafe {
            enc.setVertexBuffer_offset_atIndex(Some(&vbuf), 0, 0);
            enc.setVertexBytes_length_atIndex(vp_ptr, size_of::<[f32; 2]>(), 1);
            enc.setFragmentTexture_atIndex(Some(self.atlas.texture()), 0);
            enc.setFragmentSamplerState_atIndex(Some(&self.sampler), 0);
            enc.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, verts.len());
        }
        enc.endEncoding();
        cmd_buf.presentDrawable(ProtocolObject::from_ref(&*drawable));
        cmd_buf.commit();
    }

    fn build_vertices(
        &mut self,
        grid: &TerminalGrid,
        palette: &ThemePalette,
        crt_mode: bool,
        search_query: &str,
        scroll_offset: usize,
    ) -> Vec<TerminalVertex> {
        let (cw, ch) = self.atlas.cell_points();
        let cw_px = cw * (self.scale as f32);
        let ch_px = ch * (self.scale as f32);
        let (solid_u, solid_v) = self.atlas.solid_uv();
        let query_lower = search_query.trim().to_ascii_lowercase();
        let sb_len = grid.scrollback_len();
        let rows = grid.rows();
        let cols = grid.cols();
        let pad_x = 8.0 * (self.scale as f32);
        let pad_y = 6.0 * (self.scale as f32);
        let mut out = Vec::with_capacity(rows * cols * 6);

        let def_fg = if palette.is_dark {
            [0.91, 0.94, 0.98, 1.0]
        } else {
            rgba_arr(palette.text_primary)
        };
        let def_bg = if palette.is_dark {
            [0.04, 0.05, 0.07, 1.0]
        } else {
            rgba_arr(palette.surface_default)
        };

        for r in 0..rows {
            let y0 = pad_y + (r as f32) * ch_px;
            let row_text: String = if scroll_offset == 0 {
                (0..cols)
                    .filter_map(|c| grid.cell(r, c).map(|k| k.c))
                    .collect()
            } else {
                let abs_idx = sb_len.saturating_sub(scroll_offset) + r;
                if abs_idx < sb_len {
                    (0..cols)
                        .filter_map(|c| grid.scrollback_cell(abs_idx, c).map(|k| k.c))
                        .collect()
                } else {
                    (0..cols)
                        .filter_map(|c| grid.cell(abs_idx - sb_len, c).map(|k| k.c))
                        .collect()
                }
            };
            let row_matches =
                !query_lower.is_empty() && row_text.to_ascii_lowercase().contains(&query_lower);

            for c in 0..cols {
                let x0 = pad_x + (c as f32) * cw_px;
                let cell = resolve_cell(grid, sb_len, scroll_offset, r, c);
                let (mut fg, mut bg) = resolve_colors(cell.as_ref(), def_fg, def_bg);
                if row_matches {
                    bg = [0.28, 0.22, 0.05, 1.0];
                }
                if crt_mode && r % 2 == 1 {
                    bg[0] *= 0.90;
                    bg[1] *= 0.94;
                    bg[2] *= 0.90;
                }
                let is_cursor = scroll_offset == 0
                    && grid.cursor().visible
                    && grid.cursor().row == r
                    && grid.cursor().col == c;
                if is_cursor {
                    fg = def_bg;
                    bg = rgba_arr(palette.accent);
                }

                if cell
                    .as_ref()
                    .is_some_and(|k| k.c != ' ' && !k.flags.contains(CellFlags::HIDDEN))
                {
                    let k = cell.as_ref().expect("checked");
                    let uv = self.atlas.ensure_glyph(GlyphKey {
                        c: k.c,
                        font_size: self.font_size.round() as u32,
                        bold: k.flags.contains(CellFlags::BOLD),
                        italic: k.flags.contains(CellFlags::ITALIC),
                    });
                    push_quad(
                        &mut out, x0, y0, cw_px, ch_px, uv.u0, uv.v0, uv.u1, uv.v1, fg, bg,
                    );
                } else {
                    push_quad(
                        &mut out,
                        x0,
                        y0,
                        cw_px,
                        ch_px,
                        self.atlas.bg_uv().0,
                        self.atlas.bg_uv().1,
                        self.atlas.bg_uv().0,
                        self.atlas.bg_uv().1,
                        fg,
                        bg,
                    );
                }

                if let Some(k) = &cell
                    && k.underline_style != UnderlineStyle::None
                {
                    let u_col = k.underline_color.map_or(fg, |cc| color_to_rgba(cc, def_fg));
                    for seg in UnderlineRenderer::generate_segments(
                        k.underline_style,
                        x0,
                        y0,
                        cw_px,
                        ch_px,
                    ) {
                        push_quad(
                            &mut out,
                            seg.x0.min(seg.x1),
                            seg.y0.min(seg.y1),
                            (seg.x1 - seg.x0).abs().max(1.5),
                            seg.thickness * (self.scale as f32),
                            solid_u,
                            solid_v,
                            solid_u,
                            solid_v,
                            u_col,
                            u_col,
                        );
                    }
                }
            }
        }
        out
    }
}

fn resolve_cell(
    grid: &TerminalGrid,
    sb_len: usize,
    scroll_offset: usize,
    row: usize,
    col: usize,
) -> Option<Cell> {
    if scroll_offset == 0 {
        grid.cell(row, col).cloned()
    } else {
        let abs = sb_len.saturating_sub(scroll_offset) + row;
        if abs < sb_len {
            grid.scrollback_cell(abs, col).cloned()
        } else {
            grid.cell(abs - sb_len, col).cloned()
        }
    }
}

fn resolve_colors(cell: Option<&Cell>, def_fg: [f32; 4], def_bg: [f32; 4]) -> ([f32; 4], [f32; 4]) {
    let Some(c) = cell else {
        return (def_fg, def_bg);
    };
    let mut fg = color_to_rgba(c.fg, def_fg);
    let mut bg = color_to_rgba(c.bg, def_bg);
    if c.flags.contains(CellFlags::DIM) {
        fg[3] *= 0.65;
    }
    if c.flags.contains(CellFlags::INVERSE) {
        std::mem::swap(&mut fg, &mut bg);
    }
    (fg, bg)
}

fn color_to_rgba(color: Color, default: [f32; 4]) -> [f32; 4] {
    match color {
        Color::Default => default,
        Color::Rgb(r, g, b) => [
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            1.0,
        ],
        Color::Indexed(idx) => xterm_256_rgba(idx),
    }
}

fn xterm_256_rgba(idx: u8) -> [f32; 4] {
    const ANSI: [[u8; 3]; 16] = [
        [24, 24, 28],
        [220, 68, 55],
        [40, 184, 98],
        [229, 174, 48],
        [68, 132, 246],
        [190, 96, 224],
        [52, 192, 212],
        [220, 224, 230],
        [98, 108, 122],
        [244, 102, 92],
        [86, 214, 134],
        [248, 204, 96],
        [108, 168, 255],
        [218, 132, 248],
        [94, 224, 240],
        [250, 250, 252],
    ];
    if idx < 16 {
        let [r, g, b] = ANSI[idx as usize];
        return [
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            1.0,
        ];
    }
    if idx >= 232 {
        let v = f32::from(8 + (idx - 232) * 10) / 255.0;
        return [v, v, v, 1.0];
    }
    let n = idx - 16;
    let r = (n / 36) * 51;
    let g = ((n % 36) / 6) * 51;
    let b = (n % 6) * 51;
    [
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        1.0,
    ]
}

fn rgba_arr(c: RgbaColor) -> [f32; 4] {
    [c.r as f32, c.g as f32, c.b as f32, c.a as f32]
}

fn rgba_clear(c: RgbaColor) -> objc2_metal::MTLClearColor {
    objc2_metal::MTLClearColor {
        red: c.r,
        green: c.g,
        blue: c.b,
        alpha: c.a,
    }
}

#[allow(clippy::too_many_arguments)]
fn push_quad(
    out: &mut Vec<TerminalVertex>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    fg: [f32; 4],
    bg: [f32; 4],
) {
    let tl = TerminalVertex {
        position: [x, y],
        texcoord: [u0, v0],
        fg_color: fg,
        bg_color: bg,
    };
    let tr = TerminalVertex {
        position: [x + w, y],
        texcoord: [u1, v0],
        fg_color: fg,
        bg_color: bg,
    };
    let bl = TerminalVertex {
        position: [x, y + h],
        texcoord: [u0, v1],
        fg_color: fg,
        bg_color: bg,
    };
    let br = TerminalVertex {
        position: [x + w, y + h],
        texcoord: [u1, v1],
        fg_color: fg,
        bg_color: bg,
    };
    out.extend_from_slice(&[tl, tr, br, tl, br, bl]);
}

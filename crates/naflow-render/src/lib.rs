//! # naflow-render
//!
//! Rendu GPU de la scène via `wgpu` : Vulkan (Android), Metal (iOS/macOS),
//! DX12 (Windows), OpenGL ES (vieux Android) et WebGPU.
//!
//! - **Un seul draw call instancié** par frame, quelle que soit la complexité de l'UI.
//! - Antialiasing analytique (SDF) : coins arrondis, bordures et ombres nets à toute densité.
//! - Glyphes rasterisés à la demande dans un atlas (masque R8 + couleur RGBA pour les emojis).
#![forbid(unsafe_code)]

mod offscreen;

pub use offscreen::Offscreen;

use bytemuck::{Pod, Zeroable};
use cosmic_text::{CacheKey, FontSystem, SwashCache, SwashContent};
use etagere::{size2, AtlasAllocator};
use naflow_core::geom::Color;
use naflow_core::scene::{Clip, ImageData, Primitive, Scene};
use std::collections::HashMap;

const ATLAS_SIZE: u32 = 2048;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
struct Instance {
    rect: [f32; 4],
    color: [f32; 4],
    border_color: [f32; 4],
    radii: [f32; 4],
    shape: [f32; 4],
    clip: [f32; 4],
    params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    viewport: [f32; 2],
    _pad: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
struct AtlasRect {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

#[derive(Clone, Copy, Debug)]
struct GlyphEntry {
    rect: AtlasRect,
    left: i32,
    top: i32,
    color: bool,
}

struct Atlas {
    texture: wgpu::Texture,
    alloc: AtlasAllocator,
    bpp: u32,
}

impl Atlas {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, bpp: u32, label: &str) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: ATLAS_SIZE, height: ATLAS_SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self { texture, alloc: AtlasAllocator::new(size2(ATLAS_SIZE as i32, ATLAS_SIZE as i32)), bpp }
    }

    /// Réserve une zone (avec 1 px de marge) et y copie les pixels.
    fn insert(&mut self, queue: &wgpu::Queue, w: u32, h: u32, data: &[u8]) -> Option<AtlasRect> {
        let a = self.alloc.allocate(size2(w as i32 + 2, h as i32 + 2))?;
        let r = AtlasRect { x: a.rectangle.min.x as u32 + 1, y: a.rectangle.min.y as u32 + 1, w, h };
        if w > 0 && h > 0 {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: r.x, y: r.y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * self.bpp), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
        Some(r)
    }

    fn clear(&mut self) {
        self.alloc.clear();
    }
}

/// Statistiques de la dernière frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    pub primitives: usize,
    pub draw_calls: usize,
    pub glyphs_rasterized: usize,
}

pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    globals: wgpu::Buffer,
    instances_buf: wgpu::Buffer,
    instance_cap: usize,
    mask: Atlas,
    color: Atlas,
    glyphs: HashMap<CacheKey, Option<GlyphEntry>>,
    images: HashMap<u32, AtlasRect>,
    swash: SwashCache,
    instances: Vec<Instance>,
    pub stats: FrameStats,
}

fn clip_arr(c: &Clip) -> ([f32; 4], f32) {
    ([c.rect.x, c.rect.y, c.rect.w, c.rect.h], c.radius)
}

impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("naflow-ubershader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("naflow-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("naflow-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let attrs = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
            4 => Float32x4, 5 => Float32x4, 6 => Float32x4
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("naflow-pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attrs,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("naflow-globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instance_cap = 1024;
        let instances_buf = Self::make_instance_buffer(device, instance_cap);
        let mask = Atlas::new(device, wgpu::TextureFormat::R8Unorm, 1, "naflow-mask-atlas");
        let color = Atlas::new(device, wgpu::TextureFormat::Rgba8Unorm, 4, "naflow-color-atlas");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("naflow-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mask_view = mask.texture.create_view(&Default::default());
        let color_view = color.texture.create_view(&Default::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("naflow-bg"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&mask_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&color_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });

        Self {
            pipeline,
            bind_group,
            globals,
            instances_buf,
            instance_cap,
            mask,
            color,
            glyphs: HashMap::new(),
            images: HashMap::new(),
            swash: SwashCache::new(),
            instances: Vec::new(),
            stats: FrameStats::default(),
        }
    }

    fn make_instance_buffer(device: &wgpu::Device, cap: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("naflow-instances"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Choisit le meilleur format pour une surface : non-sRGB de préférence, pour
    /// mélanger les couleurs exactement comme les navigateurs et les outils de design.
    pub fn pick_format(formats: &[wgpu::TextureFormat]) -> wgpu::TextureFormat {
        formats
            .iter()
            .copied()
            .find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm))
            .or_else(|| formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f))
            .unwrap_or(formats[0])
    }

    /// Convertit la scène en instances GPU et téléverse glyphes / images manquants.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        font_system: &mut FontSystem,
        images: &[ImageData],
    ) {
        self.stats = FrameStats::default();
        if !self.build_instances(queue, scene, font_system, images) {
            // Atlas plein : on le vide et on recommence (les glyphes visibles sont re-rasterisés).
            log::debug!("naflow: atlas plein, réinitialisation");
            self.mask.clear();
            self.color.clear();
            self.glyphs.clear();
            self.images.clear();
            self.build_instances(queue, scene, font_system, images);
        }
        if self.instances.len() > self.instance_cap {
            self.instance_cap = self.instances.len().next_power_of_two();
            self.instances_buf = Self::make_instance_buffer(device, self.instance_cap);
        }
        if !self.instances.is_empty() {
            queue.write_buffer(&self.instances_buf, 0, bytemuck::cast_slice(&self.instances));
        }
        let g = Globals { viewport: [scene.width.max(1) as f32, scene.height.max(1) as f32], _pad: [0.0; 2] };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));
        self.stats.primitives = self.instances.len();
        self.stats.draw_calls = if self.instances.is_empty() { 0 } else { 1 };
    }

    fn glyph(&mut self, queue: &wgpu::Queue, fs: &mut FontSystem, key: CacheKey) -> Result<Option<GlyphEntry>, ()> {
        if let Some(e) = self.glyphs.get(&key) {
            return Ok(*e);
        }
        let Some(img) = self.swash.get_image_uncached(fs, key) else {
            self.glyphs.insert(key, None);
            return Ok(None);
        };
        let (w, h) = (img.placement.width, img.placement.height);
        if w == 0 || h == 0 {
            self.glyphs.insert(key, None);
            return Ok(None);
        }
        let (rect, color) = match img.content {
            SwashContent::Mask => (self.mask.insert(queue, w, h, &img.data).ok_or(())?, false),
            SwashContent::Color => (self.color.insert(queue, w, h, &img.data).ok_or(())?, true),
            SwashContent::SubpixelMask => {
                // On réduit le sous-pixel en simple couverture (rendu identique partout).
                let data: Vec<u8> = img.data.chunks(4).map(|p| ((p[0] as u16 + p[1] as u16 + p[2] as u16) / 3) as u8).collect();
                (self.mask.insert(queue, w, h, &data).ok_or(())?, false)
            }
        };
        self.stats.glyphs_rasterized += 1;
        let e = GlyphEntry { rect, left: img.placement.left, top: img.placement.top, color };
        self.glyphs.insert(key, Some(e));
        Ok(Some(e))
    }

    fn build_instances(
        &mut self,
        queue: &wgpu::Queue,
        scene: &Scene,
        fs: &mut FontSystem,
        images: &[ImageData],
    ) -> bool {
        self.instances.clear();
        let inv = 1.0 / ATLAS_SIZE as f32;
        for p in &scene.primitives {
            match p {
                Primitive::Rect { rect, color, radii, border_width, border_color, clip } => {
                    let (c, cr) = clip_arr(clip);
                    self.instances.push(Instance {
                        rect: [rect.x, rect.y, rect.w, rect.h],
                        color: color.to_array(),
                        border_color: border_color.to_array(),
                        radii: radii.to_array(),
                        shape: [rect.x, rect.y, rect.w, rect.h],
                        clip: c,
                        params: [0.0, *border_width, 0.0, cr],
                    });
                }
                Primitive::Shadow { rect, radii, color, blur, clip } => {
                    let (c, cr) = clip_arr(clip);
                    let m = blur * 1.5 + 1.0;
                    self.instances.push(Instance {
                        rect: [rect.x - m, rect.y - m, rect.w + 2.0 * m, rect.h + 2.0 * m],
                        color: color.to_array(),
                        border_color: [0.0; 4],
                        radii: radii.to_array(),
                        shape: [rect.x, rect.y, rect.w, rect.h],
                        clip: c,
                        params: [1.0, 0.0, *blur, cr],
                    });
                }
                Primitive::Glyph { key, x, y, color, clip } => {
                    let e = match self.glyph(queue, fs, *key) {
                        Ok(Some(e)) => e,
                        Ok(None) => continue,
                        Err(()) => return false,
                    };
                    let (c, cr) = clip_arr(clip);
                    let gx = (*x + e.left) as f32;
                    let gy = (*y - e.top) as f32;
                    let r = e.rect;
                    let col = if e.color { Color::WHITE.with_alpha(color.a) } else { *color };
                    self.instances.push(Instance {
                        rect: [gx, gy, r.w as f32, r.h as f32],
                        color: col.to_array(),
                        border_color: [0.0; 4],
                        radii: [0.0; 4],
                        shape: [r.x as f32 * inv, r.y as f32 * inv, (r.x + r.w) as f32 * inv, (r.y + r.h) as f32 * inv],
                        clip: c,
                        params: [if e.color { 3.0 } else { 2.0 }, 0.0, 0.0, cr],
                    });
                }
                Primitive::Image { rect, image, radii, opacity, clip } => {
                    let entry = match self.images.get(&image.0) {
                        Some(e) => *e,
                        None => {
                            let Some(data) = images.get(image.0 as usize) else { continue };
                            match self.color.insert(queue, data.width, data.height, &data.rgba) {
                                Some(r) => {
                                    self.images.insert(image.0, r);
                                    r
                                }
                                None => return false,
                            }
                        }
                    };
                    let (c, cr) = clip_arr(clip);
                    let r = entry;
                    self.instances.push(Instance {
                        rect: [rect.x, rect.y, rect.w, rect.h],
                        color: Color::WHITE.with_alpha(*opacity).to_array(),
                        border_color: [0.0; 4],
                        radii: radii.to_array(),
                        shape: [
                            (r.x as f32 + 0.5) * inv,
                            (r.y as f32 + 0.5) * inv,
                            ((r.x + r.w) as f32 - 0.5) * inv,
                            ((r.y + r.h) as f32 - 0.5) * inv,
                        ],
                        clip: c,
                        params: [4.0, 0.0, 0.0, cr],
                    });
                }
            }
        }
        true
    }

    /// Encode le rendu de la scène préparée dans `view`.
    pub fn render(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, clear: Color) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("naflow-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: clear.r as f64,
                        g: clear.g as f64,
                        b: clear.b as f64,
                        a: clear.a as f64,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if self.instances.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instances_buf.slice(..));
        pass.draw(0..4, 0..self.instances.len() as u32);
    }
}

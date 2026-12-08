//! Rendu hors écran : même pipeline GPU que sur téléphone, mais vers une texture
//! relue en mémoire. Sert aux tests automatisés et aux captures d'écran.

use crate::Renderer;
use naflow_core::scene::{ImageData, Scene};

pub struct Offscreen {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub renderer: Renderer,
    pub adapter_info: wgpu::AdapterInfo,
    target: Option<(wgpu::Texture, u32, u32)>,
}

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Offscreen {
    /// Ouvre un GPU (matériel ou logiciel) sans fenêtre.
    pub fn new() -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster_block(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            ..Default::default()
        }))
        .map_err(|e| format!("aucun GPU disponible : {e}"))?;
        let adapter_info = adapter.get_info();
        let (device, queue) = pollster_block(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("naflow-offscreen"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| format!("création du device : {e}"))?;
        let renderer = Renderer::new(&device, FORMAT);
        Ok(Self { device, queue, renderer, adapter_info, target: None })
    }

    /// Rend la scène et renvoie les pixels RGBA8 (largeur × hauteur × 4).
    pub fn render(
        &mut self,
        scene: &Scene,
        font_system: &mut cosmic_text::FontSystem,
        images: &[ImageData],
    ) -> Vec<u8> {
        let (w, h) = (scene.width.max(1), scene.height.max(1));
        if self.target.as_ref().map(|(_, tw, th)| (*tw, *th) != (w, h)).unwrap_or(true) {
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("naflow-offscreen-target"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.target = Some((tex, w, h));
        }
        let (tex, _, _) = self.target.as_ref().unwrap();
        let view = tex.create_view(&Default::default());

        self.renderer.prepare(&self.device, &self.queue, scene, font_system, images);
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        self.renderer.render(&mut enc, &view, scene.clear);

        let padded = (w * 4).div_ceil(256) * 256;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("naflow-readback"),
            size: (padded * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);

        let slice = buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let data = slice.get_mapped_range().expect("lecture du rendu");
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for row in 0..h {
            let start = (row * padded) as usize;
            out.extend_from_slice(&data[start..start + (w * 4) as usize]);
        }
        drop(data);
        buf.unmap();
        out
    }
}

fn pollster_block<F: std::future::Future>(f: F) -> F::Output {
    // Petit exécuteur bloquant (évite une dépendance de plus).
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(p: *const ()) -> RawWaker {
        RawWaker::new(p, &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

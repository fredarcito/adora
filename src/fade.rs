//! Soft change of the lyrics, the background, photos and videos. Both texts are drawn once and the graphics card mixes them,
//! so the background keeps moving underneath and nothing runs when the slider is at zero.
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Instant;

/// The two choices of the operator.
#[derive(Clone, Copy)]
pub enum Kind {
    Text,
    /// Backgrounds, photos and videos.
    Media,
}
impl Kind {
    pub const BOTH: [Self; 2] = [Self::Text, Self::Media];
    /// Name of the saved setting.
    pub fn key(self) -> &'static str {
        ["text-fade", "media-fade"][self as usize]
    }
}
/// In milliseconds. Every scene that is sent carries them.
static CHOICE: [AtomicU16; 2] = [AtomicU16::new(0), AtomicU16::new(0)];
pub const MAX: u16 = 2000;
pub const USUAL: u16 = 300;
pub fn choose(kind: Kind, ms: u16) {
    CHOICE[kind as usize].store(ms.min(MAX), Ordering::Relaxed)
}
pub fn chosen(kind: Kind) -> u16 {
    CHOICE[kind as usize].load(Ordering::Relaxed)
}
/// Starts and ends gently.
fn eased(elapsed: f32, ms: u16) -> f32 {
    let t = (elapsed / ms.max(1) as f32).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    entry: &str,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::include_wgsl!("fade.wgsl"));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}
fn target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    size: (u32, u32),
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}
fn paint(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    view: &wgpu::TextureView,
    clear: wgpu::Color,
    draw: impl FnOnce(&mut wgpu::RenderPass),
) {
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        draw(&mut pass);
    }
    queue.submit([encoder.finish()]);
}

/// Soft change of the background, a photo or a video. Only one still picture of what
/// was there is kept, so two videos never run at the same time.
pub struct Dissolve {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    amount: wgpu::Buffer,
    format: wgpu::TextureFormat,
    size: (u32, u32),
    /// What leaves, and room for an interrupted change.
    views: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    /// Duration, and when it began. Without a beginning it waits for the new video.
    state: Option<(u16, Option<Instant>)>,
}
impl Dissolve {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            pipeline: pipeline(device, format, "leaving"),
            sampler: device.create_sampler(&Default::default()),
            amount: device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            format,
            size: (0, 0),
            views: vec![],
            state: None,
        }
    }
    pub fn stop(&mut self) {
        self.state = None;
    }
    pub fn running(&self) -> bool {
        self.state.is_some_and(|v| v.1.is_some())
    }
    pub fn elapsed(&self) -> Option<u64> {
        self.state?.1.map(|t| t.elapsed().as_millis() as u64)
    }
    /// Keep what is on screen now, even in the middle of another change.
    pub fn leave(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        ms: u16,
        clear: wgpu::Color,
        draw: impl FnOnce(&mut wgpu::RenderPass),
    ) {
        if self.size != size || self.views.is_empty() {
            self.size = size;
            self.state = None;
            self.views = (0..2)
                .map(|_| {
                    let view = target(device, self.format, size);
                    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: None,
                        layout: &self.pipeline.get_bind_group_layout(0),
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: self.amount.as_entire_binding(),
                            },
                        ],
                    });
                    (view, group)
                })
                .collect();
        }
        let old = self.advance(queue, false);
        paint(device, queue, &self.views[1].0, clear, |pass| {
            draw(pass);
            if old {
                self.draw(pass)
            }
        });
        self.views.swap(0, 1);
        self.state = Some((ms, None));
    }
    /// Prepare this moment. `ready` is false until the new video has its first picture.
    pub fn advance(&mut self, queue: &wgpu::Queue, ready: bool) -> bool {
        let Some((ms, start)) = &mut self.state else {
            return false;
        };
        if start.is_none() && ready {
            *start = Some(Instant::now());
        }
        let k = start.map_or(0., |t| eased(t.elapsed().as_secs_f32() * 1000., *ms));
        if k >= 1. {
            self.state = None;
            return false;
        }
        let mut data = [0; 16];
        data[..4].copy_from_slice(&(1. - k).to_ne_bytes());
        queue.write_buffer(&self.amount, 0, &data);
        true
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.views[0].1, &[]);
        pass.draw(0..3, 0..1);
    }
}

pub struct Fade {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    amount: wgpu::Buffer,
    format: wgpu::TextureFormat,
    size: (u32, u32),
    /// Previous text, new text and room for an interrupted mix.
    views: Vec<wgpu::TextureView>,
    group: Option<wgpu::BindGroup>,
    running: Option<(Instant, u16)>,
}
impl Fade {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let pipeline = pipeline(device, format, "mixed");
        Self {
            pipeline,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            amount: device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            format,
            size: (0, 0),
            views: vec![],
            group: None,
            running: None,
        }
    }
    pub fn running(&self) -> bool {
        self.running.is_some()
    }
    pub fn stop(&mut self) {
        self.running = None;
    }
    /// Milliseconds since it began.
    pub fn elapsed(&self) -> Option<u64> {
        self.running.map(|v| v.0.elapsed().as_millis() as u64)
    }
    /// Keep what is on screen now, even in the middle of another change.
    pub fn leave(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        draw: impl FnOnce(&mut wgpu::RenderPass),
    ) {
        if self.size != size || self.views.is_empty() {
            self.size = size;
            self.running = None;
            self.views = (0..3).map(|_| target(device, self.format, size)).collect();
        }
        if self.advance(queue) {
            paint(
                device,
                queue,
                &self.views[2],
                wgpu::Color::TRANSPARENT,
                |pass| self.draw(pass),
            );
            self.views.swap(0, 2);
        } else {
            paint(
                device,
                queue,
                &self.views[0],
                wgpu::Color::TRANSPARENT,
                draw,
            );
        }
    }
    /// Receive the new text and start.
    pub fn arrive(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ms: u16,
        draw: impl FnOnce(&mut wgpu::RenderPass),
    ) {
        paint(
            device,
            queue,
            &self.views[1],
            wgpu::Color::TRANSPARENT,
            draw,
        );
        let texture = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        self.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                texture(0, &self.views[0]),
                texture(1, &self.views[1]),
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.amount.as_entire_binding(),
                },
            ],
        }));
        self.running = Some((Instant::now(), ms));
    }
    /// Prepare the mix for this moment. False when the plain text must be drawn.
    pub fn advance(&mut self, queue: &wgpu::Queue) -> bool {
        let Some((start, ms)) = self.running else {
            return false;
        };
        let k = eased(start.elapsed().as_secs_f32() * 1000., ms);
        if k >= 1. {
            self.running = None;
            return false;
        }
        let mut data = [0; 16];
        data[..4].copy_from_slice(&k.to_ne_bytes());
        queue.write_buffer(&self.amount, 0, &data);
        true
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
#[cfg(test)]
mod tests {
    use super::eased;
    #[test]
    fn a_fade_starts_and_ends_gently() {
        assert_eq!(
            (eased(0., 300), eased(300., 300), eased(900., 300)),
            (0., 1., 1.)
        );
        assert_eq!(eased(150., 300), 0.5);
        assert!(eased(30., 300) < 0.05 && eased(270., 300) > 0.95);
        // Zero means no transition at all.
        assert_eq!(eased(1., 0), 1.);
    }
}

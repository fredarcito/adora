use crate::projector::Framing;
use std::path::{Path, PathBuf};
use wgpu::util::{DeviceExt, TextureDataOrder};

pub struct Picture {
    path: PathBuf,
    aspect: f32,
    scale: wgpu::Buffer,
    pub group: wgpu::BindGroup,
    /// Only for videos.
    pub planes: Option<crate::video::Planes>,
}

pub fn fit(surface: f32, image: f32, cover: bool) -> [f32; 2] {
    let x = surface / image;
    if cover {
        [x.min(1.), (1. / x).min(1.)]
    } else {
        [x.max(1.), (1. / x).max(1.)]
    }
}
impl Picture {
    pub fn load(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &wgpu::RenderPipeline,
        path: &Path,
    ) -> Option<Self> {
        let source = image::load_from_memory(&std::fs::read(path).ok()?).ok()?;
        let limit = device.limits().max_texture_dimension_2d.min(4096);
        let resized = if source.width() > limit || source.height() > limit {
            source.thumbnail(limit, limit)
        } else {
            source
        };
        let data = resized.into_rgba8();
        let (width, height) = data.dimensions();
        Self::rgba(device, queue, pipeline, path, width, height, &data)
    }
    pub fn rgba(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &wgpu::RenderPipeline,
        path: &Path,
        width: u32,
        height: u32,
        data: &[u8],
    ) -> Option<Self> {
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("Fondo"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            TextureDataOrder::LayerMajor,
            data,
        );
        Some(Self::over(device, pipeline, path, texture, None))
    }
    pub fn over(
        device: &wgpu::Device,
        pipeline: &wgpu::RenderPipeline,
        path: &Path,
        texture: wgpu::Texture,
        planes: Option<crate::video::Planes>,
    ) -> Self {
        let view = texture.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let scale = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: scale.as_entire_binding(),
                },
            ],
        });
        Self {
            group,
            scale,
            path: path.to_owned(),
            aspect: texture.width() as f32 / texture.height() as f32,
            planes,
        }
    }
    pub fn matches(&self, path: &Path) -> bool {
        self.path == path
    }
    pub fn set_view(&self, queue: &wgpu::Queue, aspect: f32, frame: Framing, dim: bool) {
        let [x, y] = match frame {
            Framing::Stretch => [1., 1.],
            _ => fit(aspect, self.aspect, frame == Framing::Fill),
        };
        let data = [x, y, if dim { 0.52 } else { 1. }, 0.].map(f32::to_ne_bytes);
        queue.write_buffer(&self.scale, 0, data.as_flattened());
    }
}
#[test]
fn ratios() {
    assert_eq!(fit(2., 1., false), [2., 1.]);
    assert_eq!(fit(2., 1., true), [1., 0.5]);
    assert_eq!(fit(1., 2., true), [0.5, 1.]);
}

impl Picture {
    pub fn overlay_view(&self, queue: &wgpu::Queue, aspect: f32, opacity: f32, shape: bool) {
        let [x, y] = if shape {
            [1., 1.]
        } else {
            fit(aspect, self.aspect, false)
        };
        let data = [x, y, 1., opacity].map(f32::to_ne_bytes);
        queue.write_buffer(&self.scale, 0, data.as_flattened());
    }
}

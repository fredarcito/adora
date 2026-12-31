//! Video frames travel as brightness plus half-size colour, less than half the bytes of
//! a full picture. The graphics card puts them together.
use crate::{picture::Picture, playback::Shape};
use std::path::Path;
use wgpu::*;

pub struct Converter {
    pipeline: RenderPipeline,
    sampler: Sampler,
}
/// The two halves of the current frame and where they are put together.
pub struct Planes {
    pub shape: Shape,
    luma: Texture,
    chroma: Texture,
    target: TextureView,
    group: BindGroup,
}
fn texture(device: &Device, (width, height): (u32, u32), format: TextureFormat) -> Texture {
    let drawn = if format == TextureFormat::Rgba8UnormSrgb {
        TextureUsages::RENDER_ATTACHMENT
    } else {
        TextureUsages::COPY_DST
    };
    device.create_texture(&TextureDescriptor {
        label: Some("Video"),
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING | drawn,
        view_formats: &[],
    })
}
impl Converter {
    pub fn new(device: &Device) -> Self {
        let module = device.create_shader_module(include_wgsl!("video.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Video"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(TextureFormat::Rgba8UnormSrgb.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        Self { pipeline, sampler }
    }
    pub fn open(
        &self,
        device: &Device,
        queue: &Queue,
        photo: &RenderPipeline,
        path: &Path,
        shape: Shape,
    ) -> Picture {
        let (w, h) = shape.size;
        let luma = texture(device, (w, h), TextureFormat::R8Unorm);
        let chroma = texture(device, (w / 2, h / 2), TextureFormat::Rg8Unorm);
        let whole = texture(device, (w, h), TextureFormat::Rgba8UnormSrgb);
        let hd = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 16,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let kind = [shape.hd as u8 as f32, 0., 0., 0.].map(f32::to_ne_bytes);
        queue.write_buffer(&hd, 0, kind.as_flattened());
        let view = |t: &Texture| t.create_view(&Default::default());
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&view(&luma)),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&view(&chroma)),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&self.sampler),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: hd.as_entire_binding(),
                },
            ],
        });
        let planes = Planes {
            shape,
            target: view(&whole),
            luma,
            chroma,
            group,
        };
        Picture::over(device, photo, path, whole, Some(planes))
    }
    /// Put the next frame in its place. Nothing else in the renderer changes.
    pub fn upload(&self, device: &Device, queue: &Queue, planes: &Planes, data: &[u8]) {
        let (w, h) = planes.shape.size;
        let (luma, chroma) = data.split_at((w * h) as usize);
        for (texture, bytes) in [(&planes.luma, luma), (&planes.chroma, chroma)] {
            queue.write_texture(
                texture.as_image_copy(),
                bytes,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w),
                    rows_per_image: None,
                },
                texture.size(),
            );
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &planes.target,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &planes.group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }
}

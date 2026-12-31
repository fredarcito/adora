// Downscaled copy of the same render pass, in the BGRA layout GPUI expects. The swapchain never
// needs COPY_SRC. Reuse resources and skip capture in benchmarks and tests.
use wgpu::{Buffer, Device, Texture, TextureFormat, TextureView};
pub struct Mirror {
    pub view: TextureView,
    texture: Texture,
    buffer: Buffer,
    pub width: u32,
    pub height: u32,
    bgra: bool,
}
impl Mirror {
    pub fn new(device: &Device, format: TextureFormat, width: u32, height: u32) -> Option<Self> {
        let bgra = match format {
            TextureFormat::Bgra8Unorm | TextureFormat::Bgra8UnormSrgb => true,
            TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb => false,
            _ => return None,
        };
        let height = ((height as f32 / width.max(1) as f32) * 320.)
            .round()
            .clamp(1., 640.) as u32;
        let width = 320;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Vista previa"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Lectura de vista previa"),
            size: (width * height * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Some(Self {
            texture,
            view,
            buffer,
            width,
            height,
            bgra,
        })
    }
    pub fn copy(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.width * 4),
                    rows_per_image: Some(self.height),
                },
            },
            self.texture.size(),
        )
    }
    pub fn map(&self) -> std::sync::mpsc::Receiver<bool> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |status| {
                let _ = tx.send(status.is_ok());
            });
        rx
    }
    pub fn pixels(&self, rx: std::sync::mpsc::Receiver<bool>) -> Option<image::RgbaImage> {
        if !rx.try_recv().unwrap_or(false) {
            self.buffer.unmap();
            return None;
        }
        let mut bytes = self.buffer.slice(..).get_mapped_range().to_vec();
        self.buffer.unmap();
        if !self.bgra {
            for pixel in bytes.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
        }
        image::RgbaImage::from_raw(self.width, self.height, bytes)
    }
}

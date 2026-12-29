use anyhow::{Result, anyhow};
use bytemuck::{Pod, Zeroable};

use crate::image_util::{ColorRGB, ImageRGB};
use crate::render::gpu::{
    copy_texture_to_staging, create_2d_texture, create_buffer, gpu_context, readback_buffers,
};

const COORD_BIAS: i32 = 64;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct BlackGooInstance {
    xy: u32,
    wh: u32,
}

impl BlackGooInstance {
    pub(super) fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        debug_assert!(width > 0 && height > 0);
        debug_assert!(left + COORD_BIAS >= 0 && top + COORD_BIAS >= 0);
        debug_assert!(width <= u16::MAX as i32 && height <= u16::MAX as i32);

        let x = (left + COORD_BIAS) as u16 as u32;
        let y = (top + COORD_BIAS) as u16 as u32;
        let w = width as u16 as u32;
        let h = height as u16 as u32;
        Self {
            xy: x | (y << 16),
            wh: w | (h << 16),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlackGooParams {
    canvas_w: u32,
    canvas_h: u32,
    blob_w: u32,
    blob_h: u32,
}

pub(super) struct BlackGooCoverage {
    pub(super) green: Vec<u8>,
    pub(super) red: Vec<u8>,
}

/// Rasterize the green and red blob coverage masks for one BlackGoo pass.
/// The returned vectors are compact `width * height` R8 rows: 0 means
/// background, non-zero means a blob covered that pixel.
pub(super) fn render_black_goo_coverage(
    blob: &ImageRGB,
    green: &[BlackGooInstance],
    red: &[BlackGooInstance],
    width: usize,
    height: usize,
) -> Result<BlackGooCoverage> {
    if width == 0 || height == 0 {
        return Ok(BlackGooCoverage {
            green: Vec::new(),
            red: Vec::new(),
        });
    }

    let blob_width = blob.width;
    let blob_height = blob.height;
    if blob_width == 0 || blob_height == 0 {
        return Err(anyhow!("blob asset is empty"));
    }

    let mut blob_data = Vec::with_capacity(blob_width * blob_height);
    for pixel in blob.pixels() {
        let value = match *pixel {
            ColorRGB::BLACK => 255u8,
            ColorRGB::WHITE => 0u8,
            _ => {
                return Err(anyhow!(
                    "blob asset must be strictly black/white for the GPU BlackGoo path"
                ));
            }
        };
        blob_data.push(value);
    }

    if green.is_empty() && red.is_empty() {
        return Ok(BlackGooCoverage {
            green: vec![0; width * height],
            red: vec![0; width * height],
        });
    }

    let context = gpu_context()?;
    let device = &context.device;
    let queue = &context.queue;

    let blob_texture = create_2d_texture(
        device,
        "BlackGoo blob mask",
        blob_width,
        blob_height,
        wgpu::TextureFormat::R8Unorm,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &blob_texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &blob_data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(blob_width as u32),
            rows_per_image: Some(blob_height as u32),
        },
        wgpu::Extent3d {
            width: blob_width as u32,
            height: blob_height as u32,
            depth_or_array_layers: 1,
        },
    );
    let blob_view = blob_texture.create_view(&wgpu::TextureViewDescriptor::default());

    let params = BlackGooParams {
        canvas_w: width as u32,
        canvas_h: height as u32,
        blob_w: blob_width as u32,
        blob_h: blob_height as u32,
    };
    let params_buffer = create_buffer(
        device,
        queue,
        "BlackGoo blob params",
        bytemuck::bytes_of(&params),
        std::mem::size_of::<BlackGooParams>() as u64,
        wgpu::BufferUsages::UNIFORM,
    );

    let green_buffer = create_buffer(
        device,
        queue,
        "BlackGoo green instances",
        bytemuck::cast_slice(green),
        (green.len() * std::mem::size_of::<BlackGooInstance>()) as u64,
        wgpu::BufferUsages::VERTEX,
    );
    let red_buffer = create_buffer(
        device,
        queue,
        "BlackGoo red instances",
        bytemuck::cast_slice(red),
        (red.len() * std::mem::size_of::<BlackGooInstance>()) as u64,
        wgpu::BufferUsages::VERTEX,
    );

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("BlackGoo blob bind group"),
        layout: &context.black_goo_bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&blob_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: params_buffer.as_entire_binding(),
            },
        ],
    });

    let green_texture = create_2d_texture(
        device,
        "BlackGoo green coverage",
        width,
        height,
        wgpu::TextureFormat::R8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let red_texture = create_2d_texture(
        device,
        "BlackGoo red coverage",
        width,
        height,
        wgpu::TextureFormat::R8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let green_view = green_texture.create_view(&wgpu::TextureViewDescriptor::default());
    let red_view = red_texture.create_view(&wgpu::TextureViewDescriptor::default());

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("BlackGoo blob encoder"),
    });

    render_coverage_pass(
        &mut encoder,
        &context.black_goo_pipeline,
        &bind_group,
        &green_buffer,
        green.len() as u32,
        &green_view,
        "BlackGoo green pass",
    );
    render_coverage_pass(
        &mut encoder,
        &context.black_goo_pipeline,
        &bind_group,
        &red_buffer,
        red.len() as u32,
        &red_view,
        "BlackGoo red pass",
    );

    let bytes_per_row = width.div_ceil(256) * 256;
    let staging_size = (bytes_per_row * height) as u64;
    let green_staging = create_buffer(
        device,
        queue,
        "BlackGoo green staging",
        &[],
        staging_size,
        wgpu::BufferUsages::MAP_READ,
    );
    let red_staging = create_buffer(
        device,
        queue,
        "BlackGoo red staging",
        &[],
        staging_size,
        wgpu::BufferUsages::MAP_READ,
    );

    copy_texture_to_staging(
        &mut encoder,
        &green_texture,
        &green_staging,
        width,
        height,
        bytes_per_row,
    );
    copy_texture_to_staging(
        &mut encoder,
        &red_texture,
        &red_staging,
        width,
        height,
        bytes_per_row,
    );
    queue.submit(Some(encoder.finish()));

    let readbacks = readback_buffers(device, &[&green_staging, &red_staging])?;
    let green = compact_coverage(&readbacks[0], width, height, bytes_per_row);
    let red = compact_coverage(&readbacks[1], width, height, bytes_per_row);
    Ok(BlackGooCoverage { green, red })
}

fn render_coverage_pass(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
    instances: &wgpu::Buffer,
    count: u32,
    target: &wgpu::TextureView,
    label: &str,
) {
    let color_attachment = Some(wgpu::RenderPassColorAttachment {
        view: target,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            store: wgpu::StoreOp::Store,
        },
    });
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[color_attachment],
        ..Default::default()
    });
    if count > 0 {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        // Triangle strip: two triangles from four vertices per instance.
        pass.draw(0..4, 0..count);
    }
}

fn compact_coverage(
    bytes: &[u8],
    width: usize,
    height: usize,
    bytes_per_row: usize,
) -> Vec<u8> {
    let mut compact = Vec::with_capacity(width * height);
    for y in 0..height {
        let start = y * bytes_per_row;
        compact.extend_from_slice(&bytes[start..start + width]);
    }
    compact
}

use anyhow::{Result, bail};
use bytemuck::{Pod, Zeroable};

use crate::geometry::{Vec2, TILE_SIZE};
use crate::image_util::{ColorRGB, Image8, ImageRGB};
use crate::render::gpu::{create_buffer, gpu_context, readback_buffers, GpuContext};
use crate::render::stages::structs::{LAYER_COUNT, LayerFrames, RENDER_COLS, RENDER_ROWS};

const LAYERS_PER_SUBMIT: usize = 4;

#[derive(Clone, Copy)]
enum QuadifyKind {
    Rgb,
    Gradient,
}

#[derive(Clone, Copy)]
enum QuadifyTarget {
    Layer(usize),
    GradientA(usize),
    GradientB(usize),
    Decal(usize),
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct QuadifyParams {
    width: u32,
    height: u32,
    bound_l: i32,
    bound_t: i32,
    bound_r: i32,
    bound_b: i32,
    a_x: f32,
    a_y: f32,
    k1_x: f32,
    k1_y: f32,
    k2: f32,
    k3: f32,
    k4_x: f32,
    k4_y: f32,
    k5_x: f32,
    k5_y: f32,
}

impl QuadifyParams {
    fn new(quad: [Vec2; 4], width: usize, height: usize) -> Self {
        let [a, b, c, d] = quad;
        let k1 = c - d + a - b;
        let k2 = -4.0 * k1.cross(d - a);
        let k3 = (a - d).cross(b - a);
        let k4 = b - a;
        let k5 = d - a;

        let min_x = a.x.min(b.x).min(c.x).min(d.x);
        let min_y = a.y.min(b.y).min(c.y).min(d.y);
        let max_x = a.x.max(b.x).max(c.x).max(d.x);
        let max_y = a.y.max(b.y).max(c.y).max(d.y);
        let bound_l = (min_x as i32).clamp(0, width as i32);
        let bound_t = (min_y as i32).clamp(0, height as i32);
        let bound_r = (max_x.ceil() as i32).clamp(0, width as i32);
        let bound_b = (max_y.ceil() as i32).clamp(0, height as i32);

        Self {
            width: width as u32,
            height: height as u32,
            bound_l,
            bound_t,
            bound_r,
            bound_b,
            a_x: a.x,
            a_y: a.y,
            k1_x: k1.x,
            k1_y: k1.y,
            k2,
            k3,
            k4_x: k4.x,
            k4_y: k4.y,
            k5_x: k5.x,
            k5_y: k5.y,
        }
    }
}

struct GpuQuadifyJob {
    target: QuadifyTarget,
    kind: QuadifyKind,
    staging: wgpu::Buffer,
    _source: wgpu::Buffer,
    _dest: wgpu::Buffer,
    _params: wgpu::Buffer,
    _bind_group: wgpu::BindGroup,
}

pub(crate) fn quadify_members(
    level: &crate::level::Level,
    camera_index: usize,
    layers: &mut LayerFrames,
) -> Result<()> {
    let width = RENDER_COLS * TILE_SIZE;
    let height = RENDER_ROWS * TILE_SIZE;
    let camera = &level.get_cameras()[camera_index];

    // With no corner offsets every layer's quad is the identity, so skip the
    // whole pass instead of scanning every layer just to do nothing.
    if camera.deformed_quad(width, height, 1.0).is_none() {
        return Ok(());
    }

    let pixels = width * height;
    if pixels % 4 != 0 {
        bail!("GPU quadify requires an image with a pixel count divisible by four");
    }

    let context = gpu_context()?;
    let device = &context.device;
    let queue = &context.queue;

    for batch_start in (0..LAYER_COUNT).step_by(LAYERS_PER_SUBMIT) {
        let batch_end = (batch_start + LAYERS_PER_SUBMIT).min(LAYER_COUNT);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Quadify encoder"),
        });
        let mut jobs = Vec::new();

        {
            let decals = layers.decals.as_ref();
            for layer_index in batch_start..batch_end {
                let fac = (layer_index as f64 - 5.0) * 1.5;
                let Some(quad) = camera.deformed_quad(width, height, fac) else {
                    continue;
                };
                let params = QuadifyParams::new(quad, width, height);

                let layer = &layers.layers[layer_index];
                if !layer.is_all(ColorRGB::WHITE) {
                    jobs.push(create_job(
                        &context,
                        &mut encoder,
                        QuadifyTarget::Layer(layer_index),
                        QuadifyKind::Rgb,
                        bytemuck::cast_slice(layer.pixels()),
                        params,
                    )?);
                }

                let gradient_a = &layers.gradient_a[layer_index];
                if !gradient_a.is_all(255) {
                    jobs.push(create_job(
                        &context,
                        &mut encoder,
                        QuadifyTarget::GradientA(layer_index),
                        QuadifyKind::Gradient,
                        gradient_a.pixels(),
                        params,
                    )?);
                }

                let gradient_b = &layers.gradient_b[layer_index];
                if !gradient_b.is_all(255) {
                    jobs.push(create_job(
                        &context,
                        &mut encoder,
                        QuadifyTarget::GradientB(layer_index),
                        QuadifyKind::Gradient,
                        gradient_b.pixels(),
                        params,
                    )?);
                }

                if let Some(decals) = decals {
                    let decal = &decals[layer_index];
                    if !decal.is_all(ColorRGB::WHITE) {
                        jobs.push(create_job(
                            &context,
                            &mut encoder,
                            QuadifyTarget::Decal(layer_index),
                            QuadifyKind::Rgb,
                            bytemuck::cast_slice(decal.pixels()),
                            params,
                        )?);
                    }
                }
            }
        }

        if jobs.is_empty() {
            continue;
        }

        queue.submit(Some(encoder.finish()));

        let staging: Vec<&wgpu::Buffer> = jobs.iter().map(|job| &job.staging).collect();
        let readbacks = readback_buffers(device, &staging)?;
        for (job, data) in jobs.iter().zip(readbacks) {
            apply_result(layers, job.target, job.kind, &data);
        }
    }

    Ok(())
}

fn create_job(
    context: &GpuContext,
    encoder: &mut wgpu::CommandEncoder,
    target: QuadifyTarget,
    kind: QuadifyKind,
    source: &[u8],
    params: QuadifyParams,
) -> Result<GpuQuadifyJob> {
    let device = &context.device;
    let queue = &context.queue;
    if source.len() % 4 != 0 {
        bail!("GPU quadify source byte length must be divisible by four");
    }
    let size = source.len() as u64;

    let source_buffer = create_buffer(
        device,
        queue,
        "Quadify source",
        source,
        size,
        wgpu::BufferUsages::STORAGE,
    );
    let dest_buffer = create_buffer(
        device,
        queue,
        "Quadify destination",
        &[],
        size,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    );
    let staging = create_buffer(
        device,
        queue,
        "Quadify staging",
        &[],
        size,
        wgpu::BufferUsages::MAP_READ,
    );
    let params_buffer = create_buffer(
        device,
        queue,
        "Quadify params",
        bytemuck::bytes_of(&params),
        std::mem::size_of::<QuadifyParams>() as u64,
        wgpu::BufferUsages::UNIFORM,
    );

    let (pipeline, layout) = match kind {
        QuadifyKind::Rgb => (
            &context.quadify_rgb_pipeline,
            &context.quadify_rgb_bind_group_layout,
        ),
        QuadifyKind::Gradient => (
            &context.quadify_gradient_pipeline,
            &context.quadify_gradient_bind_group_layout,
        ),
    };

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Quadify bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: source_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: dest_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: params_buffer.as_entire_binding(),
            },
        ],
    });

    let pixels = params.width * params.height;
    let threads = pixels.div_ceil(4);
    let workgroups = threads.div_ceil(64);
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Quadify pass"),
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.dispatch_workgroups(workgroups, 1, 1);
    }

    encoder.copy_buffer_to_buffer(&dest_buffer, 0, &staging, 0, size);

    Ok(GpuQuadifyJob {
        target,
        kind,
        staging,
        _source: source_buffer,
        _dest: dest_buffer,
        _params: params_buffer,
        _bind_group: bind_group,
    })
}

fn apply_result(
    layers: &mut LayerFrames,
    target: QuadifyTarget,
    kind: QuadifyKind,
    data: &[u8],
) {
    match (target, kind) {
        (QuadifyTarget::Layer(index), QuadifyKind::Rgb) => {
            apply_rgb(&mut layers.layers[index], data);
        }
        (QuadifyTarget::GradientA(index), QuadifyKind::Gradient) => {
            apply_gradient(&mut layers.gradient_a[index], data);
        }
        (QuadifyTarget::GradientB(index), QuadifyKind::Gradient) => {
            apply_gradient(&mut layers.gradient_b[index], data);
        }
        (QuadifyTarget::Decal(index), QuadifyKind::Rgb) => {
            if let Some(decals) = layers.decals.as_mut() {
                apply_rgb(&mut decals[index], data);
            }
        }
        _ => debug_assert!(false, "quadify result kind/target mismatch"),
    }
}

fn apply_rgb(image: &mut ImageRGB, data: &[u8]) {
    debug_assert_eq!(data.len(), image.width * image.height * 3);
    for (pixel, bytes) in image.pixels_mut().iter_mut().zip(data.chunks_exact(3)) {
        *pixel = ColorRGB::new(bytes[0], bytes[1], bytes[2]);
    }
}

fn apply_gradient(image: &mut Image8, data: &[u8]) {
    debug_assert_eq!(data.len(), image.width * image.height);
    image.pixels_mut().copy_from_slice(data);
}

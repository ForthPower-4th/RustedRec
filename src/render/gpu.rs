use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, mpsc};

use anyhow::{Result, anyhow};

pub(crate) struct GpuContext {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) light_stage_pipeline: wgpu::ComputePipeline,
    pub(crate) light_stage_bind_group_layout: wgpu::BindGroupLayout,
    pub(crate) black_goo_pipeline: wgpu::RenderPipeline,
    pub(crate) black_goo_bind_group_layout: wgpu::BindGroupLayout,
    pub(crate) quadify_rgb_pipeline: wgpu::ComputePipeline,
    pub(crate) quadify_rgb_bind_group_layout: wgpu::BindGroupLayout,
    pub(crate) quadify_gradient_pipeline: wgpu::ComputePipeline,
    pub(crate) quadify_gradient_bind_group_layout: wgpu::BindGroupLayout,
}

static GPU_CONTEXT: OnceLock<Result<GpuContext, String>> = OnceLock::new();
static GPU_PREWARM_STARTED: AtomicBool = AtomicBool::new(false);

/// Start GPU context initialization on a background thread.
pub(crate) fn prewarm_gpu_context() {
    if GPU_CONTEXT.get().is_some() || GPU_PREWARM_STARTED.swap(true, Ordering::Relaxed) {
        return;
    }

    let _ = std::thread::Builder::new()
        .name("gpu-prewarm".to_owned())
        .spawn(|| {
            let _ = gpu_context();
        });
}

/// Synchronously initialize the shared GPU context. Used by benchmarks so
/// timings do not include one-time device initialization.
pub(crate) fn warm_gpu_context() {
    let _ = gpu_context();
}

pub(crate) fn gpu_context() -> Result<&'static GpuContext> {
    let cached =
        GPU_CONTEXT.get_or_init(|| GpuContext::new().map_err(|error| format!("{error:#}")));
    cached.as_ref().map_err(|error| anyhow!("{error}"))
}

impl GpuContext {
    fn new() -> Result<Self> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .map_err(|error| anyhow!("failed to find a wgpu adapter: {error:?}"))?;

        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("rusted_rec GPU"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                ..Default::default()
            }))
            .map_err(|error| anyhow!("failed to create wgpu device: {error:?}"))?;

        let light_stage_shader = create_shader(
            &device,
            "LightStage shader",
            include_str!("stages/light_stage/light_stage.wgsl"),
        );
        let (light_stage_pipeline, light_stage_bind_group_layout) =
            create_compute_pipeline(&device, "LightStage pipeline", &light_stage_shader, "main");

        let (black_goo_pipeline, black_goo_bind_group_layout) =
            create_black_goo_pipeline(&device)?;

        let quadify_shader = create_shader(
            &device,
            "Quadify shader",
            include_str!("stages/light_stage/quadify.wgsl"),
        );
        let (quadify_rgb_pipeline, quadify_rgb_bind_group_layout) = create_compute_pipeline(
            &device,
            "Quadify RGB pipeline",
            &quadify_shader,
            "main_rgb",
        );
        let (quadify_gradient_pipeline, quadify_gradient_bind_group_layout) =
            create_compute_pipeline(
                &device,
                "Quadify gradient pipeline",
                &quadify_shader,
                "main_gradient",
            );

        Ok(Self {
            device,
            queue,
            light_stage_pipeline,
            light_stage_bind_group_layout,
            black_goo_pipeline,
            black_goo_bind_group_layout,
            quadify_rgb_pipeline,
            quadify_rgb_bind_group_layout,
            quadify_gradient_pipeline,
            quadify_gradient_bind_group_layout,
        })
    }
}

fn create_shader(
    device: &wgpu::Device,
    label: &str,
    source: &'static str,
) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

fn create_compute_pipeline(
    device: &wgpu::Device,
    label: &str,
    shader: &wgpu::ShaderModule,
    entry_point: &str,
) -> (wgpu::ComputePipeline, wgpu::BindGroupLayout) {
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: None,
        module: shader,
        entry_point: Some(entry_point),
        compilation_options: Default::default(),
        cache: None,
    });
    let layout = pipeline.get_bind_group_layout(0);
    (pipeline, layout)
}

fn create_black_goo_pipeline(
    device: &wgpu::Device,
) -> Result<(wgpu::RenderPipeline, wgpu::BindGroupLayout)> {
    let shader = create_shader(
        device,
        "BlackGoo blob shader",
        include_str!("stages/effect_stage/effects/black_goo/black_goo_mask.wgsl"),
    );
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("BlackGoo blob pipeline"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: 8,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32,
                        offset: 4,
                        shader_location: 1,
                    },
                ],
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
                format: wgpu::TextureFormat::R8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let layout = pipeline.get_bind_group_layout(0);
    Ok((pipeline, layout))
}

pub(crate) fn create_buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    data: &[u8],
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let size = size.max(wgpu::COPY_BUFFER_ALIGNMENT as u64);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    if !data.is_empty() {
        queue.write_buffer(&buffer, 0, data);
    }
    buffer
}

pub(crate) fn create_2d_texture(
    device: &wgpu::Device,
    label: &str,
    width: usize,
    height: usize,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

pub(crate) fn copy_texture_to_staging(
    encoder: &mut wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    staging: &wgpu::Buffer,
    width: usize,
    height: usize,
    bytes_per_row: usize,
) {
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row as u32),
                rows_per_image: Some(height as u32),
            },
        },
        wgpu::Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
    );
}

/// Map one or more staging buffers, wait once, and return their bytes.
pub(crate) fn readback_buffers(
    device: &wgpu::Device,
    buffers: &[&wgpu::Buffer],
) -> Result<Vec<Vec<u8>>> {
    let mut receivers = Vec::with_capacity(buffers.len());
    for buffer in buffers {
        let (sender, receiver) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        receivers.push(receiver);
    }

    if buffers.is_empty() {
        return Ok(Vec::new());
    }

    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| anyhow!("wgpu poll failed: {error:?}"))?;

    let mut results = Vec::with_capacity(buffers.len());
    for (buffer, receiver) in buffers.iter().zip(receivers) {
        receiver
            .recv()
            .map_err(|error| anyhow!("map callback dropped: {error}"))?
            .map_err(|error| anyhow!("map failed: {error:?}"))?;
        let slice = buffer.slice(..);
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| anyhow!("get_mapped_range failed: {error:?}"))?;
        results.push(mapped.to_vec());
        drop(mapped);
        buffer.unmap();
    }
    Ok(results)
}

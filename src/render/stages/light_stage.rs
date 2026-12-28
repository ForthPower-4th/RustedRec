//! Production GPU LightStage.
//!
//! The GPU finds the first visible layer and computes base-light, band
//! occlusion, BlackGoo occlusion and the final 5-tap shadow. CPU retains the
//! original layer images so the returned hit can be turned into the current
//! `ImageRGB` ray_image and `Image<Option<u8>>` hit_layers.
//!
//! The layer stack is camera-warped, so all light bands are evaluated in the
//! layer-canvas coordinate system.

use anyhow::{Result, anyhow};
use bytemuck::{Pod, Zeroable};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, mpsc};

use crate::geometry::{
    depth_rect, tile_center, FINAL_HEIGHT, FINAL_WIDTH, IVec2, TILE_SIZE, UVec2, Vec2,
};
use crate::image_util::{ColorRGB, Image, Image1, Image8, ImageRGB, LRect};
use crate::level::{GeoType, Level, LevelObject};
use crate::render::do_render::AssetStore;
use crate::render::image::{
    copy_gradient_quad, copy_pixels32_quad, copy_pixels32_transparent,
};
use crate::render::rng::Rng;
use crate::render::stages::finalize_stage::FinalizeStage;
use crate::render::stages::structs::{
    LAYER_COUNT, LOGICAL_LAYER_COUNT, LayerFrames, RENDER_COLS, RENDER_ROWS,
};

const LIGHT_CANVAS_MARGIN: i32 = 150;
const MAX_QUADIFY_WORKERS: usize = 16;

const LIGHTMAP_PACKED_BYTES: usize = 4;
const HIT_SHADOW_BITS_PER_PIXEL: u32 = 7;
const HIT_SHADOW_PIXELS_PER_WORD: usize = 4;
const HIT_BITS: u32 = 6;
const SHADOW_SHIFT: u32 = 6;

/// Layer stack plus per-camera metadata handed to the light stage.
pub struct LightStage {
    pub(in crate::render::stages) layerframes: LayerFrames,
    pub(in crate::render::stages) blackgoo_overlay: Option<ImageRGB>,
    pub(in crate::render::stages) camera_tile_pos: IVec2,
    pub(in crate::render::stages) camera_pixel_pos: UVec2,
    pub(in crate::render::stages) camera_index: usize,
}

/// Per-camera projection and light-query constants.
struct RayTraceContext {
    toward_light: Vec2,
    flatness: i32,
    half_width: i32,
    /// Final image coordinate to layer coordinate, indexed by [layer][x/y].
    layer_x: Vec<Vec<i32>>,
    layer_y: Vec<Vec<i32>>,
    lightmap_x0: i32,
    lightmap_y0: i32,
}

impl RayTraceContext {
    fn new(stage: &LightStage, level: &Level) -> Self {
        let toward_light = -Vec2::from_clockwise_degrees(level.light_angle.to_degrees());
        let flatness = level.light_distance as i32;
        let layer_count = stage.layerframes.layers.len();

        let (src_l, src_t, src_w, src_h) = stage.source_rect_for_final();
        let mut layer_x = Vec::with_capacity(layer_count);
        let mut layer_y = Vec::with_capacity(layer_count);
        for layer in 0..layer_count {
            let destination = depth_rect(layer as i32 - 5);
            let dest_w = (destination.r - destination.l) as f32;
            let dest_h = (destination.b - destination.t) as f32;
            let mut xs = Vec::with_capacity(FINAL_WIDTH);
            for x in 0..FINAL_WIDTH {
                let lx = src_l
                    + (x as f32 + 0.5 - destination.l as f32) * src_w / dest_w;
                xs.push(lx as i32);
            }
            let mut ys = Vec::with_capacity(FINAL_HEIGHT);
            for y in 0..FINAL_HEIGHT {
                let ly = src_t
                    + (y as f32 + 0.5 - destination.t as f32) * src_h / dest_h;
                ys.push(ly as i32);
            }
            layer_x.push(xs);
            layer_y.push(ys);
        }

        let lightmap_x0 =
            stage.camera_tile_pos.x * TILE_SIZE as i32 + LIGHT_CANVAS_MARGIN * 2;
        let lightmap_y0 =
            stage.camera_tile_pos.y * TILE_SIZE as i32 + LIGHT_CANVAS_MARGIN * 2;

        Self {
            toward_light,
            flatness,
            half_width: (flatness - 1).max(0),
            layer_x,
            layer_y,
            lightmap_x0,
            lightmap_y0,
        }
    }
}

impl LightStage {
    /// Source rectangle in layer coordinates for the 1400x800 final view.
    fn source_rect_for_final(&self) -> (f32, f32, f32, f32) {
        let camera_x =
            self.camera_pixel_pos.x as f32 + 15.0 * TILE_SIZE as f32;
        let camera_y =
            self.camera_pixel_pos.y as f32 + 10.0 * TILE_SIZE as f32;
        (
            camera_x - 50.0,
            camera_y - 50.0,
            FINAL_WIDTH as f32 + 100.0,
            FINAL_HEIGHT as f32 + 100.0,
        )
    }

    fn prepare_layers(&mut self, level: &Level, assets: &mut AssetStore) {
        let mut rng = Rng::new();
        rng.set_seed(level.tile_seed as u32);

        // C# `renderLightStart` copies the live `blackOutImg2` into layer0dc.
        // This copy feeds the final decal pass, and the raw overlay is also
        // read as a light blocker when building the layer mask.
        if let Some(overlay) = self.blackgoo_overlay.as_ref() {
            copy_pixels32_transparent(
                &mut self.layerframes.decals[0],
                overlay,
                LRect::from_size(overlay.width, overlay.height),
                LRect::from_size(overlay.width, overlay.height),
                Some(ColorRGB::WHITE),
            );
        }
        draw_hive_grass(level, self.camera_tile_pos, &mut rng, &mut self.layerframes, assets);
        quadify_members(level, self.camera_index, &mut self.layerframes);
    }

    /// Production entry point. Returns the `FinalizeStage` consumed by the
    /// existing finalizer.
    pub fn render_light(self, level: &Level, assets: &mut AssetStore) -> FinalizeStage {
        self.render_light_gpu(level, assets)
            .unwrap_or_else(|error| panic!("LightStage failed: {error:#}"))
    }

    fn render_light_gpu(mut self, level: &Level, assets: &mut AssetStore) -> Result<FinalizeStage> {
        self.prepare_layers(level, assets);

        let ctx = RayTraceContext::new(&self, level);
        let (projection_x, projection_y) = flatten_projection(&ctx);
        let layer_mask = build_layer_mask(&self);
        let lightmap = build_lightmap_crop(&self, &ctx, level);

        let params = GpuParams {
            final_width: FINAL_WIDTH as u32,
            final_height: FINAL_HEIGHT as u32,
            layer_width: self.layerframes.layers[0].width as u32,
            layer_height: self.layerframes.layers[0].height as u32,
            lightmap_width: lightmap.width,
            lightmap_height: lightmap.height,
            lightmap_offset_x: lightmap.offset_x,
            lightmap_offset_y: lightmap.offset_y,
            toward_light_x: ctx.toward_light.x,
            toward_light_y: ctx.toward_light.y,
            flatness: ctx.flatness,
            half_width: ctx.half_width,
            pad0: 0,
            pad1: 0,
            pad2: 0,
            pad3: 0,
        };

        let packed = dispatch_gpu(
            &layer_mask,
            &lightmap.words,
            &projection_x,
            &projection_y,
            &params,
        )?;

        let (ray_image, hit_layers, shadowed) =
            cpu_color_lookup(&self.layerframes, &ctx, &packed)?;

        Ok(FinalizeStage {
            layers: self.layerframes,
            ray_image,
            hit_layers,
            shadowed,
            camera_tile_pos: self.camera_tile_pos,
            camera_pixel_pos: self.camera_pixel_pos,
        })
    }
}

/// No-sunlight path. The visible layer is resolved on CPU; no GPU light query
/// is executed.
pub(crate) fn finalize_without_light(
    mut stage: LightStage,
    level: &Level,
    assets: &mut AssetStore,
) -> FinalizeStage {
    stage.prepare_layers(level, assets);
    let ctx = RayTraceContext::new(&stage, level);

    let mut ray_image = ImageRGB::filled(FINAL_WIDTH, FINAL_HEIGHT, ColorRGB::WHITE);
    let mut hit_layers = Image::filled(FINAL_WIDTH, FINAL_HEIGHT, None);
    let mut shadowed = Image1::new(FINAL_WIDTH, FINAL_HEIGHT, false);

    for y in 0..FINAL_HEIGHT {
        for x in 0..FINAL_WIDTH {
            for layer in 0..LAYER_COUNT {
                let layer_x = ctx.layer_x[layer][x];
                let layer_y = ctx.layer_y[layer][y];
                let Some(color) = stage.layerframes.layers[layer].get_pixel(layer_x, layer_y) else {
                    continue;
                };
                if color == ColorRGB::WHITE {
                    continue;
                }
                ray_image.set_pixel(x as i32, y as i32, color);
                hit_layers.set_pixel(x as i32, y as i32, Some(layer as u8));
                shadowed.set_pixel(x as i32, y as i32, true);
                break;
            }
        }
    }

    FinalizeStage {
        layers: stage.layerframes,
        ray_image,
        hit_layers,
        shadowed,
        camera_tile_pos: stage.camera_tile_pos,
        camera_pixel_pos: stage.camera_pixel_pos,
    }
}

struct GpuContext {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_group_layout: wgpu::BindGroupLayout,
}

static GPU_CONTEXT: OnceLock<Result<GpuContext, String>> = OnceLock::new();
static GPU_PREWARM_STARTED: AtomicBool = AtomicBool::new(false);

/// Start GPU context initialization on a background thread.
pub(crate) fn prewarm_gpu_context() {
    if GPU_CONTEXT.get().is_some()
        || GPU_PREWARM_STARTED.swap(true, Ordering::Relaxed)
    {
        return;
    }

    let _ = std::thread::Builder::new()
        .name("light-stage-prewarm".to_owned())
        .spawn(|| {
            let _ = gpu_context();
        });
}

/// Synchronously initialize the shared GPU context. Used by the light-stage
/// benchmark so timings do not include one-time device initialization.
pub(crate) fn warm_gpu_context() {
    let _ = gpu_context();
}

fn gpu_context() -> Result<&'static GpuContext> {
    let cached = GPU_CONTEXT.get_or_init(|| GpuContext::new().map_err(|error| format!("{error:#}")));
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

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("rusted_rec LightStage"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            ..Default::default()
        }))
        .map_err(|error| anyhow!("failed to create wgpu device: {error:?}"))?;

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("LightStage shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("light_stage.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("LightStage pipeline"),
            layout: None,
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let bind_group_layout = pipeline.get_bind_group_layout(0);

        Ok(Self {
            device,
            queue,
            pipeline,
            bind_group_layout,
        })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuParams {
    final_width: u32,
    final_height: u32,
    layer_width: u32,
    layer_height: u32,
    lightmap_width: u32,
    lightmap_height: u32,
    lightmap_offset_x: i32,
    lightmap_offset_y: i32,
    toward_light_x: f32,
    toward_light_y: f32,
    flatness: i32,
    half_width: i32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
    pad3: u32,
}

fn build_layer_mask(stage: &LightStage) -> Vec<u32> {
    let width = stage.layerframes.layers[0].width;
    let height = stage.layerframes.layers[0].height;
    let mut mask = vec![0u32; width * height];

    for (layer_index, image) in stage.layerframes.layers.iter().enumerate() {
        let bit = 1u32 << layer_index;
        for (index, color) in image.pixels().iter().enumerate() {
            if *color != ColorRGB::WHITE {
                mask[index] |= bit;
            }
        }
    }

    if let Some(overlay) = stage.blackgoo_overlay.as_ref() {
        for (index, color) in overlay.pixels().iter().enumerate() {
            if *color != ColorRGB::WHITE {
                mask[index] |= 1u32 << 30;
            }
        }
    }

    mask
}

fn flatten_projection(ctx: &RayTraceContext) -> (Vec<i32>, Vec<i32>) {
    let mut x = Vec::with_capacity(LAYER_COUNT * FINAL_WIDTH);
    let mut y = Vec::with_capacity(LAYER_COUNT * FINAL_HEIGHT);
    for layer_x in &ctx.layer_x {
        x.extend_from_slice(layer_x);
    }
    for layer_y in &ctx.layer_y {
        y.extend_from_slice(layer_y);
    }
    (x, y)
}

struct LightmapCrop {
    words: Vec<u32>,
    width: u32,
    height: u32,
    offset_x: i32,
    offset_y: i32,
}

fn build_lightmap_crop(
    stage: &LightStage,
    ctx: &RayTraceContext,
    level: &Level,
) -> LightmapCrop {
    let (src_l, src_t, src_w, src_h) = stage.source_rect_for_final();
    let flatness = ctx.flatness.max(0);
    let pad = 30 * flatness + 1;

    let crop_left = ctx.lightmap_x0 + src_l.round() as i32 - pad;
    let crop_top = ctx.lightmap_y0 + src_t.round() as i32 - pad;
    let crop_width = src_w.round() as i32 + 2 * pad;
    let crop_height = src_h.round() as i32 + 2 * pad;

    let full_width = level.lightmap.width() as i32;
    let full_height = level.lightmap.height() as i32;
    let full_pixels = level.lightmap.pixels();

    let mut bytes = vec![255u8; (crop_width * crop_height) as usize];
    for y in 0..crop_height {
        let full_y = crop_top + y;
        if full_y < 0 || full_y >= full_height {
            continue;
        }
        for x in 0..crop_width {
            let full_x = crop_left + x;
            if full_x < 0 || full_x >= full_width {
                continue;
            }
            bytes[(y * crop_width + x) as usize] =
                full_pixels[(full_y * full_width + full_x) as usize];
        }
    }

    let word_count = bytes.len().div_ceil(LIGHTMAP_PACKED_BYTES);
    let mut words = vec![0u32; word_count];
    for (index, byte) in bytes.iter().enumerate() {
        words[index / LIGHTMAP_PACKED_BYTES] |=
            (*byte as u32) << ((index % LIGHTMAP_PACKED_BYTES) * 8);
    }

    LightmapCrop {
        words,
        width: crop_width as u32,
        height: crop_height as u32,
        offset_x: ctx.lightmap_x0 - crop_left,
        offset_y: ctx.lightmap_y0 - crop_top,
    }
}

fn dispatch_gpu(
    layer_mask: &[u32],
    lightmap: &[u32],
    projection_x: &[i32],
    projection_y: &[i32],
    params: &GpuParams,
) -> Result<Vec<u32>> {
    let context = gpu_context()?;
    let device = &context.device;
    let queue = &context.queue;

    let total_pixels = FINAL_WIDTH * FINAL_HEIGHT;
    let output_words = total_pixels.div_ceil(HIT_SHADOW_PIXELS_PER_WORD);
    let output_bytes = (output_words * std::mem::size_of::<u32>()) as u64;

    let layer_mask_buffer = create_buffer(
        device,
        queue,
        "layer_mask",
        bytemuck::cast_slice(layer_mask),
        (layer_mask.len() * std::mem::size_of::<u32>()) as u64,
        wgpu::BufferUsages::STORAGE,
    );
    let lightmap_buffer = create_buffer(
        device,
        queue,
        "lightmap",
        bytemuck::cast_slice(lightmap),
        (lightmap.len() * std::mem::size_of::<u32>()) as u64,
        wgpu::BufferUsages::STORAGE,
    );
    let projection_x_buffer = create_buffer(
        device,
        queue,
        "projection_x",
        bytemuck::cast_slice(projection_x),
        (projection_x.len() * std::mem::size_of::<i32>()) as u64,
        wgpu::BufferUsages::STORAGE,
    );
    let projection_y_buffer = create_buffer(
        device,
        queue,
        "projection_y",
        bytemuck::cast_slice(projection_y),
        (projection_y.len() * std::mem::size_of::<i32>()) as u64,
        wgpu::BufferUsages::STORAGE,
    );
    let params_buffer = create_buffer(
        device,
        queue,
        "params",
        bytemuck::bytes_of(params),
        std::mem::size_of::<GpuParams>() as u64,
        wgpu::BufferUsages::UNIFORM,
    );
    let output_buffer = create_buffer(
        device,
        queue,
        "hit_shadow_output",
        &[],
        output_bytes,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    );
    let staging_buffer = create_buffer(
        device,
        queue,
        "hit_shadow_staging",
        &[],
        output_bytes,
        wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
    );

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("LightStage bind group"),
        layout: &context.bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: layer_mask_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: lightmap_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: projection_x_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: projection_y_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: output_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: params_buffer.as_entire_binding(),
            },
        ],
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("LightStage encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("LightStage pass"),
            ..Default::default()
        });
        pass.set_pipeline(&context.pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.dispatch_workgroups(output_words.div_ceil(64) as u32, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&output_buffer, 0, &staging_buffer, 0, output_bytes);
    queue.submit(Some(encoder.finish()));

    let slice = staging_buffer.slice(..);
    let (sender, receiver) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| anyhow!("wgpu poll failed: {error:?}"))?;
    receiver
        .recv()
        .map_err(|error| anyhow!("wgpu map callback dropped: {error}"))?
        .map_err(|error| anyhow!("wgpu map failed: {error:?}"))?;

    let mapped = slice
        .get_mapped_range()
        .map_err(|error| anyhow!("wgpu get_mapped_range failed: {error:?}"))?;
    let packed = mapped
        .chunks_exact(std::mem::size_of::<u32>())
        .map(|chunk| u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect();
    drop(mapped);
    staging_buffer.unmap();

    Ok(packed)
}

fn create_buffer(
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

fn cpu_color_lookup(
    layerframes: &LayerFrames,
    ctx: &RayTraceContext,
    packed: &[u32],
) -> Result<(ImageRGB, Image<Option<u8>>, Image1)> {
    let mut ray_image = ImageRGB::filled(FINAL_WIDTH, FINAL_HEIGHT, ColorRGB::WHITE);
    let mut hit_layers = Image::filled(FINAL_WIDTH, FINAL_HEIGHT, None);
    let mut shadowed = Image1::new(FINAL_WIDTH, FINAL_HEIGHT, false);

    let total_pixels = FINAL_WIDTH * FINAL_HEIGHT;
    for pixel_index in 0..total_pixels {
        let word = packed[pixel_index / HIT_SHADOW_PIXELS_PER_WORD];
        let shift = (pixel_index % HIT_SHADOW_PIXELS_PER_WORD) as u32 * HIT_SHADOW_BITS_PER_PIXEL;
        let value = (word >> shift) & ((1u32 << HIT_SHADOW_BITS_PER_PIXEL) - 1);
        let hit = (value & ((1u32 << HIT_BITS) - 1)) as usize;
        let shadow = (value >> SHADOW_SHIFT) != 0;

        if hit >= LAYER_COUNT {
            continue;
        }

        let x = pixel_index % FINAL_WIDTH;
        let y = pixel_index / FINAL_WIDTH;
        let layer_x = ctx.layer_x[hit][x];
        let layer_y = ctx.layer_y[hit][y];
        let Some(color) = layerframes.layers[hit].get_pixel(layer_x, layer_y) else {
            continue;
        };
        if color == ColorRGB::WHITE {
            continue;
        }

        ray_image.set_pixel(x as i32, y as i32, color);
        hit_layers.set_pixel(x as i32, y as i32, Some(hit as u8));
        shadowed.set_pixel(x as i32, y as i32, shadow);
    }

    Ok((ray_image, hit_layers, shadowed))
}

fn draw_hive_grass(
    level: &Level,
    camera_tile_pos: IVec2,
    rng: &mut Rng,
    layers: &mut LayerFrames,
    assets: &mut AssetStore,
) {
    let width = level.get_width();
    let height = level.get_height();
    for layer in 0..LOGICAL_LAYER_COUNT {
        for x in 0..width {
            for y in 0..height {
                let cell = level.get_level_cell(layer, x, y);
                if !cell.level_object.contains(LevelObject::HIVE) || cell.geo != GeoType::Air {
                    continue;
                }
                if level.cell_geo(IVec2::new(x as i32, y as i32 + 1), layer) != GeoType::Solid {
                    continue;
                }
                let render_q = x as i32 - camera_tile_pos.x;
                let render_c = y as i32 - camera_tile_pos.y;
                let middle = tile_center(IVec2::new(render_q, render_c));
                for tp in 1..=2 {
                    for _ in 0..6 {
                        let lr = layer * 10 + rng.random(9) as usize;
                        let pos_x = middle.x - 10.0 + rng.random(20) as f32;
                        let pos_y = middle.y;
                        let rnd5 = rng.random(5);
                        let rnd10 = rng.random(10);
                        let rnd14 = rng.random(14);
                        let nested = rng.random(rnd14);
                        let y_off = rnd5 - rnd10 - nested;
                        let (member, color) = if tp == 2 && layer == 0 {
                            ("hiveGrassGraf", None)
                        } else {
                            ("hiveGrassGraf2", Some(ColorRGB::RED))
                        };
                        let image = assets.load_member(member);
                        let dest = LRect {
                            l: pos_x as i32 - 2,
                            t: pos_y as i32 + y_off,
                            r: pos_x as i32 + 3,
                            b: pos_y as i32 + 10,
                        };
                        copy_pixels32_transparent(
                            &mut layers.layers[lr],
                            image.as_ref(),
                            dest,
                            LRect {
                                l: 0,
                                t: 0,
                                r: 5,
                                b: 29,
                            },
                            color,
                        );
                    }
                }
            }
        }
    }
}

fn quadify_members(level: &Level, camera_index: usize, layers: &mut LayerFrames) {
    let camera = &level.get_cameras()[camera_index];
    let width = RENDER_COLS * TILE_SIZE;
    let height = RENDER_ROWS * TILE_SIZE;
    // With no corner offsets every layer's quad is the identity, so skip the
    // whole pass instead of scanning every layer just to do nothing.
    if camera.deformed_quad(width, height, 1.0).is_none() {
        return;
    }
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(MAX_QUADIFY_WORKERS)
        .min(LAYER_COUNT);
    let chunk_size = LAYER_COUNT.div_ceil(workers).max(1);
    let LayerFrames {
        layers,
        gradient_a,
        gradient_b,
        decals,
        any_decals,
        ..
    } = layers;
    let warp_decals = *any_decals;
    // The depth layers, their two gradient channels, and the decal layers are
    // independent. Process chunks of them in parallel; each worker keeps its
    // own scratch image for the in-place warp's source.
    std::thread::scope(|scope| {
        let layer_chunks = layers.chunks_mut(chunk_size);
        let gradient_a_chunks = gradient_a.chunks_mut(chunk_size);
        let gradient_b_chunks = gradient_b.chunks_mut(chunk_size);
        let decal_chunks = decals.chunks_mut(chunk_size);
        for (chunk_index, (((layer_chunk, gradient_a_chunk), gradient_b_chunk), decal_chunk)) in
            layer_chunks
                .zip(gradient_a_chunks)
                .zip(gradient_b_chunks)
                .zip(decal_chunks)
                .enumerate()
        {
            let start = chunk_index * chunk_size;
            scope.spawn(move || {
                let mut scratch_rgb = ImageRGB::filled(width, height, ColorRGB::WHITE);
                let mut scratch_gradient = Image8::filled(width, height, 255);
                for (offset, image) in layer_chunk.iter_mut().enumerate() {
                    let layer_index = start + offset;
                    let fac = (layer_index as f64 - 5.0) * 1.5;
                    quadify_image(image, camera, fac, &mut scratch_rgb);
                    quadify_gradient(
                        &mut gradient_a_chunk[offset],
                        camera,
                        fac,
                        &mut scratch_gradient,
                    );
                    quadify_gradient(
                        &mut gradient_b_chunk[offset],
                        camera,
                        fac,
                        &mut scratch_gradient,
                    );
                    if warp_decals {
                        quadify_image(&mut decal_chunk[offset], camera, fac, &mut scratch_rgb);
                    }
                }
            });
        }
    });
}

fn quadify_image(
    image: &mut ImageRGB,
    camera: &crate::level::Camera,
    fac: f64,
    scratch: &mut ImageRGB,
) {
    // A warp of an empty layer would only rewrite white pixels that are
    // already white, so skip the whole pass.
    if image.is_all(ColorRGB::WHITE) {
        return;
    }
    let Some(quad) = camera.deformed_quad(image.width, image.height, fac) else {
        return;
    };
    scratch.copy_rect_from(0, 0, image, 0, 0, image.width, image.height);
    let source_rect = LRect::from_size(image.width, image.height);
    copy_pixels32_quad(image, scratch, quad, source_rect, None);
}

fn quadify_gradient(
    image: &mut Image8,
    camera: &crate::level::Camera,
    fac: f64,
    scratch: &mut Image8,
) {
    if image.is_all(255) {
        return;
    }
    let Some(quad) = camera.deformed_quad(image.width, image.height, fac) else {
        return;
    };
    scratch.copy_rect_from(0, 0, image, 0, 0, image.width, image.height);
    let source_rect = LRect::from_size(image.width, image.height);
    copy_gradient_quad(image, scratch, quad, source_rect);
}

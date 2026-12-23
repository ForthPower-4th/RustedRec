use anyhow::{Result, bail};

use crate::database::effects_database::PlantColor;
use crate::image_util::{ColorRGB, Image8, ImageRGB, LRect, blend_channel, quantize_555};
use crate::level::{GeoType, Level};
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::{EffectContext, EffectTile};
use crate::geometry::tile_center;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, Vec2, rotate_to_quad};

pub(in crate::render::stages::effect_stage) fn apply_rubble(
    context: &mut EffectContext<'_>,
    tile: EffectTile,
) -> Result<()> {
    apply_standard_plant(context, tile, "Rubble")
}

pub(in crate::render::stages::effect_stage) fn apply_seed_pods(
    context: &mut EffectContext<'_>,
    tile: EffectTile,
) -> Result<()> {
    apply_standard_plant(context, tile, "Seed Pods")
}

pub(in crate::render::stages::effect_stage) fn apply_dandelions(
    context: &mut EffectContext<'_>,
    tile: EffectTile,
) -> Result<()> {
    apply_standard_plant(context, tile, "Dandelions")
}

fn apply_standard_plant(
    context: &mut EffectContext<'_>,
    tile: EffectTile,
    name: &str,
) -> Result<()> {
    let view_tile = context.view_tile(tile);
    let world_tile = tile.world_tile;
    let level_on_render = context.level_on_render;
    let frames = &mut *context.frames;
    let rng = &mut *context.rng;
    let level = context.level;
    let solid_matrix = context.solid_matrix;
    let effect = context.effect;

    let layer_mode = effect
        .layer
        .unwrap_or(crate::database::effects_database::EffectLayerMode::All);
    let plant_color = effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let amount = match name {
        "Rubble" => 11.0,
        "Seed Pods" => rng.random(5) as f32,
        "Dandelions" => rng.random(10) as f32,
        _ => bail!("unsupported standard plant effect: {name}"),
    };
    let count = (tile.strength * 0.01 * amount).floor() as i32;

    for layer in layer_mode.layer_indices() {
        if solid_matrix.solid_at(world_tile, *layer)
            || !solid_matrix.solid_at(world_tile + IVec2::new(0, 1), *layer)
        {
            continue;
        }
        for _ in 0..count {
            let point = give_ground_pos(level, view_tile, world_tile, *layer, rng);
            let depth = (rng.random(9) + (*layer as i32) * 10) as usize;

            match name {
                "Rubble" => {
                    let l = point.x.round() as i32 - 3 - rng.random(3);
                    let t = point.y.round() as i32 - 3 - rng.random(3);
                    let r = point.x.round() as i32 + 3 + rng.random(3);
                    let b = point.y.round() as i32 + 3 + rng.random(3);
                    let rect = LRect { l, t, r, b };
                    let quad = rotate_to_quad(
                        rect.l as f32,
                        rect.t as f32,
                        rect.r as f32,
                        rect.b as f32,
                        rng.random(360) as f32,
                    );
                    let variant = rng.random(4);
                    let source = level_on_render
                        .load_asset(&format!("rubbleGraf{variant}"))
                        .ok_or_else(|| anyhow::anyhow!("rubbleGraf{variant} asset missing"))?;
                    let full = LRect {
                        l: 0,
                        t: 0,
                        r: source.width as i32,
                        b: source.height as i32,
                    };
                    for rep in 1..=4 {
                        let target_depth = depth + (rep - 1);
                        if target_depth > 29 {
                            break;
                        }
                        frames.paint_layer_quad(
                            target_depth,
                            source.as_ref(),
                            quad,
                            full,
                            Some(ColorRGB::new(0, 255, 0)),
                        );
                    }
                }
                "Seed Pods" => {
                    let frame = rng.random(7);
                    let rect = LRect::from_point_offset(point, -10, -77, 10, 3);
                    let flip = rng.random(2) == 2;
                    let source_rect = LRect {
                        l: (frame - 1) * 20 + 1,
                        t: 0,
                        r: frame * 20 + 1,
                        b: 80,
                    };
                    let quad = flip.then(|| rect.vert_flip_quad());
                    let source = level_on_render
                        .load_asset("SeedPodsGraf")
                        .ok_or_else(|| anyhow::anyhow!("SeedPodsGraf asset missing"))?;
                    if let Some(quad) = quad {
                        frames.paint_layer_quad(
                            depth,
                            source.as_ref(),
                            quad,
                            source_rect,
                            Some(color),
                        );
                        if gradient_layer < 2 {
                            let gradient = level_on_render
                                .load_asset("SeedPodsGrad")
                                .ok_or_else(|| anyhow::anyhow!("SeedPodsGrad asset missing"))?;
                            frames.paint_effect_color_quad(
                                gradient_layer == 0,
                                depth,
                                gradient.as_ref(),
                                quad,
                                source_rect,
                                0.5,
                                1.0,
                            );
                        }
                    } else {
                        frames.paint_layer(depth, source.as_ref(), source_rect, rect, Some(color));
                        if gradient_layer < 2 {
                            let gradient = level_on_render
                                .load_asset("SeedPodsGrad")
                                .ok_or_else(|| anyhow::anyhow!("SeedPodsGrad asset missing"))?;
                            copy_gradient_asset_rect(
                                frames,
                                gradient_layer,
                                depth,
                                gradient.as_ref(),
                                source_rect,
                                rect,
                                0.5,
                            );
                        }
                    }
                }
                "Dandelions" => {
                    let frame = rng.random(15);
                    let rect = LRect::from_point_offset(point, -6, -28, 6, 0);
                    let flip = rng.random(2) == 2;
                    let source_rect = LRect {
                        l: (frame - 1) * 12 + 1,
                        t: 0,
                        r: frame * 12 + 1,
                        b: 28,
                    };
                    let quad = flip.then(|| rect.vert_flip_quad());
                    let source = level_on_render
                        .load_asset("dandelionsGraf")
                        .ok_or_else(|| anyhow::anyhow!("dandelionsGraf asset missing"))?;
                    if let Some(quad) = quad {
                        frames.paint_layer_quad(
                            depth,
                            source.as_ref(),
                            quad,
                            source_rect,
                            Some(color),
                        );
                        if gradient_layer < 2 {
                            let gradient = level_on_render
                                .load_asset("dandelionsGrad")
                                .ok_or_else(|| anyhow::anyhow!("dandelionsGrad asset missing"))?;
                            frames.paint_effect_color_quad(
                                gradient_layer == 0,
                                depth,
                                gradient.as_ref(),
                                quad,
                                source_rect,
                                0.5,
                                1.0,
                            );
                        }
                    } else {
                        frames.paint_layer(depth, source.as_ref(), source_rect, rect, Some(color));
                        if gradient_layer < 2 {
                            let gradient = level_on_render
                                .load_asset("dandelionsGrad")
                                .ok_or_else(|| anyhow::anyhow!("dandelionsGrad asset missing"))?;
                            copy_gradient_asset_rect(
                                frames,
                                gradient_layer,
                                depth,
                                gradient.as_ref(),
                                source_rect,
                                rect,
                                0.5,
                            );
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
    }
    Ok(())
}

fn give_ground_pos(
    level: &Level,
    view_tile: IVec2,
    world_tile: IVec2,
    layer: usize,
    rng: &mut Rng,
) -> Vec2 {
    let middle = tile_center(view_tile);
    let mut point = middle + Vec2::new(-11.0 + rng.random(21) as f32, 10.0);
    let geo = level.cell_geo(world_tile, layer);
    if geo == GeoType::SlopeLeftUp {
        point.y -= (point.x - middle.x) - 5.0;
    } else if geo == GeoType::SlopeRightUp {
        point.y -= (middle.x - point.x) - 5.0;
    }
    point
}

fn gradient_rect_with_blend(
    target: &mut Image8,
    source: &ImageRGB,
    source_rect: LRect,
    dest_rect: LRect,
    white_blend: f32,
) {
    let sw = source_rect.r - source_rect.l;
    let sh = source_rect.b - source_rect.t;
    let dw = dest_rect.r - dest_rect.l;
    let dh = dest_rect.b - dest_rect.t;
    if sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0 {
        return;
    }
    for y in dest_rect.t.max(0)..dest_rect.b.min(target.height as i32) {
        let sy = source_rect.t
            + (((y - dest_rect.t) as f32 + 0.5) * sh as f32 / dh as f32).floor() as i32;
        if sy < 0 || sy >= source.height as i32 {
            continue;
        }
        for x in dest_rect.l.max(0)..dest_rect.r.min(target.width as i32) {
            let sx = source_rect.l
                + (((x - dest_rect.l) as f32 + 0.5) * sw as f32 / dw as f32).floor() as i32;
            if sx < 0 || sx >= source.width as i32 {
                continue;
            }
            let source_value = source.data[sy as usize * source.width + sx as usize].r as i32;
            let mut value = source_value;
            if white_blend < 1.0 {
                value = blend_channel(255, source_value, white_blend);
            }
            let index = y as usize * target.width + x as usize;
            let existing = target.data[index] as i32;
            target.data[index] = quantize_555(value.min(existing).clamp(0, 255) as u8);
        }
    }
}

/// Copy an RGB mask/graphic into a gradient layer using C#'s `ink:39`
/// (darkest) behavior. `color_layer` is 0 for A, 1 for B, and 2 for "C"
/// (no gradient).
fn copy_gradient_asset_rect(
    frames: &mut LayerFrames,
    color_layer: usize,
    depth: usize,
    source: &ImageRGB,
    source_rect: LRect,
    dest_rect: LRect,
    zbleed: f32,
) {
    if color_layer >= 2 {
        return;
    }
    let target = if color_layer == 0 {
        &mut frames.gradient_a[depth.min(29)]
    } else {
        &mut frames.gradient_b[depth.min(29)]
    };
    gradient_rect_with_blend(target, source, source_rect, dest_rect, 1.0);
    if zbleed > 0.0 {
        for offset in [-1i32, 1] {
            let neighbor = (depth as i32 + offset).clamp(0, 29) as usize;
            let target = if color_layer == 0 {
                &mut frames.gradient_a[neighbor]
            } else {
                &mut frames.gradient_b[neighbor]
            };
            gradient_rect_with_blend(target, source, source_rect, dest_rect, zbleed.min(1.0));
        }
    }
}

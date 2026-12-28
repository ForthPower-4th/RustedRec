use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{IVec2, Vec2, tile_center};
use crate::image_util::LRect;
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::copy_root_gradient_asset_rect;

pub(in crate::render::stages::effect_stage) fn render_colored_fungi_flowers(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    if plant_color == PlantColor::Dead {
        return super::fungi_flowers::render_fungi_flowers(context, params);
    }
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let mut remaining: Vec<u8> = (2..=5).collect();
    let mut frame_order = Vec::with_capacity(4);
    while !remaining.is_empty() {
        let index = (context.rng.random(remaining.len() as i32) - 1) as usize;
        frame_order.push(remaining.remove(index));
    }
    let mut list_pos = 0usize;
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::First);

    for_each_effect_tile(context, |tile_context, world_tile, _strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let layer = match layer_mode {
            EffectLayerMode::All => (rng.random(3) - 1) as usize,
            EffectLayerMode::First => 0,
            EffectLayerMode::Second => 1,
            EffectLayerMode::Third => 2,
            EffectLayerMode::FirstAndSecond => (rng.random(2) - 1) as usize,
            EffectLayerMode::SecondAndThird => rng.random(2) as usize,
        };
        let depth = layer * 10 + (rng.random(9) - 1) as usize;
        let current_frame = frame_order
            .get(list_pos)
            .copied()
            .ok_or_else(|| anyhow::anyhow!("colored fungi frame order exhausted"))?;

        let mut frame = 0u8;
        let mut flip = false;
        let mut point = Vec2::ZERO;
        if level.cell_geo(world_tile, layer) == GeoType::Air {
            if solid_matrix.solid_at(world_tile + IVec2::new(0, 1), layer) {
                frame = current_frame;
                flip = rng.random(2) == 2;
                let mut closest_edge: i32 = 1000;
                for offset in -5..=5 {
                    if !solid_matrix.solid_at(world_tile + IVec2::new(offset, 1), layer)
                        && offset.abs() <= closest_edge.abs()
                    {
                        flip = offset > 0;
                        closest_edge = offset;
                        if offset == 0 {
                            flip = rng.random(2) == 2;
                        }
                    }
                }
                point = tile_center(view_tile)
                    + Vec2::new(-10.0 + rng.random(20) as f32, 10.0);
            } else if solid_matrix.solid_at(world_tile + IVec2::new(1, 0), layer) {
                frame = 1;
                flip = false;
                point = tile_center(view_tile) + Vec2::new(10.0, -rng.random(10) as f32);
            } else if solid_matrix.solid_at(world_tile + IVec2::new(-1, 0), layer) {
                frame = 1;
                flip = true;
                point = tile_center(world_tile) + Vec2::new(-10.0, -rng.random(10) as f32);
            }
        }

        if frame != 0 {
            let rect = LRect::from_point_offset(point, -80, -80, 80, 80);
            let source_rect = LRect {
                l: (frame as i32 - 1) * 160 + 1,
                t: 0,
                r: frame as i32 * 160 + 1,
                b: 160,
            };
            let source = tile_context
                .level_on_render
                .load_member("fungiFlowersGraf2")
                .ok_or_else(|| anyhow::anyhow!("fungiFlowersGraf2 asset missing"))?;
            if flip {
                frames.paint_layer_quad(
                    depth,
                    source.as_ref(),
                    rect.vert_flip_quad(),
                    source_rect,
                    Some(color),
                );
            } else {
                frames.paint_layer(depth, source.as_ref(), source_rect, rect, Some(color));
            }
            let gradient = tile_context
                .level_on_render
                .load_member("fungiFlowersGrad")
                .ok_or_else(|| anyhow::anyhow!("fungiFlowersGrad asset missing"))?;
            if flip {
                frames.paint_root_effect_color_quad(
                    gradient_layer == 0,
                    depth,
                    gradient.as_ref(),
                    rect.vert_flip_quad(),
                    source_rect,
                    0.5,
                    1.0,
                );
            } else {
                copy_root_gradient_asset_rect(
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

        list_pos += 1;
        if list_pos >= frame_order.len() {
            let mut remaining: Vec<u8> = (2..=5).collect();
            let mut order = Vec::with_capacity(4);
            while !remaining.is_empty() {
                let index = (rng.random(remaining.len() as i32) - 1) as usize;
                order.push(remaining.remove(index));
            }
            frame_order = order;
            list_pos = 0;
        }
        Ok(())
    })
}

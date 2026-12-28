use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{Vec2, tile_center};
use crate::image_util::{ColorRGB, LRect};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_assorted_trash(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let mut remaining: Vec<u8> = (1..=48).collect();
    let mut frame_order = Vec::with_capacity(48);
    while !remaining.is_empty() {
        let index = (context.rng.random(remaining.len() as i32) - 1) as usize;
        frame_order.push(remaining.remove(index));
    }
    let mut list_pos = 0usize;
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let effect_color = match params {
        EffectParams::EffectColor(color) => color,
        _ => PlantColor::Dead,
    };
    let color = effect_color.rgb();
    let gradient_layer = effect_color.gradient_layer();

    for_each_effect_tile(context, |tile_context, world_tile, _strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let level = tile_context.level_on_render.level;
        let layer = match layer_mode {
            EffectLayerMode::All => (rng.random(3) - 1) as usize,
            EffectLayerMode::First => 0,
            EffectLayerMode::Second => 1,
            EffectLayerMode::Third => 2,
            EffectLayerMode::FirstAndSecond => (rng.random(2) - 1) as usize,
            EffectLayerMode::SecondAndThird => rng.random(2) as usize,
        };
        let depth = layer * 10 + (rng.random(9) - 1) as usize;
        let frame = frame_order
            .get(list_pos)
            .copied()
            .ok_or_else(|| anyhow::anyhow!("assorted trash frame order exhausted"))?;

        if level.cell_geo(world_tile, layer) == GeoType::Air {
            for _ in 0..3 {
                let _flip = rng.random(2) == 2;
                let point = tile_center(view_tile) + Vec2::new(-10.0 + rng.random(20) as f32, 10.0);
                let rect = LRect::from_point_offset(point, -25, -25, 25, 25);
                let quad = rect.rotated_quad(rng.random(360) as f32);
                let source_rect = LRect {
                    l: (frame as i32 - 1) * 50 + 1,
                    t: 0,
                    r: frame as i32 * 50 + 1,
                    b: 50,
                };
                let source = tile_context
                    .level_on_render
                    .load_member("assortedTrash")
                    .ok_or_else(|| anyhow::anyhow!("assortedTrash asset missing"))?;

                if gradient_layer >= 2 {
                    let random_color = match rng.random(3) {
                        1 => ColorRGB::new(255, 0, 0),
                        2 => ColorRGB::new(0, 255, 0),
                        _ => ColorRGB::new(0, 0, 255),
                    };
                    frames.paint_layer_quad(
                        depth,
                        source.as_ref(),
                        quad,
                        source_rect,
                        Some(random_color),
                    );
                } else {
                    frames.paint_layer_quad(depth, source.as_ref(), quad, source_rect, Some(color));
                    frames.paint_gradient_quad(
                        gradient_layer == 0,
                        depth,
                        source.as_ref(),
                        quad,
                        source_rect,
                    );
                }
            }
        }

        list_pos += 1;
        if list_pos >= frame_order.len() {
            let mut remaining: Vec<u8> = (1..=48).collect();
            let mut order = Vec::with_capacity(48);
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

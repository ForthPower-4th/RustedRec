use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    Vec2, flip_quad_h, lerp_f32, rotate_rect_around_point, tile_center,
};
use crate::image_util::LRect;
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_mushroom_colonies(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);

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
        let dmax = ((layer as i32 + 1) * 10 - 1).max(0);
        let dmin = ((layer as i32 + 1) * 10 - 9).max(0);
        let sublayer = dmin + rng.random(7);

        if level.cell_geo(world_tile, layer) == GeoType::Air
            && solid_matrix.solid_at(world_tile + crate::geometry::IVec2::new(0, 1), layer)
        {
            let groundpoint = tile_center(view_tile)
                + Vec2::new(
                    lerp_f32(-10.0, 10.0, rng.random(100) as f32 / 100.0),
                    10.0,
                );
            let friendcount = 2 + rng.random(3);
            // Kept for RNG compatibility with the unused C# `childcount`.
            let _ = rng.random(2);

            for colonycounter in 0..=friendcount {
                let colony_center = colonycounter as f32 - friendcount as f32 / 2.0;
                let colonytilt = lerp_f32(
                    -5.0 + colony_center * 10.0,
                    5.0 + colony_center * 10.0,
                    rng.random(100) as f32 / 100.0,
                );
                let colonyrandom = rng.random(10);
                let colonysz = lerp_f32(0.9, 1.5, rng.random(100) as f32 / 100.0);
                let mut qd = rotate_rect_around_point(
                    -35.0 * colonysz,
                    -56.0 * colonysz,
                    35.0 * colonysz,
                    4.0 * colonysz,
                    groundpoint,
                    colonytilt,
                );
                if (colonycounter as f32) < friendcount as f32 / 2.0 {
                    qd = flip_quad_h(qd);
                }
                let qd2 = LRect {
                    l: (colonyrandom - 1) * 70 + 1,
                    t: 0,
                    r: colonyrandom * 70 + 1,
                    b: 60,
                };
                let layerrandom = rng.random(5) - 1;
                let depth = (sublayer - 2 + layerrandom).clamp(dmin, dmax) as usize;
                let blend = ((lerp_f32(0.7, 0.9, rng.random(100) as f32 / 100.0)
                    + colonysz)
                    / 2.0)
                    .clamp(0.0, 1.0);
                let source = tile_context
                    .level_on_render
                    .load_member("MushroomColonyGraf")
                    .ok_or_else(|| anyhow::anyhow!("MushroomColonyGraf asset missing"))?;
                frames.paint_layer_quad(depth, source.as_ref(), qd, qd2, Some(color));
                if gradient_layer < 2 {
                    let gradient = tile_context
                        .level_on_render
                        .load_member("MushroomColonyGrad")
                        .ok_or_else(|| anyhow::anyhow!("MushroomColonyGrad asset missing"))?;
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        depth,
                        gradient.as_ref(),
                        qd,
                        qd2,
                        0.5,
                        blend,
                    );
                }
            }
        }
        Ok(())
    })
}

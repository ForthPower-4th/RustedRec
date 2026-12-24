use anyhow::Result;

use crate::database::drizzle_configs_loader::DRIZZLE_CONFIG;
use crate::database::effects_database::EffectLayerMode;
use crate::geometry::Vec2;
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_dark_slime(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let dark_slime_fix = DRIZZLE_CONFIG
        .bool_value("Dark Slime fix")
        .unwrap_or(false);

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let solid_matrix = tile_context.solid_matrix;
        let (dmin, dmax) = match layer_mode {
            EffectLayerMode::All => (0, 29),
            EffectLayerMode::First => (0, 9),
            EffectLayerMode::Second => (10, 19),
            EffectLayerMode::Third => (20, 29),
            EffectLayerMode::FirstAndSecond => (0, 19),
            EffectLayerMode::SecondAndThird => (10, 29),
        };
        let mut fc = solid_matrix.solid_at(world_tile, 0);
        let mut sld = solid_matrix.solid_at(world_tile, 2);

        for d in 0..=29 {
            let lr = d.clamp(dmin, dmax);
            if lr == 0 || lr == 10 || lr == 20 {
                let lraddc = 1 + i32::from(lr > 9) + i32::from(lr > 19);
                sld = solid_matrix.solid_at(world_tile, (lraddc - 1) as usize);
                fc = if dark_slime_fix {
                    solid_matrix.solid_at(world_tile, (lraddc - 1) as usize)
                } else {
                    solid_matrix.solid_at(
                        world_tile + tile_context.view_tile_origin,
                        (lraddc - 1) as usize,
                    )
                };
            }
            let deepeffect = lr == 0 || lr == 10 || lr == 20 || !sld;
            let endofloop = strength
                * (0.2 + 0.8 * f32::from(deepeffect))
                * 0.01
                * 80.0
                * f32::from(fc);
            let repeat = endofloop.floor() as i32;

            for _ in 0..repeat {
                let base = Vec2::new(view_tile.x as f32 * 20.0, view_tile.y as f32 * 20.0);
                let pnt = if deepeffect {
                    base + Vec2::new(rng.random(20) as f32, rng.random(20) as f32)
                } else if rng.random(2) == 1 {
                    base + Vec2::new(
                        1.0 + 19.0 * (rng.random(2) - 1) as f32,
                        rng.random(20) as f32,
                    )
                } else {
                    base + Vec2::new(
                        rng.random(20) as f32,
                        1.0 + 19.0 * (rng.random(2) - 1) as f32,
                    )
                };

                if frames.layers[d as usize].pixel(pnt) == ColorRGB::WHITE
                    || d < dmin
                    || d > dmax
                {
                    continue;
                }
                let lgt = rng.random(40);
                if frames.layers[d as usize].pixel(pnt + Vec2::new(0.0, lgt as f32))
                    == ColorRGB::WHITE
                {
                    continue;
                }
                let colors = [
                    ColorRGB::new(255, 0, 0),
                    ColorRGB::new(0, 255, 0),
                    ColorRGB::new(0, 0, 255),
                ];
                let color = colors[(rng.random(3) - 1) as usize];
                let layer = &mut frames.layers[lr as usize];
                layer.fill_lrect(
                    LRect {
                        l: pnt.x.round() as i32,
                        t: pnt.y.round() as i32,
                        r: pnt.x.round() as i32 + 1,
                        b: pnt.y.round() as i32 + lgt,
                    },
                    color,
                );
                let x = pnt.x.round() as i32;
                let y = pnt.y.round() as i32;
                if rng.random(2) == 1 {
                    layer.fill_lrect(
                        LRect {
                            l: x - 1,
                            t: y + 1,
                            r: x,
                            b: y + lgt - 1,
                        },
                        color,
                    );
                } else {
                    layer.fill_lrect(
                        LRect {
                            l: x + 1,
                            t: y + 1,
                            r: x + 2,
                            b: y + lgt - 1,
                        },
                        color,
                    );
                }
            }
        }
        Ok(())
    })
}

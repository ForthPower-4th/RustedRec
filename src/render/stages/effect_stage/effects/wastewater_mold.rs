use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{LRect, Vec2, grid_pos, lerp_f32, tile_center};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_wastewater_mold(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let dead = plant_color == PlantColor::Dead;
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let (dmin, dmax) = match layer_mode {
        EffectLayerMode::All => (0, 29),
        EffectLayerMode::First => (0, 6),
        EffectLayerMode::Second => (10, 16),
        EffectLayerMode::Third => (20, 29),
        EffectLayerMode::FirstAndSecond => (0, 16),
        EffectLayerMode::SecondAndThird => (10, 29),
    };
    // The Lingo dispatch sends a dead-colored Wastewater Mold to
    // JoarEffects.applyCorruptionNoEye; both handlers share the same point
    // generation and differ only in the sprite/color they write.
    let (source_name, gradient_name) = if dead {
        ("CNEBulb", None)
    } else {
        ("wastewaterMoldGraf", Some("wastewaterMoldGrad"))
    };
    let source = context
        .load_asset(source_name)
        .ok_or_else(|| anyhow::anyhow!("{source_name} asset missing"))?;
    let gradient = if let Some(name) = gradient_name {
        Some(
            context
                .load_asset(name)
                .ok_or_else(|| anyhow::anyhow!("{name} asset missing"))?,
        )
    } else {
        None
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let solid_matrix = tile_context.solid_matrix;
        let origin = tile_context.view_tile_origin;
        let middle = tile_center(view_tile);
        let count = (strength / 2.0).floor() as i32;

        for _ in 0..count {
            let mut dp = rng.random(28) - 1;
            if dp > 3 {
                dp += 2;
            }
            let mut lr = 3;
            let mut rad = (rng.random(100) as f32 * 0.2)
                * lerp_f32(0.2, 1.0, strength / 100.0);
            if dp < 10 {
                lr = 1;
            } else if dp < 20 {
                lr = 2;
            }
            let startpos = middle
                + Vec2::new(
                    (-11 + rng.random(21)) as f32,
                    (-11 + rng.random(21)) as f32,
                );

            let mut solid = solid_matrix.solid_at(world_tile, (lr - 1) as usize);
            if !solid && lr < 3 && dp - (lr - 1) * 10 > 6 {
                solid = solid_matrix.solid_at(world_tile, lr as usize);
            }
            if !solid {
                for (dx, dy) in [(-1, 0), (0, -1), (0, 1), (1, 0)] {
                    let pos = grid_pos(startpos + Vec2::new(dx as f32, dy as f32) * rad)
                        + origin;
                    if solid_matrix.solid_at(pos, (lr - 1) as usize) {
                        solid = true;
                        break;
                    }
                }
            }
            if !solid && dp < 27 && rad > 1.2 {
                for (dx, dy) in [(0, 0), (-1, 0), (0, -1), (0, 1), (1, 0)] {
                    let pos = startpos
                        + Vec2::new(dx as f32, dy as f32) * rad * 0.5;
                    if frames.layers[(dp + 2) as usize].pixel(pos) != crate::image_util::ColorRGB::WHITE {
                        rad /= 2.0;
                        solid = true;
                        break;
                    }
                }
            }

            if solid {
                for d in 0..=2 {
                    let depth = dp + d;
                    if depth > dmax || depth < dmin {
                        break;
                    }
                    let source_rect = if rad <= 10.0 {
                        LRect {
                            l: 0,
                            t: 1 + 20 * d,
                            r: 20,
                            b: 1 + 20 * (d + 1),
                        }
                    } else {
                        LRect {
                            l: 20,
                            t: 1 + 40 * d,
                            r: 60,
                            b: 1 + 40 * (d + 1),
                        }
                    };
                    let dest_rect = LRect {
                        l: (startpos.x - rad).round() as i32,
                        t: (startpos.y - rad).round() as i32,
                        r: (startpos.x + rad).round() as i32,
                        b: (startpos.y + rad).round() as i32,
                    };
                    let depth = depth as usize;
                    if dead {
                        frames.paint_layer(
                            depth,
                            source.as_ref(),
                            source_rect,
                            dest_rect,
                            None,
                        );
                    } else {
                        frames.paint_layer(
                            depth,
                            source.as_ref(),
                            source_rect,
                            dest_rect,
                            Some(color),
                        );
                        if let Some(gradient) = gradient.as_ref() {
                            frames.paint_gradient_rect(
                                gradient_layer == 0,
                                depth,
                                gradient.as_ref(),
                                source_rect,
                                dest_rect,
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    })
}

use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    grid_pos, lerp_f32, lingo_integer, rotate_to_quad, tile_center, LRect, Vec2,
};
use crate::image_util::ColorRGB;
use crate::render::image::Ink;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_daddy_corruption(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let daddy_bulb = context
        .load_asset("DaddyBulb")
        .ok_or_else(|| anyhow!("DaddyBulb asset missing"))?;
    let soft_brush = context
        .load_asset("softBrush1")
        .ok_or_else(|| anyhow!("softBrush1 asset missing"))?;
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let (dmin, dmax, dmax2): (i32, i32, i32) = match layer_mode {
        EffectLayerMode::All => (0, 29, 26),
        EffectLayerMode::First => (0, 6, 6),
        EffectLayerMode::Second => (10, 16, 16),
        EffectLayerMode::Third => (20, 29, 26),
        EffectLayerMode::FirstAndSecond => (0, 16, 16),
        EffectLayerMode::SecondAndThird => (10, 29, 26),
    };
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);

    // The reference keeps `daddyCorruptionHoles` as a global list filled by
    // `applyDaddyCorruption` and drawn once in `exitEffect`. The Rust effect
    // runs the whole traversal synchronously, so keep the list local and draw
    // it after the tile pass.
    let mut holes: Vec<(Vec2, f32, f32, i32, f32)> = Vec::new();

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let origin = tile_context.view_tile_origin;
        let solid_matrix = tile_context.solid_matrix;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;

        let mid_point = tile_center(view_tile);
        let amount = strength;
        let mut extra_hole_chance = 1;
        let iterations = (amount / 2.0) as i32;

        for _ in 0..iterations {
            let mut dp = rng.random(28) - 1;
            if dp > 3 {
                dp += 2;
            }
            let mut lr = 3;
            let mut rad = rng.random(100) as f32
                * 0.2
                * lerp_f32(0.2, 1.0, amount / 100.0);
            if dp < 10 {
                lr = 1;
            } else if dp < 20 {
                lr = 2;
            }

            let start_x = -11 + rng.random(21);
            let start_y = -11 + rng.random(21);
            let start_pos = mid_point + Vec2::new(start_x as f32, start_y as f32);

            let mut solid = solid_matrix.solid_at(world_tile, (lr - 1) as usize);
            if !solid && lr < 3 && dp - (lr - 1) * 10 > 6 {
                solid = solid_matrix.solid_at(world_tile, lr as usize);
            }
            if !solid {
                for (dx, dy) in [(-1, 0), (0, -1), (0, 1), (1, 0)] {
                    let tile =
                        grid_pos(start_pos + Vec2::new(dx as f32, dy as f32) * rad) + origin;
                    if solid_matrix.solid_at(tile, (lr - 1) as usize) {
                        solid = true;
                        break;
                    }
                }
            }
            if !solid && dp < 27 && rad > 1.2 {
                for (dx, dy) in [(0, 0), (-1, 0), (0, -1), (0, 1), (1, 0)] {
                    let point =
                        start_pos + Vec2::new(dx as f32, dy as f32) * rad * 0.5;
                    if frames.layers[(dp + 2) as usize].pixel(point) != ColorRGB::WHITE {
                        rad /= 2.0;
                        solid = true;
                        break;
                    }
                }
            }

            if solid {
                for d in 0..=2 {
                    let layer_depth = dp + d;
                    if layer_depth > dmax || layer_depth < dmin {
                        break;
                    }
                    let source_rect = if rad <= 10.0 {
                        LRect {
                            l: 0,
                            t: 1 + d * 20,
                            r: 20,
                            b: 1 + (d + 1) * 20,
                        }
                    } else {
                        LRect {
                            l: 20,
                            t: 1 + d * 40,
                            r: 60,
                            b: 1 + (d + 1) * 40,
                        }
                    };
                    let dest_rect = LRect {
                        l: (start_pos.x - rad).round() as i32,
                        t: (start_pos.y - rad).round() as i32,
                        r: (start_pos.x + rad).round() as i32,
                        b: (start_pos.y + rad).round() as i32,
                    };
                    frames.paint_layer_copy(
                        layer_depth as usize,
                        daddy_bulb.as_ref(),
                        source_rect,
                        dest_rect,
                        Ink::BackgroundTransparent,
                        None,
                    );
                }

                // Lingo's `and`/`or` are evaluated without short-circuiting in
                // the translated reference, so the random(3) roll always
                // happens while the tile is solid.
                let roll = rng.random(3);
                if (roll == 1 || extra_hole_chance == 1)
                    && dp <= dmax2
                    && dp >= dmin
                {
                    let hole_radius = rad * (50 + rng.random(50)) as f32 * 0.01;
                    let angle = rng.random(360) as f32;
                    holes.push((start_pos, hole_radius, angle, dp, amount));
                    extra_hole_chance = 0;
                }
            }
        }
        Ok(())
    })?;

    // exitEffect: draw every accumulated hole. The reference uses the global
    // (effect-level) RNG here, which in Rust is the context RNG that the tile
    // scopes restore after each tile.
    let frames = &mut *context.frames;
    let rng = &mut *context.rng;
    let color1 = plant_color == PlantColor::Color1;
    let bulb_source_rect = LRect {
        l: 60,
        t: 1,
        r: 134,
        b: 74,
    };
    for (start_pos, radius, angle, dp, amount) in holes {
        let center_x = start_pos.x.round();
        let center_y = start_pos.y.round();
        let quad = rotate_to_quad(
            center_x - radius,
            center_y - radius,
            center_x + radius,
            center_y + radius,
            angle,
        );

        for d in 0..=1 {
            frames.paint_layer_quad_copy(
                (dp + d) as usize,
                daddy_bulb.as_ref(),
                quad,
                bulb_source_rect,
                Ink::BackgroundTransparent,
                Some(ColorRGB::WHITE),
            );
        }

        // Both rolls are always performed, matching the reference's
        // non-short-circuit condition.
        let eye_roll = rng.random(2);
        let amount_roll = rng.random(100);
        if eye_roll == 1 && amount_roll as f32 > amount {
            frames.paint_layer_quad_copy(
                (dp + 2) as usize,
                daddy_bulb.as_ref(),
                quad,
                bulb_source_rect,
                Ink::BackgroundTransparent,
                Some(ColorRGB::new(255, 0, 0)),
            );
        } else {
            let bulb_color = if color1 {
                ColorRGB::new(255, 0, 255)
            } else {
                ColorRGB::new(0, 255, 255)
            };
            frames.paint_layer_quad_copy(
                (dp + 2) as usize,
                daddy_bulb.as_ref(),
                quad,
                bulb_source_rect,
                Ink::BackgroundTransparent,
                Some(bulb_color),
            );

            let half = radius * 1.5;
            let gradient_rect = LRect {
                l: (center_x - half).round() as i32,
                t: (center_y - half).round() as i32,
                r: (center_x + half).round() as i32,
                b: (center_y + half).round() as i32,
            };
            let first = rng.random(50);
            let second = rng.random(lingo_integer(amount));
            let blend = lerp_f32(first as f32 * 0.01, 1.0, second as f32 * 0.01);
            frames.paint_effect_color_quad(
                color1,
                (dp + 2) as usize,
                soft_brush.as_ref(),
                gradient_rect.quad(),
                soft_brush.rect(),
                0.5,
                blend,
            );
        }
    }

    Ok(())
}

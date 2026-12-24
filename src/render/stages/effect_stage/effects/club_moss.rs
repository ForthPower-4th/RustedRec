use anyhow::{Context, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    IVec2, LRect, Vec2, grid_pos, lerp_f32, lingo_integer, rotate_to_quad, tile_center,
};
use crate::image_util::ColorRGB;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_club_moss(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let source = context
        .load_asset("clubMossGraf")
        .context("clubMossGraf asset missing")?;
    let gradient = if gradient_layer < 2 {
        Some(
            context
                .load_asset("clubMossGrad")
                .context("clubMossGrad asset missing")?,
        )
    } else {
        None
    };

    for_each_effect_tile(context, |context, world_tile, strength| {
        let view_tile = context.view_tile(world_tile);
        let origin = context.view_tile_origin;
        let solid_matrix = context.solid_matrix;
        let rng = &mut *context.rng;
        let frames = &mut *context.frames;
        let (dmin, dmax) = match layer_mode {
            EffectLayerMode::All => (0, 29),
            EffectLayerMode::First => (0, 6),
            EffectLayerMode::Second => (10, 16),
            EffectLayerMode::Third => (20, 29),
            EffectLayerMode::FirstAndSecond => (0, 16),
            EffectLayerMode::SecondAndThird => (10, 29),
        };
        let middle = tile_center(view_tile);
        let count = (strength / 2.0).floor() as i32;

        for _ in 0..count {
            let mut dp = rng.random(28) - 1;
            if dp > 3 {
                dp += 2;
            }
            let mut lr = 3;
            let mut rad = rng.random(100) as f32 * 0.2 * lerp_f32(0.2, 1.0, strength / 100.0);
            if dp < 10 {
                lr = 1;
            } else if dp < 20 {
                lr = 2;
            }
            let startpos =
                middle + Vec2::new(-11.0 + rng.random(21) as f32, -11.0 + rng.random(21) as f32);

            let mut solid = false;
            if solid_matrix.solid_at(world_tile, (lr - 1) as usize) {
                solid = true;
            }
            if !solid && lr < 3 && dp - (lr - 1) * 10 > 6 {
                if solid_matrix.solid_at(world_tile, lr as usize) {
                    solid = true;
                }
            }
            if !solid {
                for dr in [
                    IVec2::new(-1, 0),
                    IVec2::new(0, -1),
                    IVec2::new(0, 1),
                    IVec2::new(1, 0),
                ] {
                    let tile =
                        grid_pos(startpos + Vec2::new(dr.x as f32, dr.y as f32) * rad) + origin;
                    if solid_matrix.solid_at(tile, (lr - 1) as usize) {
                        solid = true;
                        break;
                    }
                }
            }
            if !solid && dp < 27 && rad > 1.2 {
                for dr in [
                    IVec2::new(0, 0),
                    IVec2::new(-1, 0),
                    IVec2::new(0, -1),
                    IVec2::new(0, 1),
                    IVec2::new(1, 0),
                ] {
                    let px = (startpos.x + dr.x as f32 * rad * 0.5) as i32;
                    let py = (startpos.y + dr.y as f32 * rad * 0.5) as i32;
                    if frames.layers[(dp + 2) as usize].get_or_white(px, py) != ColorRGB::WHITE {
                        rad /= 2.0;
                        solid = true;
                        break;
                    }
                }
            }

            if solid && dp <= dmax && dp >= dmin {
                let vari = rng.random(13);
                let rotation = rng.random(360) as f32;
                let cx = lingo_integer(startpos.x);
                let cy = lingo_integer(startpos.y);
                let quad = rotate_to_quad(
                    cx as f32 - rad,
                    cy as f32 - rad,
                    cx as f32 + rad,
                    cy as f32 + rad,
                    rotation,
                );
                let source_rect = LRect {
                    l: (vari - 1) * 20,
                    t: 1,
                    r: vari * 20,
                    b: 14,
                };
                frames.paint_layer_quad(
                    dp as usize,
                    source.as_ref(),
                    quad,
                    source_rect,
                    Some(color),
                );
                if let Some(gradient) = gradient.as_ref() {
                    frames.paint_gradient_quad(
                        gradient_layer == 0,
                        dp as usize,
                        gradient.as_ref(),
                        quad,
                        source_rect,
                    );
                }
            }
        }

        Ok(())
    })
}

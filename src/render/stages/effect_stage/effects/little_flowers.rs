use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{LRect, Vec2, grid_pos, lerp_f32, rotate_to_quad, tile_center};
use crate::image_util::{ColorRGB, ImageRGB};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;
use crate::render::stages::structs::LayerFrames;

pub(in crate::render::stages::effect_stage) fn render_little_flowers(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let (detail_color, rotate) = match params {
        EffectParams::DetailColorRotate {
            detail_color,
            rotate,
        } => (detail_color, rotate),
        _ => (PlantColor::Color2, false),
    };
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let detail_rgb = detail_color.rgb();
    let detail_gradient_layer = detail_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let (dmin, dmax) = match layer_mode {
        EffectLayerMode::All => (0, 29),
        EffectLayerMode::First => (0, 6),
        EffectLayerMode::Second => (10, 16),
        EffectLayerMode::Third => (20, 29),
        EffectLayerMode::FirstAndSecond => (0, 16),
        EffectLayerMode::SecondAndThird => (10, 29),
    };
    let flower2 = context
        .load_asset("flowerGraf2")
        .ok_or_else(|| anyhow::anyhow!("flowerGraf2 asset missing"))?;
    let flower1 = context
        .load_asset("flowerGraf1")
        .ok_or_else(|| anyhow::anyhow!("flowerGraf1 asset missing"))?;
    let grad2 = if gradient_layer < 2 {
        Some(
            context
                .load_asset("flowerGrad2")
                .ok_or_else(|| anyhow::anyhow!("flowerGrad2 asset missing"))?,
        )
    } else {
        None
    };
    let grad1 = if detail_gradient_layer < 2 {
        Some(
            context
                .load_asset("flowerGrad1")
                .ok_or_else(|| anyhow::anyhow!("flowerGrad1 asset missing"))?,
        )
    } else {
        None
    };

    let paint_shape = |frames: &mut LayerFrames,
                       depth: usize,
                       source: &ImageRGB,
                       source_rect: LRect,
                       sprite_color: ColorRGB,
                       gradient: Option<&ImageRGB>,
                       gradient_is_a: bool,
                       shape: Option<[Vec2; 4]>,
                       dest_rect: LRect| {
        match shape {
            Some(quad) => {
                frames.paint_layer_quad(depth, source, quad, source_rect, Some(sprite_color));
                if let Some(gradient) = gradient {
                    frames.paint_gradient_quad(
                        gradient_is_a,
                        depth,
                        gradient,
                        quad,
                        source_rect,
                    );
                }
            }
            None => {
                frames.paint_layer(depth, source, source_rect, dest_rect, Some(sprite_color));
                if let Some(gradient) = gradient {
                    // Use the quad path for the gradient. The cast member
                    // images are trimmed, so some source rects intentionally
                    // extend past the image; the quad sampler returns white
                    // for those pixels, like the Lingo copyPixels rect path.
                    frames.paint_gradient_quad(
                        gradient_is_a,
                        depth,
                        gradient,
                        dest_rect.quad(),
                        source_rect,
                    );
                }
            }
        }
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
                    if frames.layers[(dp + 2) as usize].pixel(pos) != ColorRGB::WHITE {
                        rad /= 2.0;
                        solid = true;
                        break;
                    }
                }
            }

            let dest_rect = LRect {
                l: (startpos.x - rad).round() as i32,
                t: (startpos.y - rad).round() as i32,
                r: (startpos.x + rad).round() as i32,
                b: (startpos.y + rad).round() as i32,
            };
            let (shape1, shape2) = if rotate {
                let bounds = (
                    startpos.x - rad,
                    startpos.y - rad,
                    startpos.x + rad,
                    startpos.y + rad,
                );
                let shape1 = Some(rotate_to_quad(
                    bounds.0,
                    bounds.1,
                    bounds.2,
                    bounds.3,
                    rng.random(360) as f32,
                ));
                let shape2 = Some(rotate_to_quad(
                    bounds.0,
                    bounds.1,
                    bounds.2,
                    bounds.3,
                    rng.random(360) as f32,
                ));
                (shape1, shape2)
            } else {
                (None, None)
            };

            if solid {
                for d in 0..=2 {
                    let depth = dp + d;
                    if depth > dmax || depth < dmin {
                        break;
                    }
                    let (source_rect, flower2_rect) = if rad <= 10.0 {
                        let rect = LRect {
                            l: 0,
                            t: 1 + 20 * d,
                            r: 20,
                            b: 1 + 20 * (d + 1),
                        };
                        (rect, rect)
                    } else {
                        let rect = LRect {
                            l: 20,
                            t: 1 + 40 * d,
                            r: 60,
                            b: 1 + 40 * (d + 1),
                        };
                        (rect, rect)
                    };
                    let depth = depth as usize;
                    paint_shape(
                        frames,
                        depth,
                        flower2.as_ref(),
                        flower2_rect,
                        color,
                        grad2.as_deref(),
                        gradient_layer == 0,
                        shape1,
                        dest_rect,
                    );
                    paint_shape(
                        frames,
                        depth,
                        flower1.as_ref(),
                        source_rect,
                        detail_rgb,
                        grad1.as_deref(),
                        detail_gradient_layer == 0,
                        shape2,
                        dest_rect,
                    );
                }
            }
        }
        Ok(())
    })
}

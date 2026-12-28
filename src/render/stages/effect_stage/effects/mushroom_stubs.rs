use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{Vec2, lerp_f32, tile_center};
use crate::image_util::LRect;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::{
    EffectMushroomSize, EffectMushroomWidth, EffectParams,
};
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::copy_gradient_asset_rect;

pub(in crate::render::stages::effect_stage) fn render_mushroom_stubs(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let (mushroom_size, mushroom_width) = match params {
        EffectParams::MushroomStubs {
            mushroom_size,
            mushroom_width,
        } => (mushroom_size, mushroom_width),
        _ => (EffectMushroomSize::Medium, EffectMushroomWidth::Medium),
    };
    let (dij, dj, fullamount_scale) = match mushroom_size {
        EffectMushroomSize::Small => (0, 0, 1.0),
        EffectMushroomSize::Medium => (1, 1, 1.0),
        EffectMushroomSize::Random => (0, 1, 1.0 / 3.0),
    };
    let (wminscale, wmaxscale) = match mushroom_width {
        EffectMushroomWidth::Small => (0.2, 0.5),
        EffectMushroomWidth::Medium => (0.5, 1.0),
        EffectMushroomWidth::Wide => (1.0, 1.3),
        EffectMushroomWidth::Random => (0.5, 1.0),
    };
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let solid_matrix = tile_context.solid_matrix;
        let (dmin, dmax) = match layer_mode {
            EffectLayerMode::All => (1, 29),
            EffectLayerMode::First => (1, 6),
            EffectLayerMode::Second => (10, 16),
            EffectLayerMode::Third => (20, 29),
            EffectLayerMode::FirstAndSecond => (1, 16),
            EffectLayerMode::SecondAndThird => (10, 29),
        };

        let source = tile_context
            .level_on_render
            .load_member("mushroomStubsGraf")
            .ok_or_else(|| anyhow::anyhow!("mushroomStubsGraf asset missing"))?;
        let gradient = tile_context
            .level_on_render
            .load_member("mushroomStubsGrad")
            .ok_or_else(|| anyhow::anyhow!("mushroomStubsGrad asset missing"))?;
        let middle = tile_center(view_tile);
        let fullamount = strength * fullamount_scale;

        for di in dij..=dj {
            let (mminsize, mmaxsize) = if di == 0 { (10, 20) } else { (20, 40) };
            let count = (fullamount / (mmaxsize as f32 / 10.0)).floor() as i32;
            for _ in 0..count {
                let mut dp = rng.random(28) - 1;
                if dp > 3 {
                    dp += 2;
                }
                let mut lr = 3;
                let rad = lerp_f32(
                    mminsize as f32,
                    mmaxsize as f32,
                    rng.random(90) as f32 / 120.0,
                );
                let radw = lerp_f32(
                    wminscale,
                    wmaxscale,
                    rng.random(100) as f32 / 100.0,
                );
                if dp < 10 {
                    lr = 1;
                } else if dp < 20 {
                    lr = 2;
                }
                let startpos = middle
                    + Vec2::new(
                        -11.0 + rng.random(21) as f32,
                        -11.0 + rng.random(21) as f32,
                    );
                let mut solid = solid_matrix.solid_at(world_tile, (lr - 1) as usize);
                if dp > 0 {
                    let pixel = frames.layers[dp as usize].pixel(startpos);
                    if pixel != crate::image_util::ColorRGB::WHITE {
                        let below = frames.layers[(dp - 1) as usize].pixel(startpos);
                        if below == crate::image_util::ColorRGB::WHITE {
                            solid = false;
                        }
                    }
                }
                if !solid {
                    continue;
                }

                for d in 0..=2 {
                    let depth = dp + d;
                    if depth > dmax || depth < dmin {
                        break;
                    }
                    let dest = LRect {
                        l: (startpos.x - rad * radw).round() as i32,
                        t: (startpos.y - rad).round() as i32,
                        r: (startpos.x + rad * radw).round() as i32,
                        b: (startpos.y + rad).round() as i32,
                    };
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
                    frames.paint_layer(
                        depth as usize,
                        source.as_ref(),
                        source_rect,
                        dest,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        copy_gradient_asset_rect(
                            frames,
                            gradient_layer,
                            depth as usize,
                            gradient.as_ref(),
                            source_rect,
                            dest,
                            0.0,
                        );
                    }
                }
            }
        }
        Ok(())
    })
}

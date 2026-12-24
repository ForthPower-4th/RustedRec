use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    grid_pos, look_at_point, rotate_to_quad, tile_center, IVec2, LRect, Vec2,
};
use crate::image_util::{ColorRGB, ImageRGB};
use crate::level::GeoType;
use crate::render::image::{CopyParams, Ink, copy_pixels32_quad};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_ring_chains(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let effect_color = match params {
        EffectParams::EffectColor(color) => color,
        _ => PlantColor::Color2,
    };
    let color = effect_color.rgb();
    let gradient_layer = effect_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let ring_segment = context
        .load_asset("ringChainSegment")
        .ok_or_else(|| anyhow::anyhow!("ringChainSegment asset missing"))?;

    // Recover the camera being rendered from its tile origin. The effect
    // context does not expose the camera index directly.
    let cameras = context.level_on_render.level.get_cameras();
    let camera_pixels: Vec<Vec2> = cameras
        .iter()
        .map(|camera| camera.position * 20.0)
        .collect();
    let current_camera = cameras
        .iter()
        .position(|camera| {
            let pixel = camera.position * 20.0;
            let tile_x = (pixel.x / 20.0 - 0.49999).round() as i32;
            let tile_y = (pixel.y / 20.0 - 0.49999).round() as i32;
            IVec2::new(tile_x - 15, tile_y - 10) == context.view_tile_origin
        })
        .map(|index| index as i32 + 1)
        .unwrap_or(0);

    let seen_by_camera = |camera_number: i32, pos: Vec2| -> bool {
        if camera_number <= 0 {
            return false;
        }
        let Some(camera) = camera_pixels.get((camera_number - 1) as usize) else {
            return false;
        };
        pos.x >= camera.x - 300.0
            && pos.x < camera.x + 1700.0
            && pos.y >= camera.y - 200.0
            && pos.y < camera.y + 1000.0
    };
    let closest_camera = |pos: Vec2| -> i32 {
        let mut closest = 1000.0f32;
        let mut best = 0i32;
        for (index, camera) in camera_pixels.iter().enumerate() {
            let number = index as i32 + 1;
            if seen_by_camera(number, pos) {
                let distance = pos.distance(*camera + Vec2::new(700.0, 400.0));
                if distance < closest {
                    closest = distance;
                    best = number;
                }
            }
        }
        best
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let origin = tile_context.view_tile_origin;

        // renderEffects.ls dispatch: random(100) < strength and random(2) = 1.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(2) == 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
        }

        let d = match layer_mode {
            EffectLayerMode::All => rng.random(30) - 1,
            EffectLayerMode::First => rng.random(10) - 1,
            EffectLayerMode::Second => rng.random(10) - 1 + 10,
            EffectLayerMode::Third => rng.random(10) - 1 + 20,
            EffectLayerMode::FirstAndSecond => rng.random(20) - 1,
            EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
        };
        let lr = 1 + i32::from(d > 9) + i32::from(d > 19);
        if level.cell_geo(world_tile, (lr - 1) as usize) != GeoType::Air {
            return Ok(());
        }

        let width = frames.layers[d as usize].width;
        let height = frames.layers[d as usize].height;
        let mut wire_image = ImageRGB::filled(width, height, ColorRGB::WHITE);

        let mdpnt = tile_center(view_tile);
        let startpos = mdpnt
            + Vec2::new(
                -11.0 + rng.random(21) as f32,
                -11.0 + rng.random(21) as f32,
            );
        let mycamera = closest_camera(startpos + Vec2::from(origin) * 20.0);
        if mycamera == 0 {
            return Ok(());
        }

        // C# evaluates the outer add left-to-right: random(100) first, then
        // the nested random(900)/random/random chain.
        let a100 = rng.random(100);
        let r900 = rng.random(900);
        let r1 = rng.random(r900);
        let r2 = rng.random(r1);
        let mut a = 1.0 + a100 as f32 + r2 as f32;
        let keepitfromtoforty = rng.random(30);
        a = (a * keepitfromtoforty as f32 + 40.0) / (keepitfromtoforty as f32 + 1.0);
        let origornt = rng.random(2) - 1;

        let mut goodstops = 0i32;
        for dir in 0..=1 {
            let mut pnt = startpos;
            let mut lastpnt = startpos;
            let mut ornt = if dir == 0 { origornt } else { 1 - origornt };

            for rep in 1..=4000 {
                let mut checkterrain = false;
                let repf = rep as f32;
                pnt.x = startpos.x + (-1.0 + 2.0 * dir as f32) * repf * 0.25;
                pnt.y = startpos.y + a
                    - (2.7183f32.powf(repf * 0.25 / a)
                        + 2.7183f32.powf(-repf * 0.25 / a))
                        * (a / 2.0);

                if pnt.distance(lastpnt) >= 12.0 {
                    let pos = (pnt + lastpnt) * 0.5;
                    let (rct, gtrect) = if ornt != 0 {
                        ornt = 0;
                        (
                            LRect::from_point_offset(pos, -7, -9, 7, 9),
                            LRect {
                                l: 0,
                                t: 0,
                                r: 14,
                                b: 14,
                            },
                        )
                    } else {
                        ornt = 1;
                        (
                            LRect::from_point_offset(pos, -2, -9, 2, 9),
                            LRect {
                                l: 15,
                                t: 0,
                                r: 18,
                                b: 14,
                            },
                        )
                    };
                    let quad = rotate_to_quad(
                        rct.l as f32,
                        rct.t as f32,
                        rct.r as f32,
                        rct.b as f32,
                        look_at_point(lastpnt, pnt),
                    );
                    copy_pixels32_quad(
                        &mut wire_image,
                        ring_segment.as_ref(),
                        quad,
                        gtrect,
                        &CopyParams::new(
                            Ink::BackgroundTransparent,
                            Some(ColorRGB::BLACK),
                        ),
                    );
                    lastpnt = pnt;
                    checkterrain = true;
                }

                if checkterrain {
                    let tlpos = grid_pos(pnt) + origin;
                    if !level.within_level_bounds(tlpos) {
                        break;
                    }
                    if mycamera == current_camera
                        && seen_by_camera(mycamera, pnt + Vec2::from(origin))
                    {
                        if level.cell_geo(tlpos, (lr - 1) as usize) == GeoType::Solid
                            && wire_image.pixel(pnt) != ColorRGB::WHITE
                        {
                            goodstops += 1;
                            break;
                        }
                    } else if solid_matrix.solid_at(tlpos, (lr - 1) as usize) {
                        goodstops += 1;
                        break;
                    }
                }
            }
        }

        if goodstops == 2 {
            if effect_color == PlantColor::Dead {
                frames.paint_layer_copy(
                    d as usize,
                    &wire_image,
                    wire_image.rect(),
                    wire_image.rect(),
                    Ink::BackgroundTransparent,
                    Some(ColorRGB::RED),
                );
            } else {
                frames.paint_layer_copy(
                    d as usize,
                    &wire_image,
                    wire_image.rect(),
                    wire_image.rect(),
                    Ink::BackgroundTransparent,
                    Some(color),
                );
                if gradient_layer < 2 {
                    super::plant_common::copy_root_gradient_asset_rect(
                        frames,
                        gradient_layer,
                        d as usize,
                        &wire_image,
                        wire_image.rect(),
                        wire_image.rect(),
                        0.0,
                    );
                }
            }
        }

        Ok(())
    })
}

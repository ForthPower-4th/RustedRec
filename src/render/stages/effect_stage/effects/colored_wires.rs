use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{grid_pos, tile_center, IVec2, LRect, Vec2};
use crate::image_util::{ColorRGB, ImageRGB};
use crate::level::GeoType;
use crate::render::image::Ink;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::{EffectFatness, EffectParams};
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_colored_wires(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let (fatness, effect_color) = match params {
        EffectParams::FatnessEffectColor {
            fatness,
            effect_color,
        } => (fatness, effect_color),
        EffectParams::Fatness(fatness) => (fatness, PlantColor::Color2),
        _ => (EffectFatness::TwoPixels, PlantColor::Color2),
    };
    if effect_color == PlantColor::Dead {
        return super::wires::render_wires(context, EffectParams::Fatness(fatness));
    }
    let color = effect_color.rgb();
    let gradient_layer = effect_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);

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
        let origin = tile_context.view_tile_origin;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;

        // renderEffects.ls dispatch: random(100) and random(2) are both rolled.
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

        let fatness_px: i32 = match fatness {
            EffectFatness::OnePixel => 1,
            EffectFatness::TwoPixels => 2,
            EffectFatness::ThreePixels => 3,
            EffectFatness::Random => rng.random(3),
        };

        // C# evaluates the outer add left-to-right: random(100) first, then
        // the nested random(900)/random/random chain.
        let a100 = rng.random(100);
        let r900 = rng.random(900);
        let r1 = rng.random(r900);
        let r2 = rng.random(r1);
        let mut a = 1.0 + a100 as f32 + r2 as f32;
        let keepitfromtoforty = rng.random(30);
        a = (a * keepitfromtoforty as f32 + 40.0) / (keepitfromtoforty as f32 + 1.0);

        let fat_gt = i32::from(fatness_px > 1);
        let fat_eq3 = i32::from(fatness_px == 3);

        let start_rect = LRect {
            l: (startpos.x - fat_gt as f32).round() as i32,
            t: (startpos.y - 1.0 - fat_gt as f32).round() as i32,
            r: (startpos.x + 1.0 + fat_eq3 as f32).round() as i32,
            b: (startpos.y + 1.0 + fat_eq3 as f32).round() as i32,
        };
        wire_image.fill_lrect(start_rect, ColorRGB::BLACK);

        let mut goodstops = 0i32;
        for dir in 0..=1 {
            let mut pnt = startpos;
            let mut lastpnt = startpos;
            for rep in 1..=1000 {
                let repf = rep as f32;
                pnt.x = startpos.x + (-1.0 + 2.0 * dir as f32) * repf;
                pnt.y = startpos.y + a
                    - (2.7183f32.powf(repf / a) + 2.7183f32.powf(-repf / a))
                        * (a / 2.0);

                let segment = LRect {
                    l: (pnt.x - fat_gt as f32).round() as i32,
                    t: (pnt.y - fat_gt as f32).round() as i32,
                    r: (pnt.x + 1.0 + fat_eq3 as f32).round() as i32,
                    b: (lastpnt.y + 1.0 + fat_eq3 as f32).round() as i32,
                };
                wire_image.fill_lrect(segment, ColorRGB::BLACK);
                lastpnt = pnt;

                let tlpos = grid_pos(pnt) + origin;
                if !level.within_level_bounds(tlpos) {
                    break;
                }

                if mycamera == current_camera
                    && seen_by_camera(mycamera, pnt + Vec2::from(origin))
                {
                    if level.cell_geo(tlpos, (lr - 1) as usize) == GeoType::Solid
                        && frames.layers[d as usize].pixel(pnt) != ColorRGB::WHITE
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

        if goodstops == 2 {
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

        Ok(())
    })
}

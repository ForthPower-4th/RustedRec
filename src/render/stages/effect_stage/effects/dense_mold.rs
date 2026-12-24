use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{IVec2, LRect, Vec2, lingo_integer, rotate_to_quad, tile_center};
use crate::level::GeoType;
use crate::render::image::{Ink, copy_pixels32_quad_to_gradient};
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;
use crate::render::stages::structs::LayerFrames;

pub(in crate::render::stages::effect_stage) fn render_dense_mold(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let source = context
        .load_asset("denseMoldGraf")
        .ok_or_else(|| anyhow::anyhow!("denseMoldGraf asset missing"))?;
    let gradient = if gradient_layer < 2 {
        Some(
            context
                .load_asset("denseMoldGrad")
                .ok_or_else(|| anyhow::anyhow!("denseMoldGrad asset missing"))?,
        )
    } else {
        None
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let level = tile_context.level_on_render.level;
        let bldr = strength * 1.5;
        let repeat_count = (strength * 0.01 * 20.0).floor() as i32;
        let offsets = [-1, 1, -2, 2];

        for layer in layer_mode.layer_indices() {
            let layer = *layer;
            let geo = level.cell_geo(world_tile, layer);
            let edit_m = geo as u8 as i32;
            if !(1..=6).contains(&edit_m) {
                continue;
            }

            let draw_part = |frames: &mut LayerFrames,
                             rng: &mut Rng,
                             base: LRect,
                             rep_start: i32,
                             rep_end: i32,
                             rubbl_offset: i32|
             -> Result<()> {
                for rep in rep_start..=rep_end {
                    let quad = rotate_to_quad(
                        base.l as f32,
                        base.t as f32,
                        base.r as f32,
                        base.b as f32,
                        rng.random(360) as f32,
                    );
                    let rubbl = rng.random(4) + rubbl_offset;
                    let depth = (layer * 10) as i32 + rep;
                    let source_rect = LRect {
                        l: 10 * rubbl,
                        t: 1,
                        r: 10 + 10 * rubbl,
                        b: 11,
                    };
                    let depth = depth as usize;
                    frames.paint_layer_quad(
                        depth,
                        source.as_ref(),
                        quad,
                        source_rect,
                        Some(color),
                    );
                    if let Some(gradient) = gradient.as_ref() {
                        let target = if gradient_layer == 0 {
                            &mut frames.gradient_a[depth]
                        } else {
                            &mut frames.gradient_b[depth]
                        };
                        copy_pixels32_quad_to_gradient(
                            target,
                            gradient.as_ref(),
                            quad,
                            source_rect,
                            Ink::Darkest,
                            bldr,
                            1.0,
                        );
                    }
                }
                Ok(())
            };

            for _ in 0..repeat_count {
                let ox = offsets[(rng.random(4) - 1) as usize] as f32;
                let oy = offsets[(rng.random(4) - 1) as usize] as f32;
                let pnt = tile_center(view_tile) - Vec2::new(ox, oy);
                let px = lingo_integer(pnt.x);
                let py = lingo_integer(pnt.y);

                let open = |dx: i32, dy: i32| {
                    matches!(
                        level.cell_geo(world_tile + IVec2::new(dx, dy), layer),
                        GeoType::Air
                            | GeoType::ShortcutEntrance
                            | GeoType::Platform
                            | GeoType::Glass
                    )
                };
                let mut bttm_r = open(0, 1);
                let mut tp_r = open(0, -1);
                let mut rght_r = open(1, 0);
                let mut lft_r = open(-1, 0);

                match edit_m {
                    2 => {
                        tp_r = false;
                        rght_r = false;
                        let slp1 = rng.random(21) - 11;
                        let rand2 = rng.random(2);
                        let base = LRect {
                            l: px - 1 + slp1 - rand2,
                            t: py - 1 + slp1 - rand2,
                            r: px + 1 + slp1 + rand2,
                            b: py + 1 + slp1 + rand2,
                        };
                        draw_part(frames, rng, base, 2, 9, 0)?;
                    }
                    3 => {
                        tp_r = false;
                        lft_r = false;
                        let slp1 = rng.random(21) - 11;
                        let rand2 = rng.random(2);
                        let base = LRect {
                            l: px - 1 + slp1 - rand2,
                            t: py - 1 - slp1 - rand2,
                            r: px + 1 + slp1 + rand2,
                            b: py + 1 - slp1 + rand2,
                        };
                        draw_part(frames, rng, base, 2, 9, 0)?;
                    }
                    4 => {
                        bttm_r = false;
                        rght_r = false;
                        let slp1 = rng.random(21) - 11;
                        let rand2 = rng.random(2);
                        let base = LRect {
                            l: px - 1 - slp1 - rand2,
                            t: py - 1 + slp1 - rand2,
                            r: px + 1 - slp1 + rand2,
                            b: py + 1 + slp1 + rand2,
                        };
                        draw_part(frames, rng, base, 2, 9, 0)?;
                    }
                    5 => {
                        bttm_r = false;
                        lft_r = false;
                        let slp1 = rng.random(21) - 11;
                        let rand2 = rng.random(2);
                        let base = LRect {
                            l: px - 1 - slp1 - rand2,
                            t: py - 1 - slp1 - rand2,
                            r: px + 1 - slp1 + rand2,
                            b: py + 1 - slp1 + rand2,
                        };
                        draw_part(frames, rng, base, 2, 9, 0)?;
                    }
                    6 => {
                        tp_r = false;
                        lft_r = false;
                        bttm_r = false;
                        rght_r = false;
                        let rand = rng.random(10) - rng.random(10);
                        let rand2 = rng.random(2);
                        let base = LRect {
                            l: px - 1 + rand - rand2,
                            t: py - 11 - rand2,
                            r: px + 1 + rand + rand2,
                            b: py - 9 + rand2,
                        };
                        draw_part(frames, rng, base, 7, 9, 0)?;
                    }
                    _ => {}
                }

                if rght_r {
                    let rand = rng.random(10) - rng.random(10);
                    let rand2 = rng.random(2);
                    let base = LRect {
                        l: px + 9 - rand2,
                        t: py - 1 + rand - rand2,
                        r: px + 11 + rand2,
                        b: py + 1 + rand + rand2,
                    };
                    draw_part(frames, rng, base, 2, 9, 0)?;
                }
                if lft_r {
                    let rand = rng.random(10) - rng.random(10);
                    let rand2 = rng.random(2);
                    let base = LRect {
                        l: px - 11 - rand2,
                        t: py - 1 + rand - rand2,
                        r: px - 9 + rand2,
                        b: py + 1 + rand + rand2,
                    };
                    draw_part(frames, rng, base, 2, 9, -1)?;
                }
                if bttm_r {
                    let rand = rng.random(10) - rng.random(10);
                    let rand2 = rng.random(2);
                    let base = LRect {
                        l: px - 1 + rand - rand2,
                        t: py + 9 - rand2,
                        r: px + 1 + rand + rand2,
                        b: py + 11 + rand2,
                    };
                    draw_part(frames, rng, base, 2, 9, 0)?;
                }
                if tp_r {
                    let rand = rng.random(10) - rng.random(10);
                    let rand2 = rng.random(2);
                    let base = LRect {
                        l: px - 1 + rand - rand2,
                        t: py - 11 - rand2,
                        r: px + 1 + rand + rand2,
                        b: py - 9 + rand2,
                    };
                    draw_part(frames, rng, base, 2, 9, 0)?;
                }
            }
        }
        Ok(())
    })
}

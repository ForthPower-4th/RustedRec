use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    grid_pos, lerp_f32, lerp_vector, lingo_integer, tile_center, Vec2, LRect,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_hand_growers(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);

    let oglumpgraf = context
        .load_asset("oglumpgraf")
        .ok_or_else(|| anyhow!("oglumpgraf asset missing"))?;
    let oglumpgrad = context
        .load_asset("oglumpgrad")
        .ok_or_else(|| anyhow!("oglumpgrad asset missing"))?;
    let blob = context
        .load_asset("blob")
        .ok_or_else(|| anyhow!("blob asset missing"))?;
    let soft_brush = context
        .load_asset("softBrush1")
        .ok_or_else(|| anyhow!("softBrush1 asset missing"))?;
    let destroy = context
        .load_asset("destructiveMeltDestroy")
        .ok_or_else(|| anyhow!("destructiveMeltDestroy asset missing"))?;

    let restrict_f = |value: f32, low: f32, high: f32| {
        if value < low {
            low
        } else if value > high {
            high
        } else {
            value
        }
    };
    let restrict_i = |value: i32, low: i32, high: i32| {
        if value < low {
            low
        } else if value > high {
            high
        } else {
            value
        }
    };
    let bezpoint = |start: Vec2, end: Vec2, ctrl: Vec2, t: f32| {
        // Mirrors the C# expression's nested (1-t)/t arithmetic exactly.
        let one = 1.0 - t;
        Vec2::new(
            one * (one * start.x + t * ctrl.x) + t * (one * ctrl.x + t * end.x),
            one * (one * start.y + t * ctrl.y) + t * (one * ctrl.y + t * end.y),
        )
    };
    let rect_from_center_half = |center: Vec2, half: f32| LRect {
        l: (center.x - half).round() as i32,
        t: (center.y - half).round() as i32,
        r: (center.x + half).round() as i32,
        b: (center.y + half).round() as i32,
    };
    let expand_rect = |rect: LRect, by: f32| LRect {
        l: (rect.l as f32 - by).round() as i32,
        t: (rect.t as f32 - by).round() as i32,
        r: (rect.r as f32 + by).round() as i32,
        b: (rect.b as f32 + by).round() as i32,
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let origin = tile_context.view_tile_origin;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;

        'body: {
            let (d, dmin, dmax) = match layer_mode {
                EffectLayerMode::All => (rng.random(30) - 1, 1, 29),
                EffectLayerMode::First => (rng.random(10) - 1, 1, 9),
                EffectLayerMode::Second => (rng.random(10) - 1 + 10, 10, 19),
                EffectLayerMode::Third => (rng.random(10) - 1 + 20, 20, 29),
                EffectLayerMode::FirstAndSecond => (rng.random(20) - 1, 1, 19),
                EffectLayerMode::SecondAndThird => (rng.random(20) - 1 + 10, 20, 29),
            };
            let lr = 1 + i32::from(d > 9) + i32::from(d > 19);
            if level.cell_geo(world_tile, (lr - 1) as usize) != GeoType::Air {
                break 'body;
            }

            let mdpnt = tile_center(view_tile);
            let headpos = mdpnt
                + Vec2::new(
                    -11.0 + rng.random(21) as f32,
                    -11.0 + rng.random(21) as f32,
                );
            let mut pnt = headpos;
            let mut points: Vec<Vec2> = Vec::new();
            let mut mog: i32 = 0;
            while pnt.y < 30000.0 {
                mog += 1;
                pnt.y += 1.0;
                pnt.x += -2.0 + rng.random(3) as f32;
                points.push(pnt);
                let tlpos = grid_pos(pnt) + origin;
                if !level.within_level_bounds(tlpos) {
                    break;
                }
                if solid_matrix.solid_at(tlpos, (lr - 1) as usize) {
                    break;
                }
            }

            let count = points.len();
            // Lingo integer division: `points.count / 5`.
            let thickness = restrict_f(
                lerp_f32((count / 5) as f32, 1.0, 0.8),
                1.0,
                80.0,
            );
            let mut lumpdir = rng.random(2);
            if lumpdir == 2 {
                lumpdir = -1;
            }
            if rng.random(3) == 1 {
                // Lingo integer division: `points.count / 2` and `points.count / 3`.
                // C# integer arithmetic is unchecked, so a random(0) result wraps.
                let a = ((count / 2) as i32)
                    .wrapping_sub(rng.random((count / 3) as i32));
                if a >= 1 && a <= count as i32 {
                    let intensitylerp = lerp_f32(80.0, 0.01, a as f32 / count as f32) / 100.0;
                    let thicknessl = restrict_f(
                        lerp_f32(
                            thickness * 2.0,
                            thickness / 2.0,
                            1.0 - (1.0 - a as f32 / count as f32).powi(5),
                        ),
                        4.0,
                        thickness * 2.0,
                    );
                    let pt = points[(a - 1) as usize];
                    let lump = Vec2::new(pt.x + thicknessl * 2.0 * lumpdir as f32, pt.y);
                    let lump_center = Vec2::new(lump.x.round(), lump.y.round());
                    let rand = rng.random(6);
                    let lumpsprite = LRect {
                        l: 30 * (rand - 1),
                        t: 0,
                        r: 30 * rand - 1,
                        b: 29,
                    };
                    let lump_rect = |half: f32| LRect {
                        l: (lump_center.x - half).round() as i32,
                        t: (lump_center.y - half).round() as i32,
                        r: (lump_center.x + half).round() as i32,
                        b: (lump_center.y + half).round() as i32,
                    };
                    let big = lump_rect(thickness * 2.0);
                    let small = lump_rect(thickness);
                    frames.paint_layer(
                        restrict_i(d, dmin, dmax) as usize,
                        oglumpgraf.as_ref(),
                        lumpsprite,
                        big,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            restrict_i(d, dmin, dmax) as usize,
                            oglumpgrad.as_ref(),
                            big.quad(),
                            lumpsprite,
                            0.5,
                            intensitylerp,
                        );
                    }
                    frames.paint_layer(
                        restrict_i(d - 1, dmin, dmax) as usize,
                        oglumpgraf.as_ref(),
                        lumpsprite,
                        small,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            restrict_i(d - 1, dmin, dmax) as usize,
                            oglumpgrad.as_ref(),
                            small.quad(),
                            lumpsprite,
                            0.5,
                            intensitylerp,
                        );
                    }
                }
            }

            for a in 1..=count {
                let thicknessl = restrict_f(
                    lerp_f32(
                        thickness * 2.0,
                        thickness / 2.0,
                        1.0 - (1.0 - a as f32 / count as f32).powi(5),
                    ),
                    4.0,
                    thickness * 2.0,
                );
                let thicknessl2 = restrict_f(thicknessl / 2.0, 1.0, thicknessl * 2.0);
                let intensitylerp = lerp_f32(80.0, 0.01, a as f32 / count as f32) / 100.0;
                let pnt2 = points[a - 1];
                let qd = rect_from_center_half(pnt2, thicknessl);
                let qd2 = rect_from_center_half(pnt2, thicknessl2);
                frames.paint_layer(
                    d as usize,
                    blob.as_ref(),
                    blob.rect(),
                    qd,
                    Some(color),
                );
                frames.paint_layer(
                    restrict_i(d - 1, dmin, dmax) as usize,
                    blob.as_ref(),
                    blob.rect(),
                    qd2,
                    Some(color),
                );
                if gradient_layer < 2 {
                    let qd_expanded = expand_rect(qd, thicknessl);
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        d as usize,
                        soft_brush.as_ref(),
                        qd_expanded.quad(),
                        soft_brush.rect(),
                        0.5,
                        intensitylerp,
                    );
                    let qd2_expanded = expand_rect(qd2, thicknessl2);
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        restrict_i(d - 1, dmin, dmax) as usize,
                        soft_brush.as_ref(),
                        qd2_expanded.quad(),
                        soft_brush.rect(),
                        0.5,
                        intensitylerp,
                    );
                }
            }

            // Lingo integer division: `mog / 10` and `mog / 2`.
            let v = restrict_f((mog / 10) as f32, 30.0, mog as f32);
            let mog = restrict_f((mog / 2) as f32, 45.0, (mog / 2) as f32);
            let startpnt = headpos;
            for i in 1..=5 {
                let mut endpnt = Vec2::new(mog, 0.0);
                let mut ang = ((i as f32 + 1.0) * std::f32::consts::PI) / 8.0;
                ang += std::f32::consts::PI;
                let tempendx = endpnt.x;
                let tempendy = endpnt.y;
                endpnt.x = tempendx * ang.cos() - tempendy * ang.sin();
                endpnt.y = tempendy * ang.cos() + tempendx * ang.sin();
                endpnt += startpnt;
                let midpnt = lerp_vector(startpnt, endpnt, 0.5);
                let widthpnt = strength / 2.0;
                let ctrl = Vec2::new(midpnt.x + widthpnt * ang.cos(), midpnt.y);
                let mut prevpnt = Vec2::ZERO;
                endpnt.x += (-mog / 2.0 + rng.random(lingo_integer(mog)) as f32) / 2.0;
                let mut t = 0.0f32;
                let mut depthdir = 1i32;
                let depthamount = rng.random(10);
                if rng.random(2) == 1 {
                    depthdir = -1;
                }
                let mut depthlerp = 0.0f32;
                while t < v {
                    let timepercent = t / v;
                    t += 1.0;
                    let currentpnt = bezpoint(startpnt, endpnt, ctrl, timepercent);
                    let pxlsize = restrict_f(
                        lerp_f32(thickness, thickness / 2.0, timepercent),
                        4.0,
                        thickness,
                    );
                    if t != 0.0 {
                        let rand = rng.random(6);
                        let lumpsprite = LRect {
                            l: 30 * (rand - 1),
                            t: 0,
                            r: 30 * rand - 1,
                            b: 29,
                        };
                        let along_center = Vec2::new(
                            ((prevpnt.x + currentpnt.x) * 0.5).round(),
                            ((prevpnt.y + currentpnt.y) * 0.5).round(),
                        );
                        let along_rect = |extra: f32| LRect {
                            l: (along_center.x - pxlsize - extra).round() as i32,
                            t: (along_center.y - pxlsize - extra).round() as i32,
                            r: (along_center.x + pxlsize + extra).round() as i32,
                            b: (along_center.y + pxlsize + extra).round() as i32,
                        };
                        if t < 0.0 || t > 1.0 {
                            depthlerp = lerp_f32(0.0, depthamount as f32, timepercent)
                                * depthdir as f32;
                            let target = restrict_i(
                                d + lingo_integer(depthlerp),
                                dmin,
                                dmax,
                            ) as usize;
                            frames.paint_layer(
                                target,
                                oglumpgraf.as_ref(),
                                lumpsprite,
                                along_rect(0.0),
                                Some(color),
                            );
                        }
                        let intensitylerp =
                            lerp_f32(80.0, 0.01, timepercent) / 100.0;
                        let target =
                            restrict_i(d + lingo_integer(depthlerp), dmin, dmax) as usize;
                        if timepercent > 0.95 {
                            frames.paint_layer(
                                target,
                                destroy.as_ref(),
                                destroy.rect(),
                                along_rect(pxlsize),
                                Some(color),
                            );
                            if gradient_layer < 2 {
                                frames.paint_effect_color_quad(
                                    gradient_layer == 0,
                                    target,
                                    soft_brush.as_ref(),
                                    along_rect(thickness).quad(),
                                    soft_brush.rect(),
                                    0.5,
                                    1.0,
                                );
                            }
                        }
                        if gradient_layer < 2 {
                            frames.paint_effect_color_quad(
                                gradient_layer == 0,
                                target,
                                blob.as_ref(),
                                along_rect(0.0).quad(),
                                blob.rect(),
                                0.5,
                                intensitylerp,
                            );
                        }
                        prevpnt = currentpnt;
                    }
                }
            }
        }
        Ok(())
    })
}

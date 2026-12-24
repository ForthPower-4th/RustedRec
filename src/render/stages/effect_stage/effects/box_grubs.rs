use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    bezier, lerp_f32, lingo_integer, rotate_to_quad, tile_center, IVec2, Vec2, LRect,
};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_box_grubs(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let blob = context
        .load_asset("blob")
        .ok_or_else(|| anyhow!("blob asset missing"))?;
    let grub1 = context
        .load_asset("BoxGrubGraf1")
        .ok_or_else(|| anyhow!("BoxGrubGraf1 asset missing"))?;
    let grub2 = context
        .load_asset("BoxGrubGraf2")
        .ok_or_else(|| anyhow!("BoxGrubGraf2 asset missing"))?;
    let gradient = if gradient_layer < 2 {
        Some(
            context
                .load_asset("BoxGrubGrad2")
                .ok_or_else(|| anyhow!("BoxGrubGrad2 asset missing"))?,
        )
    } else {
        None
    };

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

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let solid_matrix = tile_context.solid_matrix;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let lsl = layer_mode.layer_indices();

        let layer = (lsl[(rng.random(lsl.len() as i32) - 1) as usize] as i32) * 10
            + rng.random(9);
        let cond1 = lsl[(rng.random(lsl.len() as i32) - 1) as usize];
        let cond2 = lsl[(rng.random(lsl.len() as i32) - 1) as usize];
        if !(!solid_matrix.solid_at(world_tile, cond1)
            && solid_matrix.solid_at(world_tile + IVec2::new(0, 1), cond2))
        {
            return Ok(());
        }

        let mdpnt = tile_center(view_tile);
        let headpos = mdpnt
            + Vec2::new(rng.random(21) as f32 - 11.0, 12.0);
        let boxheight = rng.random(10) + 10;
        let joarsegmenttotal = restrict_f(strength / 10.0, 3.0, strength / 10.0);
        let mut points: Vec<(Vec2, f32)> = vec![(headpos, 90.0)];
        let mut pnt = headpos;
        for joarsegment in 1..=joarsegmenttotal.floor() as i32 {
            let ratio = joarsegment as f32 / joarsegmenttotal;
            let angl = rng
                .random(lingo_integer(lerp_f32(180.0, 90.0, ratio))) as f32
                - lerp_f32(90.0, 45.0, ratio);
            let intensitylerp = lerp_f32(boxheight as f32, 6.0, ratio);
            pnt += Vec2::from_clockwise_degrees(angl) * intensitylerp;
            points.push((pnt, angl));
        }

        let mut totalv = 0i32;
        for t in 2..=points.len() {
            let a = points[t - 1].0;
            let b = points[t - 2].0;
            let v = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2))
                .sqrt()
                .round() as i32;
            totalv += v * 5;
        }

        let mut totalt = 1i32;
        let mut targetthickness = 0i32;
        for t in 2..=points.len() {
            let p = points[t - 1].0;
            let prev = points[t - 2].0;
            let v = ((p.x - prev.x).powi(2) + (p.y - prev.y).powi(2))
                .sqrt()
                .round() as i32;
            let qd2 = p;
            let qd = prev;
            let bezang = if t % 2 == 0 {
                points[t - 2].1 + 90.0
            } else {
                points[t - 2].1 - 90.0
            };
            let mut ctrlpnta = (prev + p) * 0.5;
            // Lingo integer division: `v / t`.
            let bezfactor = (v / t as i32) as f32 + rng.random(10) as f32;
            ctrlpnta += Vec2::from_clockwise_degrees(bezang) * bezfactor;
            let mut ctrlpntb = ctrlpnta;
            ctrlpnta += Vec2::from_clockwise_degrees(bezang - 90.0) * bezfactor;
            ctrlpntb += Vec2::from_clockwise_degrees(bezang + 90.0) * bezfactor;

            let rand = rng.random(100);
            let sizelerp = rand as f32 / 100.0;
            let basethickness = rng.random(2) + 1;
            targetthickness = rng.random(4) + 2;
            let v = v * 5;
            for t2 in 1..=v {
                totalt += 1;
                let t2percent = t2 as f32 / v as f32;
                let bezqd = if t % 2 == 0 {
                    bezier(qd, ctrlpntb, qd2, ctrlpnta, t2percent)
                } else {
                    bezier(qd, ctrlpnta, qd2, ctrlpntb, t2percent)
                };
                let thickness = if t2percent < sizelerp {
                    let yurp = t2percent / sizelerp;
                    lerp_f32(
                        basethickness as f32,
                        targetthickness as f32,
                        1.0 - (1.0 - yurp.powi(2)).sqrt(),
                    )
                } else {
                    lerp_f32(
                        targetthickness as f32,
                        basethickness as f32,
                        (t2percent - sizelerp) / sizelerp,
                    )
                };
                let cx = bezqd.x.round();
                let cy = bezqd.y.round();
                let rect = LRect {
                    l: (cx - thickness).round() as i32,
                    t: (cy - thickness).round() as i32,
                    r: (cx + thickness).round() as i32,
                    b: (cy + thickness).round() as i32,
                };
                frames.paint_layer(
                    layer as usize,
                    blob.as_ref(),
                    blob.rect(),
                    rect,
                    Some(color),
                );
                if let Some(gradient) = &gradient {
                    let effectlerp =
                        lerp_f32(0.0, 0.8, totalt as f32 / totalv as f32);
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        layer as usize,
                        gradient.as_ref(),
                        rect.quad(),
                        blob.rect(),
                        0.5,
                        effectlerp,
                    );
                }
            }
        }

        let last = points.last().unwrap();
        let target = targetthickness as f32;
        let quad = rotate_to_quad(
            -target * 6.0 + last.0.x,
            -target * 2.0 + last.0.y,
            target * 6.0 + last.0.x,
            target * 2.0 + last.0.y,
            last.1 + 90.0,
        );
        let dmin = (lsl[0] as i32) * 10;
        let dmax = (lsl[lsl.len() - 1] as i32) * 10 + 9;
        let mut dep = 1i32;
        while dep <= rng.random(3) {
            if dep == 1 {
                frames.paint_layer_quad(
                    layer as usize,
                    grub1.as_ref(),
                    quad,
                    grub1.rect(),
                    Some(color),
                );
                if let Some(gradient) = &gradient {
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        layer as usize,
                        gradient.as_ref(),
                        quad,
                        gradient.rect(),
                        0.5,
                        1.0,
                    );
                }
            } else {
                let mut dmin = dmin;
                if layer < 10 && layer > 5 {
                    dmin = 5;
                }
                let depth = restrict_i(layer - dep, dmin, dmax);
                frames.paint_layer_quad(
                    depth as usize,
                    grub2.as_ref(),
                    quad,
                    grub2.rect(),
                    Some(color),
                );
                if let Some(gradient) = &gradient {
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        depth as usize,
                        gradient.as_ref(),
                        quad,
                        gradient.rect(),
                        0.5,
                        1.0,
                    );
                }
            }
            dep += 1;
        }
        Ok(())
    })
}

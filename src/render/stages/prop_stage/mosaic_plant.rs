use anyhow::Result;

use crate::database::prop::PropTypeInfo;
use crate::image_util::{ColorRGB, LRect};
use crate::util::{MosaicPlantColorIntensity, PropEffectColor};
use crate::geometry::{
    Vec2, distance_f64_pair, look_at_point, quad_around_fix, quad_center,
};

use super::model::{PropCtx, PropDrawItem};

pub(super) fn draw(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    let Some(PropTypeInfo::PropMosaicPlant {
        effect_color,
        color_intensity,
        has_flowers,
        flower_color,
    }) = item.prop_type
    else {
        return Ok(());
    };
    let Some(pixel) = ctx.level_on_render.load_asset("pxl") else {
        return Ok(());
    };
    let Some(leaf) = ctx.level_on_render.load_asset("mosaicLeafGraf") else {
        return Ok(());
    };
    let (effect_letter, leaf_color) = match effect_color {
        PropEffectColor::Color1 => (Some(true), ColorRGB::new(255, 0, 255)),
        PropEffectColor::Dead => (None, ColorRGB::new(0, 255, 0)),
        PropEffectColor::Color2 => (Some(false), ColorRGB::new(0, 255, 255)),
    };
    let (flower_letter, flower_tint) = match flower_color {
        PropEffectColor::Color2 => (Some(false), ColorRGB::new(0, 255, 255)),
        PropEffectColor::Dead => (None, ColorRGB::new(0, 255, 0)),
        PropEffectColor::Color1 => (Some(true), ColorRGB::new(255, 0, 255)),
    };
    let max_blend = match color_intensity {
        MosaicPlantColorIntensity::High => 0.8,
        MosaicPlantColorIntensity::Medium => 0.5,
        MosaicPlantColorIntensity::Low => 0.2,
        MosaicPlantColorIntensity::Random => ctx.rng.random(3) as f32 * 0.3 - 0.1,
        MosaicPlantColorIntensity::None => 0.0,
    };
    let layer = item.depth.clamp(0, 28);
    let start_point = quad_center(item.quad);
    let start64 = (start_point.x as f64, start_point.y as f64);
    let size = distance_f64_pair(
        (item.quad[0].x as f64, item.quad[0].y as f64),
        (item.quad[1].x as f64, item.quad[1].y as f64),
    ) / 2.0;
    let _max_iterations = ctx.rng.random(1500) + 500;
    let offset = ctx.rng.random(360) as f64;
    let mut leaves: Vec<(f64, f64)> = Vec::new();
    let mut point = start64;
    let mut i = 1;
    while {
        let within_radius = distance_f64_pair(start64, point) < size;
        let within_count = i < 10 + ctx.rng.random(6);
        within_radius || within_count
    } {
        let distance = (i as f64).sqrt().round() * 0.3 * 20.0;
        let angle = i as f64 * std::f64::consts::PI * (3.0 - 5.0f64.sqrt());
        point = (
            start64.0 + (angle + offset).cos() * distance,
            start64.1 + (angle + offset).sin() * distance,
        );
        leaves.push(point);
        i += 1;
    }
    let old_len = leaves.len();
    if old_len > 0 {
        for index in (1..=old_len).rev() {
            if ctx.rng.random(old_len as i32) < (index as i32 - 8) {
                leaves.remove(index - 1);
            }
        }
    }
    let leaf_size = Vec2::new(3.0, 6.5);
    for index in (1..=leaves.len()).rev() {
        let (leaf_x, leaf_y) = leaves[index - 1];
        let leaf_point = Vec2::new(leaf_x as f32, leaf_y as f32);
        let middle = Vec2::new(
            ((start64.0 + leaf_x) / 2.0) as f32,
            ((start64.1 + leaf_y) / 2.0) as f32,
        );
        let stem_size = Vec2::new(
            1.0,
            distance_f64_pair(start64, (leaf_x, leaf_y)).round() as f32,
        ) / 2.0;
        let quad = quad_around_fix(middle, stem_size, look_at_point(leaf_point, start_point));
        ctx.frames.paint_layer_quad_copy(
            layer + 1,
            pixel.as_ref(),
            quad,
            LRect {
                l: 0,
                t: 0,
                r: 1,
                b: 1,
            },
            crate::render::image::Ink::Copy,
            Some(ColorRGB::RED),
        );
        let leaf_quad = quad_around_fix(
            leaf_point,
            leaf_size,
            look_at_point(leaf_point, start_point),
        );
        ctx.frames.paint_layer_quad(
            layer,
            leaf.as_ref(),
            leaf_quad,
            LRect {
                l: 0,
                t: 0,
                r: 6,
                b: 11,
            },
            Some(leaf_color),
        );
        if let Some(effect_a) = effect_letter {
            ctx.frames.paint_effect_color_quad(
                effect_a,
                layer,
                leaf.as_ref(),
                leaf_quad,
                LRect {
                    l: 6,
                    t: 0,
                    r: 12,
                    b: 11,
                },
                0.5,
                max_blend * (1.0 - (index as f32 / leaves.len() as f32) * 0.5),
            );
        }
    }

    let flower_count = (leaves.len() as f32 / 50.0).round() as i32 + 1;
    for _ in 0..flower_count {
        let roll = ctx.rng.random(3);
        if !*has_flowers || roll != 1 {
            continue;
        }
        let Some(last_leaf) = leaves.last() else {
            continue;
        };
        let distance =
            ctx.rng
                .random(distance_f64_pair(start64, *last_leaf).round() as i32) as f64
                * 0.45;
        let angle = ctx.rng.random(360) as f64 / std::f64::consts::PI;
        let center = (
            start64.0 + angle.cos() * distance,
            start64.1 + angle.sin() * distance,
        );
        let center_f32 = Vec2::new(center.0 as f32, center.1 as f32);
        let mut angle = ctx
            .rng
            .random((360.0 / std::f64::consts::PI).round() as i32) as f64;
        let amount = ctx.rng.random(3) + 3;
        let flower_layer = (layer - 1).clamp(0, 29);
        for _ in 0..amount {
            let point64 = (center.0 + angle.cos() * 6.5, center.1 + angle.sin() * 6.5);
            let point = Vec2::new(point64.0 as f32, point64.1 as f32);
            let quad = quad_around_fix(point, leaf_size, look_at_point(point, center_f32));
            ctx.frames.paint_layer_quad(
                flower_layer,
                leaf.as_ref(),
                quad,
                LRect {
                    l: 0,
                    t: 0,
                    r: 6,
                    b: 11,
                },
                Some(flower_tint),
            );
            if let Some(effect_a) = flower_letter {
                let blend = (ctx.rng.random(10) as f32 + 90.0) / 100.0;
                ctx.frames.paint_effect_color_quad(
                    effect_a,
                    flower_layer,
                    leaf.as_ref(),
                    quad,
                    LRect {
                        l: 6,
                        t: 0,
                        r: 12,
                        b: 11,
                    },
                    0.5,
                    blend,
                );
            }
            angle += 2.0 * std::f64::consts::PI / amount as f64;
        }
    }
    Ok(())
}



use anyhow::Result;

use crate::image_util::{ColorRGB, ImageRGB, LRect};
use crate::level::{GeoType, LevelObject};
use crate::render::image::Ink;
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;
use crate::geometry::tile_center;
use crate::geometry::{IVec2, Vec2};

pub(in crate::render::stages::effect_stage) fn render_black_goo(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let mut green_overlay = ImageRGB::filled(2000, 1200, ColorRGB::BLACK);
    let mut red_overlay = ImageRGB::filled(2000, 1200, ColorRGB::BLACK);
    let level = context.level_on_render.level;
    let effect = context.effect;
    let view_origin = context.view_tile_origin;
    let blob = context
        .load_asset("blob")
        .ok_or_else(|| anyhow::anyhow!("blob asset missing"))?;

    let draw_blob = |target: &mut ImageRGB,
                     blob: &ImageRGB,
                     center: Vec2,
                     half: i32,
                     jitter_limit: i32,
                     rng: &mut Rng| {
        let jitter = |rng: &mut Rng| {
            let first = rng.random(jitter_limit);
            rng.random(first)
        };
        let l = center.x.round() as i32 - half - jitter(rng);
        let t = center.y.round() as i32 - half - jitter(rng);
        let r = center.x.round() as i32 + half + jitter(rng);
        let b = center.y.round() as i32 + half + jitter(rng);
        let source_rect = LRect {
            l: 0,
            t: 0,
            r: blob.width as i32,
            b: blob.height as i32,
        };
        target.paint(
            blob,
            source_rect,
            LRect { l, t, r, b },
            Some(ColorRGB::WHITE),
        );
    };

    // C# clears the parts of the 100x60 overlay that fall outside the level
    // before painting the in-level blobs.
    for q in 0..100 {
        for c in 0..60 {
            let view_tile = IVec2::new(q, c);
            let world_tile = view_tile + view_origin;
            if !level.within_level_bounds(world_tile) {
                let rect = LRect {
                    l: q * 20,
                    t: c * 20,
                    r: (q + 1) * 20,
                    b: (c + 1) * 20,
                };
                green_overlay.fill_lrect(rect, ColorRGB::WHITE);
                red_overlay.fill_lrect(rect, ColorRGB::WHITE);
            }
        }
    }

    for q in 0..100 {
        for c in 0..60 {
            let view_tile = IVec2::new(q, c);
            let world_tile = view_tile + view_origin;
            if !level.within_level_bounds(world_tile) {
                continue;
            }
            let strength = effect
                .matrix
                .get_value(world_tile.x as usize, world_tile.y as usize);
            if strength == 0.0 {
                let base = tile_center(view_tile) + Vec2::new(-10.0, -10.0);
                for d in 1..=10 {
                    for e in 1..=10 {
                        let point = base + Vec2::new((d * 2) as f32, (e * 2) as f32);
                        draw_blob(&mut green_overlay, blob.as_ref(), point, 6, 11, &mut *context.rng);
                        draw_blob(&mut red_overlay, blob.as_ref(), point, 7, 14, &mut *context.rng);
                    }
                }
            } else {
                let flags = level.cell_flags(world_tile, 0);
                let wall = flags.intersects(LevelObject::SHORTCUT_MARK | LevelObject::SHORTCUT)
                    && level.cell_geo(world_tile, 1) == GeoType::Solid;
                if wall {
                    let point = tile_center(view_tile);
                    draw_blob(&mut green_overlay, blob.as_ref(), point, 4, 9, &mut *context.rng);
                    draw_blob(&mut red_overlay, blob.as_ref(), point, 7, 9, &mut *context.rng);
                    draw_blob(&mut green_overlay, blob.as_ref(), point, 4, 9, &mut *context.rng);
                    draw_blob(&mut red_overlay, blob.as_ref(), point, 7, 9, &mut *context.rng);
                }
            }
        }
    }

    for_each_effect_tile(context, |tile_context, world_tile, _strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let blob = tile_context
            .load_asset("blob")
            .ok_or_else(|| anyhow::anyhow!("blob asset missing"))?;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let base = tile_center(view_tile) + Vec2::new(-10.0, -10.0);
        for d in 1..=10 {
            for e in 1..=10 {
                let point = base + Vec2::new((d * 2) as f32, (e * 2) as f32);
                if frames.layers[0].pixel(point) == ColorRGB::WHITE {
                    draw_blob(&mut green_overlay, blob.as_ref(), point, 6, 11, rng);
                    draw_blob(&mut red_overlay, blob.as_ref(), point, 7, 14, rng);
                }
            }
        }
        Ok(())
    })?;

    let frames = &mut *context.frames;
    let full = LRect {
        l: 0,
        t: 0,
        r: 2000,
        b: 1200,
    };
    frames.paint_layer_copy(
        0,
        &green_overlay,
        full,
        full,
        Ink::BackgroundTransparent,
        Some(ColorRGB::new(0, 255, 0)),
    );
    frames.paint_layer_copy(
        0,
        &red_overlay,
        full,
        full,
        Ink::BackgroundTransparent,
        Some(ColorRGB::new(255, 0, 0)),
    );
    // The C# effect resets `blackOutImg1` but deliberately leaves
    // `blackOutImg2` alive so `renderLightStart` can use it as a blocker in
    // the active-light mask and as layer-0 decal input.
    frames.black_goo_overlay = Some(red_overlay);
    Ok(())
}

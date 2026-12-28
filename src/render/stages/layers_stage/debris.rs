//! Debris and dirt material render types.

use anyhow::Result;

use crate::database::prop_database::PropInit;
use crate::image_util::{ColorRGB, LRect};
use crate::level::{GeoType, Level};
use crate::render::rng::Rng;
use crate::render::seed;
use crate::geometry;
use crate::render::stages::prop_stage::GeneratedProp;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, Vec2, lerp_f32};
use crate::render::do_render::AssetStore;
use super::DrawItem;
use super::rocks::{distance_to_air, draw_pipe_material};
use super::trash::generate_trash_props;

const DIRS8: [(i32, i32); 8] = [
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
];

fn dirt_distance(level: &Level, layer: usize, x: usize, y: usize) -> i32 {
    for dist in 1..=5 {
        for (dx, dy) in DIRS8 {
            let nx = x as i32 + dx * dist;
            let ny = y as i32 + dy * dist;
            if level.cell_geo(IVec2::new(nx, ny), layer) != GeoType::Solid {
                return dist;
            }
        }
    }
    6
}

fn dirt_clot_condition(
    level: &Level,
    layer: usize,
    pos: Vec2,
    distance: i32,
    camera: IVec2,
    rng: &mut Rng,
) -> bool {
    let random_clot = rng.random(6) > distance && rng.random(3) == 1;
    let left = geometry::grid_pos(pos + Vec2::new(-10.0, -10.0)) + camera;
    let right = geometry::grid_pos(pos + Vec2::new(10.0, 10.0)) + camera;
    random_clot
        || (level.cell_geo(left, layer) != GeoType::Solid
            && level.cell_geo(right, layer) == GeoType::Solid)
        || layer == 1
}

fn draw_dirt_clot(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    pos: Vec2,
    dp: i32,
    var: i32,
    distance: i32,
    camera: IVec2,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    let sz_add = rng.random(distance + 1) - 1;
    let image = assets.load_member(&format!("rubbleGraf{var}"));
    let source = image.rect();
    for d in 0..=2 {
        let size = 5 + sz_add + d * 2;
        let target = (dp - 1 + d).clamp(0, 29) as usize;
        let quad = LRect::around(pos, Vec2::new(size as f32, size as f32))
            .rotated_quad(rng.random(360) as f32);
        frames.paint_layer_quad(
            target,
            image.as_ref(),
            quad,
            source,
            Some(ColorRGB::new(0, 255, 0)),
        );
    }

    if dirt_clot_condition(level, layer, pos, distance, camera, rng) {
        for d in 0..=2 {
            let size = 2.0 + sz_add as f32 * 0.5 + d as f32 * 2.0;
            let target = (dp - 1 + d).clamp(0, 29) as usize;
            let offset = Vec2::new(-4.0 - 2.0 * d as f32, -4.0 - 2.0 * d as f32);
            let quad = LRect::around(pos + offset, Vec2::new(size, size))
                .rotated_quad(rng.random(360) as f32);
            frames.paint_layer_quad(
                target,
                image.as_ref(),
                quad,
                source,
                Some(ColorRGB::new(0, 0, 255)),
            );
        }
    }
    if dirt_clot_condition(level, layer, pos, distance, camera, rng) {
        for d in 0..=2 {
            let size = 2.0 + sz_add as f32 * 0.5 + d as f32 * 2.0;
            let target = (dp - 1 + d).clamp(0, 29) as usize;
            let offset = Vec2::new(4.0 + 2.0 * d as f32, 4.0 + 2.0 * d as f32);
            let quad = LRect::around(pos + offset, Vec2::new(size, size))
                .rotated_quad(rng.random(360) as f32);
            frames.paint_layer_quad(target, image.as_ref(), quad, source, Some(ColorRGB::RED));
        }
    }
}

pub(super) fn draw_dirt(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    item: DrawItem,
    camera: IVec2,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    let mut scope = rng.scoped(seed::for_cell(
        level.tile_seed as u32,
        level.get_width(),
        layer,
        item.ax,
        item.ay,
    ));
    let rng = &mut *scope;
    let pos = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
    let opt_out = layer > 0
        && level.cell_geo(
            IVec2::new(item.ax as i32, item.ay as i32),
            layer - 1,
        ) == GeoType::Solid;
    if opt_out {
        frames.layer_mut(layer, 0).fill_rect(
            pos.x as i32 - 14,
            pos.y as i32 - 14,
            28,
            28,
            ColorRGB::new(0, 255, 0),
        );
        let var = rng.random(4);
        let image = assets.load_member(&format!("rubbleGraf{var}"));
        let source = image.rect();
        let quad = LRect::around(pos, Vec2::new(18.0, 18.0)).rotated_quad(rng.random(360) as f32);
        frames.paint_layer_quad(
            layer * 10 + 0,
            image.as_ref(),
            quad,
            source,
            Some(ColorRGB::new(0, 255, 0)),
        );
        return;
    }

    let distance = dirt_distance(level, layer, item.ax, item.ay) + -2 + rng.random(3);
    if distance >= 5 {
        frames.layer_mut(layer, 0).fill_rect(
            pos.x as i32 - 14,
            pos.y as i32 - 14,
            28,
            28,
            ColorRGB::new(0, 255, 0),
        );
        let var = rng.random(4);
        let image = assets.load_member(&format!("rubbleGraf{var}"));
        let source = image.rect();
        let quad = LRect::around(pos, Vec2::new(18.0, 18.0)).rotated_quad(rng.random(360) as f32);
        frames.paint_layer_quad(
            layer * 10 + 0,
            image.as_ref(),
            quad,
            source,
            Some(ColorRGB::new(0, 255, 0)),
        );
    } else {
        let amount = if layer > 0 {
            distance as f32 * 10.0
        } else {
            lerp_f32(distance as f32, 3.0, 0.5) * 15.0
        } as i32;
        for _ in 0..amount.max(0) {
            let depth = (layer * 10) as i32 + rng.random(10) - 1;
            let p = pos + Vec2::new(-11.0 + rng.random(21) as f32, -11.0 + rng.random(21) as f32);
            let var = rng.random(4);
            draw_dirt_clot(
                frames,
                level,
                layer,
                p,
                depth,
                var,
                distance,
                camera,
                rng, assets
            );
        }
        if layer < 2 {
            for dist in 1..=3 {
                for (dx, dy) in DIRS8 {
                    let nx = item.ax as i32 + dx * dist;
                    let ny = item.ay as i32 + dy * dist;
                    if level.cell_geo(IVec2::new(nx, ny), layer + 1)
                        == GeoType::Solid
                        && level.cell_geo(IVec2::new(nx, ny), layer)
                            != GeoType::Solid
                    {
                        for _ in 0..10 {
                            let dp_add = if layer == 0 {
                                6 + rng.random(4)
                            } else {
                                2 + rng.random(8)
                            };
                            let p =
                                pos + Vec2::new(
                                    -11.0 + rng.random(21) as f32,
                                    -11.0 + rng.random(21) as f32,
                                ) + Vec2::new(dx as f32, dy as f32)
                                    * dist as f32
                                    * dist as f32
                                    * dp_add as f32
                                    * rng.random(85) as f32
                                    * 0.01;
                            let var = rng.random(4);
                            draw_dirt_clot(
                                frames,
                                level,
                                layer,
                                p,
                                layer as i32 * 10 + dp_add,
                                var,
                                distance,
                                camera,
                                rng, assets
                            );
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn draw_sandy(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    item: DrawItem,
    mat: &str,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    let mut scope = rng.scoped(seed::for_cell(
        level.tile_seed as u32,
        level.get_width(),
        layer,
        item.ax,
        item.ay,
    ));
    let rng = &mut *scope;
    let image = assets.load_member(&format!("{mat}STile"));
    let vars = 4i32;
    let sizes = [40.0f32, 28.0, 24.0, 16.0, 10.0];
    let h_adds = [0i32, 40, 68, 92, 108];
    let slope_size = 30.0f32;
    let geo = level.get_level_cell(layer, item.ax, item.ay).geo;
    let center = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));

    if geo == GeoType::Solid {
        let distance = distance_to_air(level, layer, item.ax, item.ay);
        let fat_fac = if distance < 5 { 2usize } else { 1usize };
        for _ in 0..fat_fac + 4 {
            if rng.random(5) <= distance {
                let var = rng.random(vars);
                let fat_side = sizes[fat_fac - 1];
                let fat_add = h_adds[fat_fac - 1];
                let source = LRect {
                    l: (fat_side * (var - 1) as f32) as i32,
                    t: fat_add + 1,
                    r: (fat_side * var as f32) as i32,
                    b: fat_add + fat_side as i32 + 1,
                };
                let quad = LRect::around(center, Vec2::new(fat_side / 2.0, fat_side / 2.0))
                    .rotated_quad((rng.random(45) - rng.random(45)) as f32);
                frames
                    .layer_mut(layer, 0)
                    .paint_quad(image.as_ref(), quad, source, None);
            }
            for _ in 0..distance {
                let depth = (rng.random(10) - 1) as usize;
                let fat_d = fat_fac as f32 * 3.0;
                let fat_dd = fat_d * 2.0 - 1.0;
                let p = center
                    + Vec2::new(
                        -fat_d + rng.random(fat_dd as i32) as f32,
                        -fat_d + rng.random(fat_dd as i32) as f32,
                    );
                let var = rng.random(vars);
                let fat_side = sizes[fat_fac - 1];
                let fat_add = h_adds[fat_fac - 1];
                let source = LRect {
                    l: (fat_side * (var - 1) as f32) as i32,
                    t: fat_add + 1,
                    r: (fat_side * var as f32) as i32,
                    b: fat_add + fat_side as i32 + 1,
                };
                let quad = LRect::around(p, Vec2::new(fat_side / 2.0, fat_side / 2.0))
                    .rotated_quad((rng.random(45) - rng.random(45)) as f32);
                frames
                    .layer_mut(layer, depth)
                    .paint_quad(image.as_ref(), quad, source, None);
            }
        }
    } else if geo == GeoType::Platform {
        for _ in 0..sizes.len() + 2 {
            for depth in 5..=9 {
                let p = center
                    + Vec2::new(-2.0 + rng.random(3) as f32, -2.0 + rng.random(3) as f32)
                    + Vec2::new((rng.random(8) - rng.random(8)) as f32, -10.0);
                let var = rng.random(vars);
                let rn = rng.random(2) as usize;
                let index = if rn == 1 {
                    sizes.len() - 1
                } else {
                    sizes.len() - 2
                };
                let fat_side = sizes[index];
                let fat_add = h_adds[index];
                let source = LRect {
                    l: (fat_side * (var - 1) as f32) as i32,
                    t: fat_add + 1,
                    r: (fat_side * var as f32) as i32,
                    b: fat_add + fat_side as i32 + 1,
                };
                let quad = LRect::around(p, Vec2::new(fat_side / 2.0, fat_side / 2.0))
                    .rotated_quad((rng.random(10) - rng.random(10)) as f32);
                frames
                    .layer_mut(layer, depth)
                    .paint_quad(image.as_ref(), quad, source, None);
            }
        }
    } else if matches!(
        geo,
        GeoType::SlopeRightUp
            | GeoType::SlopeLeftUp
            | GeoType::SlopeRightDown
            | GeoType::SlopeLeftDown
    ) {
        let gradient_add = *h_adds.last().unwrap() + *sizes.last().unwrap() as i32;
        for depth in 0..=9 {
            let pt_add = match geo {
                GeoType::SlopeRightUp => Vec2::new(-4.0, 4.0),
                GeoType::SlopeLeftUp => Vec2::new(4.0, 4.0),
                GeoType::SlopeRightDown => Vec2::new(-4.0, -4.0),
                GeoType::SlopeLeftDown => Vec2::new(4.0, -4.0),
                _ => Vec2::ZERO,
            };
            let p = center
                + Vec2::new(-2.0 + rng.random(3) as f32, -2.0 + rng.random(3) as f32)
                + pt_add;
            let var = match geo {
                GeoType::SlopeRightUp => 1,
                GeoType::SlopeLeftUp => 2,
                GeoType::SlopeRightDown => 3,
                GeoType::SlopeLeftDown => 4,
                _ => 0,
            };
            let source = LRect {
                l: (slope_size * (var - 1) as f32) as i32,
                t: gradient_add + 1,
                r: (slope_size * var as f32) as i32,
                b: gradient_add + slope_size as i32 + 1,
            };
            let quad = LRect::around(p, Vec2::new(slope_size / 2.0, slope_size / 2.0))
                .rotated_quad((rng.random(10) - rng.random(10)) as f32);
            frames
                .layer_mut(layer, depth)
                .paint_quad(image.as_ref(), quad, source, None);
        }
    }
}

fn big_junk(
    frames: &mut LayerFrames,
    layer: usize,
    depth: usize,
    center: Vec2,
    var: i32,
    angle: f32,
    assets: &mut AssetStore
) {
    let image = assets.load_member("bigJunk");
    let source = LRect {
        l: (var - 1) * 60,
        t: 1,
        r: var * 60,
        b: 61,
    };
    let quad = LRect::around(center, Vec2::new(30.0, 30.0)).rotated_quad(angle);
    frames
        .layer_mut(layer, depth)
        .paint_quad(image.as_ref(), quad, source, None);
}

pub(super) fn draw_mega_trash(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    item: DrawItem,
    material_fixes: bool,
    mega_trash_props: &[&'static PropInit],
    generated_props: &mut Vec<GeneratedProp>,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let mut scope = rng.scoped(seed::for_cell(
        level.tile_seed as u32,
        level.get_width(),
        layer,
        item.ax,
        item.ay,
    ));
    let rng = &mut *scope;
    let distance = distance_to_air(level, layer, item.ax, item.ay);
    if distance < 5 {
        draw_pipe_material(frames, level, layer, item, "Trash", material_fixes, rng, assets)?;
    }
    if distance < 3 {
        generate_trash_props(
            item,
            layer,
            distance,
            mega_trash_props,
            generated_props,
            rng, assets
        );
    }
    if distance <= 2 {
        return Ok(());
    }

    let center = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
    if rng.random(5) <= distance {
        let target = frames.layer_mut(layer, 0);
        target.fill_rect(
            center.x as i32 - 10,
            center.y as i32 - 10,
            20,
            20,
            ColorRGB::RED,
        );
        let var = rng.random(14);
        big_junk(frames, layer, 0, center, var, rng.random(360) as f32, assets);
    }
    for _ in 0..distance {
        let depth = (rng.random(10) - 1) as usize;
        let pos = center + Vec2::new(-11.0 + rng.random(21) as f32, -11.0 + rng.random(21) as f32);
        let var = rng.random(14);
        big_junk(frames, layer, depth, pos, var, rng.random(360) as f32, assets);
    }
    Ok(())
}

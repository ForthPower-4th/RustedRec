//! Rock-like material render types: rocks, rough rock, ridge and WV.

use anyhow::Result;

use crate::database::drizzle_configs_loader::DRIZZLE_CONFIG;
use crate::image_util::{ColorRGB, LRect};
use crate::level::{GeoType, Level};
use crate::render::rng::Rng;
use crate::render::seed;
use crate::geometry;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, Vec2};
use crate::render::do_render::AssetStore;
use super::{DrawItem, material_open, pipe};

const DIRS: [(i32, i32); 4] = [(-1, 0), (0, -1), (1, 0), (0, 1)];

pub(super) fn distance_to_air(
    level: &Level,
    layer: usize,
    ax: usize,
    ay: usize,
) -> i32 {
    for dist in 1..=5 {
        for (dx, dy) in DIRS {
            let x = ax as i32 + dx * dist;
            let y = ay as i32 + dy * dist;
            if level.cell_geo(IVec2::new(x, y), layer) != GeoType::Solid {
                return dist;
            }
        }
    }
    5
}

pub(super) fn draw_pipe_material(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    item: DrawItem,
    mat: &str,
    material_fixes: bool,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    pipe::draw_pipe_type_tile(frames, level, layer, item, mat, material_fixes, rng, assets)
}

fn rect_from_sheet(h: i32, v: i32, member_size: i32) -> LRect {
    let half = member_size / 2;
    LRect {
        l: (h - 1) * member_size - half + 1,
        t: (v - 1) * member_size - half + 1,
        r: h * member_size + half + 1,
        b: v * member_size + half + 1,
    }
}

pub(super) fn draw_rock_type(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    item: DrawItem,
    mat: &str,
    tr_bool: bool,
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
    let cell = level.get_level_cell(layer, item.ax, item.ay);
    let gt_h = if cell.geo == GeoType::Solid {
        let mut nbrs = String::with_capacity(4);
        for (dx, dy) in DIRS {
            let ax = item.ax as i32 + dx;
            let ay = item.ay as i32 + dy;
            let rolled = rng.random(2) == 1;
            let solid = level.cell_geo(IVec2::new(ax, ay), layer) == GeoType::Solid;
            let open = if rolled && solid {
                true
            } else {
                material_open(level, ax, ay, layer, mat)?
            };
            nbrs.push(if open { '1' } else { '0' });
        }
        match nbrs.as_str() {
            "0101" => 2,
            "1010" => 4,
            "1111" => 6,
            "0111" => 8,
            "1101" => 10,
            "1110" => 12,
            "1011" => 14,
            "0011" => 16,
            "1001" => 18,
            "1100" => 20,
            "0110" => 22,
            "1000" => 24,
            "0010" => 26,
            "0100" => 28,
            "0001" => 30,
            "0000" => 40,
            _ => 0,
        }
    } else {
        match cell.geo {
            GeoType::SlopeLeftUp => 32,
            GeoType::SlopeRightUp => 34,
            GeoType::SlopeRightDown => 36,
            GeoType::SlopeLeftDown => 38,
            GeoType::Platform => 42,
            GeoType::Glass => 44,
            _ => 0,
        }
    };
    if gt_h == 0 {
        return Ok(());
    }

    let image = assets.load_member("rockTiles");
    let dest = item.cell_rect(10);
    let start = if tr_bool { 1 } else { 0 };
    let v = 2 + 2 * (rng.random(16) - 1);
    let src = rect_from_sheet(gt_h, v, 20);
    for depth in start..=4 {
        frames
            .layer_mut(layer, depth)
            .paint(image.as_ref(), src, dest, None);
    }
    let v = 2 + 2 * (rng.random(16) - 1);
    let src = rect_from_sheet(gt_h, v, 20);
    for depth in 5..=9 {
        frames
            .layer_mut(layer, depth)
            .paint(image.as_ref(), src, dest, None);
    }
    Ok(())
}

fn draw_rock_sprite(
    frames: &mut LayerFrames,
    layer: usize,
    depth: usize,
    image: &crate::image_util::ImageRGB,
    center: Vec2,
    half: f32,
    var: i32,
    size: i32,
    angle: f32,
) {
    let rct = LRect::around(center, Vec2::new(half, half));
    let source = LRect {
        l: (var - 1) * size * 2,
        t: 1,
        r: var * size * 2,
        b: size * 2 + 1,
    };
    frames
        .layer_mut(layer, depth)
        .paint_quad(image, rct.rotated_quad(angle), source, None);
}

pub(super) fn draw_rough_rock(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    item: DrawItem,
    mat: &str,
    material_fixes: bool,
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
    let (image_name, size, int_op) = match mat {
        "Rough Rock" => ("roughRock", 60, 6),
        "Sandy Dirt" => ("sandRR", 20, 2),
        _ => return Ok(()),
    };
    let mut distance = distance_to_air(level, layer, item.ax, item.ay);
    if DRIZZLE_CONFIG
        .bool_value("Rough Rock spreads more")
        .unwrap_or(false)
    {
        distance += 1;
    }

    if distance < 5 {
        match mat {
            "Rough Rock" => {
                draw_rock_type(frames, level, layer, item, "Rocks", true, rng, assets)?;
            }
            "Sandy Dirt" => {
                draw_pipe_material(
                    frames,
                    level,
                    layer,
                    item,
                    "Sandy Dirt",
                    material_fixes,
                    rng, assets
                )?;
                distance += 1;
            }
            _ => {}
        }
    }

    if distance <= 2 {
        return Ok(());
    }

    let image = assets.load_member(image_name);
    let center = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
    let base = 0usize;
    if rng.random(5) <= distance {
        let target = frames.layer_mut(layer, base);
        target.fill_rect(
            center.x as i32 - 10,
            center.y as i32 - 10,
            20,
            20,
            ColorRGB::RED,
        );
        let var = rng.random(int_op);
        let fat = [1.0f32, 1.05, 1.1][(rng.random(3) - 1) as usize];
        draw_rock_sprite(
            frames,
            layer,
            base,
            image.as_ref(),
            center,
            size as f32 * fat,
            var,
            size,
            rng.random(360) as f32,
        );
    }

    let offset = Vec2::new(-11.0 + rng.random(21) as f32, -11.0 + rng.random(21) as f32);
    let var = rng.random(int_op);
    let fat = [1.0f32, 1.05, 1.1][(rng.random(3) - 1) as usize];
    draw_rock_sprite(
        frames,
        layer,
        base,
        image.as_ref(),
        center + offset,
        size as f32 * fat,
        var,
        size,
        rng.random(360) as f32,
    );

    for _ in 0..distance {
        let depth = (rng.random(10) - 1) as usize;
        let pos = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32))
            + Vec2::new(-11.0 + rng.random(21) as f32, -11.0 + rng.random(21) as f32);
        let var = rng.random(int_op);
        let fat = [1.0f32, 1.05, 1.1][(rng.random(3) - 1) as usize];
        draw_rock_sprite(
            frames,
            layer,
            depth,
            image.as_ref(),
            pos,
            size as f32 * fat,
            var,
            size,
            rng.random(360) as f32,
        );
    }

    if mat == "Sandy Dirt" && rng.random(2) == 1 {
        if rng.random(5) <= distance {
            let pos = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
            frames.layer_mut(layer, base).fill_rect(
                pos.x as i32 - 10,
                pos.y as i32 - 10,
                20,
                20,
                ColorRGB::RED,
            );
            let var = rng.random(int_op);
            let fat = [1.0f32, 1.05, 1.1][(rng.random(3) - 1) as usize];
            draw_rock_sprite(
                frames,
                layer,
                base,
                image.as_ref(),
                pos,
                size as f32 * fat,
                var,
                size,
                rng.random(360) as f32,
            );
        }
        for _ in 0..distance {
            let depth = (rng.random(10) - 1) as usize;
            let pos = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32))
                + Vec2::new(-11.0 + rng.random(21) as f32, -11.0 + rng.random(21) as f32);
            let var = rng.random(int_op);
            let fat = [1.0f32, 1.05, 1.1][(rng.random(3) - 1) as usize];
            draw_rock_sprite(
                frames,
                layer,
                depth,
                image.as_ref(),
                pos,
                size as f32 * fat,
                var,
                size,
                rng.random(360) as f32,
            );
        }
    }
    Ok(())
}

pub(super) fn draw_ridge(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    item: DrawItem,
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
    let distance = distance_to_air(level, layer, item.ax, item.ay);
    if distance < 1 {
        return;
    }
    let center = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
    if distance == 1 {
        frames.paint_layer(
            layer * 10 + 2,
            assets.load_member("ridgeBase").as_ref(),
            LRect {
                l: 0,
                t: 0,
                r: 22,
                b: 22,
            },
            LRect {
                l: center.x as i32 - 10,
                t: center.y as i32 - 10,
                r: center.x as i32 + 10,
                b: center.y as i32 + 10,
            },
            None,
        );
    }
    let image = assets.load_member("ridgeRocks");
    if rng.random(5) <= distance {
        let var = rng.random(30);
        let rct = LRect::around(center, Vec2::new(30.0, 30.0));
        let src = LRect {
            l: (var - 1) * 52,
            t: 1,
            r: var * 52,
            b: 53,
        };
        frames.paint_layer_quad(
            layer * 10 + 0,
            image.as_ref(),
            rct.rotated_quad(rng.random(15) as f32),
            src,
            None,
        );
    }
    for _ in 0..distance {
        let depth = if distance == 1 {
            rng.random(2) - 1
        } else {
            rng.random(10) - 1
        } as usize;
        let pos = center + Vec2::new(-11.0 + rng.random(21) as f32, -11.0 + rng.random(21) as f32);
        let var = rng.random(30);
        let rct = LRect::around(pos, Vec2::new(30.0, 30.0));
        let src = LRect {
            l: (var - 1) * 52,
            t: 1,
            r: var * 52,
            b: 53,
        };
        frames.paint_layer_quad(
            layer * 10 + depth,
            image.as_ref(),
            rct.rotated_quad(rng.random(15) as f32),
            src,
            None,
        );
    }
}

pub(super) fn draw_wv(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    item: DrawItem,
    mat: &str,
    assets: &mut AssetStore

) {
    let cell = level.get_level_cell(layer, item.ax, item.ay);
    let geo = cell.geo as i32;
    let pos = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
    let image = assets.load_member(&format!("{mat}WVTile"));
    let x_pos = (geo - 1) * 20;
    let dest = LRect {
        l: pos.x as i32 - 10,
        t: pos.y as i32 - 10,
        r: pos.x as i32 + 10,
        b: pos.y as i32 + 10,
    };
    for depth in 0..=9usize {
        let src = LRect {
            l: x_pos,
            t: depth as i32 * 20 + 1,
            r: x_pos + 20,
            b: (depth as i32 + 1) * 20 + 1,
        };
        frames
            .layer_mut(layer, depth)
            .paint(image.as_ref(), src, dest, None);
    }
}

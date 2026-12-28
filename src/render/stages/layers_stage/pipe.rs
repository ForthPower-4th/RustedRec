use anyhow::Result;

use crate::image_util::{ColorRGB, LRect};
use crate::level::{GeoType, Level};
use crate::render::rng::Rng;
use crate::render::seed;
use crate::geometry;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, Vec2};
use crate::render::do_render::AssetStore;
use super::{DrawItem, material_open};

/// Port of C# `drawPipeTypeTile`: one RNG scope per tile, neighbor rolls once,
/// then all depth layers are written from that same scope.
pub(super) fn draw_pipe_type_tile(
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

    let cell = level.get_level_cell(layer, item.ax, item.ay);
    let geo = cell.geo;
    let gt_pos;
    if geo == GeoType::Solid {
        let mut nbrs = String::with_capacity(4);
        for (dx, dy) in [(-1, 0), (0, -1), (1, 0), (0, 1)] {
            let ax = item.ax as i32 + dx;
            let ay = item.ay as i32 + dy;
            let rolled = rng.random(2) == 1;
            let air_neighbor =
                level.cell_geo(IVec2::new(ax, ay), layer) == GeoType::Solid;
            let bit = if rolled && air_neighbor {
                true
            } else {
                material_open(level, ax, ay, layer, mat)?
            };
            nbrs.push(if bit { '1' } else { '0' });
        }
        gt_pos = match nbrs.as_str() {
            "0101" => (2, 2),
            "1010" => (4, 2),
            "1111" => (6, 2),
            "0111" => (8, 2),
            "1101" => (10, 2),
            "1110" => (12, 2),
            "1011" => (14, 2),
            "0011" => (16, 2),
            "1001" => (18, 2),
            "1100" => (20, 2),
            "0110" => (22, 2),
            "1000" => (24, 2),
            "0010" => (26, 2),
            "0100" => (28, 2),
            "0001" => (30, 2),
            "0000" if material_fixes => (40, 2),
            _ => (0, 0),
        };
        if mat.eq_ignore_ascii_case("small pipes") {
            let framework = assets.load_member("frameWork");
            let target = &mut frames.layers[layer * 10 + 5];
            target.paint(
                framework.as_ref(),
                LRect {
                    l: 0,
                    t: 0,
                    r: 20,
                    b: 20,
                },
                item.cell_rect(0),
                None,
            );
        }
    } else {
        gt_pos = match geo {
            GeoType::SlopeLeftUp => (32, 2),
            GeoType::SlopeRightUp => (34, 2),
            GeoType::SlopeRightDown => (36, 2),
            GeoType::SlopeLeftDown => (38, 2),
            GeoType::Platform if material_fixes => (42, 2),
            GeoType::Glass if material_fixes => (44, 2),
            _ => (0, 0),
        };
    }

    let mat_lower = mat.to_ascii_lowercase();
    let member = match mat_lower.as_str() {
        "small pipes" => "pipeTiles2",
        "trash" => "trashTiles3",
        "large trash" => "largeTrashTiles",
        "mega trash" => "largeTrashTiles",
        "dirt" => "dirtTiles",
        "sandy dirt" => "sandyDirtTiles",
        _ => return Ok(()),
    };
    let image = assets.load_member(member);
    let dest = item.cell_rect(10);
    let dp = layer as i32 * 10;
    for start_layer in [dp + 2, dp + 7] {
        let rnd = rng.random(4) as usize;
        let gt_v = [2, 4, 6, 8][rnd - 1];
        let src = LRect {
            l: (gt_pos.0 - 1) * 20 + 1 - 10,
            t: (gt_v - 1) * 20 + 1 - 10,
            r: gt_pos.0 * 20 + 1 + 10,
            b: gt_v * 20 + 1 + 10,
        };
        for depth in start_layer..=start_layer + 1 {
            if depth == dp {
                continue;
            }
            frames.paint_layer(depth as usize, image.as_ref(), src, dest, None);
        }
    }

    if mat_lower == "trash" && (geo != GeoType::Glass || !material_fixes) {
        let image = assets.load_member("assortedTrash");
        let middle = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
        for _ in 0..3 {
            let target_rand = dp + rng.random(9);
            let gt = rng.random(48) as i32;
            let pos = middle - Vec2::new(11.0, 11.0)
                + Vec2::new(rng.random(21) as f32, rng.random(21) as f32);
            let rct = LRect {
                l: pos.x as i32 - 25,
                t: pos.y as i32 - 25,
                r: pos.x as i32 + 25,
                b: pos.y as i32 + 25,
            };
            let quad = rct.rotated_quad(rng.random(360) as f32);
            let src = LRect {
                l: (gt - 1) * 50 + 1,
                t: 1,
                r: gt * 50 + 1,
                b: 51,
            };
            let color = [
                ColorRGB::RED,
                ColorRGB::new(0, 255, 0),
                ColorRGB::new(0, 0, 255),
            ][rng.random(3) as usize - 1];
            if target_rand != dp {
                frames.paint_layer_quad(
                    target_rand as usize,
                    image.as_ref(),
                    quad,
                    src,
                    Some(color),
                );
            }
        }
    }
    Ok(())
}

use std::collections::HashSet;

use anyhow::{Context, Result};

use crate::database;
use crate::image_util::ImageRGB;
use crate::level::{GeoType, Level};
use crate::render::rng::Rng;
use crate::render::seed;
use crate::render::stages::structs::{LayerFrames, RENDER_COLS, RENDER_ROWS};
use crate::geometry::{IVec2, UVec2};
use crate::render::do_render::AssetStore;
use super::tiles;

/// Port of C# `renderTileMaterial` for the Random Machines material. The whole
/// material group is one RNG scope; every anchor tile gets its own seed scope.
pub(super) fn draw_group(
    frames: &mut LayerFrames,
    front: &mut ImageRGB,
    level: &Level,
    layer: usize,
    camera_tile_pos: IVec2,
    material_fixes: bool,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let width = level.get_width();
    let height = level.get_height();
    let group_seed = seed::for_layer(level.tile_seed as u32, layer);
    let mut group_scope = rng.scoped(group_seed);
    let rng = &mut *group_scope;

    let mut tls_ordered: Vec<(i32, UVec2)> = Vec::new();
    for x in 0..width {
        for y in 0..height {
            let cell = level.get_level_cell(layer, x, y);
            let geo = cell.geo;
            if geo == GeoType::Air || cell.tile_head.is_some() || cell.tile.is_some() {
                continue;
            }
            let material = level.material_id(cell);
            if !database::material_database()
                .name_eq_ignore_ascii_case(material, "Random Machines")?
            {
                continue;
            }
            let key = rng.random((width + height) as i32);
            let point = UVec2::new(x, y);
            if geo == GeoType::Solid || material_fixes {
                tls_ordered.push((key, point));
            }
        }
    }
    tls_ordered.sort_by_key(|(key, point)| (*key, point.x, point.y));
    let mut tls: Vec<UVec2> = tls_ordered.into_iter().map(|(_, point)| point).collect();

    let categories = database::tile_database().categories();
    let missing_machine_tiles = categories
        .iter()
        .find(|category| category.name.eq_ignore_ascii_case("LB Missing Machine"))
        .map(|category| category.tiles());

    if material_fixes {
        let count = tls.len();
        let mut keep = vec![true; count];
        for q in 0..count {
            let index = count - 1 - q;
            let point = tls[index];
            let geo = level.cell_geo(
                IVec2::new(point.x as i32, point.y as i32),
                layer,
            );
            let tile_index = match geo {
                GeoType::SlopeRightUp => Some(0usize),
                GeoType::SlopeLeftUp => Some(1),
                GeoType::SlopeRightDown => Some(3),
                GeoType::SlopeLeftDown => Some(2),
                GeoType::Platform => Some(4),
                _ => None,
            };
            if let Some(tile_index) = tile_index {
                if let Some(tiles) = missing_machine_tiles {
                    if let Some(tile) = tiles.get(tile_index) {
                        let q = i32::try_from(point.x).context("machine x fits i32")?
                            - camera_tile_pos.x;
                        let c = i32::try_from(point.y).context("machine y fits i32")?
                            - camera_tile_pos.y;
                        if q >= 0 && c >= 0 {
                            tiles::draw_tile_at_front(
                                frames,
                                front,
                                level,
                                layer,
                                camera_tile_pos,
                                IVec2::new(point.x as i32, point.y as i32),
                                tile,
                                rng, assets
                            )?;
                        }
                    }
                }
                keep[index] = false;
            } else if geo != GeoType::Solid {
                keep[index] = false;
            }
        }
        tls = tls
            .into_iter()
            .enumerate()
            .filter_map(|(index, point)| keep[index].then_some(point))
            .collect();
    }

    let tls_block: HashSet<UVec2> = tls.iter().copied().collect();
    let grab_categories = [
        "Machinery",
        "Machinery2",
        "Small machine",
        "LB Machinery",
        "Custom Random Machines",
    ];
    let forbidden = [
        "Feather Box - W",
        "Feather Box - E",
        "Piston Arm",
        "Vertical Conveyor Belt A",
        "Piston Head No Cage",
        "Conveyor Belt Holder Only",
        "Conveyor Belt Wheel Only",
        "Drill Valve",
    ];
    let mut random_machines: Vec<Vec<Vec<(usize, usize)>>> = vec![vec![Vec::new(); 9]; 9];
    for grab_name in grab_categories {
        for (category_index, category) in categories.iter().enumerate() {
            if !category.name.eq_ignore_ascii_case(grab_name) {
                continue;
            }
            for (tile_index, tile) in category.tiles().iter().enumerate() {
                if tile.width <= 8
                    && tile.height <= 8
                    && !tile.has_second_layer()
                    && !forbidden
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(&tile.name))
                {
                    random_machines[tile.width][tile.height].push((category_index, tile_index));
                }
            }
        }
    }

    rng.set_seed(group_seed);
    let mut deleted: HashSet<UVec2> = HashSet::new();
    for &anchor in &tls {
        let mut anchor_scope = rng.scoped(seed::for_cell(
            level.tile_seed as u32,
            width,
            layer,
            anchor.x,
            anchor.y,
        ));
        let rng = &mut *anchor_scope;
        if deleted.contains(&anchor) {
            continue;
        }
        let mut random_order: Vec<(i32, usize, usize)> = Vec::new();
        for w in 1..=8 {
            for h in 1..=8 {
                for &(category_index, tile_index) in &random_machines[w][h] {
                    random_order.push((rng.random(1000), category_index, tile_index));
                }
            }
        }
        random_order
            .sort_by_key(|(key, category_index, tile_index)| (*key, *category_index, *tile_index));
        for (_, category_index, tile_index) in random_order {
            let tile = &categories[category_index].tiles()[tile_index];
            let mut legal = true;
            let mut required_cells = Vec::new();
            for a in 0..tile.width {
                for b in 0..tile.height {
                    let test_point = anchor + UVec2::new(a, b);
                    let spec = tile.get_requirement(a, b);
                    if !tls_block.contains(&test_point) {
                        legal = false;
                        break;
                    }
                    if spec > -1 {
                        if deleted.contains(&test_point) {
                            legal = false;
                            break;
                        }
                        let Ok(required_geo) = GeoType::try_from(i32::from(spec)) else {
                            legal = false;
                            break;
                        };
                        if level.cell_geo(
                            IVec2::new(test_point.x as i32, test_point.y as i32),
                            layer,
                        ) != required_geo
                        {
                            legal = false;
                            break;
                        }
                        required_cells.push(test_point);
                    }
                }
                if !legal {
                    break;
                }
            }
            if legal {
                let root = anchor
                    + UVec2::new(
                        usize::try_from(tile.center_x).context("tile center x fits usize")?,
                        usize::try_from(tile.center_y).context("tile center y fits usize")?,
                    );
                let q = i32::try_from(root.x).context("machine root x fits i32")?
                    - camera_tile_pos.x;
                let c = i32::try_from(root.y).context("machine root y fits i32")?
                    - camera_tile_pos.y;
                if q >= 0 && c >= 0 && q < RENDER_COLS as i32 && c < RENDER_ROWS as i32 {
                    tiles::draw_tile_at_front(
                        frames,
                        front,
                        level,
                        layer,
                        camera_tile_pos,
                        IVec2::new(root.x as i32, root.y as i32),
                        tile,
                        rng, assets
                    )?;
                }
                for cell in required_cells {
                    deleted.insert(cell);
                }
                break;
            }
        }
    }
    Ok(())
}

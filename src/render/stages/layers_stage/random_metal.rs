//! Random Metal and Random Metals materials.

use std::collections::HashSet;

use anyhow::Result;

use crate::database;
use crate::level::{GeoType, Level};
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, UVec2};
use crate::render::do_render::AssetStore;
use super::tiles;

const RANDOM_METAL_NEEDED: [&str; 7] = [
    "Small Metal",
    "Metal Floor",
    "Square Metal",
    "Big Metal",
    "Big Metal Marked",
    "Four Holes",
    "Cross Beam Intersection",
];

const RANDOM_METALS_ALLOWED: [&str; 10] = [
    "Small Metal",
    "Metal Floor",
    "Square Metal",
    "Big Metal",
    "Big Metal Marked",
    "C Beam Horizontal AA",
    "C Beam Horizontal AB",
    "C Beam Vertical AA",
    "C Beam Vertical BA",
    "Plate 2",
];

const RANDOM_METALS_CATEGORIES: [&str; 3] = ["Metal", "Metal construction", "Plate"];

pub(super) fn draw(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[super::DrawItem],
    camera_tile_pos: IVec2,
    material: &str,
    rng: &mut Rng,
    assets: &mut AssetStore,
) -> Result<()> {
    let mut anchors: Vec<UVec2> = Vec::new();
    let mut tls_block: HashSet<UVec2> = HashSet::new();
    for item in items {
        if level.get_level_cell(layer, item.ax, item.ay).geo != GeoType::Solid {
            continue;
        }
        let point = UVec2::new(item.ax, item.ay);
        anchors.push(point);
        tls_block.insert(point);
    }
    if anchors.is_empty() {
        return Ok(());
    }

    let categories = database::tile_database().categories();
    let mut candidates: Vec<Vec<Vec<(usize, usize)>>> = vec![vec![Vec::new(); 9]; 9];
    if material.eq_ignore_ascii_case("Random Metals") {
        for (category_index, category) in categories.iter().enumerate() {
            if !RANDOM_METALS_CATEGORIES
                .iter()
                .any(|name| category.name.eq_ignore_ascii_case(name))
            {
                continue;
            }
            for (tile_index, tile) in category.tiles().iter().enumerate() {
                if tile.width <= 8
                    && tile.height <= 8
                    && tile.requirements2.is_none()
                    && RANDOM_METALS_ALLOWED
                        .iter()
                        .any(|name| tile.name.eq_ignore_ascii_case(name))
                {
                    candidates[tile.width][tile.height].push((category_index, tile_index));
                }
            }
        }
    } else {
        for (category_index, category) in categories.iter().enumerate() {
            for (tile_index, tile) in category.tiles().iter().enumerate() {
                let needed = tile
                    .tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("randomMetal"))
                    || RANDOM_METAL_NEEDED
                        .iter()
                        .any(|name| tile.name.eq_ignore_ascii_case(name));
                if needed && tile.width <= 8 && tile.height <= 8 {
                    candidates[tile.width][tile.height].push((category_index, tile_index));
                }
            }
        }
    }

    let mut deleted: HashSet<UVec2> = HashSet::new();
    for anchor in anchors {
        if deleted.contains(&anchor) {
            continue;
        }
        let mut order: Vec<(i32, usize, usize)> = Vec::new();
        for width in 1..=8 {
            for height in 1..=8 {
                for &(category_index, tile_index) in &candidates[width][height] {
                    order.push((rng.random(1000), category_index, tile_index));
                }
            }
        }
        order.sort_by_key(|(key, category_index, tile_index)| (*key, *category_index, *tile_index));
        for (_, category_index, tile_index) in order {
            let tile = &categories[category_index].tiles()[tile_index];
            let mut legal = true;
            let mut required_cells: Vec<UVec2> = Vec::new();
            for a in 0..tile.width {
                for b in 0..tile.height {
                    let test_point = anchor + UVec2::new(a, b);
                    if !tls_block.contains(&test_point) {
                        legal = false;
                        break;
                    }
                    let spec = tile.get_requirement(a, b);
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
            if !legal {
                continue;
            }
            let root = anchor
                + UVec2::new(
                    usize::try_from(tile.center_x).unwrap_or(0),
                    usize::try_from(tile.center_y).unwrap_or(0),
                );
            tiles::draw_tile_at(
                frames,
                level,
                layer,
                camera_tile_pos,
                IVec2::new(root.x as i32, root.y as i32),
                tile,
                rng, assets
            )?;
            for cell in required_cells {
                deleted.insert(cell);
            }
            break;
        }
    }
    Ok(())
}

//! Chaotic Greeble material placement.

use std::collections::HashSet;

use anyhow::Result;

use crate::database;
use crate::level::{GeoType, Level};
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, UVec2};
use crate::render::do_render::AssetStore;
use super::tiles;

pub(super) fn draw(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[super::DrawItem],
    camera_tile_pos: IVec2,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let mut remaining: Vec<UVec2> = items
        .iter()
        .map(|item| UVec2::new(item.ax, item.ay))
        .collect();
    if remaining.is_empty() {
        return Ok(());
    }
    let initial_count = remaining.len();
    let categories = database::tile_database().categories();
    let mut candidates: Vec<(usize, usize)> = Vec::new();
    for (category_index, category) in categories.iter().enumerate() {
        for (tile_index, tile) in category.tiles().iter().enumerate() {
            if tile
                .tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("notChaos"))
                || !tile.requirements.iter().any(|&spec| spec > 0)
            {
                continue;
            }
            candidates.push((category_index, tile_index));
        }
    }
    if candidates.is_empty() {
        return Ok(());
    }

    let mut available: HashSet<UVec2> = remaining.iter().copied().collect();
    for _ in 0..initial_count {
        if remaining.is_empty() {
            break;
        }
        let anchor_index = (rng.random(remaining.len() as i32) - 1) as usize;
        let anchor = remaining[anchor_index];
        let mut order: Vec<(i32, usize, usize)> = candidates
            .iter()
            .map(|&(category_index, tile_index)| (rng.random(10000), category_index, tile_index))
            .collect();
        order.sort_by_key(|(key, category_index, tile_index)| (*key, *category_index, *tile_index));
        for (_, category_index, tile_index) in order {
            let tile = &categories[category_index].tiles()[tile_index];
            let mut legal = true;
            let mut required: Vec<UVec2> = Vec::new();
            for a in 0..tile.width {
                for b in 0..tile.height {
                    let spec = tile.get_requirement(a, b);
                    if spec <= 0 {
                        continue;
                    }
                    let test_point = anchor + UVec2::new(a, b);
                    if !available.contains(&test_point) {
                        legal = false;
                        break;
                    }
                    let Ok(required_geo) = GeoType::try_from(i32::from(spec)) else {
                        legal = false;
                        break;
                    };
                    let geo = level.cell_geo(
                        IVec2::new(test_point.x as i32, test_point.y as i32),
                        layer,
                    );
                    if geo != required_geo
                        && geo != GeoType::Solid
                        && geo != GeoType::ShortcutEntrance
                    {
                        legal = false;
                        break;
                    }
                    required.push(test_point);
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
            for cell in required {
                available.remove(&cell);
            }
            remaining.retain(|point| available.contains(point));
            break;
        }
    }
    Ok(())
}

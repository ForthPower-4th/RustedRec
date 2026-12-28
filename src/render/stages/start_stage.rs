use super::structs::ShortcutKind;
use crate::database;
use crate::geometry::{IVec2, TILE_SIZE, UVec2};
use crate::level::{GeoType, Level, LevelObject};
use crate::render::stages::layers_stage::LayersStage;
use crate::render::stages::structs::SolidMatrix;
use anyhow::{Context, Result};
use pathfinding::prelude::bfs_reach;
use std::collections::HashMap;

pub struct StartStage;
impl StartStage {
    fn creates_shortcuts(level: &Level) -> HashMap<UVec2, ShortcutKind> {
        let width = level.get_width();
        let height = level.get_height();
        let mut shortcuts: HashMap<UVec2, ShortcutKind> = HashMap::new();
        for start_x in 1..width.saturating_sub(1) {
            for start_y in 1..height.saturating_sub(1) {
                let cell = level.get_level_cell(0, start_x, start_y);
                if !cell.has(LevelObject::SHORTCUT_MARK) {
                    continue;
                }
                const DIRS: [IVec2; 4] = [
                    IVec2::new(-1, 0),
                    IVec2::new(0, -1),
                    IVec2::new(1, 0),
                    IVec2::new(0, 1),
                ];
                let start = IVec2::new(start_x as i32, start_y as i32);
                let iter = bfs_reach(start, |pos: &IVec2| {
                    let pos = *pos;
                    DIRS.into_iter().filter_map(move |dir| {
                        let next = pos + dir;
                        if next.x < 0
                            || next.y < 0
                            || next.x >= width as i32
                            || next.y >= height as i32
                        {
                            return None;
                        }
                        Some(next)
                    })
                });
                let kind = iter
                    .skip(1)
                    .take(1000)
                    .find_map(|each| {
                        let neighbor = level.get_level_cell(0, each.x as usize, each.y as usize);
                        [
                            (LevelObject::ENTRANCE, ShortcutKind::PlayerHole),
                            (LevelObject::CREATURE_DEN, ShortcutKind::LizardHole),
                            (LevelObject::WHACK_A_MOLE_HOLE, ShortcutKind::Whamh),
                            (LevelObject::SCAVENGER_HOLE, ShortcutKind::ScavengerHole),
                            (LevelObject::SHORTCUT_MARK, ShortcutKind::ShortCut),
                        ]
                        .into_iter()
                        .find_map(|(possible_object, kind)| {
                            neighbor
                                .level_object
                                .contains(possible_object)
                                .then_some(kind)
                        })
                    })
                    .unwrap_or(ShortcutKind::ShortCut);
                shortcuts.insert(UVec2::new(start_x, start_y), kind);
            }
        }
        shortcuts
    }
    fn build_solid_matrix(
        level: &Level,
        is_trash_and_small_pipes_nonsolid: bool,
        is_invisible_solid: bool,
    ) -> Result<SolidMatrix> {
        let width = level.get_width();
        let height = level.get_height();
        let mut non_solid_tile_sets: Vec<&str> = Vec::new();
        if is_trash_and_small_pipes_nonsolid {
            non_solid_tile_sets.push("Small Pipes");
            non_solid_tile_sets.push("Trash");
        }
        if !is_invisible_solid {
            non_solid_tile_sets.push("Invisible");
        }
        let mut matrix: Box<[bool]> = vec![false; width * height * 3].into_boxed_slice();
        for layer in 0..3 {
            for x in 0..width {
                for y in 0..height {
                    let cell = level.get_level_cell(layer, x, y);
                    if cell.geo != GeoType::Solid || cell.has(LevelObject::CRACK) {
                        continue;
                    }
                    let solid = match cell.tile_head {
                        Some(tile) => !tile.has_tag("nonSolid"),
                        None => match &cell.tile {
                            Some(body) => {
                                let root = level.get_level_cell(
                                    body.tile_layer,
                                    body.tile_root_x,
                                    body.tile_root_y,
                                );
                                root.tile_head.is_none_or(|tile| !tile.has_tag("nonSolid"))
                            }
                            None => {
                                let material = level.material_id(cell);
                                let info = database::material_database()
                                    .get(material)
                                    .context("unknown material id {material}")?;
                                !non_solid_tile_sets.contains(&info.name.as_str())
                            }
                        },
                    };
                    matrix[layer * width * height + x * height + y] = solid;
                }
            }
        }
        Ok(SolidMatrix::new(width, height, matrix))
    }
    fn set_up_camera(level: &Level, camera_index: usize) -> Result<(IVec2, UVec2)> {
        let camera = level
            .get_cameras()
            .get(camera_index)
            .context(format!("level does not have camera index {camera_index}"))?;
        let tile = TILE_SIZE as f32;
        let camera = camera.position * tile;
        let tile_x = (camera.x / tile - 0.49999).round() as i32;
        let tile_y = (camera.y / tile - 0.49999).round() as i32;
        let pixel_x = (camera.x - tile_x as f32 * tile).round() as i32;
        let pixel_y = (camera.y - tile_y as f32 * tile).round() as i32;
        let tile_pos = IVec2::new(tile_x - 15, tile_y - 10);
        let camera_pixel_pos = UVec2::new(
            usize::try_from(pixel_x).context("camera pixel x must be non-negative")?,
            usize::try_from(pixel_y).context("camera pixel y must be non-negative")?,
        );
        Ok((tile_pos, camera_pixel_pos))
    }
    pub fn new(
        level: &Level,
        camera_index: usize,
        is_trash_and_small_pipes_solid: bool,
        is_invisible_solid: bool,
        material_fixes: bool,
        not_trash_prop_fix: bool,
    ) -> Result<LayersStage> {
        let (camera_tile_pos, camera_pixel_pos) = Self::set_up_camera(level, camera_index)?;
        Ok(LayersStage {
            solid_matrix: Self::build_solid_matrix(
                level,
                is_trash_and_small_pipes_solid,
                is_invisible_solid,
            )?,
            shortcuts: Self::creates_shortcuts(level),
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
            material_fixes,
            invisible_material_fix: is_invisible_solid,
            not_trash_prop_fix,
        })
    }
}

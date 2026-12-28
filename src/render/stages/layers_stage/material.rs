use anyhow::{Context, Result};

use crate::database;
use crate::database::material_database::{MaterialInfo, RenderType};
use crate::database::prop_database::PropInit;
use crate::geometry::{IVec2, TILE_SIZE};
use crate::image_util::ImageRGB;
use crate::level::{GeoType, Level};
use crate::render::do_render::AssetStore;
use crate::render::rng::Rng;
use crate::render::stages::prop_stage::GeneratedProp;
use crate::render::stages::structs::LayerFrames;
use crate::render::stages::structs::SolidMatrix;

use super::{
    DrawItem, ceramic, custom_material, debris, pipe_materials, random_machine, rocks, tile_set,
    tiles, trash,
};

pub(super) fn draw_group(
    frames: &mut LayerFrames,
    front: &mut ImageRGB,
    level: &Level,
    solid_matrix: &SolidMatrix,
    layer: usize,
    items: &[DrawItem],
    info: &MaterialInfo,
    camera_tile_pos: IVec2,
    material_fixes: bool,
    invisible_material_fix: bool,
    trash_props: &[&'static PropInit],
    mega_trash_props: &[&'static PropInit],
    generated_props: &mut Vec<GeneratedProp>,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let assets = assets;
    match info.render_type {
        RenderType::Tiles if info.name.eq_ignore_ascii_case("Random Machines") => {
            random_machine::draw_group(
                frames,
                front,
                level,
                layer,
                camera_tile_pos,
                material_fixes,
                rng, assets
            )?;
            return Ok(());
        }
        RenderType::Tiles => {
            tiles::draw(
                frames,
                level,
                layer,
                items,
                &info.name,
                camera_tile_pos,
                material_fixes,
                rng, assets
            )?;
            return Ok(());
        }
        RenderType::PipeType => {
            for item in items {
                let cell = level.get_level_cell(layer, item.ax, item.ay);
                if cell.geo != GeoType::Air {
                    rocks::draw_pipe_material(
                        frames,
                        level,
                        layer,
                        *item,
                        &info.name,
                        material_fixes,
                        rng, assets
                    )?;
                }
            }
            return Ok(());
        }
        RenderType::LargeTrashType => {
            for item in items {
                let cell = level.get_level_cell(layer, item.ax, item.ay);
                let geom = cell.geo;
                let slope_or_platform = matches!(
                    geom,
                    GeoType::SlopeRightUp
                        | GeoType::SlopeLeftUp
                        | GeoType::SlopeRightDown
                        | GeoType::SlopeLeftDown
                        | GeoType::Platform
                );
                if material_fixes && slope_or_platform {
                    rocks::draw_pipe_material(
                        frames,
                        level,
                        layer,
                        *item,
                        &info.name,
                        material_fixes,
                        rng, assets
                    )?;
                }
                if geom == GeoType::Solid || (material_fixes && slope_or_platform) {
                    trash::draw_large_trash_type_tile(
                        frames,
                        front,
                        level,
                        layer,
                        *item,
                        material_fixes,
                        trash_props,
                        generated_props,
                        rng, assets
                    )?;
                }
            }
            return Ok(());
        }
        RenderType::RockType => {
            for item in items {
                rocks::draw_rock_type(frames, level, layer, *item, &info.name, false, rng, assets)?;
            }
            return Ok(());
        }
        RenderType::RoughRock => {
            for item in items {
                rocks::draw_rough_rock(
                    frames,
                    level,
                    layer,
                    *item,
                    &info.name,
                    material_fixes,
                    rng, assets
                )?;
            }
            return Ok(());
        }
        RenderType::RidgeType => {
            for item in items {
                rocks::draw_ridge(frames, level, layer, *item, rng, assets);
            }
            return Ok(());
        }
        RenderType::Wv => {
            for item in items {
                rocks::draw_wv(frames, level, layer, *item, &info.name, assets);
            }
            return Ok(());
        }
        RenderType::MegaTrashType => {
            for item in items {
                debris::draw_mega_trash(
                    frames,
                    level,
                    layer,
                    *item,
                    material_fixes,
                    mega_trash_props,
                    generated_props,
                    rng, assets
                )?;
            }
            return Ok(());
        }
        RenderType::DirtType => {
            for item in items {
                debris::draw_dirt(frames, level, layer, *item, camera_tile_pos, rng, assets);
            }
            return Ok(());
        }
        RenderType::Sandy => {
            for item in items {
                debris::draw_sandy(frames, level, layer, *item, &info.name, rng, assets);
            }
            return Ok(());
        }
        RenderType::CustomUnified | RenderType::CustomAutofit | RenderType::CustomPattern => {
            if custom_material::draw_unified(
                frames,
                front,
                level,
                layer,
                items,
                info,
                camera_tile_pos,
                rng, assets
            )? {
                return Ok(());
            }
        }
        RenderType::CeramicType | RenderType::CeramicAType | RenderType::CeramicBType => {
            let variant = match info.render_type {
                RenderType::CeramicAType => ceramic::CeramicVariant::ColorA,
                RenderType::CeramicBType => ceramic::CeramicVariant::ColorB,
                _ => ceramic::CeramicVariant::Default,
            };
            for item in items {
                ceramic::draw(frames, level, layer, *item, material_fixes, variant, rng, assets);
            }
            return Ok(());
        }
        RenderType::InvisibleI if !invisible_material_fix => {
            for depth in 0..10 {
                let target = frames.layer_mut(layer, depth);
                for item in items {
                    tile_set::draw(
                        target,
                        None,
                        level,
                        *item,
                        depth,
                        material_fixes,
                        &assets,
                    )?;
                }
            }
            return Ok(());
        }
        RenderType::InvisibleI => return Ok(()),
        RenderType::DensePipeType => {
            for item in items {
                pipe_materials::draw_dense_pipes(
                    frames,
                    level,
                    solid_matrix,
                    layer,
                    *item,
                    &info.name,
                    material_fixes,
                    rng, assets
                );
            }
            return Ok(());
        }
        RenderType::RandomPipesType => {
            for item in items {
                pipe_materials::draw_random_pipes(
                    frames,
                    level,
                    solid_matrix,
                    layer,
                    *item,
                    &info.name,
                    rng, assets
                );
            }
            return Ok(());
        }
        _ => {}
    }

    for depth in 0..10 {
        if depth == 0 {
            // Base tile sets go through the front image; the base layer is
            // passed separately so textures and slope cut-outs stay under it.
            for item in items {
                draw(
                    front,
                    Some(&mut frames.layers[layer * 10]),
                    level,
                    *item,
                    depth,
                    material_fixes,
                    &assets,
                )?;
            }
        } else {
            let target = frames.layer_mut(layer, depth);
            for item in items {
                draw(target, None, level, *item, depth, material_fixes, &assets)?;
            }
        }
    }

    // C# `drawATileMaterial` runs the material's normal tile-set pass and then
    // its per-material special branches. Stained Glass is the one unified
    // material with such a branch.
    if info.name.eq_ignore_ascii_case("Stained Glass") {
        tile_set::draw_stained_glass(frames, front, level, layer, items, rng, assets)?;
    }
    Ok(())
}

pub(super) fn draw(
    target: &mut ImageRGB,
    under: Option<&mut ImageRGB>,
    level: &Level,
    item: DrawItem,
    depth: usize,
    material_fixes: bool,
    assets: &AssetStore,
) -> Result<()> {
    let cell = level.get_level_cell(item.layer, item.ax, item.ay);
    if cell.geo == GeoType::Air {
        return Ok(());
    }
    let material = level.material_id(cell);
    let Some(info) = database::material_database().get(material) else {
        return Ok(());
    };
    match info.render_type {
        RenderType::Unified => {
            if cell.geo == GeoType::Solid || cell.geo.is_slope() || cell.geo == GeoType::Platform {
                tile_set::draw(target, under, level, item, depth, material_fixes, assets)?;
            }
        }
        RenderType::Tiles => {}
        _ => {
            if depth == 0 {
                let tile_size = i32::try_from(TILE_SIZE).context("tile size fits i32")?;
                let x = i32::try_from(item.q).context("material x fits i32")? * tile_size;
                let y = i32::try_from(item.c).context("material y fits i32")? * tile_size;
                target.fill_rect(x, y, TILE_SIZE, TILE_SIZE, info.color);
            }
        }
    }
    Ok(())
}

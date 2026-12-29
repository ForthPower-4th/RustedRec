
mod assets_loader;
pub(crate) use assets_loader::AssetStore;
use crate::render::gpu::prewarm_gpu_context;
use crate::render::stages::start_stage::StartStage;
use rayon::prelude::*;
use std::path::Path;

use crate::database::drizzle_configs_loader::DRIZZLE_CONFIG;
use crate::image_util::ImageRGB;
use crate::level::{load_level_from_lingo, Level, LevelLoadResult};
use crate::render::rng::Rng;
use anyhow::{bail, Context, Result};

/// Render every camera of every supplied level concurrently. The returned
/// vector follows input level order; each entry contains that level's camera
/// images and the level text from its first camera. A level that fails to load
/// or render produces an `Err` in its input position; other levels still run.
pub fn render_levels<'a>(
    data: Vec<(String, &'a str, Option<&'a Path>)>,
) -> Result<Vec<Result<(Vec<ImageRGB>, String)>>> {
    let mut loaded: Vec<(usize, LevelLoadResult)> = Vec::new();
    let mut outcomes: Vec<Option<Result<(Vec<ImageRGB>, String)>>> =
        (0..data.len()).map(|_| None).collect();

    for (input_index, (level_name, level_data, lightmap_path)) in
        data.into_iter().enumerate()
    {
        match load_level_from_lingo(level_name, level_data, lightmap_path) {
            Ok(level_result) => {
                warn_unrecognized_assets(&level_result);
                loaded.push((input_index, level_result));
            }
            Err(error) => {
                outcomes[input_index] = Some(Err(error));
            }
        }
    }

    // Each level has its own strong asset cache, while every camera of that
    // level shares the same cache handle.
    let asset_stores: Vec<AssetStore> = (0..loaded.len()).map(|_| AssetStore::new()).collect();

    let mut cameras = Vec::new();
    for (loaded_index, (_, level_result)) in loaded.iter().enumerate() {
        let camera_count = level_result.level.get_cameras().len();
        for camera_index in 0..camera_count {
            cameras.push((
                loaded_index,
                CameraOnRender::new(
                    &level_result.level,
                    camera_index,
                    &asset_stores[loaded_index],
                )?,
            ));
        }
    }

    if !cameras.is_empty() {
        prewarm_gpu_context();
    }

    // `CameraOnRender` only holds shared references to the level and asset
    // store. Every camera gets its own stages/rng/output buffers, so the jobs
    // can run concurrently without cloning the level or the asset cache.
    let results = cameras
        .into_par_iter()
        .map(|(loaded_index, camera)| {
            (
                loaded_index,
                camera
                    .do_render()
                    .map(|(image, txt)| (image, txt)),
            )
        })
        .collect::<Vec<_>>();

    let mut per_level: Vec<Vec<Result<(ImageRGB, String)>>> = (0..loaded.len())
        .map(|_| Vec::new())
        .collect();
    for (loaded_index, result) in results {
        per_level[loaded_index].push(result);
    }

    for (loaded_index, (input_index, _)) in loaded.iter().enumerate() {
        let camera_results = std::mem::take(&mut per_level[loaded_index]);
        let outcome = camera_results.into_iter().collect::<Result<Vec<_>>>().map(
            |camera_outputs| {
                let mut images = Vec::with_capacity(camera_outputs.len());
                let mut txt = String::new();
                for (index, (image, camera_txt)) in camera_outputs.into_iter().enumerate() {
                    if index == 0 {
                        txt = camera_txt;
                    }
                    images.push(image);
                }
                (images, txt)
            },
        );
        outcomes[*input_index] = Some(outcome);
    }

    Ok(outcomes
        .into_iter()
        .map(|outcome| outcome.expect("every input level has an outcome"))
        .collect())
}

fn warn_unrecognized_assets(level: &LevelLoadResult) {
    if !level.had_unrecognized_assets {
        return;
    }
    eprintln!(
        "warning: level `{}` contains unrecognized assets: materials={:?}, tiles={:?}, props={:?}, effects={:?}",
        level.level.level_name,
        level.unrecognized_materials,
        level.unrecognized_tiles,
        level.unrecognized_props,
        level.unrecognized_effects,
    );
}

struct CameraOnRender<'a> {
    pub level_on_render: &'a Level,
    pub camera_index: usize,
    pub assets: &'a AssetStore,
}

impl<'a> CameraOnRender<'a> {
    pub fn new(
        level_on_render: &'a Level,
        camera_index: usize,
        assets: &'a AssetStore,
    ) -> Result<Self> {
        if !(0..level_on_render.get_cameras().len()).contains(&camera_index) {
            bail!("camera_index out of range");
        }
        Ok(Self {
            level_on_render,
            camera_index,
            assets,
        })
    }

    pub fn do_render(&self) -> Result<(ImageRGB, String)> {
        let level = self.level_on_render;
        let configs = &*DRIZZLE_CONFIG;
        let is_trash_and_pipes_solid = configs
            .bool_value("Trash and Small pipes non solid")
            .context(
                "cannot initialize rendering: editorConfig.txt missed 'Trash and Small pipes non solid' property",
            )?;
        let is_invisible_solid = configs
            .bool_value("Invisible material fix")
            .context(
                "cannot initialize rendering: editorConfig.txt missed 'Invisible material fix' property",
            )?;
        let grime_active = configs.bool_value("Grime").unwrap_or(false);
        let grime_on_gradients = configs.bool_value("Grime on gradients").unwrap_or(false);
        let bkg_fix = configs
            .bool_value("Gradients with BackgroundScenes fix")
            .unwrap_or(false);
        let material_fixes = configs.bool_value("Material fixes").unwrap_or(false);
        let not_trash_prop_fix = configs.bool_value("notTrashProp fix").unwrap_or(false);
        let mut rng = Rng::new();
        rng.set_seed(level.tile_seed as u32);

        // Set RUSTEDREC_PROFILE=1 to print per-stage timings to stderr.
        // let profile = std::env::var_os("RUSTEDREC_PROFILE").is_some();
        // let mut mark = std::time::Instant::now();
        // let mut lap = |name: &str| {
        //     if profile {
        //         eprintln!("{name}: {:?}", mark.elapsed());
        //     }
        //     mark = std::time::Instant::now();
        // };
        let level_name = &level.level_name;
        let assets = self.assets;

        let light_stage = StartStage::new(
            level,
            self.camera_index,
            is_trash_and_pipes_solid,
            is_invisible_solid,
            material_fixes,
            not_trash_prop_fix,
        )?
        .render_layers(level, &mut rng, assets)?
        .render_pre_props(level, &mut rng, assets)?
        .render_effect(level, &mut rng, assets)?
        .render_post_prop(level, &mut rng, assets)?;

        let finalize_stage = if level.has_sunlight {
            light_stage.render_light(level, assets)?
        } else {
            light_stage.skip_light(level, assets)?
        };

        let (image, txt) = finalize_stage
            .finalize(level, assets)
            .render_colors(grime_active, grime_on_gradients, bkg_fix)
            .into_image_with_text(level, level_name);
        Ok((image, txt))
    }
}

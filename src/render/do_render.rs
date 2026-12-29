
mod assets_loader;
pub(crate) use assets_loader::AssetStore;
use crate::render::gpu::{prewarm_gpu_context, warm_gpu_context};
use crate::render::stages::light_stage::LightStage;
use crate::render::stages::start_stage::StartStage;
use rayon::prelude::*;
use std::ops::Deref;
use std::path::Path;
use std::sync::Arc;

use crate::database::drizzle_configs_loader::DRIZZLE_CONFIG;
use crate::database::prop_database::PropInit;
use crate::image_util::ImageRGB;
use crate::level::{Level, load_level_from_lingo};
use crate::render::rng::Rng;
use anyhow::{Context, Result, bail};


pub fn render_all_cameras_from_data(
    data: &str,
    lightmap_path: Option<&Path>,
    level_name: String,
) -> Result<(Vec<ImageRGB>, String)> {
    let result = load_level_from_lingo(data, lightmap_path)?;
    if result.level.has_sunlight {
        prewarm_gpu_context();
    }
    let template = LevelOnRender::new(&result.level, level_name)?;
    let renderers: Vec<_> = (0..result.level.get_cameras().len())
        .map(|_| template.fork_for_camera())
        .collect();
    let results: Vec<Result<(ImageRGB, String)>> = renderers
        .into_par_iter()
        .enumerate()
        .map(|(camera_index, mut renderer)| {
            let image = renderer.do_render_with_camera_index(camera_index)?;
            Ok((image, renderer.txt))
        })
        .collect();

    let mut images = Vec::with_capacity(results.len());
    let mut txt = String::new();
    for (index, result) in results.into_iter().enumerate() {
        let (image, renderer_txt) = result?;
        if index == 0 {
            txt = renderer_txt;
        }
        images.push(image);
    }
    Ok((images, txt))
}

/// Development benchmark: prepare N cameras' post-prop stages, then run the
/// production GPU light stage for all cameras concurrently.
pub fn benchmark_light_cameras_from_data(
    data: &str,
    lightmap_path: Option<&Path>,
    level_name: String,
    camera_limit: Option<usize>,
) -> Result<std::time::Duration> {
    let result = load_level_from_lingo(data, lightmap_path)?;
    let camera_count = result.level.get_cameras().len();
    if camera_count == 0 {
        bail!("level has no cameras");
    }
    let wanted = camera_limit.unwrap_or(camera_count).min(camera_count);
    if wanted == 0 {
        bail!("camera limit must be at least one");
    }

    let mut renderer = LevelOnRender::new(&result.level, level_name)?;
    let mut stages = Vec::with_capacity(wanted);
    for camera_index in 0..wanted {
        stages.push(renderer.prepare_light_stage(camera_index)?);
    }
    let assets = renderer.asset_store.clone();
    let _ = assets.load_member_opt("hiveGrassGraf");
    let _ = assets.load_member_opt("hiveGrassGraf2");
    if result.level.has_sunlight {
        warm_gpu_context();
    }

    let start = std::time::Instant::now();
    stages.into_par_iter().for_each(|stage| {
        let mut assets = assets.clone();
        let _ = stage.render_light(&result.level, &mut assets);
    });
    Ok(start.elapsed())
}

// A process of render_written_by_llm_and_i_will_rewrite_it.
pub(crate) struct LevelOnRender<'a> {
    pub(crate) level: &'a Level,
    asset_store: AssetStore,
    level_name: String,
    pub(crate) txt: String,
}
impl Deref for LevelOnRender<'_> {
    type Target = Level;

    fn deref(&self) -> &Level {
        self.level
    }
}

impl<'a> LevelOnRender<'a> {
    pub(crate) fn config_bool(&self, key: &str) -> bool {
        DRIZZLE_CONFIG.bool_value(key).unwrap_or(false)
    }

    pub fn new(level: &'a Level, level_name: String) -> Result<Self> {
        Ok(Self {
            level,
            asset_store: AssetStore::new(),
            level_name,
            txt: String::new(),
        })
    }

    /// Run the common pre-light pipeline and stop at the `LightStage`.
    fn prepare_light_stage(&mut self, camera_index: usize) -> Result<LightStage> {
        let configs = &*DRIZZLE_CONFIG;
        let is_trash_and_pipes_solid = configs
            .bool_value("Trash and Small pipes non solid")
            .context("cannot prepare light: editorConfig.txt missed 'Trash and Small pipes non solid' property")?;
        let is_invisible_solid = configs
            .bool_value("Invisible material fix")
            .context("cannot prepare light: editorConfig.txt missed 'Invisible material fix' property")?;
        let material_fixes = configs.bool_value("Material fixes").unwrap_or(false);
        let not_trash_prop_fix = configs.bool_value("notTrashProp fix").unwrap_or(false);

        let mut rng = Rng::new();
        rng.set_seed(self.level.tile_seed as u32);

        let props_stage = StartStage::new(
            self.level,
            camera_index,
            is_trash_and_pipes_solid,
            is_invisible_solid,
            material_fixes,
            not_trash_prop_fix,
        )?
        .render_layers(self.level, &mut rng, &mut self.asset_store)?;
        let effects_stage = props_stage.pre(self, &mut rng)?;
        let effects_stage = effects_stage.render_effects(self, &mut rng)?;
        effects_stage.post(self, &mut rng)
    }

    /// Share the preloaded/on-demand asset cache with another camera while
    /// keeping its output text separate.
    fn fork_for_camera(&self) -> Self {
        Self {
            level: self.level,
            asset_store: self.asset_store.clone(),
            level_name: self.level_name.clone(),
            txt: String::new(),
        }
    }

    /// Load a member image on demand. The per-level store keeps it alive for
    /// the rest of this renderer.
    pub(crate) fn load_member(&self, name: &str) -> Option<Arc<ImageRGB>> {
        self.asset_store.load_member_opt(name)
    }

    /// Load a prop image through the prop-specific path rules and retain it
    /// for this renderer. Props can live under `Props/` or have a custom
    /// `Segment` filename, so they cannot be resolved by member name alone.
    pub(crate) fn load_prop_asset(&self, prop: &PropInit) -> Option<Arc<ImageRGB>> {
        self.asset_store.load_prop_asset(prop)
    }


    pub fn do_render_with_camera_index(&mut self, camera_index: usize) -> Result<ImageRGB> {
        let configs = &*DRIZZLE_CONFIG;
        let is_trash_and_pipes_solid = configs
            .bool_value("Trash and Small pipes non solid")
            .context("cannot initialize rendering: editorConfig.txt missed 'Trash and Small pipes non solid' property")?;
        let is_invisible_solid = configs
            .bool_value("Invisible material fix")
            .context("cannot initialize rendering: editorConfig.txt missed 'Invisible material fix' property")?;
        let grime_active = configs.bool_value("Grime").unwrap_or(false);
        let grime_on_gradients = configs.bool_value("Grime on gradients").unwrap_or(false);
        let bkg_fix = configs
            .bool_value("Gradients with BackgroundScenes fix")
            .unwrap_or(false);
        let material_fixes = configs.bool_value("Material fixes").unwrap_or(false);
        let not_trash_prop_fix = configs.bool_value("notTrashProp fix").unwrap_or(false);
        let mut rng = Rng::new();
        rng.set_seed(self.level.tile_seed as u32);

        // Set RUSTEDREC_PROFILE=1 to print per-stage timings to stderr.
        let profile = std::env::var_os("RUSTEDREC_PROFILE").is_some();
        let mut mark = std::time::Instant::now();
        let mut lap = |name: &str| {
            if profile {
                eprintln!("{name}: {:?}", mark.elapsed());
            }
            mark = std::time::Instant::now();
        };

        let props_stage = StartStage::new(
            self.level,
            camera_index,
            is_trash_and_pipes_solid,
            is_invisible_solid,
            material_fixes,
            not_trash_prop_fix,
        )?
        .render_layers(self.level, &mut rng, &mut self.asset_store)?;
        lap("layers");
        let effects_stage = props_stage.pre(self, &mut rng)?;
        lap("pre");
        let level = self.level;
        let level_name = self.level_name.clone();
        let skip_light = !level.has_sunlight;
        let mut assets = self.asset_store.clone();
        let finalize_stage = effects_stage.render_to_finalize(
            self,
            &mut rng,
            &mut assets,
            skip_light,
        )?;
        lap("light");
        let colors_stage = finalize_stage.finalize(level, &mut self.asset_store);
        lap("finalize");
        let colors_stage = colors_stage.render_colors(grime_active, grime_on_gradients, bkg_fix);
        lap("colors");
        let image = colors_stage.into_image_with_text(level, &level_name, &mut self.txt);
        Ok(image)
    }

}

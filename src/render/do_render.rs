use crate::render::stages::start_stage::StartStage;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::path::Path;
use std::sync::Arc;

use crate::database::drizzle_configs_loader::DRIZZLE_CONFIG;
use crate::database::loader;
use crate::database::prop_database::PropInit;
use crate::image_util::ImageRGB;
use crate::level::{Level, load_level_from_lingo};
use crate::render::rng::Rng;
use anyhow::{Context, Result};

pub fn render_camera_from_data(
    data: &str,
    lightmap_path: Option<&Path>,
    camera_index: usize,
) -> Result<ImageRGB> {
    let result = load_level_from_lingo(data, lightmap_path)?;
    let mut renderer = LevelOnRender::new(&result.level, camera_index)?;
    renderer.do_render()
}

pub fn render_all_cameras_from_data(
    data: &str,
    lightmap_path: Option<&Path>,
) -> Result<Vec<ImageRGB>> {
    let result = load_level_from_lingo(data, lightmap_path)?;
    let mut renderer = LevelOnRender::new(&result.level, 0)?;
    let mut images = Vec::with_capacity(result.level.get_cameras().len());
    for camera_index in 0..result.level.get_cameras().len() {
        images.push(renderer.do_render_with_camera_index(camera_index)?);
    }
    Ok(images)
}

pub fn render_all_cameras_from_data_with_name(
    data: &str,
    lightmap_path: Option<&Path>,
    level_name: &str,
) -> Result<(Vec<ImageRGB>, String)> {
    let result = load_level_from_lingo(data, lightmap_path)?;
    let mut renderer = LevelOnRender::new_with_name(&result.level, 0, level_name)?;
    let mut images = Vec::with_capacity(result.level.get_cameras().len());
    for camera_index in 0..result.level.get_cameras().len() {
        images.push(renderer.do_render_with_camera_index(camera_index)?);
    }
    Ok((images, renderer.txt))
}

pub fn render_camera_tile_only_from_data(
    data: &str,
    lightmap_path: Option<&Path>,
    camera_index: usize,
) -> Result<ImageRGB> {
    let result = load_level_from_lingo(data, lightmap_path)?;
    let mut renderer = LevelOnRender::new(&result.level, camera_index)?;
    renderer.skip_effects = true;
    renderer.do_render()
}

pub fn render_all_cameras_tile_only_from_data(
    data: &str,
    lightmap_path: Option<&Path>,
) -> Result<Vec<ImageRGB>> {
    let result = load_level_from_lingo(data, lightmap_path)?;
    let mut renderer = LevelOnRender::new(&result.level, 0)?;
    renderer.skip_effects = true;
    let mut images = Vec::with_capacity(result.level.get_cameras().len());
    for camera_index in 0..result.level.get_cameras().len() {
        images.push(renderer.do_render_with_camera_index(camera_index)?);
    }
    Ok(images)
}

#[derive(Eq, Hash, PartialEq)]
enum AssetKey {
    Member(String),
    Prop(usize),
}

// A process of render_written_by_llm_and_i_will_rewrite_it.
pub(crate) struct LevelOnRender<'a> {
    pub(crate) level: &'a Level,
    camera_index: usize,
    /// Strong references to assets preloaded for the level stages.
    pub(crate) assets: Vec<Arc<ImageRGB>>,
    /// Strong references to prop assets loaded on demand during rendering.
    loaded_assets: RefCell<HashMap<AssetKey, Arc<ImageRGB>>>,
    skip_effects: bool,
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

    pub fn new(level: &'a Level, camera_index: usize) -> Result<Self> {
        let mut this = Self {
            level,
            camera_index,
            assets: Vec::new(),
            loaded_assets: RefCell::new(HashMap::new()),
            skip_effects: false,
            level_name: String::new(),
            txt: String::new(),
        };
        this.preload_assets();
        Ok(this)
    }

    pub fn new_with_name(
        level: &'a Level,
        camera_index: usize,
        level_name: &str,
    ) -> Result<Self> {
        let mut this = Self::new(level, camera_index)?;
        this.level_name = level_name.to_owned();
        Ok(this)
    }

    fn preload_assets(&mut self) {
        let mut assets = loader().load_level_asset(self);
        assets.extend(
            [
                "shortCutArrows",
                "shortCutDots",
                "shortCut",
                "shortCutTile",
                "shortCutsGraf",
                "hiveGrassGraf",
                "hiveGrassGraf2",
                "smallAsianSigns",
                "smallAsianSignsStation",
                "bigSigns1",
                "bigSigns2",
                "bigSignGradient",
            ]
            .into_iter()
            .map(|name| loader().load_member(name)),
        );
        self.assets = assets;
        let material_assets = loader().load_level_material_assets(self.level);
        self.assets.extend(material_assets);
    }

    /// Load a cast member on demand and retain it until this renderer is
    /// dropped. The loader cache is weak, so the returned Arc must be stored
    /// here to keep the image alive for later prop draws.
    pub(crate) fn load_asset(&self, name: &str) -> Option<Arc<ImageRGB>> {
        let key = AssetKey::Member(name.to_ascii_lowercase());
        if let Some(image) = self.loaded_assets.borrow().get(&key) {
            return Some(Arc::clone(image));
        }
        let image = loader().load_member_opt(name)?;
        self.loaded_assets
            .borrow_mut()
            .insert(key, Arc::clone(&image));
        Some(image)
    }

    /// Load a prop's primary image on demand and retain it until this renderer
    /// is dropped.
    pub(crate) fn load_prop_asset(&self, prop: &PropInit) -> Option<Arc<ImageRGB>> {
        let key = AssetKey::Prop(prop as *const PropInit as usize);
        if let Some(image) = self.loaded_assets.borrow().get(&key) {
            return Some(Arc::clone(image));
        }
        let image = loader().load_prop_asset(prop)?;
        self.loaded_assets
            .borrow_mut()
            .insert(key, Arc::clone(&image));
        Some(image)
    }

    pub fn do_render(&mut self) -> Result<ImageRGB> {
        self.do_render_with_camera_index(self.camera_index)
    }

    pub fn do_render_with_camera_index(&mut self, camera_index: usize) -> Result<ImageRGB> {
        self.camera_index = camera_index;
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

        let props_stage = StartStage::new(
            self.level,
            camera_index,
            is_trash_and_pipes_solid,
            is_invisible_solid,
            material_fixes,
            not_trash_prop_fix,
        )?
        .render_layers(self.level, &mut rng)?;
        let effects_stage = if self.skip_effects {
            props_stage.skip_props()
        } else {
            props_stage.pre(self, &mut rng)?
        };
        let level = self.level;
        let level_name = self.level_name.clone();
        let image = if self.skip_effects {
            effects_stage
                .skip_effects(level)
                .skip_props()
                .render_light(level)
                .finalize(level)
                .render_colors(grime_active, grime_on_gradients, bkg_fix)
                .into_image_with_text(level, &level_name, &mut self.txt)
        } else {
            effects_stage
                .render_effects(self, &mut rng)?
                .post(self, &mut rng)?
                .render_light(level)
                .finalize(level)
                .render_colors(grime_active, grime_on_gradients, bkg_fix)
                .into_image_with_text(level, &level_name, &mut self.txt)
        };
        Ok(image)
    }
}

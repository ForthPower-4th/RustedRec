use crate::render::stages::start_stage::StartStage;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::ops::Deref;
use std::path::Path;
use std::sync::Arc;

use crate::database::prop_database::PropInit;
use crate::database::{get_data_path, loader};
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
    (0..result.level.get_cameras().len())
        .map(|camera_index| {
            let mut renderer = LevelOnRender::new(&result.level, camera_index)?;
            renderer.do_render()
        })
        .collect()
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
    (0..result.level.get_cameras().len())
        .map(|camera_index| {
            let mut renderer = LevelOnRender::new(&result.level, camera_index)?;
            renderer.skip_effects = true;
            renderer.do_render()
        })
        .collect()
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
    config: HashMap<String, bool>,
    /// Strong references to assets preloaded for the level stages.
    pub(crate) assets: Vec<Arc<ImageRGB>>,
    /// Strong references to prop assets loaded on demand during rendering.
    loaded_assets: RefCell<HashMap<AssetKey, Arc<ImageRGB>>>,
    skip_effects: bool,
}
impl Deref for LevelOnRender<'_> {
    type Target = Level;

    fn deref(&self) -> &Level {
        self.level
    }
}

impl<'a> LevelOnRender<'a> {
    pub(crate) fn config_bool(&self, key: &str) -> bool {
        self.config.get(key).copied().unwrap_or(false)
    }

    pub fn new(level: &'a Level, camera_index: usize) -> Result<Self> {
        let path = get_data_path().join("editorConfig.txt");
        let text = fs::read_to_string(&path)
            .context("cannot initialize rendering: data/editorConfig.txt missed")?;
        let config: HashMap<String, bool> = text
            .lines()
            .filter_map(|line| {
                let (name, value) = line.split_once(" : ")?;
                Some((name.to_owned(), value == "TRUE"))
            })
            .collect();

        let mut this = Self {
            level,
            camera_index,
            config,
            assets: Vec::new(),
            loaded_assets: RefCell::new(HashMap::new()),
            skip_effects: false,
            // grime_active: *values.get("Grime").context("cannot initialize rendering: editorConfig.txt missed 'Grime' property")?,
            // grime_on_gradients: *values.get("Grime on gradients").context("cannot initialize rendering: editorConfig.txt missed 'Grime on gradients' property")?,
            // material_fix: *values.get("Material fixes").context("cannot initialize rendering: editorConfig.txt missed 'Material fixes' property")?,
            // is_invisible_as_solid: *values.get("Invisible material fix").context("cannot initialize rendering: editorConfig.txt missed 'Invisible material fix' property")?,
        };
        this.preload_assets();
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
        let is_trash_and_pipes_solid = *self
            .config
            .get("Trash and Small pipes non solid")
            .context("cannot initialize rendering: editorConfig.txt missed 'Trash and Small pipes non solid' property")?;
        let is_invisible_solid = *self
            .config
            .get("Invisible material fix")
            .context("cannot initialize rendering: editorConfig.txt missed 'Invisible material fix' property")?;
        let grime_active = self.config.get("Grime").copied().unwrap_or(false);
        let grime_on_gradients = self
            .config
            .get("Grime on gradients")
            .copied()
            .unwrap_or(false);
        let bkg_fix = self
            .config
            .get("Gradients with BackgroundScenes fix")
            .copied()
            .unwrap_or(false);
        let material_fixes = self.config.get("Material fixes").copied().unwrap_or(false);
        let not_trash_prop_fix = self
            .config
            .get("notTrashProp fix")
            .copied()
            .unwrap_or(false);
        let mut rng = Rng::new();
        rng.set_seed(self.level.tile_seed as u32);

        let props_stage = StartStage::new(
            self.level,
            self.camera_index,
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
        let image = if self.skip_effects {
            effects_stage
                .skip_effects(self.level)
                .skip_props()
                .render_light(self.level)
                .finalize(self.level)
                .render_colors(grime_active, grime_on_gradients, bkg_fix)
                .into_image()
        } else {
            effects_stage
                .render_effects(self, &mut rng)?
                .post(self, &mut rng)?
                .render_light(self.level)
                .finalize(self.level)
                .render_colors(grime_active, grime_on_gradients, bkg_fix)
                .into_image()
        };
        Ok(image)
    }
}

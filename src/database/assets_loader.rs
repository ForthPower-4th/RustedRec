use crate::database::get_data_path;
use crate::database::prop_database::{LongKind, PropFlags, PropInit, PropType, RopeKind};
use crate::database::tile_database::{Tile, find_cast_member_file};
use crate::image_util::ImageRGB;
use crate::level::Level;
use crate::render::do_render::LevelOnRender;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, RwLock, Weak};
pub(crate) struct Loader {
    tile_refs: RwLock<HashMap<&'static Tile, Weak<ImageRGB>>>,
    member_refs: RwLock<HashMap<String, Weak<ImageRGB>>>,
    prop_refs: RwLock<HashMap<String, Weak<ImageRGB>>>,
    paths: RwLock<HashMap<String, Option<PathBuf>>>,
    member_overrides: RwLock<HashMap<String, Arc<ImageRGB>>>,
}

impl Loader {
    pub(crate) fn new() -> Self {
        Self {
            tile_refs: RwLock::new(HashMap::new()),
            member_refs: RwLock::new(HashMap::new()),
            prop_refs: RwLock::new(HashMap::new()),
            paths: RwLock::new(HashMap::new()),
            member_overrides: RwLock::new(HashMap::new()),
        }
    }
    fn find_path_from_name(tile_name: &str) -> Option<PathBuf> {
        let graphics = get_data_path()
            .join("Graphics")
            .join(format!("{tile_name}.png"));
        if graphics.is_file() {
            return Some(graphics);
        }
        let material = get_data_path()
            .join("Materials")
            .join(format!("{tile_name}.png"));
        if material.is_file() {
            return Some(material);
        }
        find_cast_member_file(&format!("{tile_name}.png"))
    }

    fn resolve_path(&self, name: &str) -> Option<PathBuf> {
        let key = name.to_ascii_lowercase();
        {
            let paths = self.paths.read().expect("path cache poisoned");
            if let Some(path) = paths.get(&key) {
                return path.clone();
            }
        }
        let path = Self::find_path_from_name(name);
        self.paths
            .write()
            .expect("path cache poisoned")
            .insert(key, path.clone());
        path
    }

    pub(crate) fn has_member(&self, name: &str) -> bool {
        let key = name.to_ascii_lowercase();
        if self
            .member_overrides
            .read()
            .expect("override cache poisoned")
            .contains_key(&key)
        {
            return true;
        }
        self.resolve_path(name).is_some()
    }

    pub(crate) fn set_member_override(&self, name: &str, image: Arc<ImageRGB>) {
        self.member_overrides
            .write()
            .expect("override cache poisoned")
            .insert(name.to_ascii_lowercase(), image);
    }

    pub(crate) fn load_tile_asset(&self, tile: &'static Tile) -> Arc<ImageRGB> {
        {
            let refs = self.tile_refs.read().expect("tile cache poisoned");
            if let Some(image) = refs.get(&tile).and_then(Weak::upgrade) {
                return image;
            }
        }

        let image = self.load_member(tile.name.as_str());
        let mut refs = self.tile_refs.write().expect("tile cache poisoned");
        if let Some(existing) = refs.get(&tile).and_then(Weak::upgrade) {
            return existing;
        }
        refs.insert(tile, Arc::downgrade(&image));
        image
    }

    pub(crate) fn load_member(&self, name: &str) -> Arc<ImageRGB> {
        let key = name.to_ascii_lowercase();
        if let Some(image) = self
            .member_overrides
            .read()
            .expect("override cache poisoned")
            .get(&key)
            .cloned()
        {
            return image;
        }
        {
            let refs = self.member_refs.read().expect("member cache poisoned");
            if let Some(image) = refs.get(&key).and_then(Weak::upgrade) {
                return image;
            }
        }

        let path = self
            .resolve_path(name)
            .unwrap_or_else(|| panic!("tile asset not found: {name}"));
        let image = Arc::new(ImageRGB::load_png(&path).trimmed());
        let mut refs = self.member_refs.write().expect("member cache poisoned");
        if let Some(existing) = refs.get(&key).and_then(Weak::upgrade) {
            return existing;
        }
        refs.insert(key, Arc::downgrade(&image));
        image
    }

    /// Load a cast member if it exists through the shared weak cache.
    pub(crate) fn load_member_opt(&self, name: &str) -> Option<Arc<ImageRGB>> {
        self.has_member(name).then(|| self.load_member(name))
    }

    fn resolve_prop_asset(&self, prop: &PropInit) -> Option<(String, PathBuf)> {
        let kind = if prop.prop_flags.contains(PropFlags::TILE) {
            "graphics"
        } else {
            match prop.type_ {
                PropType::Rope {
                    kind: RopeKind::Custom(_),
                    ..
                } => "customrope",
                PropType::Long {
                    kind: LongKind::Custom(_),
                    ..
                } => "customlong",
                _ => "props",
            }
        };
        let custom_segment = matches!(kind, "customrope" | "customlong");
        let key = format!("prop:{kind}:{}", prop.name.to_ascii_lowercase());
        {
            let paths = self.paths.read().expect("path cache poisoned");
            if let Some(path) = paths.get(&key) {
                return path.clone().map(|path| (key, path));
            }
        }

        let directory = if kind == "graphics" {
            "Graphics"
        } else {
            "Props"
        };
        let file_name = if custom_segment {
            format!("{}Segment", prop.name)
        } else {
            prop.name.clone()
        };
        let path = get_data_path()
            .join(directory)
            .join(format!("{}.png", file_name));
        let path = if path.is_file() {
            Some(path)
        } else {
            find_cast_member_file(&format!("{}.png", file_name))
        };
        self.paths
            .write()
            .expect("path cache poisoned")
            .insert(key.clone(), path.clone());
        path.map(|path| (key, path))
    }

    /// Load a prop image through the same weak cache as tile assets. The
    /// strong reference is retained by the current `LevelOnRender` after the
    /// prop is first drawn.
    pub(crate) fn load_prop_asset(&self, prop: &PropInit) -> Option<Arc<ImageRGB>> {
        let lower = prop.name.to_ascii_lowercase();
        if let Some(image) = self
            .member_overrides
            .read()
            .expect("override cache poisoned")
            .get(&lower)
            .cloned()
        {
            return Some(image);
        }
        let (key, path) = self.resolve_prop_asset(prop)?;
        {
            let refs = self.prop_refs.read().expect("prop cache poisoned");
            if let Some(image) = refs.get(&key).and_then(Weak::upgrade) {
                return Some(image);
            }
        }
        let image = Arc::new(ImageRGB::load_png(&path).trimmed());
        let mut refs = self.prop_refs.write().expect("prop cache poisoned");
        if let Some(existing) = refs.get(&key).and_then(Weak::upgrade) {
            return Some(existing);
        }
        refs.insert(key, Arc::downgrade(&image));
        Some(image)
    }

    pub(crate) fn load_level_asset(&self, level: &LevelOnRender) -> Vec<Arc<ImageRGB>> {
        let level = &level.level;

        let mut images = Vec::new();
        let mut seen = HashSet::new();
        for layer in 0..3 {
            for x in 0..level.get_width() {
                for y in 0..level.get_height() {
                    let Some(tile): Option<&Tile> = level.get_level_cell(layer, x, y).tile_head
                    else {
                        continue;
                    };
                    if !seen.insert(tile) {
                        continue;
                    }
                    images.push(self.load_tile_asset(tile));
                }
            }
        }
        images
    }

    pub(crate) fn load_level_material_assets(&self, level: &Level) -> Vec<Arc<ImageRGB>> {
        let mut names: HashSet<String> = HashSet::new();
        for layer in 0..3 {
            for x in 0..level.get_width() {
                for y in 0..level.get_height() {
                    let cell = level.get_level_cell(layer, x, y);
                    if cell.tile_head.is_some() || cell.tile.is_some() {
                        continue;
                    }
                    let material = if cell.material == 0 {
                        level.default_material
                    } else {
                        cell.material
                    };
                    let Some(info) = crate::database::material_database().get(material) else {
                        continue;
                    };
                    let mat = info.name.as_str();
                    names.insert(format!("tileSet{mat}"));
                    names.insert(format!("tileSet{mat}Floor"));
                    names.insert(format!("{mat}Texture"));
                    if mat == "Scaffolding" {
                        names.insert("tileSetScaffoldingDR".to_owned());
                    } else if mat == "Invisible" {
                        names.insert("tileSetSuperStructure".to_owned());
                    }
                }
            }
        }
        for name in [
            "frameWork",
            "pipeTiles2",
            "trashTiles3",
            "largeTrashTiles",
            "dirtTiles",
            "sandyDirtTiles",
            "assortedTrash",
            "bigJunk",
        ] {
            names.insert(name.to_owned());
        }

        let mut images: Vec<Arc<ImageRGB>> = names
            .into_iter()
            .filter(|name| self.has_member(name))
            .map(|name| self.load_member(&name))
            .collect();

        let grab_categories = [
            "Machinery",
            "Machinery2",
            "Small machine",
            "LB Machinery",
            "Custom Random Machines",
            "LB Missing Machine",
        ];
        for category in crate::database::tile_database().categories() {
            if !grab_categories
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&category.name))
            {
                continue;
            }
            for tile in category.tiles() {
                images.push(self.load_tile_asset(tile));
            }
        }
        images
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn loader_is_shareable_across_threads() {
        let loader = Arc::new(Loader::new());
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let loader = Arc::clone(&loader);
                thread::spawn(move || loader.load_member("shortCutTile"))
            })
            .collect();

        for handle in handles {
            let image = handle.join().unwrap();
            assert!(image.width > 0 && image.height > 0);
        }
    }
}

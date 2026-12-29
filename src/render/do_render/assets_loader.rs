use crate::database::get_data_path;
use crate::database::prop_database::{LongKind, PropFlags, PropInit, PropType, RopeKind};
use crate::database::cast_files::find_cast_member_file;
use crate::image_util::ImageRGB;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, RwLock, Weak};

/// Process-wide path resolution and weakly-held image index. The strong
/// references live in the current [`AssetStore`], so images are released when
/// the level renderer is dropped.
struct Loader {
    images: RwLock<HashMap<PathBuf, Weak<ImageRGB>>>,
    paths: RwLock<HashMap<String, Option<PathBuf>>>,
    member_overrides: RwLock<HashMap<String, Arc<ImageRGB>>>,
}

impl Loader {
    fn new() -> Self {
        Self {
            images: RwLock::new(HashMap::new()),
            paths: RwLock::new(HashMap::new()),
            member_overrides: RwLock::new(HashMap::new()),
        }
    }

    fn find_path_from_name(name: &str) -> Option<PathBuf> {
        let graphics = get_data_path()
            .join("Graphics")
            .join(format!("{name}.png"));
        if graphics.is_file() {
            return Some(graphics);
        }
        let material = get_data_path()
            .join("Materials")
            .join(format!("{name}.png"));
        if material.is_file() {
            return Some(material);
        }
        find_cast_member_file(&format!("{name}.png"))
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

    fn load_path(&self, path: &Path) -> Arc<ImageRGB> {
        if let Some(image) = self
            .images
            .read()
            .expect("image cache poisoned")
            .get(path)
            .and_then(Weak::upgrade)
        {
            return image;
        }
        let image = Arc::new(ImageRGB::load_png(path).into_trimmed());
        let mut images = self.images.write().expect("image cache poisoned");
        if let Some(existing) = images.get(path).and_then(Weak::upgrade) {
            return existing;
        }
        images.insert(path.to_path_buf(), Arc::downgrade(&image));
        image
    }

    fn has_member(&self, name: &str) -> bool {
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

    fn set_member_override(&self, name: &str, image: Arc<ImageRGB>) {
        self.member_overrides
            .write()
            .expect("override cache poisoned")
            .insert(name.to_ascii_lowercase(), image);
    }

    fn load_member(&self, name: &str) -> Arc<ImageRGB> {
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
        let path = self
            .resolve_path(name)
            .unwrap_or_else(|| panic!("asset not found: {name}"));
        self.load_path(&path)
    }

    fn resolve_prop_asset(&self, prop: &PropInit) -> Option<PathBuf> {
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
                return path.clone();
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
            .join(format!("{file_name}.png"));
        let path = if path.is_file() {
            Some(path)
        } else {
            find_cast_member_file(&format!("{file_name}.png"))
        };
        self.paths
            .write()
            .expect("path cache poisoned")
            .insert(key, path.clone());
        path
    }

    fn load_prop_asset(&self, prop: &PropInit) -> Option<Arc<ImageRGB>> {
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
        let path = self.resolve_prop_asset(prop)?;
        Some(self.load_path(&path))
    }
}

static LOADER: LazyLock<Loader> = LazyLock::new(Loader::new);

fn loader() -> &'static Loader {
    &LOADER
}

/// Per-level strong reference table over the global weak image index.
pub(crate) struct AssetStore {
    loaded: Arc<RwLock<HashMap<String, Arc<ImageRGB>>>>,
}

impl Clone for AssetStore {
    fn clone(&self) -> Self {
        Self {
            loaded: Arc::clone(&self.loaded),
        }
    }
}

impl AssetStore {
    pub(crate) fn new() -> Self {
        Self {
            loaded: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub(crate) fn load_member(&self, name: &str) -> Arc<ImageRGB> {
        let key = name.to_ascii_lowercase();
        if let Some(image) = self
            .loaded
            .read()
            .expect("asset store poisoned")
            .get(&key)
            .cloned()
        {
            return image;
        }
        let image = loader().load_member(name);
        self.loaded
            .write()
            .expect("asset store poisoned")
            .insert(key, Arc::clone(&image));
        image
    }

    pub(crate) fn load_member_opt(&self, name: &str) -> Option<Arc<ImageRGB>> {
        let key = name.to_ascii_lowercase();
        if let Some(image) = self
            .loaded
            .read()
            .expect("asset store poisoned")
            .get(&key)
            .cloned()
        {
            return Some(image);
        }
        if !loader().has_member(name) {
            return None;
        }
        let image = loader().load_member(name);
        self.loaded
            .write()
            .expect("asset store poisoned")
            .insert(key, Arc::clone(&image));
        Some(image)
    }

    pub(crate) fn has_member(&self, name: &str) -> bool {
        if self
            .loaded
            .read()
            .expect("asset store poisoned")
            .contains_key(&name.to_ascii_lowercase())
        {
            return true;
        }
        loader().has_member(name)
    }

    pub(crate) fn load_prop_asset_opt(&self, prop: &PropInit) -> Option<Arc<ImageRGB>> {
        let key = format!("prop:{prop:p}");
        if let Some(image) = self
            .loaded
            .read()
            .expect("asset store poisoned")
            .get(&key)
            .cloned()
        {
            return Some(image);
        }
        let image = loader().load_prop_asset(prop)?;
        self.loaded
            .write()
            .expect("asset store poisoned")
            .insert(key, Arc::clone(&image));
        Some(image)
    }

    pub(crate) fn load_prop_asset(&self, prop: &PropInit) -> Arc<ImageRGB> {
        self.load_prop_asset_opt(prop)
            .unwrap_or_else(|| panic!("prop asset not found: {}", prop.name))
    }

    pub(crate) fn set_member_override(&self, name: &str, image: Arc<ImageRGB>) {
        loader().set_member_override(name, image);
        self.loaded
            .write()
            .expect("asset store poisoned")
            .remove(&name.to_ascii_lowercase());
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

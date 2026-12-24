use std::path::PathBuf;
use std::sync::{LazyLock, OnceLock};

use anyhow::{Result, anyhow};

use crate::image_util::ColorRGB;
use crate::lingo::LingoNode;

pub(crate) mod assets_loader;
pub(crate) mod drizzle_configs_loader;
pub mod effects_database;
pub mod lightmap;
pub mod material_database;
pub mod prop;
pub mod prop_database;
pub mod tile_database;

static DATA_PATH_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();
static CAST_PATH_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

pub fn set_data_path(path: PathBuf) {
    let _ = DATA_PATH_OVERRIDE.set(path);
}

pub fn set_cast_path(path: PathBuf) {
    let _ = CAST_PATH_OVERRIDE.set(path);
}

pub fn get_data_path() -> PathBuf {
    if let Some(path) = DATA_PATH_OVERRIDE.get() {
        return path.clone();
    }
    if let Ok(path) = std::env::var("RAINED_DATA") {
        return PathBuf::from(path);
    }
    PathBuf::from("data")
}

pub fn get_cast_path() -> PathBuf {
    CAST_PATH_OVERRIDE
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from(CAST_PATH))
}

static PROP_DATABASE: LazyLock<prop_database::PropDatabase> = LazyLock::new(|| {
    prop_database::PropDatabase::init_props_db().expect("Failed to initialize props database")
});

pub(crate) fn prop_database() -> &'static prop_database::PropDatabase {
    &PROP_DATABASE
}

/// Parses the `["name", color(...)]` shape shared by category headers and
/// prop-color entries. Destructuring the two-item list keeps this aligned with
/// the Lingo parser instead of pulling items out of an iterator one at a time.
pub(crate) fn parse_name_color_pair(node: LingoNode) -> Result<(String, ColorRGB)> {
    let [name, color] =
        Vec::<LingoNode>::try_from(node)?
            .try_into()
            .map_err(|items: Vec<LingoNode>| {
                anyhow!("expected [name, color], found {} item(s)", items.len())
            })?;
    Ok((name.try_into()?, color.try_into()?))
}
static TILE_DATABASE: LazyLock<tile_database::TileDatabase> = LazyLock::new(|| {
    tile_database::TileDatabase::init_tiles().expect("Failed to initialize tile database")
});

pub(crate) fn tile_database() -> &'static tile_database::TileDatabase {
    &TILE_DATABASE
}

static MATERIAL_DATABASE: LazyLock<material_database::MaterialDatabase> = LazyLock::new(|| {
    material_database::MaterialDatabase::init_materials()
        .expect("Failed to initialize material database")
});

/// Loads the material database on first call (built-in materials + `Materials/Init.txt`).
pub(crate) fn material_database() -> &'static material_database::MaterialDatabase {
    &MATERIAL_DATABASE
}

static EFFECTS_DATABASE: LazyLock<effects_database::EffectsDatabase> = LazyLock::new(|| {
    effects_database::EffectsDatabase::init_effects()
        .expect("Failed to initialize effects database")
});

/// Loads the effects database on first call (built-in effects + `Effects/Init.txt`).
pub(crate) fn effects_database() -> &'static effects_database::EffectsDatabase {
    &EFFECTS_DATABASE
}

pub(crate) static CAST_PATH: &str = "assets/drizzle-cast";

static LOADER: LazyLock<assets_loader::Loader> = LazyLock::new(assets_loader::Loader::new);
pub(crate) fn loader() -> &'static assets_loader::Loader {
    &LOADER
}

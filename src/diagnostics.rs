use std::path::Path;

use crate::database;
use crate::database::prop_database::{PropColorTreatment, PropType};
use crate::level;

/// Development entry point: dump databases and the world-level load report.
pub fn run() -> std::io::Result<()> {
    // `tools/csharp_dump` holds the original Rained output these files are
    // diffed against.
    dump_prop_database(Path::new("prop_database_dump.txt"))?;
    dump_tile_database(Path::new("tile_database_dump.txt"))?;
    dump_material_database(Path::new("material_database_dump.txt"))?;
    level::load_all_world_levels_report();
    Ok(())
}

/// Same names as C# `PropType.ToString()` so the dumps can be diffed directly.
fn prop_type_name(type_: &PropType) -> &'static str {
    match type_ {
        PropType::Standard { .. } => "Standard",
        PropType::VariedStandard { .. } => "VariedStandard",
        PropType::Soft { .. } => "Soft",
        PropType::ColoredSoft { .. } => "ColoredSoft",
        PropType::VariedSoft { .. } => "VariedSoft",
        PropType::SoftEffect { .. } => "SoftEffect",
        PropType::SimpleDecal => "SimpleDecal",
        PropType::VariedDecal => "VariedDecal",
        PropType::Antimatter { .. } => "Antimatter",
        PropType::Rope { .. } => "Rope",
        PropType::Long { .. } => "Long",
        PropType::FezTree => "FezTree",
        PropType::MosaicPlant => "MosaicPlant",
    }
}

/// C# keeps `ColorTreatment` and `Bevel` as separate fields.
fn color_treatment_name(treatment: &PropColorTreatment) -> String {
    match treatment {
        PropColorTreatment::Unspecified => "Unspecified".to_owned(),
        PropColorTreatment::Standard => "Standard".to_owned(),
        // C# uses an int here, defaulting to 0.
        PropColorTreatment::Bevel { width } => {
            format!("Bevel({})", width.unwrap_or(0))
        }
    }
}

fn dump_prop_database(path: &Path) -> std::io::Result<()> {
    let db = database::prop_database();
    let categories = db.categories();
    assert!(!categories.is_empty(), "prop database is empty");
    let prop_count: usize = categories.iter().map(|c| c.props().len()).sum();
    // C# `TileCategories.Count` counts tile categories with at least one tile-as-prop,
    // not the flat list of tile props.
    let tile_category_count = database::tile_database()
        .categories()
        .iter()
        .filter(|category| category.tiles().iter().any(|tile| tile.can_be_prop))
        .count();

    let mut out = String::new();
    out.push_str(&format!(
        "# PropDatabase\ncategories: {}\nprops: {}\ntile_categories: {}\nprop_colors: {}\n",
        categories.len(),
        prop_count,
        tile_category_count,
        db.prop_colors().len(),
    ));

    out.push_str("\n## categories\n");
    for category in categories {
        out.push_str(&format!(
            "[{}] {}\tis_tile_category={}\tprops={}\n",
            category.index(),
            category.name,
            category.is_tile_category,
            category.props().len(),
        ));
        for prop in category.props() {
            let layers = prop
                .layer_depths
                .iter()
                .map(|depth| depth.to_string())
                .collect::<Vec<_>>()
                .join(",");
            out.push_str(&format!(
                "  {}\ttype={}\tdepth={}\tlayers={}\tvars={}\tflags={}\tct={}\tnotes={}\n",
                prop.name,
                prop_type_name(&prop.type_),
                prop.depth,
                layers,
                prop.variation_count,
                prop.prop_flags.bits(),
                color_treatment_name(&prop.color_treatment),
                prop.notes.join(","),
            ));
        }
    }

    out.push_str("\n## prop colors\n");
    for color in db.prop_colors() {
        out.push_str(&format!(
            "{}\t{},{},{}\n",
            color.name, color.color.r, color.color.g, color.color.b,
        ));
    }

    std::fs::write(path, out)?;
    println!(
        "PropDatabase: {} categories / {} props / {} colors -> {}",
        categories.len(),
        prop_count,
        db.prop_colors().len(),
        std::env::current_dir()?.join(path).display(),
    );
    Ok(())
}

fn dump_tile_database(path: &Path) -> std::io::Result<()> {
    let db = database::tile_database();
    let categories = db.categories();
    assert!(!categories.is_empty(), "tile database is empty");
    let tile_count: usize = categories.iter().map(|c| c.tiles().len()).sum();

    let mut out = String::new();
    out.push_str(&format!(
        "# TileDatabase\ncategories: {}\ntiles: {}\n",
        categories.len(),
        tile_count,
    ));

    for category in categories {
        out.push_str(&format!(
            "\n[{}] {}\tcolor=({},{},{})\ttiles={}\n",
            category.index(),
            category.name,
            category.color.r,
            category.color.g,
            category.color.b,
            category.tiles().len(),
        ));
        for tile in category.tiles() {
            out.push_str(&format!(
                "  {}\ttype={:?}\tsize={}x{}\tbf_tiles={}\tcan_be_prop={}\tlayer_count={}\tdepth={}\tvars={}\ttags={}\n",
                tile.name,
                tile.type_,
                tile.width,
                tile.height,
                tile.bf_tiles,
                tile.can_be_prop,
                tile.layer_count,
                tile.depth,
                tile.variation_count,
                tile.tags.join(","),
            ));
        }
    }

    std::fs::write(path, out)?;
    println!(
        "TileDatabase: {} categories / {} tiles -> {}",
        categories.len(),
        tile_count,
        std::env::current_dir()?.join(path).display(),
    );
    Ok(())
}

fn dump_material_database(path: &Path) -> std::io::Result<()> {
    let db = database::material_database();

    let mut out = String::new();
    out.push_str(&format!(
        "# MaterialDatabase\ncategories: {}\nmaterials: {}\n",
        db.categories().len(),
        db.materials().len(),
    ));

    out.push_str("\n## categories\n");
    for category in db.categories() {
        out.push_str(&format!(
            "[{}]\tmaterials={}\n",
            category.name,
            category.material_count(),
        ));
        for material in db.materials_in(category) {
            out.push_str(&format!(
                "  {}\t{}\t({},{},{})\n",
                material.id, material.name, material.color.r, material.color.g, material.color.b,
            ));
        }
    }

    std::fs::write(path, out)?;
    println!(
        "MaterialDatabase: {} categories / {} materials -> {}",
        db.categories().len(),
        db.materials().len(),
        std::env::current_dir()?.join(path).display(),
    );
    Ok(())
}

use std::fs;

use anyhow::{Context, Result};
use log::{info, warn};

use crate::database::get_data_path;
use crate::image_util::ColorRGB;
use crate::lingo::{LingoNode, parse_lingo};
use crate::geometry::{IVec2, UVec2};
use crate::util::DictExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RenderType {
    Unified,
    Tiles,
    DensePipeType,
    PipeType,
    RandomPipesType,
    RockType,
    RoughRock,
    LargeTrashType,
    MegaTrashType,
    Sandy,
    DirtType,
    RidgeType,
    CeramicType,
    CeramicAType,
    CeramicBType,
    Wv,
    InvisibleI,
    CustomUnified,
    CustomAutofit,
    CustomPattern,
}

impl RenderType {
    pub fn name(self) -> &'static str {
        match self {
            Self::Unified => "unified",
            Self::Tiles => "tiles",
            Self::DensePipeType => "densePipeType",
            Self::PipeType => "pipeType",
            Self::RandomPipesType => "randomPipesType",
            Self::RockType => "rockType",
            Self::RoughRock => "roughRock",
            Self::LargeTrashType => "largeTrashType",
            Self::MegaTrashType => "megaTrashType",
            Self::Sandy => "sandy",
            Self::DirtType => "dirtType",
            Self::RidgeType => "ridgeType",
            Self::CeramicType => "ceramicType",
            Self::CeramicAType => "ceramicAType",
            Self::CeramicBType => "ceramicBType",
            Self::Wv => "wv",
            Self::InvisibleI => "invisibleI",
            Self::CustomUnified => "customUnified",
            Self::CustomAutofit => "customAutofit",
            Self::CustomPattern => "customPattern",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MaterialTexture {
    pub sz: UVec2,
    pub repeat_l: Box<[usize]>,
    pub rnd: usize,
    pub bf_tiles: usize,
    pub tags: Box<[String]>,
}

/// One tile placement inside a `#pattern` material.
///
/// C# `LRenderPatternMaterial` stores each pattern entry as
/// `[tileName, pointOffset, corners?]`; the offset anchors the tile inside the
/// repeating tile-size block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PatternEntry {
    pub tile: String,
    pub offset: IVec2,
}

/// One weighted alternative of a custom pattern.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PatternVariant {
    pub entries: Box<[PatternEntry]>,
    pub weight: f32,
}

/// The `#pattern` property list of a `CustomPattern` material.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MaterialPattern {
    /// Repetition period (`#pattern.#sz`), defaulting to 1x1.
    pub size: UVec2,
    pub patterns: Box<[PatternVariant]>,
    /// Fallback tiles (`#pattern.#tiles`) used for solid cells not covered by
    /// any pattern entry.
    pub tiles: Box<[String]>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MaterialInfo {
    /// 1-based, 0 is the sentinel value representing null material
    pub id: usize,
    pub name: String,
    pub color: ColorRGB,
    pub render_type: RenderType,
    pub block: Option<MaterialTexture>,
    pub slope: Option<MaterialTexture>,
    pub floor: Option<MaterialTexture>,
    pub texture: Option<MaterialTexture>,
    pub pattern: Option<MaterialPattern>,
    category_index: usize,
}

impl MaterialInfo {
    pub fn texture_tiling(&self) -> Option<usize> {
        Some(match self.name.as_str() {
            "Concrete" => 45,
            "RainStone" => 6,
            "Bricks" => 1,
            "Tiny Signs" => 10,
            "Cliff" => 45,
            "Non-Slip Metal" => 5,
            "BulkMetal" => 5,
            "MassiveBulkMetal" => 10,
            "Asphalt" => 45,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MaterialCategory {
    pub name: String,
    materials: Vec<usize>,
}

impl MaterialCategory {
    pub fn material_count(&self) -> usize {
        self.materials.len()
    }
}

pub(crate) struct MaterialDatabase {
    materials: Vec<MaterialInfo>,
    categories: Vec<MaterialCategory>,
}
const BUILTIN_CATEGORIES: &[(&str, &[(&str, (u8, u8, u8))])] = &[
    (
        "Materials",
        &[
            ("Standard", (148, 148, 148)),
            ("Concrete", (148, 255, 255)),
            ("RainStone", (0, 0, 255)),
            ("Bricks", (206, 148, 99)),
            ("BigMetal", (255, 0, 0)),
            ("Tiny Signs", (255, 206, 255)),
            ("Scaffolding", (57, 57, 41)),
            ("Dense Pipes", (0, 0, 148)),
            ("SuperStructure", (165, 181, 255)),
            ("SuperStructure2", (189, 165, 0)),
            ("Tiled Stone", (99, 0, 255)),
            ("Chaotic Stone", (255, 0, 255)),
            ("Small Pipes", (255, 255, 0)),
            ("Trash", (90, 255, 0)),
            ("Invisible", (206, 206, 206)),
            ("LargeTrash", (173, 24, 255)),
            ("3DBricks", (255, 148, 0)),
            ("Random Machines", (74, 115, 82)),
            ("Dirt", (123, 74, 49)),
            ("Ceramic Tile", (57, 57, 99)),
            ("Temple Stone", (0, 123, 181)),
            ("Circuits", (0, 148, 0)),
            ("Ridge", (206, 8, 57)),
        ],
    ),
    (
        "LB Materials",
        &[
            ("Steel", (220, 170, 195)),
            ("4Mosaic", (227, 76, 13)),
            ("Color A Ceramic", (120, 0, 90)),
            ("Color B Ceramic", (0, 175, 175)),
            ("Random Pipes", (80, 0, 140)),
            ("Rocks", (185, 200, 0)),
            ("Rough Rock", (155, 170, 0)),
            ("Random Metal", (180, 10, 10)),
            ("Cliff", (75, 75, 75)),
            ("Non-Slip Metal", (180, 80, 80)),
            ("Stained Glass", (180, 80, 180)),
            ("Sandy Dirt", (180, 180, 80)),
            ("MegaTrash", (135, 10, 255)),
            ("Shallow Dense Pipes", (13, 23, 110)),
            ("Sheet Metal", (145, 135, 125)),
            ("Chaotic Stone 2", (90, 90, 90)),
            ("Asphalt", (115, 115, 115)),
        ],
    ),
    (
        "Community Materials",
        &[
            ("Shallow Circuits", (15, 200, 155)),
            ("Random Machines 2", (116, 116, 80)),
            ("Small Machines", (80, 116, 116)),
            ("Random Metals", (255, 0, 80)),
            ("ElectricMetal", (255, 0, 100)),
            ("Grate", (190, 50, 190)),
            ("CageGrate", (50, 190, 190)),
            ("BulkMetal", (50, 19, 190)),
            ("MassiveBulkMetal", (255, 19, 19)),
            ("Dune Sand", (255, 255, 100)),
            ("Chaotic Greeble", (100, 100, 100)),
        ],
    ),
];

impl MaterialDatabase {
    fn with_builtins() -> Self {
        let mut database = Self {
            materials: Vec::new(),
            categories: Vec::new(),
        };

        for (category_name, materials) in BUILTIN_CATEGORIES {
            database.add_category(*category_name);
            for (name, (r, g, b)) in *materials {
                database.create_material(
                    *name,
                    ColorRGB::new(*r, *g, *b),
                    builtin_render_type(name),
                    None,
                    None,
                    None,
                    None,
                    None,
                );
            }
        }

        database
    }

    fn add_category(&mut self, name: impl Into<String>) -> usize {
        let index = self.categories.len();
        self.categories.push(MaterialCategory {
            name: name.into(),
            materials: Vec::new(),
        });
        index
    }

    fn create_material(
        &mut self,
        name: impl Into<String>,
        color: ColorRGB,
        render_type: RenderType,
        block: Option<MaterialTexture>,
        slope: Option<MaterialTexture>,
        floor: Option<MaterialTexture>,
        texture: Option<MaterialTexture>,
        pattern: Option<MaterialPattern>,
    ) -> usize {
        let id = self.materials.len() + 1;
        let category_index = self
            .categories
            .len()
            .checked_sub(1)
            .expect("material category must exist before adding a material");

        self.materials.push(MaterialInfo {
            id,
            name: name.into(),
            color,
            render_type,
            block,
            slope,
            floor,
            texture,
            pattern,
            category_index,
        });
        self.categories[category_index].materials.push(id);
        id
    }

    /// Category headers are the raw text after `-`, not lingo.
    fn register_custom_materials(&mut self, text: &str) {
        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }

            if let Some(header) = line.strip_prefix('-') {
                self.add_category(header);
                continue;
            }

            match parse_custom_material(line) {
                Ok(material) => {
                    self.create_material(
                        material.name,
                        material.color,
                        material.render_type,
                        material.block,
                        material.slope,
                        material.floor,
                        material.texture,
                        material.pattern,
                    );
                }
                Err(err) => warn!(
                    "Could not add material at line {}: {err:#} (ignored)",
                    index + 1
                ),
            }
        }
    }

    pub fn init_materials() -> Result<Self> {
        let mut database = Self::with_builtins();

        let init_path = get_data_path().join("Materials").join("Init.txt");
        if !init_path.exists() {
            warn!("Materials/Init.txt not found");
            return Ok(database);
        }

        let text = fs::read_to_string(&init_path)
            .with_context(|| format!("failed to read {}", init_path.display()))?;
        database.register_custom_materials(&text);

        info!(
            "Loaded material database: {} categories / {} materials",
            database.categories.len(),
            database.materials.len()
        );
        Ok(database)
    }

    pub fn get(&self, id: usize) -> Option<&MaterialInfo> {
        self.materials.get(id.checked_sub(1)?)
    }
    pub fn get_name_by_id(&self, id: usize) -> Result<&str> {
        self.get(id)
            .context(format!("unknown material id {}", id))
            .map(|material| material.name.as_str())
    }
    pub fn name_eq_ignore_ascii_case(&self, id: usize, name: &str) -> Result<bool> {
        Ok(self.get_name_by_id(id)?.eq_ignore_ascii_case(name))
    }
    pub fn get_by_name(&self, name: &str) -> Option<&MaterialInfo> {
        self.materials.iter().find(|material| material.name == name)
    }

    pub fn materials(&self) -> &[MaterialInfo] {
        &self.materials
    }

    pub fn categories(&self) -> &[MaterialCategory] {
        &self.categories
    }

    pub fn category_of(&self, material: &MaterialInfo) -> Option<&MaterialCategory> {
        self.categories.get(material.category_index)
    }

    pub fn materials_in(&self, category: &MaterialCategory) -> impl Iterator<Item = &MaterialInfo> {
        category.materials.iter().filter_map(|id| self.get(*id))
    }
}

fn builtin_render_type(name: &str) -> RenderType {
    match name {
        "Dense Pipes" | "Circuits" | "Shallow Dense Pipes" | "Shallow Circuits" => {
            RenderType::DensePipeType
        }
        "Tiled Stone" | "Chaotic Stone" | "3DBricks" | "Random Machines" | "Temple Stone"
        | "4Mosaic" | "Random Metal" | "Chaotic Stone 2" | "Random Machines 2"
        | "Small Machines" | "Random Metals" | "Dune Sand" | "Chaotic Greeble" => RenderType::Tiles,
        "Small Pipes" | "Trash" => RenderType::PipeType,
        "Random Pipes" => RenderType::RandomPipesType,
        "Rocks" => RenderType::RockType,
        "Rough Rock" => RenderType::RoughRock,
        "LargeTrash" => RenderType::LargeTrashType,
        "MegaTrash" => RenderType::MegaTrashType,
        "Sandy Dirt" => RenderType::Sandy,
        "Dirt" => RenderType::DirtType,
        "Ridge" => RenderType::RidgeType,
        "Ceramic Tile" => RenderType::CeramicType,
        "Color A Ceramic" => RenderType::CeramicAType,
        "Color B Ceramic" => RenderType::CeramicBType,
        "Sheet Metal" => RenderType::Wv,
        "Invisible" => RenderType::InvisibleI,
        _ => RenderType::Unified,
    }
}

struct CustomMaterial {
    name: String,
    color: ColorRGB,
    render_type: RenderType,
    block: Option<MaterialTexture>,
    slope: Option<MaterialTexture>,
    floor: Option<MaterialTexture>,
    texture: Option<MaterialTexture>,
    pattern: Option<MaterialPattern>,
}

fn parse_custom_material(line: &str) -> Result<CustomMaterial> {
    let mut attrs: Vec<(String, LingoNode)> = parse_lingo(line)?
        .try_into()
        .context("material line is not a property list")?;

    let name: String = attrs.take("nm").context("missing `#nm`")?.try_into()?;
    let color: ColorRGB = attrs
        .take("color")
        .context("missing `#color`")?
        .try_into()?;
    let render_type = if attrs.iter().any(|(key, _)| key == "autofit") {
        RenderType::CustomAutofit
    } else if attrs.iter().any(|(key, _)| key == "pattern") {
        RenderType::CustomPattern
    } else {
        RenderType::CustomUnified
    };

    let block = attrs.take("block").map(parse_texture).transpose()?;
    let slope = attrs.take("slope").map(parse_texture).transpose()?;
    let floor = attrs.take("floor").map(parse_texture).transpose()?;
    let texture = attrs.take("texture").map(parse_texture).transpose()?;
    let pattern = attrs.take("pattern").map(parse_pattern).transpose()?;

    Ok(CustomMaterial {
        name,
        color,
        render_type,
        block,
        slope,
        floor,
        texture,
        pattern,
    })
}

/// C# custom pattern materials use:
///
/// `#pattern: [#sz: point(w, h), #tiles: ["fallback", ...], #patterns: [[[[tile, point(x, y)], ...], weight], ...]]`
fn parse_pattern(node: LingoNode) -> Result<MaterialPattern> {
    let mut attrs: Vec<(String, LingoNode)> = node.try_into()?;
    let size = attrs
        .take("sz")
        .map(UVec2::try_from)
        .transpose()?
        .unwrap_or(UVec2::new(1, 1));
    let tiles = attrs
        .take("tiles")
        .map(Vec::<String>::try_from)
        .transpose()?
        .unwrap_or_default()
        .into_boxed_slice();
    let patterns = attrs
        .take("patterns")
        .map(parse_pattern_variants)
        .transpose()?
        .unwrap_or_default();

    Ok(MaterialPattern {
        size,
        patterns,
        tiles,
    })
}

fn parse_pattern_variants(node: LingoNode) -> Result<Box<[PatternVariant]>> {
    let variants: Vec<LingoNode> = node.try_into()?;
    let mut parsed = Vec::with_capacity(variants.len());
    for variant in variants {
        let parts: Vec<LingoNode> = variant.try_into()?;
        let mut parts = parts.into_iter();
        let entries = parts
            .next()
            .context("pattern variant is missing its entry list")?;
        let entries = parse_pattern_entries(entries)?;
        let weight = parts.next().map(f32::try_from).transpose()?.unwrap_or(1.0);
        parsed.push(PatternVariant { entries, weight });
    }
    Ok(parsed.into_boxed_slice())
}

fn parse_pattern_entries(node: LingoNode) -> Result<Box<[PatternEntry]>> {
    let entries: Vec<LingoNode> = node.try_into()?;
    let mut parsed = Vec::with_capacity(entries.len());
    for entry in entries {
        let parts: Vec<LingoNode> = entry.try_into()?;
        let mut parts = parts.into_iter();
        let tile = parts
            .next()
            .context("pattern entry is missing its tile name")?;
        let tile = String::try_from(tile)?;
        let offset = parts
            .next()
            .context("pattern entry is missing its tile offset")?;
        let offset = IVec2::try_from(offset)?;
        parsed.push(PatternEntry { tile, offset });
    }
    Ok(parsed.into_boxed_slice())
}

fn parse_texture(node: LingoNode) -> Result<MaterialTexture> {
    let mut attrs: Vec<(String, LingoNode)> = node.try_into()?;
    let sz = attrs
        .take("sz")
        .map(UVec2::try_from)
        .transpose()?
        .unwrap_or(UVec2::new(1, 1));
    let repeat_l = attrs
        .take("repeatL")
        .map(Vec::<usize>::try_from)
        .transpose()?
        .unwrap_or_else(|| vec![1])
        .into_boxed_slice();
    let rnd = attrs
        .take("rnd")
        .map(usize::try_from)
        .transpose()?
        .unwrap_or(1);
    let bf_tiles = attrs
        .take("bfTiles")
        .map(usize::try_from)
        .transpose()?
        .unwrap_or(0);
    let tags = attrs
        .take("tags")
        .map(Vec::<String>::try_from)
        .transpose()?
        .unwrap_or_default()
        .into_boxed_slice();

    Ok(MaterialTexture {
        sz,
        repeat_l,
        rnd,
        bf_tiles,
        tags,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_render_types_match_lingo() {
        let db = MaterialDatabase::with_builtins();
        assert_eq!(
            db.get_by_name("Dense Pipes").unwrap().render_type,
            RenderType::DensePipeType
        );
        assert_eq!(
            db.get_by_name("Tiled Stone").unwrap().render_type,
            RenderType::Tiles
        );
        assert_eq!(
            db.get_by_name("Small Pipes").unwrap().render_type,
            RenderType::PipeType
        );
        assert_eq!(
            db.get_by_name("Rocks").unwrap().render_type,
            RenderType::RockType
        );
        assert_eq!(
            db.get_by_name("Invisible").unwrap().render_type,
            RenderType::InvisibleI
        );
    }

    #[test]
    fn builtin_materials_have_expected_ids() {
        let db = MaterialDatabase::with_builtins();

        assert_eq!(db.categories().len(), 3);
        assert_eq!(db.materials().len(), 51);
        assert_eq!(
            db.categories()
                .iter()
                .map(|c| c.material_count())
                .collect::<Vec<_>>(),
            vec![23, 17, 11]
        );

        assert_eq!(db.get(1).unwrap().name, "Standard");
        assert_eq!(db.get(1).unwrap().color, ColorRGB::new(148, 148, 148));
        assert_eq!(db.get(24).unwrap().name, "Steel");
        assert_eq!(db.get(41).unwrap().name, "Shallow Circuits");
        assert_eq!(db.get(51).unwrap().name, "Chaotic Greeble");
        assert_eq!(
            db.category_of(db.get(24).unwrap()).unwrap().name,
            "LB Materials"
        );

        assert_eq!(db.get(0), None);
        assert_eq!(db.get(52), None);
        assert_eq!(db.get_by_name("Steel").unwrap().id, 24);
        assert_eq!(db.get_by_name("No Such Material"), None);
    }

    #[test]
    fn custom_materials_append_to_last_category() {
        let mut db = MaterialDatabase::with_builtins();
        db.register_custom_materials(
            "-Additional Community Materials\n\
             [#nm:\"GlassOutline\", #color:color(190, 190, 190)]\n\
             [#nm:\"ShellBrickWall\", #color:color(265, 145, 130)]\n\
             \n\
             not a property list\n",
        );

        assert_eq!(db.categories().len(), 4);
        assert_eq!(db.categories()[3].name, "Additional Community Materials");
        assert_eq!(db.materials().len(), 53);

        let glass = db.get(52).unwrap();
        assert_eq!(glass.name, "GlassOutline");
        assert_eq!(glass.color, ColorRGB::new(190, 190, 190));
        assert_eq!(
            db.category_of(glass).unwrap().name,
            "Additional Community Materials"
        );

        // C# `new Color(int, ...)` casts to byte: 265 -> 9.
        assert_eq!(db.get(53).unwrap().color, ColorRGB::new(9, 145, 130));
    }

    #[test]
    fn custom_pattern_materials_parse_their_pattern_definition() {
        let mut db = MaterialDatabase::with_builtins();
        db.register_custom_materials(
            "-Pattern Materials\n\
             [#nm:\"PatternMat\", #color:color(10, 20, 30), #pattern:[#sz:point(2, 1), #patterns:[[[ [\"TileA\", point(0, 0)] ], 3]], #tiles:[\"Fallback\"]]]\n",
        );

        let material = db.get_by_name("PatternMat").expect("pattern material");
        assert_eq!(material.render_type, RenderType::CustomPattern);
        let pattern = material.pattern.as_ref().expect("pattern data");
        assert_eq!(pattern.size, UVec2::new(2, 1));
        assert_eq!(pattern.tiles.as_ref(), ["Fallback"]);
        assert_eq!(pattern.patterns.len(), 1);
        assert_eq!(pattern.patterns[0].weight, 3.0);
        assert_eq!(
            pattern.patterns[0].entries.as_ref(),
            [PatternEntry {
                tile: "TileA".to_owned(),
                offset: IVec2::new(0, 0),
            }]
        );
    }

    #[test]
    fn material_name_and_texture_queries() {
        let db = MaterialDatabase::with_builtins();

        assert!(db.name_eq_ignore_ascii_case(1, "standard").unwrap());
        assert!(!db.name_eq_ignore_ascii_case(1, "Concrete").unwrap());
        assert_eq!(
            db.get_by_name("Concrete").unwrap().texture_tiling(),
            Some(45)
        );
        assert_eq!(db.get_by_name("Standard").unwrap().texture_tiling(), None);
    }
}

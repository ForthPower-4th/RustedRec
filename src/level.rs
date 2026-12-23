use crate::database;
use crate::database::lightmap::Lightmap;
use crate::database::prop::PropTypeInfo;
use crate::database::prop::{Prop, PropRenderTime};
use crate::lingo::LingoNode;
use crate::geometry::{IVec2, UVec2, Vec2};
use crate::util::{DictExt, MosaicPlantColorIntensity, PropEffectColor, RopeReleaseMode};
use anyhow::{Context, Result, anyhow, bail};
use bitflags::bitflags;
use log::warn;
use rand::{RngExt, rng};
use std::collections::HashMap;
use std::path::Path;
type Material = usize; // use Rained regulation, 0: sentinel value representing empty material
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub(crate) enum GeoType {
    #[default]
    Air = 0,
    Solid = 1,
    SlopeRightUp = 2,
    SlopeLeftUp = 3,
    SlopeRightDown = 4,
    SlopeLeftDown = 5,
    Platform = 6,
    ShortcutEntrance = 7,
    // 8th enum is empty
    Glass = 9,
}
impl GeoType {
    pub(crate) fn is_slope(self) -> bool {
        matches!(
            self,
            Self::SlopeRightUp | Self::SlopeLeftUp | Self::SlopeRightDown | Self::SlopeLeftDown
        )
    }
}

impl TryFrom<i32> for GeoType {
    type Error = anyhow::Error;

    fn try_from(value: i32) -> Result<Self> {
        Ok(match value {
            0 => Self::Air,
            1 => Self::Solid,
            2 => Self::SlopeRightUp,
            3 => Self::SlopeLeftUp,
            4 => Self::SlopeRightDown,
            5 => Self::SlopeLeftDown,
            6 => Self::Platform,
            7 => Self::ShortcutEntrance,
            9 => Self::Glass,
            other => bail!("unknown geometry type {other}"),
        })
    }
}
bitflags! {
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
    pub struct LevelObject:usize {
        const HORIZONTAL_BEAM = 1<<0;
        const VERTICAL_BEAM = 1<<1;
        const HIVE = 1<<2;
        const SHORTCUT_MARK = 1<<3; // always appears with shortcut entrance
        const SHORTCUT = 1<<4;
        const ENTRANCE = 1<<5;
        const CREATURE_DEN = 1<<6;
         // Likely, 1<<7 is empty
        const ROCK = 1<<8;
        const SPEAR = 1<<9;
        const CRACK = 1<<10;
        const FORBID_FLY_CHAIN = 1<<11;
        const GARBAGE_WORM = 1<<12;
        //ID jumps 13 to 18
        const WATERFALL = 1<<17;
        const WHACK_A_MOLE_HOLE = 1<<18;
        const WORM_GRASS = 1<<19;
        const SCAVENGER_HOLE = 1<<20;
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TileInfo {
    // Rained expand tile_info struct into level cell as 4 independent properties
    // to follow the rust's convention, tile_info will be integrated as TileInfo
    pub tile_root_x: usize,
    pub tile_root_y: usize,
    pub tile_layer: usize,
}
#[derive(Debug, Clone, Default, Eq, PartialEq, Hash)]
pub struct LevelCell {
    pub geo: GeoType,
    pub level_object: LevelObject,
    pub material: Material,
    pub tile: Option<TileInfo>,
    pub tile_head: Option<&'static Tile>,
}
impl LevelCell {
    pub fn add(&mut self, obj: LevelObject) {
        self.level_object |= obj;
    }
    pub fn remove(&mut self, obj: LevelObject) {
        self.level_object &= !obj;
    }
    pub fn has(&self, obj: LevelObject) -> bool {
        self.level_object.contains(obj)
    }
}
pub struct Camera {
    // Rained Comment:
    // camera size is 70x39 tiles
    // camera red border is 52.5x35
    // left black inner border is 1 tile away
    // game resolution is 1040x800
    // render_written_by_llm_and_i_will_rewrite_it scales up pixels by 1.25 (each tile is 16 pixels) (me smort. i was already aware tiles were 20 px large)
    // quad save format: [A, O]
    //  A: clockwise angle in degrees, where 0 is up
    //  O: offset number from 0 to 1 (1.0 translate to 4 tiles)
    // corner order is: TL, TR, BR, BL
    pub position: Vec2,
    pub corner_offset: [f32; 4],
    pub corner_angles: [f32; 4],
    /// Original `[A, O]` angle from the level file, in degrees. The renderer's
    /// `quadifyMember` uses degrees; keep the exact file value to avoid a
    /// radians round-trip changing quad sampling at the edge.
    pub corner_angles_degrees: [f64; 4],
    pub corner_offset_exact: [f64; 4],
}
impl Default for Camera {
    fn default() -> Self {
        // C# `Camera()` is `this(new(1f, 1f))`.
        Self::new(1f32, 1f32)
    }
}
impl Camera {
    /// <summary>
    /// Size of the in-game 16:9 view area.
    /// </summary>
    const WIDE_SCREEN_SIZE: Vec2 = Vec2 {
        x: 68.3f32,
        y: 38.4f32,
    };
    /// <summary>
    /// Size of the in-game 4:3 ("fullscreen" aspect ratio) view area.
    /// </summary>
    const STANDARD_SIZE: Vec2 = Vec2 {
        x: 51.2f32,
        y: 38.4f32,
    };
    /// <summary>
    /// Full size of the render_written_by_llm_and_i_will_rewrite_it output.
    /// </summary>
    const SIZE: Vec2 = Vec2 { x: 70f32, y: 40f32 };
    pub fn new(pos_x: f32, pos_y: f32) -> Self {
        Self {
            position: Vec2::new(pos_x, pos_y),
            corner_offset: [0f32; 4],
            corner_angles: [0f32; 4],
            corner_angles_degrees: [0f64; 4],
            corner_offset_exact: [0f64; 4],
        }
    }
    pub(crate) fn deformed_quad(&self, width: usize, height: usize, fac: f64) -> Option<[Vec2; 4]> {
        let width = width as f64;
        let height = height as f64;
        let base = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)];
        let mut identity = true;
        let quad: [(f64, f64); 4] = std::array::from_fn(|corner| {
            let angle = self.corner_angles_degrees[corner];
            let rad = -2.0 * std::f64::consts::PI * ((angle + 90.0) / 360.0);
            let direction = (-rad.cos(), rad.sin());
            let scalar = self.corner_offset_exact[corner] * fac * 2.5;
            let q = (
                base[corner].0 + direction.0 * scalar,
                base[corner].1 + direction.1 * scalar,
            );
            if (q.0 - base[corner].0).abs() >= f64::EPSILON
                || (q.1 - base[corner].1).abs() >= f64::EPSILON
            {
                identity = false;
            }
            q
        });
        if identity {
            return None;
        }
        Some(quad.map(|(x, y)| Vec2::new(x as f32, y as f32)))
    }
    pub fn get_corner_offset(&self, corner_index: usize) -> Vec2 {
        assert!(corner_index < 4);
        Vec2::from_clockwise_radians(self.corner_angles[corner_index])
            * self.corner_offset[corner_index]
            * 4f32
    }
    pub fn get_corner_position(&self, corner_index: usize, offset: bool) -> Vec2 {
        assert!(corner_index < 4);
        let x = (corner_index == 1) | (corner_index == 2);
        let y = (corner_index == 3) | (corner_index == 4);
        let offset = if offset {
            self.get_corner_offset(corner_index)
        } else {
            Vec2::ZERO
        };
        Vec2::new(
            self.position.x + if x { Self::SIZE.x } else { 0f32 } + offset.x,
            self.position.y + if y { Self::SIZE.y } else { 0f32 } + offset.y,
        )
    }
}

use crate::database::effects_database::{
    CustomEffectConfig, EffectInit, EffectKind, EffectLayerMode, PlantColor,
};
use crate::database::prop_database::{PropFlags, PropType};
use crate::database::tile_database::Tile;
use crate::lingo::parse_lingo;

pub struct EffectMatrix {
    width: usize,
    height: usize,
    values: Box<[f32]>,
}
impl EffectMatrix {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            values: Box::from(vec![0f32; width * height]),
        }
    }
    pub fn get_width(&self) -> usize {
        self.width
    }
    pub fn get_height(&self) -> usize {
        self.height
    }
    pub fn get_value(&self, x: usize, y: usize) -> f32 {
        assert!(x < self.width && y < self.height);
        self.values[y * self.width + x]
    }
    pub fn set_value(&mut self, x: usize, y: usize, value: f32) {
        assert!(x < self.width && y < self.height);
        self.values[y * self.width + x] = value;
    }
    pub fn fill(&mut self, value: f32) {
        self.values.fill(value);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomValue {
    // String: indexed into CustomEffectConfig::String::options
    Choice(usize),
    // Integer: value itself
    Num(i32),
}
pub struct Effect {
    pub init: &'static EffectInit,
    pub layer: Option<EffectLayerMode>,
    // None : do not support plant_color option
    pub plant_color: Option<PlantColor>,
    pub affect_gradient_and_decals: Option<bool>,
    pub is_3d: bool,
    pub seed: usize,
    pub require_in_bounds: Option<bool>,
    pub matrix: EffectMatrix,
    pub custom_values: Box<[CustomValue]>, // haven't realized anything about sky root option
}
impl Effect {
    pub fn new(width: usize, height: usize, init: &'static EffectInit) -> Self {
        let custom_values = init
            .custom_configs
            .iter()
            .map(|config| -> CustomValue {
                match config {
                    CustomEffectConfig::CustomEffectString {
                        options, default, ..
                    } => {
                        //unwrap is safe, options must contain default value, which is checked in constructor
                        CustomValue::Choice(
                            options
                                .iter()
                                .position(|each_option| *each_option == *default)
                                .unwrap(),
                        )
                    }
                    CustomEffectConfig::CustomEffectInteger {
                        min_inclusive,
                        max_inclusive,
                        ..
                    } => CustomValue::Num(rng().random_range(*min_inclusive..=*max_inclusive)),
                }
            })
            .collect::<Vec<CustomValue>>()
            .into_boxed_slice();
        let mut matrix = EffectMatrix::new(width, height);
        matrix.fill(init.fill_with);
        Self {
            init,
            layer: init.layer_settings.as_ref().map(|a| a.default),
            plant_color: init.default_plant_color,
            affect_gradient_and_decals: init.decal_affect_default,
            //here rained use func SkyrootsFixConfig to load drizzle configurations file, but I haven't realized it just yet
            require_in_bounds: if init.supports_in_bounds {
                Some(false)
            } else {
                None
            },
            is_3d: false,
            seed: rng().random_range(0..=500),
            custom_values,
            matrix,
        }
    }
}
struct WaterInfo {
    water_level: usize,
    is_water_in_front: bool,
}
pub(crate) struct Level {
    // public static readonly LevelObject[] ShortcutObjects has been moved into LevelObject enum
    pub layers: Box<[LevelCell]>, // three-dimensional array
    width: usize,
    height: usize,
    pub buffer_tiles_left: usize,
    pub buffer_tiles_right: usize,
    pub buffer_tiles_top: usize,
    pub buffer_tiles_bottom: usize,
    pub default_material: Material, // default : Some(2) Concrete material
    cameras: Vec<Camera>,
    pub prioritized_camera: Option<Camera>,
    // TODO(lightmap): C# `LightMap` also supports editing; only loading is ported.
    pub lightmap: Lightmap,
    pub light_angle: f32,
    pub light_distance: f32,
    pub effects: Vec<Effect>,
    pub props: Vec<Prop>,
    pub chain_data: HashMap<(usize, usize, usize), UVec2>,
    pub tile_seed: usize,
    pub default_medium: bool, // idk what the hell this does
    pub has_sunlight: bool,
    pub has_water: Option<WaterInfo>,
}
impl Level {
    pub fn get_cameras(&self) -> &Vec<Camera> {
        &self.cameras
    }
    pub fn get_width(&self) -> usize {
        self.width
    }
    pub fn get_height(&self) -> usize {
        self.height
    }
    pub fn get_level_cell(&self, layer: usize, x: usize, y: usize) -> &LevelCell {
        &self.layers[layer * self.width * self.height + x * self.height + y]
    }
    pub fn level_size_tiles(&self) -> IVec2 {
        IVec2::new(self.width as i32, self.height as i32)
    }
    pub fn within_level_bounds(&self, world_tile: IVec2) -> bool {
        world_tile.x >= 0
            && world_tile.y >= 0
            && world_tile.x < self.width as i32
            && world_tile.y < self.height as i32
    }
    /// Mirrors C# `withinBoundsOfLevel`. The Lingo `inside(rect)` test is
    /// half-open, so the C# 1-based `rect(2, 2, width, height)` becomes
    /// `1..width - 1` / `1..height - 1` in 0-based coordinates.
    ///
    /// Kept as part of the shared Level query surface for effect ports that
    /// need the sky-root bounds; the currently ported effect subset does not
    /// call it yet.
    #[allow(dead_code)]
    pub fn within_sky_bounds(&self, world_tile: IVec2) -> bool {
        world_tile.x >= 1
            && world_tile.y >= 1
            && world_tile.x < self.width as i32 - 1
            && world_tile.y < self.height as i32 - 1
    }
    pub fn cell_geo(&self, world_tile: IVec2, layer: usize) -> GeoType {
        if !self.within_level_bounds(world_tile) || layer >= 3 {
            return GeoType::Solid;
        }
        self.get_level_cell(layer, world_tile.x as usize, world_tile.y as usize)
            .geo
    }
    pub fn cell_flags(&self, world_tile: IVec2, layer: usize) -> LevelObject {
        if !self.within_level_bounds(world_tile) || layer >= 3 {
            return LevelObject::empty();
        }
        self.get_level_cell(layer, world_tile.x as usize, world_tile.y as usize)
            .level_object
    }
    pub(crate) fn material_id(&self, cell: &LevelCell) -> usize {
        if cell.material == 0 {
            self.default_material
        } else {
            cell.material
        }
    }
    pub const LAYER_COUNT: usize = 3;
}

/// C# `LevelLoadResult` (`ILevelFileFormat.cs`): the loaded level plus the
/// assets that could not be resolved from the databases.
pub struct LevelLoadResult {
    pub level: Level,
    pub had_unrecognized_assets: bool,
    pub unrecognized_materials: Vec<String>,
    pub unrecognized_tiles: Vec<String>,
    pub unrecognized_props: Vec<String>,
    pub unrecognized_effects: Vec<String>,
}

/// Rained VanillaFileFormat.cs LoadRaw(L127 - 1331)
pub fn load_level_from_lingo(
    level_data: &str,
    lightmap_path: Option<&Path>,
) -> Result<LevelLoadResult> {
    let mut unknown_materials: Vec<String> = Vec::new();
    let mut unknown_tiles: Vec<String> = Vec::new();
    let mut unknown_props: Vec<String> = Vec::new();
    let mut unknown_effects: Vec<String> = Vec::new();
    //  treats `\r`, `\n` and `\r\n` as line breaks.
    // `str::lines` which only splits on `\n`, is not enough.
    let level_lines = line_ending::LineEnding::split(level_data);
    let mut lines = level_lines.iter().map(String::as_str);

    // a shitty converting helper func, just ignore it
    // parse a line into LingoNode
    // @params : loaded_name, line_number, used for error message
    // valid_to_be_omitted : whether line == None is valid
    fn helper_load_func<T>(
        line: Option<&str>,
        loaded_name: &str,
        line_number: u8,
        valid_to_be_omitted: bool,
    ) -> Result<Option<T>>
    where
        T: TryFrom<LingoNode>,
        T::Error: Into<anyhow::Error>,
    {
        let result = line
            .map(parse_lingo)
            .unwrap_or(Err(anyhow!("line {line_number} ({loaded_name}): missing")))
            .context(format!(
                "line {line_number} ({loaded_name}): failed to parse"
            ))
            .and_then(|node| T::try_from(node).map_err(Into::into)); // non-property-list optional line is treated as absent instead of failing.

        match result {
            Ok(t) => Ok(Some(t)),
            Err(err) if valid_to_be_omitted => {
                warn!("{}", err);
                Ok(None)
            }
            Err(err) => Err(err),
        }
    }

    //safe to unwrap, never return Ok(None) s.t. valid_to_be_omitted == false
    let level_geometry: Vec<Vec<Vec<Vec<LingoNode>>>> =
        helper_load_func(lines.next(), "geometry", 1, false)?.unwrap();
    let mut level_tile_data: Vec<(String, LingoNode)> =
        helper_load_func(lines.next(), "tile", 2, false)?.unwrap();
    let mut level_effect_data: Vec<(String, LingoNode)> =
        helper_load_func(lines.next(), "effect", 3, false)?.unwrap();
    let mut level_light_data: Vec<(String, LingoNode)> =
        helper_load_func(lines.next(), "light", 4, false)?.unwrap();
    let mut level_misc_data: Vec<(String, LingoNode)> =
        helper_load_func(lines.next(), "misc", 5, false)?.unwrap();
    let mut level_properties: Vec<(String, LingoNode)> =
        helper_load_func(lines.next(), "level properties", 6, false)?.unwrap();

    // commented by Rained developer:
    // it is valid for these lines to be omitted
    // i assume these were features not present in older versions of the RWLE
    let level_camera_data: Option<Vec<(String, LingoNode)>> =
        helper_load_func(lines.next(), "camera", 7, true)?;
    let level_water_data: Option<Vec<(String, LingoNode)>> =
        helper_load_func(lines.next(), "water", 8, true)?;
    let level_prop_data: Option<Vec<(String, LingoNode)>> =
        helper_load_func(lines.next(), "prop", 9, true)?;

    // get level dimensions
    let level_size: UVec2 = level_properties
        .take("size")
        .context("line 6 (level properties): missing `#size`")?
        .try_into()
        .context("line 6 (level properties): `#size` is not a non-negative point")?;
    let width = level_size.x;
    let height = level_size.y;
    let lightmap = match lightmap_path {
        Some(path) => match Lightmap::from_png(path, width, height) {
            Ok(lightmap) => lightmap,
            Err(err) => {
                warn!(
                    "Failed to load lightmap {}: {err:#}; using blank lightmap",
                    path.display()
                );
                Lightmap::new(width, height)
            }
        },
        None => Lightmap::new(width, height),
    };
    let extra_tiles: [usize; 4] = level_properties
        .take("extraTiles")
        .context("line 6 (level properties): missing `#extraTiles`")?
        .try_into()
        .context("line 6 (level properties): `#extraTiles` must be a list of 4 integers")?;
    let seed = level_properties
        .take("tileSeed")
        .context("line 6 (level properties): missing `#tileSeed`")?
        .try_into()?;
    let has_sunlight = match level_properties.take("light") {
        None => true,
        Some(node) => i32::try_from(node)? != 0,
    };
    let default_medium: bool = level_misc_data
        .take("defaultTerrain")
        .context("line 5 (misc): missing `#defaultTerrain`")?
        .try_into()?;

    // read light data
    let light_angle: f32 = level_light_data
        .take("lightAngle")
        .context("line 4 (light): missing `#lightAngle`")?
        .try_into()
        .context("line 4 (light): `#lightAngle` must be a number")?;
    let light_distance: f32 = level_light_data
        .take("flatness")
        .context("line 4 (light): missing `#flatness`")?
        .try_into()
        .context("line 4 (light): `#flatness` must be a number")?;
    let light_angle = light_angle / 180f32 * std::f32::consts::PI;
    // TODO(lightmap): C# `LoadRaw` also takes the light map `Image`; not ported yet.

    // so horrible nesting....
    let layer_count = Level::LAYER_COUNT;
    let mut layers = vec![LevelCell::default(); width * height * layer_count];
    for (x, yv) in level_geometry.into_iter().enumerate() {
        for (y, zv) in yv.into_iter().enumerate() {
            for (z, cell) in zv.into_iter().enumerate() {
                if x >= width || y >= height || z >= layer_count {
                    bail!(
                        "line 1 (geometry) at ({x}, {y}, layer {z}): outside the {width}x{height}x{layer_count} level"
                    );
                }
                let Ok([geo_node, flags_node]) = <[LingoNode; 2]>::try_from(cell) else {
                    // consume cell rather than borrow it
                    bail!("line 1 (geometry) at ({x}, {y}, layer {z}): expected `[geo, flags]`");
                };

                let geo = GeoType::try_from(i32::try_from(geo_node)?)?;
                let level_object = Vec::<usize>::try_from(flags_node)?
                    .iter()
                    .fold(Some(LevelObject::empty()), |level_object, flag| {
                        return match level_object {
                            // safe to use "as". flag never be larger than usize::MAX
                            Some(obj) => Some(
                                obj | LevelObject::from_bits_retain(
                                    1usize.checked_shl(flag.checked_sub(1)? as u32)?,
                                ),
                            ),
                            None => None,
                        };
                    })
                    .context(format!(
                        "line 1 (geometry) at ({x}, {y}, layer {z}): failed to parse level_object"
                    ))?;

                layers[z * width * height + x * height + y] = LevelCell {
                    geo,
                    level_object,
                    ..LevelCell::default() // the material is filled later at line 439
                };
            }
        }
    }
    // read tile data
    let tile_matrix: Vec<Vec<Vec<Vec<(String, LingoNode)>>>> = level_tile_data
        .take("tlMatrix")
        .context("line 2 (tile): missing `#tlMatrix`")?
        .try_into()
        .context("line 2 (tile): `#tlMatrix` is malformed")?;
    // get default material
    let default_material_name: String = level_tile_data
        .take("defaultMaterial")
        .context("line 2 (tile): missing `#defaultMaterial`")?
        .try_into()?;
    let material_info = database::material_database().get_by_name(default_material_name.as_str());
    let default_material = match material_info {
        Some(info) => info
            .id
            .try_into()
            .context("line 2 (tile): `#defaultMaterial` id is negative or too large")?,
        None => {
            // unrecognized material
            warn!("line 2 (tile): unrecognized default material {default_material_name}");
            if !unknown_materials.contains(&default_material_name) {
                unknown_materials.push(default_material_name);
            }
            0
        }
    };
    let mut chain_data: HashMap<(usize, usize, usize), UVec2> = HashMap::new();
    // read tile matrix
    //to avoid over-nesting, I extract the core func out of the for loop as a closure
    //so horrible nesting >:(
    let mut helper_modify_tile_func = |type_: &str,
                                       data_obj: LingoNode,
                                       modified_cell: &mut LevelCell,
                                       pos: (usize, usize, usize)|
     -> Result<()> {
        // Material = usize, 0: empty material
        match type_ {
            "default" => return Ok(()), //empty material
            "material" => {
                let name: String = data_obj
                    .try_into()
                    .context("line 2 (tile matrix): `material` data must be a string")?;
                let material_info = database::material_database().get_by_name(name.as_str());
                match material_info {
                    Some(info) => {
                        modified_cell.material = info.id; // fill material
                        Ok(())
                    }
                    None => {
                        //unrecognized material
                        warn!("line 2 (tile matrix): unrecognized material {name}");
                        if !unknown_materials.contains(&name) {
                            unknown_materials.push(name);
                        }
                        Ok(())
                    }
                }
            }
            "tileBody" => {
                let [pos, layer]: [LingoNode; 2] = data_obj
                    .try_into()
                    .context("line 2 (tile matrix): `tileBody` data must be `[point, layer]`")?;
                let pos: UVec2 = pos.try_into().context(
                    "line 2 (tile matrix): `tileBody` position must be a non-negative point",
                )?;
                let layer: usize = layer
                    .try_into()
                    .context("line 2 (tile matrix): `tileBody` layer must be an integer")?;
                if !(1..=3).contains(&layer) {
                    bail!("line 2 (tile matrix): `tileBody` layer {layer} is out of range");
                }
                if pos.x == 0 || pos.y == 0 {
                    bail!("line 2 (tile matrix): `tileBody` position must be 1-based");
                }
                let tile_info = TileInfo {
                    tile_root_x: pos.x - 1,
                    tile_root_y: pos.y - 1,
                    tile_layer: layer - 1,
                };
                modified_cell.tile = Some(tile_info);
                Ok(())
            }
            "tileHead" => {
                let (name, chain_end) = {
                    if let Ok([_, name]) = <[LingoNode; 2]>::try_from(&data_obj) {
                        (name, None)
                    } else if let Ok([_, name, chain_end]) = <[LingoNode; 3]>::try_from(&data_obj) {
                        (name, Some(chain_end))
                    } else {
                        bail!(
                            "line 2 (tile matrix): `tileHead` data must be `[point, name]` or `[point, name, point|\"NONE\"]`"
                        );
                    }
                };

                let name: String = name
                    .try_into()
                    .context("line 2 (tile matrix): `tileHead` name must be a string")?;

                let tile_db = database::tile_database();
                if let Some(tile) = tile_db.get_tile(name.as_str()) {
                    modified_cell.tile_head = Some(tile);

                    if tile.has_tag("Chain Holder")
                        && let Some(chain_end) = chain_end
                    {
                        // build chain data
                        match chain_end {
                            LingoNode::String(value) if value == "NONE" => {}
                            node => {
                                let chain_pos: UVec2 = node.try_into().context(
                                    "line 2 (tile matrix): `tileHead` chain end must be a non-negative point or \"NONE\"",
                                )?;
                                if chain_pos.x == 0 || chain_pos.y == 0 {
                                    bail!(
                                        "line 2 (tile matrix): `tileHead` chain end must be 1-based"
                                    );
                                }
                                chain_data
                                    .insert(pos, UVec2::new(chain_pos.x - 1, chain_pos.y - 1));
                            }
                        }
                    }
                } else {
                    warn!("line 2 (tile matrix): unrecognized tile {name}");
                    if !unknown_tiles.contains(&name) {
                        unknown_tiles.push(name);
                    }
                }
                Ok(())
            }
            _ => {
                bail!(
                    "line 2 (tile matrix): invalid tile type {type_}, expected `default`, `material`, `tileBody` or `tileHead`"
                )
            }
        }
    };
    for (x, xv) in tile_matrix.into_iter().enumerate() {
        for (y, yv) in xv.into_iter().enumerate() {
            for (z, mut cell_data) in yv.into_iter().enumerate() {
                let type_: String = cell_data
                    .take("tp")
                    .context(format!(
                        "line 2 (tile matrix) at (x: {x}, y: {y}): missing `#tp`"
                    ))?
                    .try_into()
                    .context(format!(
                        "line 2 (tile matrix) at (x: {x}, y: {y}): `#tp` must be a string"
                    ))?;
                let data_obj: LingoNode = cell_data.take("data").context(format!(
                    "line 2 (tile matrix) at (x: {x}, y: {y}): missing `#data`"
                ))?;
                helper_modify_tile_func(
                    type_.as_str(),
                    data_obj,
                    &mut layers[z * (width * height) + x * height + y],
                    (z, x, y),
                )
                .context(format!(
                    "line 2 (tile matrix) at (x: {x}, y: {y}): failed to apply the cell"
                ))?;
            }
        }
    }
    // read effects data
    let effect_list: Vec<Vec<(String, LingoNode)>> = level_effect_data
        .take("effects")
        .context("line 3 (effect): missing `#effects`")?
        .try_into()
        .context("line 3 (effect): `#effects` must be a list of property lists")?;

    let effects_db = database::effects_database();
    let mut effects: Vec<Effect> = Vec::with_capacity(effect_list.len());

    for (idx, mut effect_data) in effect_list.into_iter().enumerate() {
        let name: String = effect_data
            .take("nm")
            .context(format!("line 3 (effect {idx}): missing `#nm`"))?
            .try_into()
            .context(format!("line 3 (effect {idx}): `#nm` must be a string"))?;
        let type_name: String = effect_data
            .take("tp")
            .context(format!("line 3 (effect {idx}): missing `#tp`"))?
            .try_into()
            .context(format!("line 3 (effect {idx}): `#tp` must be a string"))?;

        let Some(effect_init) = effects_db.get_effect_with_name(name.as_str()) else {
            warn!("line 3 (effect {idx}): unrecognized effect '{name}'");
            if !unknown_effects.contains(&name) {
                unknown_effects.push(name);
            }
            continue;
        };

        let required_type = match effect_init.kind {
            EffectKind::Nn => "nn",
            EffectKind::StandardErosion { .. } => "standardErosion",
        };
        if required_type != type_name {
            bail!("line 3 (effect {idx}): '{name}' has incompatible parameters");
        }

        let mut effect = Effect::new(width, height, effect_init);

        // `#mtrx` is column-major: the outer index is x
        let matrix: Vec<Vec<LingoNode>> = effect_data
            .take("mtrx")
            .context(format!("line 3 (effect {idx}): missing `#mtrx`"))?
            .try_into()
            .context(format!(
                "line 3 (effect {idx}): `#mtrx` must be a 2-dimension matrix"
            ))?;
        for (x, yv) in matrix.into_iter().enumerate() {
            for (y, value) in yv.into_iter().enumerate() {
                if x >= width || y >= height {
                    bail!(
                        "line 3 (effect {idx}): `#mtrx` is larger than the level ({width}x{height})"
                    );
                }
                effect.matrix.set_value(x, y, f32::try_from(value)?);
            }
        }

        // read effect options
        // `#options` entries are `[name, values, selected]`
        let options: Vec<Vec<LingoNode>> = effect_data
            .take("options")
            .context(format!("line 3 (effect {idx}): missing `#options`"))?
            .try_into()
            .context(format!("line 3 (effect {idx}): `#options` must be a list"))?;
        for option in options {
            let [option_name, values, selected] = option.as_slice() else {
                warn!(
                    "line 3 (effect {idx}): an option must be `[name, values, selected]` of length 3, got {} elements",
                    option.len()
                );
                continue;
            };
            let option_name: String = option_name.try_into()?;
            if option_name == "Seed" {
                effect.seed = selected.try_into()?;
                continue;
            }
            if option_name == "Delete/Move" {
                continue;
            }
            // the list of options are stored in the level file
            // alongside the selected option as a string
            let values: Vec<String> = values.try_into()?;
            let option_index =
                if !values.is_empty() {
                    let selected: String = selected.try_into()?;
                    values.iter().position(|value| *value == selected).unwrap_or_else(|| {
                    let message = format!(
                        "Invalid value {selected} for option {option_name} for effect {name}"
                    );
                    warn!("{message}");
                    0
                })
                } else {
                    0
                };
            match option_name.as_str() {
                "Layers" => {
                    effect.layer = Some(
                        EffectLayerMode::from_index(option_index)
                            .context(format!("line 3 (effect {idx}): invalid `Layers` option"))?,
                    );
                }
                "Color" => {
                    effect.plant_color = Some(
                        PlantColor::from_index(option_index)
                            .context(format!("line 3 (effect {idx}): invalid `Color` option"))?,
                    );
                }
                "3D" => effect.is_3d = option_index != 0,
                "Affect Gradients and Decals" => {
                    effect.affect_gradient_and_decals = Some(option_index == 0);
                }
                "Require In-Bounds" => {
                    effect.require_in_bounds = Some(option_index == 0);
                }
                other => {
                    let Some(config_index) = effect_init
                        .custom_configs
                        .iter()
                        .position(|config| config.get_name() == other)
                    else {
                        let message = format!("Unknown option '{other}' in effect '{name}'");
                        warn!("{message}");
                        continue;
                    };

                    effect.custom_values[config_index] =
                        match &effect_init.custom_configs[config_index] {
                            CustomEffectConfig::CustomEffectInteger { .. } => {
                                CustomValue::Num(selected.try_into()?)
                            }
                            _ => CustomValue::Choice(option_index),
                        };
                }
            }
        }
        effects.push(effect);
    }

    // read camera data
    let cameras: Vec<Camera> = if let Some(mut level_camera_data) = level_camera_data {
        let camera_positions: Vec<Vec2> = level_camera_data
            .take("cameras")
            .context("line 7 (camera): missing `#cameras`")?
            .try_into()
            .context("line 7 (camera): `#cameras` must be a list")?;

        let mut cameras: Vec<Camera> = camera_positions
            .into_iter()
            .map(|position| Camera {
                position: position / 20f32,
                ..Default::default()
            })
            .collect();

        // Each camera's corner shape is stored as `[angle (degrees), offset]` per corner.
        if let Some(quads) = level_camera_data
            .take("quads") //Option<LingoNode>
            .map(Vec::<[[f64; 2]; 4]>::try_from) // Option<Result<Vec>>
            .transpose() //Result<Option<Vec>>
            .context("line 7 (camera): `#quads` is malformed")?
        {
            //Option<Vec>
            if quads.len() > cameras.len() {
                bail!("line 7 (camera): more `#quads` than cameras");
            }
            for (camera, quad) in cameras.iter_mut().zip(quads) {
                for (corner, [angle, offset]) in quad.into_iter().enumerate() {
                    // commented by rained developers
                    // i did not think this through
                    // although, i'm not sure how to do Newtonsoft.Json-esque

                    // i don't care, i'm just copying it lol
                    camera.corner_angles[corner] = (angle as f32).to_radians();
                    camera.corner_angles_degrees[corner] = angle;
                    camera.corner_offset[corner] = offset as f32;
                    camera.corner_offset_exact[corner] = offset;
                }
            }
        }

        cameras
    } else {
        vec![Camera {
            position: Vec2::new(1f32, 1f32),
            ..Default::default()
        }]
    };

    // read water data
    let has_water = match level_water_data {
        Some(mut level_water_data) => {
            let water_level: i32 = level_water_data
                .take("waterLevel")
                .context("line 8 (water): missing `#waterLevel`")?
                .try_into()
                .context("line 8 (water): `#waterLevel` must be an integer")?;
            let is_water_in_front: bool = level_water_data
                .take("waterInFront")
                .context("line 8 (water): missing `#waterInFront`")?
                .try_into()
                .context("line 8 (water): `#waterInFront` must be an integer")?;

            usize::try_from(water_level)
                .ok()
                .map(|water_level| WaterInfo {
                    water_level,
                    is_water_in_front,
                })
        }
        None => None,
    };

    //READ PROP DATA
    let mut props: Vec<Prop> = Vec::new();
    if let Some(mut level_prop_data) = level_prop_data {
        let prop_db = database::prop_database();
        let prop_list: Vec<[LingoNode; 5]> = level_prop_data
            .take("props")
            .context("line 9 (prop): missing `#props`")?
            .try_into()
            .context("line 9 (prop): `#props` must be a list")?;

        for prop in prop_list {
            let [depth, name, _, quad_corner_data, more_data] = prop;
            let depth: i32 = depth
                .try_into()
                .context("line 9 (prop): `depth` must be an integer")?;
            let name: String = name
                .try_into()
                .context("line 9 (prop): prop name must be a string")?;

            // File stores corners in 16-per-tile units; internal transform is in tiles.
            let corners: [Vec2; 4] = quad_corner_data
                .try_into()
                .context("line 9 (prop): expected 4 corner points")?;
            let corners = corners.map(|corner| corner / 16f32);

            // Skip index 2: it is the vanilla editor's category/index pair, not a lookup key.
            let mut more_data: Vec<(String, LingoNode)> = more_data
                .try_into()
                .context("line 9 (prop): `#more` must be a property list")?;
            let mut settings: Vec<(String, LingoNode)> = more_data
                .take("settings")
                .context("line 9 (prop): missing `#settings`")?
                .try_into()
                .context("line 9 (prop): `#settings` must be a property list")?;

            let Some(prop_init) = prop_db.try_get_prop_from_name(&name) else {
                warn!("unrecognized prop '{}'", name);
                if !unknown_props.contains(&name) {
                    unknown_props.push(name);
                }
                continue;
            };

            let depth_offset =
                u8::try_from(-depth).context("line 9 (prop): depth offset is out of range")?;
            let render_order: i32 = settings
                .take("renderorder")
                .context("line 9 (prop): missing `#renderorder`")?
                .try_into()
                .context("line 9 (prop): `#renderorder` must be an integer")?;
            let seed: usize = settings
                .take("seed")
                .context("line 9 (prop): missing `#seed`")?
                .try_into()
                .context("line 9 (prop): `#seed` must be an integer")?;
            let render_time: u8 = settings
                .take("renderTime")
                .context("line 9 (prop): missing `#renderTime`")?
                .try_into()
                .context("line 9 (prop): `#renderTime` must be an integer")?;
            let render_time = match render_time {
                0 => PropRenderTime::PreEffects,
                1 => PropRenderTime::PostEffects,
                other => bail!("line 9 (prop): unknown `#renderTime` value {other}"),
            };

            let mut prop = Prop::new_with_corners(prop_init, corners);
            prop.depth_offset = depth_offset;
            prop.render_order = render_order;
            prop.seed = seed;
            prop.render_time = render_time;

            if let Some(node) = settings.take("customDepth") {
                prop.custom_depth = node
                    .try_into()
                    .context("line 9 (prop): `#customDepth` must be an integer")?;
            }
            if let Some(node) = settings.take("color") {
                let color_index: usize = node
                    .try_into()
                    .context("line 9 (prop): `#color` must be an integer")?;
                prop.custom_color = color_index
                    .checked_sub(1)
                    .and_then(|index| prop_db.prop_colors().get(index));
            }
            if let Some(node) = settings.take("variation") {
                // Level files store `prop.Variation + 1`; C# keeps the result as an int,
                // so 0 in the file legitimately becomes -1.
                let variation: i32 = node
                    .try_into()
                    .context("line 9 (prop): `#variation` must be an integer")?;
                prop.variation = variation - 1;
            }
            if let Some(node) = settings.take("applyColor") {
                prop.apply_color = node
                    .try_into()
                    .context("line 9 (prop): `#applyColor` must be an integer")?;
            }

            // C# parses these two rope settings for every prop and warns on mismatches.
            let is_rope = matches!(prop_init.type_, PropType::Rope { .. });
            let can_set_thickness = prop_init.prop_flags.contains(PropFlags::CAN_SET_THICKNESS);

            let release_mode = match settings.take("release") {
                Some(node) => {
                    if is_rope {
                        let value: i32 = node
                            .try_into()
                            .context("line 9 (prop): `#release` must be an integer")?;
                        match value {
                            0 => RopeReleaseMode::None,
                            -1 => RopeReleaseMode::Left,
                            1 => RopeReleaseMode::Right,
                            other => bail!("line 9 (prop): invalid rope release mode {other}"),
                        }
                    } else {
                        warn!(
                            "Rope release mode was specified for a regular prop {}",
                            prop_init.name
                        );
                        RopeReleaseMode::None
                    }
                }
                None => RopeReleaseMode::None,
            };

            let thickness = match settings.take("thickness") {
                Some(node) => {
                    if is_rope && can_set_thickness {
                        let value: f32 = node
                            .try_into()
                            .context("line 9 (prop): `#thickness` must be a number")?;
                        Some(value)
                    } else {
                        warn!(
                            "Wire thickness was specified for an incompatible prop {}",
                            prop_init.name
                        );
                        None
                    }
                }
                None => None,
            };

            // read rope
            if is_rope {
                let points_data: Vec<Vec2> = more_data
                    .take("points")
                    .context("line 9 (prop): rope prop requires `#points`")?
                    .try_into()
                    .context("line 9 (prop): `#points` must be a list")?;
                // Drizzle stores rope points in 20px world coordinates. The
                // static renderer consumes them directly; a future rope model
                // can normalize them when/if simulation is ported.
                let deferred_load_segments = points_data;

                prop.prop_type = Some(PropTypeInfo::PropRope {
                    deferred_load_segments,
                    release_mode,
                    thickness: thickness.unwrap_or(2f32),
                });
            }
            //read fez tree
            else if matches!(prop_init.type_, PropType::FezTree) {
                let mut fez_tree_parameters: Vec<(String, LingoNode)> = more_data
                    .take("treeParameters")
                    .context("line 9 (prop): missing `#treeParameters`")?
                    .try_into()
                    .context("line 9 (prop): `#treeParameters` must be a property list")?;
                let trunk_position: Vec2 =
                    Vec2::try_from(fez_tree_parameters.take("trunkPos").context("")?)
                        .context("")?
                        / 20f32;
                let trunk_angle =
                    f32::try_from(fez_tree_parameters.take("trunkAngle").context("")?)
                        .context("")?
                        .to_radians();
                let leaf_position: Vec2 = match fez_tree_parameters.take("leafPos") {
                    Some(node) => Vec2::try_from(node)? / 20f32,
                    None => Vec2::ZERO,
                };
                let leaf_size: Vec2 = match fez_tree_parameters.take("leafSize") {
                    Some(node) => Vec2::try_from(node)?,
                    None => Vec2::ZERO,
                };
                let leaf_angle = match fez_tree_parameters.take("leafAngle") {
                    Some(node) => f32::try_from(node)?.to_radians(),
                    None => 0.0,
                };
                //commented by Rained developers:
                // i think this is present for all versions of fez tree code before public release, but better
                // safe than sorry
                let leaf_density = settings
                    .take("leafDensity")
                    .map(f32::try_from)
                    .transpose()
                    .context("")?
                    .unwrap_or(1f32);
                let effect_color = settings
                    .take("effectColor")
                    .map(PropEffectColor::try_from)
                    .transpose()
                    .context("")?
                    .unwrap_or(PropEffectColor::Dead);
                prop.prop_type = Some(PropTypeInfo::PropFezTree {
                    trunk_position,
                    trunk_angle,
                    leaf_position,
                    leaf_size,
                    leaf_angle,
                    leaf_density,
                    effect_color,
                });
            }
            // read mosaic plant
            else if matches!(prop_init.type_, PropType::MosaicPlant) {
                let effect_color = settings
                    .take("effectColor")
                    .map(PropEffectColor::try_from)
                    .transpose()
                    .context("line 9 (prop): `#effectColor` must be a string")?
                    .unwrap_or(PropEffectColor::Color2);

                let color_intensity = match settings.take("colorIntensity") {
                    Some(node) => {
                        let value: String = node
                            .try_into()
                            .context("line 9 (prop): `#colorIntensity` must be a string")?;
                        match value.to_ascii_lowercase().as_str() {
                            "none" => MosaicPlantColorIntensity::None,
                            "low" => MosaicPlantColorIntensity::Low,
                            "medium" => MosaicPlantColorIntensity::Medium,
                            "high" => MosaicPlantColorIntensity::High,
                            "random" => MosaicPlantColorIntensity::Random,
                            other => {
                                bail!("line 9 (prop): invalid `#colorIntensity` value '{other}'")
                            }
                        }
                    }
                    None => MosaicPlantColorIntensity::Medium,
                };

                let has_flowers = match settings.take("hasFlowers") {
                    Some(node) => {
                        let value: i32 = node
                            .try_into()
                            .context("line 9 (prop): `#hasFlowers` must be an integer")?;
                        value == 1
                    }
                    None => false,
                };

                let flower_color = settings
                    .take("flowerColor")
                    .map(PropEffectColor::try_from)
                    .transpose()
                    .context("line 9 (prop): `#flowerColor` must be a string")?
                    .unwrap_or(PropEffectColor::Color1);

                prop.prop_type = Some(PropTypeInfo::PropMosaicPlant {
                    effect_color,
                    color_intensity,
                    has_flowers,
                    flower_color,
                });
            }

            prop.try_convert_to_affine();
            props.push(prop);
        }
    }

    let level = Level {
        layers: layers.into_boxed_slice(),
        width,
        height,
        buffer_tiles_left: extra_tiles[0],
        buffer_tiles_top: extra_tiles[1],
        buffer_tiles_right: extra_tiles[2],
        buffer_tiles_bottom: extra_tiles[3],
        tile_seed: seed,
        default_medium,
        has_sunlight,
        default_material,
        chain_data,
        cameras,
        lightmap,
        light_angle,
        light_distance,
        prioritized_camera: None,
        effects,
        props,

        has_water,
    };

    let had_unrecognized_assets = !(unknown_materials.is_empty()
        && unknown_tiles.is_empty()
        && unknown_props.is_empty()
        && unknown_effects.is_empty());

    Ok(LevelLoadResult {
        level,
        had_unrecognized_assets,
        unrecognized_materials: unknown_materials,
        unrecognized_tiles: unknown_tiles,
        unrecognized_props: unknown_props,
        unrecognized_effects: unknown_effects,
    })
}

/// Loads every level under `WORLD_LEVELS_DIR`, writing the report to
/// `WORLD_LEVELS_REPORT` and printing it. Used by the ignored test and the
/// diagnostic binary.
pub fn load_all_world_levels_report() {
    use std::io::Write;
    use std::path::{Path, PathBuf};

    fn collect_txt(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("failed to read directory") {
            let entry = entry.expect("failed to read directory entry");
            let path = entry.path();
            if path.is_dir() {
                collect_txt(&path, out);
            } else if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".txt"))
            {
                out.push(path);
            }
        }
    }

    fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
        payload
            .downcast_ref::<&str>()
            .map(|message| (*message).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".to_owned())
    }

    // Defaults to the data folder relative to the crate root, so no env var is
    // needed when running from the repo. `WORLD_LEVELS_DIR` overrides it.
    let root = match std::env::var("WORLD_LEVELS_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => PathBuf::from("target/debug/data/LevelEditorProjects/World"),
    };
    assert!(
        root.is_dir(),
        "world levels directory not found: {} (set WORLD_LEVELS_DIR)",
        root.display()
    );
    let report_path = std::env::var("WORLD_LEVELS_REPORT")
        .unwrap_or_else(|_| "world_levels_report.txt".to_owned());
    let mut report = std::io::BufWriter::new(
        std::fs::File::create(&report_path).expect("failed to create report file"),
    );

    // Each top-level folder under World is a region (AR Save Rooms, etc.).
    let mut regions: Vec<(String, Vec<PathBuf>)> = Vec::new();
    let mut root_files = Vec::new();
    for entry in std::fs::read_dir(&root).expect("failed to read world directory") {
        let entry = entry.expect("failed to read world directory entry");
        let path = entry.path();
        if path.is_dir() {
            let mut files = Vec::new();
            collect_txt(&path, &mut files);
            files.sort();
            regions.push((entry.file_name().to_string_lossy().into_owned(), files));
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".txt"))
        {
            root_files.push(path);
        }
    }
    regions.sort_by(|left, right| left.0.cmp(&right.0));
    if !root_files.is_empty() {
        root_files.sort();
        regions.insert(0, ("(root)".to_owned(), root_files));
    }

    // Silence the default panic hook so caught panics do not flood stderr.
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));

    let mut total_rooms = 0usize;
    let mut total_failed = 0usize;
    for (region, files) in &regions {
        let mut region_failed = 0usize;
        for path in files {
            total_rooms += 1;
            let relative = path.strip_prefix(&root).unwrap_or(path);
            let (line, extra) = match std::fs::read_to_string(path) {
                Err(err) => {
                    region_failed += 1;
                    (
                        format!("FAIL {}\tread error: {err}", relative.display()),
                        Vec::new(),
                    )
                }
                Ok(data) => {
                    let lightmap_file = path.with_extension("png");
                    let lightmap_path = lightmap_file.exists().then_some(lightmap_file.as_path());
                    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        load_level_from_lingo(&data, lightmap_path)
                    }));
                    match outcome {
                        Ok(Ok(result)) => {
                            let extra = result
                                .unrecognized_effects
                                .iter()
                                .map(|name| {
                                    format!(
                                        "WARN {}\tUnrecognized effect '{name}'",
                                        relative.display()
                                    )
                                })
                                .chain(result.unrecognized_tiles.iter().map(|name| {
                                    format!(
                                        "WARN {}\tUnrecognized tile '{name}'",
                                        relative.display()
                                    )
                                }))
                                .chain(result.unrecognized_props.iter().map(|name| {
                                    format!(
                                        "WARN {}\tUnrecognized prop '{name}'",
                                        relative.display()
                                    )
                                }))
                                .collect();
                            (format!("OK   {}", relative.display()), extra)
                        }
                        Ok(Err(err)) => {
                            region_failed += 1;
                            (format!("FAIL {}\t{err:#}", relative.display()), Vec::new())
                        }
                        Err(payload) => {
                            region_failed += 1;
                            (
                                format!(
                                    "FAIL {}\tpanic: {}",
                                    relative.display(),
                                    panic_message(&payload)
                                ),
                                Vec::new(),
                            )
                        }
                    }
                }
            };
            println!("{line}");
            writeln!(report, "{line}").expect("failed to write report");
            for extra_line in extra {
                println!("{extra_line}");
                writeln!(report, "{extra_line}").expect("failed to write report");
            }
        }

        total_failed += region_failed;
        let marker = format!(
            "=== region '{region}' done: {} room(s), {region_failed} failed ===",
            files.len()
        );
        println!("{marker}");
        writeln!(report, "{marker}").expect("failed to write report");
        report.flush().expect("failed to flush report");
    }

    std::panic::set_hook(previous_hook);

    let summary = format!(
        "=== TOTAL: {total_rooms} room(s), {} ok, {total_failed} failed; report: {report_path} ===",
        total_rooms - total_failed
    );
    println!("{summary}");
    writeln!(report, "{summary}").expect("failed to write report");
    report.flush().expect("failed to flush report");

    assert_eq!(
        total_failed, 0,
        "{total_failed} room(s) failed to load; see {report_path}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2x1 level, 3 layers, `[x][y][layer] = [geo, flags]`.
    #[test]
    fn loads_geometry_cells() {
        let data = concat!(
            "[[[[1, []], [1, [2, 4]], [1, []]]], [[[0, []], [0, []], [0, []]]]]\n",
            "[#tlMatrix: [], #defaultMaterial: \"concrete\"]\n",
            "[#effects: [[#nm: \"No Such Effect\", #tp: \"nn\"]]]\n",
            "[#lightAngle: 180, #flatness: 2]\n",
            "[#defaultTerrain: 0]\n",
            "[#size: point(2, 1), #tileSeed: 7, #light: 1, #extraTiles: [0, 0, 0, 0]]\n",
            "[#cameras: [point(20, 40)]]\n",
            "[#waterLevel: 9, #waterInFront: 1]\n",
        );

        let result = load_level_from_lingo(data, None).expect("level should load");
        let level = &result.level;
        assert_eq!(level.width, 2);
        assert_eq!(level.height, 1);
        assert_eq!(level.layers.len(), 2 * 1 * 3);
        assert_eq!(level.tile_seed, 7);
        assert!(level.has_sunlight);
        assert!(!level.default_medium);
        assert_eq!(level.lightmap.width(), 2 * 20 + 300);
        assert_eq!(level.lightmap.height(), 1 * 20 + 300);

        assert_eq!(level.light_angle, std::f32::consts::PI);
        assert_eq!(level.light_distance, 2.0);

        assert_eq!(level.cameras.len(), 1);
        assert_eq!(level.cameras[0].position, Vec2::new(1.0, 2.0));

        let water = level.has_water.as_ref().expect("water should be loaded");
        assert_eq!(water.water_level, 9);
        assert!(water.is_water_in_front);

        // Layer-major index: z * width * height + x * height + y.
        assert_eq!(level.layers[0].geo, GeoType::Solid); // z=0, x=0
        assert_eq!(level.layers[1].geo, GeoType::Air); // z=0, x=1
        assert_eq!(level.layers[4].geo, GeoType::Solid); // z=2, x=0

        // flags: 2 -> VERTICAL_BEAM, 4 -> SHORTCUT_MARK.
        let flags = level.layers[2].level_object; // z=1, x=0
        assert!(flags.contains(LevelObject::VERTICAL_BEAM));
        assert!(flags.contains(LevelObject::SHORTCUT_MARK));
        assert_eq!(
            flags,
            LevelObject::VERTICAL_BEAM | LevelObject::SHORTCUT_MARK
        );

        assert!(level.effects.is_empty()); // the unknown effect was skipped
    }

    #[test]
    fn parses_fez_tree_parameters() {
        let data = concat!(
            "[[[[1, []], [1, [2, 4]], [1, []]]], [[[0, []], [0, []], [0, []]]]]\n",
            "[#tlMatrix: [], #defaultMaterial: \"concrete\"]\n",
            "[#effects: []]\n",
            "[#lightAngle: 180, #flatness: 2]\n",
            "[#defaultTerrain: 0]\n",
            "[#size: point(2, 1), #tileSeed: 7, #light: 1, #extraTiles: [0, 0, 0, 0]]\n",
            "[#cameras: [point(20, 40)]]\n",
            "[#waterLevel: 9, #waterInFront: 1]\n",
            "[#props: [[-10, \"Fez Tree\", point(1, 1), [point(20, 20), point(116, 20), point(116, 116), point(20, 116)], [#settings: [#renderorder: 0, #seed: 1, #renderTime: 0, #leafDensity: 0.5, #effectColor: 1], #treeParameters: [#trunkPos: point(100, 200), #trunkAngle: 45, #leafPos: point(120, 220), #leafSize: point(80, 80), #leafAngle: 10]]]]]\n",
        );

        let result = load_level_from_lingo(data, None).expect("level should load");
        let prop = result.level.props.first().expect("fez tree prop");
        let Some(PropTypeInfo::PropFezTree {
            trunk_position,
            trunk_angle,
            leaf_position,
            leaf_size,
            leaf_angle,
            leaf_density,
            effect_color,
        }) = prop.prop_type.as_ref()
        else {
            panic!("expected FezTree type info");
        };
        assert_eq!(*trunk_position, Vec2::new(5.0, 10.0));
        assert!((*trunk_angle - 45.0f32.to_radians()).abs() < 1e-6);
        assert_eq!(*leaf_position, Vec2::new(6.0, 11.0));
        assert_eq!(*leaf_size, Vec2::new(80.0, 80.0));
        assert!((*leaf_angle - 10.0f32.to_radians()).abs() < 1e-6);
        assert_eq!(*leaf_density, 0.5);
        assert_eq!(*effect_color, PropEffectColor::Color1);
    }

    /// Run with:
    /// `WORLD_LEVELS_DIR=<...>/LevelEditorProjects/World WORLD_LEVELS_REPORT=<...>/report.txt cargo test loads_all_world_levels -- --ignored --nocapture`
    #[test]
    #[ignore = "requires WORLD_LEVELS_DIR pointing at LevelEditorProjects/World"]
    fn loads_all_world_levels() {
        super::load_all_world_levels_report();
    }
}

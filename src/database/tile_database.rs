use anyhow::{Context, Result, bail};
use log::warn;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::database::get_data_path;
use crate::database::parse_name_color_pair;
use crate::image_util::ColorRGB;
use crate::lingo::{LingoNode, parse_lingo};
use crate::geometry::UVec2;
use crate::util::DictExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileType {
    VoxelStruct,
    VoxelStructRockType,
    VoxelStructRandomDisplaceVertical,
    VoxelStructRandomDisplaceHorizontal,
    Box,
    VoxelStructSandType,
    VoxelStructSeamlessHorizontal,
    VoxelStructSeamlessVertical,
}

impl TryFrom<&str> for TileType {
    type Error = anyhow::Error;

    fn try_from(value: &str) -> Result<Self> {
        Ok(match value {
            "voxelStruct" => Self::VoxelStruct,
            "voxelStructRockType" => Self::VoxelStructRockType,
            "voxelStructSandType" => Self::VoxelStructSandType,
            "voxelStructRandomDisplaceHorizontal" => Self::VoxelStructRandomDisplaceHorizontal,
            "voxelStructRandomDisplaceVertical" => Self::VoxelStructRandomDisplaceVertical,
            "box" => Self::Box,
            "voxelStructSeamlessHorizontal" => Self::VoxelStructSeamlessHorizontal,
            "voxelStructSeamlessVertical" => Self::VoxelStructSeamlessVertical,
            _ => bail!("invalid tile type `{value}`"),
        })
    }
}

impl TileType {
    fn is_voxel_struct_like(self) -> bool {
        matches!(
            self,
            Self::VoxelStruct
                | Self::VoxelStructRandomDisplaceHorizontal
                | Self::VoxelStructRandomDisplaceVertical
                | Self::VoxelStructSeamlessHorizontal
                | Self::VoxelStructSeamlessVertical
        )
    }
}

#[derive(Debug, Eq, PartialEq, Hash)]
pub(crate) struct Tile {
    pub name: String,
    pub type_: TileType,
    pub width: usize,
    pub height: usize,
    /// unfold by `x * height + y`
    pub requirements: Box<[i8]>,
    pub requirements2: Option<Box<[i8]>>,
    pub bf_tiles: usize,
    pub can_be_prop: bool,
    /// voxel slice num
    pub layer_count: usize,
    /// accumulated layer depth
    pub layer_depths: Box<[usize]>,
    /// C# `Tile.RepeatL`: voxel slice repeat counts; empty for non-voxel types.
    pub repeat_l: Box<[usize]>,
    pub depth: usize,
    pub variation_count: usize,
    pub seam: usize,
    pub center_x: i32,
    pub center_y: i32,
    pub image_y_offset: usize,
    pub image_row_count: usize,
    pub tags: Box<[String]>,
    /// Index into `TileDatabase::categories` (C# `Tile.Category`).
    pub category_index: usize,
}

impl Tile {
    const DEFAULT_REPEAT_L: [usize; 1] = [1];

    fn center(size: usize) -> i32 {
        (size as f32 / 2.0).ceil() as i32 - 1
    }

    pub fn synthetic_voxel_struct(
        name: &str,
        width: usize,
        height: usize,
        repeat_l: &[usize],
        bf_tiles: usize,
        variation_count: usize,
    ) -> Self {
        Self {
            name: name.to_owned(),
            type_: TileType::VoxelStruct,
            width,
            height,
            requirements: vec![0i8; width * height].into_boxed_slice(),
            requirements2: None,
            bf_tiles,
            can_be_prop: false,
            layer_count: repeat_l.len(),
            layer_depths: Box::new([]),
            repeat_l: repeat_l.to_vec().into_boxed_slice(),
            depth: 10,
            variation_count,
            seam: 1,
            center_x: Self::center(width),
            center_y: Self::center(height),
            image_y_offset: 0,
            image_row_count: 0,
            tags: Box::new([]),
            category_index: 0,
        }
    }

    pub fn repeats(&self) -> &[usize] {
        if self.repeat_l.is_empty() {
            &Self::DEFAULT_REPEAT_L
        } else {
            &self.repeat_l
        }
    }

    pub fn slice_at_depth(&self, depth: usize) -> Option<usize> {
        let mut start = 0;
        for (index, &repeat) in self.repeats().iter().enumerate() {
            if depth >= start && depth < start + repeat {
                return Some(index);
            }
            start += repeat;
        }
        None
    }

    pub fn variation_index(&self, q: usize, c: usize) -> usize {
        1 + (q + c + 2) % self.variation_count.max(1)
    }

    pub fn get_requirement(&self, x: usize, y: usize) -> i8 {
        assert!(x < self.width && y < self.height);
        self.requirements[x * self.height + y]
    }

    pub fn get_requirement2(&self, x: usize, y: usize) -> Option<i8> {
        let Some(req2) = &self.requirements2 else {
            return None;
        };
        assert!(x < self.width && y < self.height);
        Some(req2[x * self.height + y])
    }
    pub fn has_second_layer(&self) -> bool {
        matches!(self.requirements2, Some(_))
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|value| value == tag)
    }
}

#[derive(Debug)]
pub(crate) struct TileCategory {
    pub name: String,
    index: usize,
    pub color: ColorRGB,
    tiles: Vec<Tile>,
}

impl TileCategory {
    pub fn index(&self) -> usize {
        self.index
    }

    pub fn tiles(&self) -> &[Tile] {
        &self.tiles.as_slice()
    }
}
/// this struct is used to index the tiles in the TileDatabase.categories to avoid self reference
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
struct TileIndex {
    pub category: usize,
    pub tile: usize,
}
#[derive(Debug)]
pub(crate) struct TileDatabase {
    categories: Vec<TileCategory>,
    dictionary: HashMap<String, TileIndex>,
}

/// TODO: move this to `Render/DrizzleConfiguration` once that module exists.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct DrizzleConfiguration {
    pub voxel_struct_random_displace_for_tiles_as_props: bool,
}
fn load_drizzle_configuration() -> Result<DrizzleConfiguration> {
    let path = get_data_path().join("editorConfig.txt");
    let mut config = DrizzleConfiguration::default();

    let file = match File::open(&path) {
        Ok(file) => file,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            warn!(
                "{} not found; using default Drizzle configuration",
                path.display()
            );
            return Ok(config);
        }
        Err(err) => {
            return Err(err).with_context(|| format!("failed to open {}", path.display()));
        }
    };

    for line in BufReader::new(file).lines() {
        let line = line?;
        let Some((key, value)) = line.split_once(" : ") else {
            continue;
        };
        if key.eq_ignore_ascii_case("voxelStructRandomDisplace for tiles as props") {
            config.voxel_struct_random_displace_for_tiles_as_props =
                value.trim().eq_ignore_ascii_case("TRUE");
        }
    }

    Ok(config)
}

impl TileDatabase {
    pub fn init_tiles() -> Result<Self> {
        let drizzle_config = load_drizzle_configuration()?;
        let mut database = Self {
            categories: Vec::new(),
            dictionary: HashMap::new(),
        };

        let init_file_path = get_data_path().join("Graphics").join("Init.txt");
        let reader = BufReader::new(
            File::open(&init_file_path)
                .context(format!("failed to open {}", init_file_path.display()))?,
        );
        for (line_number, line) in reader.lines().enumerate() {
            database.process_init_line(&line?, (line_number + 1) as i32, &drizzle_config)?;
        }

        // Rained/Drizzle append this cast member to Graphics/Init.txt. It
        // supplies LB's internal machine, metal and 4Mosaic tile categories.
        match find_cast_member_file("Drought Needed Init.txt") {
            Some(path) => {
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("failed to read {}", path.display()))?;
                for line in text.lines() {
                    database.process_init_line(line, -1, &drizzle_config)?;
                }
            }
            None => warn!("Could not find cast member Drought Needed Init.txt"),
        }

        for category in &database.categories {
            if category.tiles.is_empty() {
                warn!("{} was empty", category.name);
            }
        }
        Ok(database)
    }

    fn process_init_line(
        &mut self,
        line: &str,
        line_number: i32,
        drizzle_config: &DrizzleConfiguration,
    ) -> Result<()> {
        if line.is_empty() {
            return Ok(());
        }

        if let Some(header_text) = line.strip_prefix('-') {
            let (name, color) = match parse_lingo(header_text).and_then(parse_name_color_pair) {
                Ok(header) => header,
                Err(err) => {
                    warn!("Malformed category header at line {}: {err}", line_number);
                    return Ok(());
                }
            };

            self.categories.push(TileCategory {
                name,
                index: self.categories.len(),
                color,
                tiles: Vec::new(),
            });
        } else {
            let category_index = self
                .categories
                .len()
                .checked_sub(1)
                .context("the first category header is missing")?;
            // C# wraps each line in try/catch (`TileDatabase.cs` L291).
            match parse_lingo(line)
                .map_err(anyhow::Error::from)
                .and_then(|node| init_tile_db(category_index, node, drizzle_config))
            {
                Ok(tile) => {
                    let tile_index = self.categories[category_index].tiles.len();
                    // C# uses TryAdd: keep the first tile with a given name.
                    if !self.dictionary.contains_key(&tile.name) {
                        self.dictionary.insert(
                            tile.name.clone(),
                            TileIndex {
                                category: category_index,
                                tile: tile_index,
                            },
                        );
                    }
                    self.categories[category_index].tiles.push(tile);
                }
                Err(err) => {
                    warn!("Could not add tile at line {}: {err:#}", line_number);
                }
            }
        }
        Ok(())
    }

    pub fn categories(&self) -> &[TileCategory] {
        &self.categories
    }

    pub fn has_tile(&self, name: &str) -> bool {
        self.dictionary.contains_key(name)
    }

    pub fn get_tile(&self, name: &str) -> Option<&Tile> {
        let index = self.dictionary.get(name).copied()?;
        self.categories.get(index.category)?.tiles().get(index.tile)
    }
}

/// C# Rained Tile Constructor (`TileDatabase.cs` L57–160)。
/// part of func ProcessLine is integrated to here roo (`TileDatabase.cs` L187–299)
fn init_tile_db(
    category_index: usize,
    attr: LingoNode,                       // parsed from lingo node directly
    drizzle_config: &DrizzleConfiguration, // needed for the setting that controls if certain tiles can be loaded as props
) -> Result<Tile> {
    let mut attrs: Vec<(String, LingoNode)> = attr.try_into()?;

    let name = attrs.take("nm").context("missing `#nm`")?.try_into()?;
    let type_name = String::try_from(attrs.take("tp").context("missing `#tp`")?)?;
    let type_ = TileType::try_from(type_name.as_str())?;

    let size = UVec2::try_from(attrs.take("sz").context("missing `#sz`")?)?;
    let width = size.x;
    let height = size.y;
    let area = width.checked_mul(height).context("tile size overflow")?;

    let specs: Vec<i8> = attrs
        .take("specs")
        .context("missing `#specs`")?
        .try_into()
        .context("`#specs` must be a list of 8-bit integers")?;
    if specs.len() < area {
        bail!(
            "`#specs` has {} values, expected at least {area}",
            specs.len()
        );
    }

    let bf_tiles: usize = attrs
        .take("bfTiles")
        .context("missing `#bfTiles`")?
        .try_into()?;

    let repeat_l = match attrs.take("repeatL") {
        Some(node) => Some(
            Vec::<usize>::try_from(node)
                .context("`#repeatL` must be a list of non-negative integers")?,
        ),
        None => None,
    };
    // Only a linear list counts as a second layer (`TileDatabase.cs` L250);
    // `#specs2:void` and `#specs2:0` mean "none".
    let specs2 = match attrs.take("specs2") {
        Some(node @ LingoNode::List(_)) => {
            Some(Vec::<i8>::try_from(node).context("`#specs2` must be a list of 8-bit integers")?)
        }
        _ => None,
    };
    let variation_count: usize = match attrs.take("rnd") {
        Some(node) => {
            let value: i32 = node.try_into()?;
            if value < 0 { 1 } else { value as usize }
        }
        None => 1,
    };
    let seam: usize = match attrs.take("seam") {
        Some(node) => usize::try_from(node).context("`#seam` must be a non-negative integer")?,
        None => 1,
    };
    let tags: Vec<String> = attrs.take("tags").context("missing `#tags`")?.try_into()?;

    let center_x = Tile::center(width);
    let center_y = Tile::center(height);

    let requirements = specs
        .into_iter()
        .take(area)
        .collect::<Vec<_>>()
        .into_boxed_slice();

    let (requirements2, layer_depth) = if let Some(specs2) = specs2 {
        let mut rq2 = vec![-1i8; area].into_boxed_slice();
        if specs2.len() < area {
            bail!(
                "`#specs2` has {} values, expected at least {area}",
                specs2.len()
            );
        }
        for (destination, source) in rq2.iter_mut().zip(specs2.into_iter().take(area)) {
            *destination = source;
        }
        (Some(rq2), 20)
    } else {
        (None, 10)
    };

    let border = bf_tiles.checked_mul(2).context("bfTiles overflow")?;
    let mut image_row_count = height
        .checked_add(border)
        .context("image row count overflow")?;
    let mut image_y_offset = 1usize;
    let mut layer_count = 1usize;
    let mut layer_depths = vec![0usize].into_boxed_slice();
    let mut can_be_prop = false;
    let mut repeat_list: Box<[usize]> = Box::new([]);

    if type_.is_voxel_struct_like() {
        let repeat_l = repeat_l.context("missing `#repeatL` for voxel struct tile")?;
        if repeat_l.is_empty() {
            bail!("`#repeatL` must contain at least one layer depth");
        }

        layer_count = repeat_l.len();
        image_row_count = image_row_count
            .checked_mul(layer_count)
            .context("image row count overflow")?;

        let mut depths = Vec::with_capacity(layer_count);
        let mut depth = 0usize;
        for &increment in &repeat_l {
            depths.push(depth);
            depth = depth
                .checked_add(increment)
                .context("`#repeatL` depth overflow")?;
        }
        layer_depths = depths.into_boxed_slice();
        repeat_list = repeat_l.into_boxed_slice();

        if type_ == TileType::VoxelStruct
            || drizzle_config.voxel_struct_random_displace_for_tiles_as_props
        {
            can_be_prop = true;
        }
    } else {
        match type_ {
            TileType::VoxelStructRockType | TileType::VoxelStructSandType => {
                layer_depths = vec![0usize].into_boxed_slice();
            }
            TileType::Box => {
                image_row_count = height
                    .checked_mul(width)
                    .and_then(|value| value.checked_add(height))
                    .and_then(|value| value.checked_add(border))
                    .context("box image row count overflow")?;
                image_y_offset = 0;
                layer_depths = vec![0usize].into_boxed_slice();
            }
            _ => {}
        }
    }

    if tags.iter().any(|tag| tag == "notProp") {
        can_be_prop = false;
    }
    Ok(Tile {
        name,
        category_index,
        type_,
        width,
        height,
        requirements,
        requirements2,
        bf_tiles,
        can_be_prop,
        layer_count,
        layer_depths,
        repeat_l: repeat_list,
        depth: layer_depth,
        variation_count,
        seam,
        center_x,
        center_y,
        image_y_offset,
        image_row_count,
        tags: tags.into_boxed_slice(),
    })
}

pub(crate) fn find_cast_member_file(name: &str) -> Option<PathBuf> {
    let cast_root = PathBuf::from(crate::database::CAST_PATH);

    let mut files = Vec::new();
    collect_cast_files(&cast_root, &mut files);
    files.sort();
    let name = name.to_ascii_lowercase();
    let suffix = format!("_{name}");
    files.into_iter().find(|path| {
        path.file_name()
            .and_then(|file_name| file_name.to_str())
            .is_some_and(|file_name| {
                let file_name = file_name.to_ascii_lowercase();
                file_name == name || file_name.ends_with(&suffix)
            })
    })
}

fn collect_cast_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_cast_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_voxel_struct_sets_defaults_and_queries() {
        let tile = Tile::synthetic_voxel_struct("test", 3, 2, &[1, 7, 12], 1, 2);

        assert_eq!(tile.type_, TileType::VoxelStruct);
        assert_eq!(tile.layer_count, 3);
        assert_eq!(tile.repeats(), &[1, 7, 12]);
        assert_eq!(tile.center_x, 1);
        assert_eq!(tile.center_y, 0);
        assert_eq!(tile.get_requirement(2, 1), 0);
        assert!(!tile.has_second_layer());
        assert_eq!(tile.variation_index(4, 5), 2);
        assert_eq!(tile.slice_at_depth(0), Some(0));
        assert_eq!(tile.slice_at_depth(1), Some(1));
        assert_eq!(tile.slice_at_depth(8), Some(2));
        assert_eq!(tile.slice_at_depth(20), None);
    }

    #[test]
    fn empty_repeat_list_behaves_like_one_slice() {
        let tile = Tile::synthetic_voxel_struct("test", 1, 1, &[], 0, 1);

        assert_eq!(tile.repeats(), &[1]);
        assert_eq!(tile.slice_at_depth(0), Some(0));
        assert_eq!(tile.slice_at_depth(1), None);
    }
}

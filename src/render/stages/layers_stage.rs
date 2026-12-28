use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, Result};

use crate::database;
use crate::database::tile_database::{Tile, TileType};
use crate::geometry::{IVec2, TILE_SIZE, UVec2};
use crate::image_util::LRect;
use crate::image_util::{ColorRGB, ImageRGB};
use crate::level::{GeoType, Level, LevelObject};
use crate::render::do_render::AssetStore;
use crate::render::rng::Rng;
use crate::render::seed;

use super::prop_stage::GeneratedProp;
use super::props_render_stage::PropsPreStage;
use super::structs::{LAYER_COUNT, LayerFrames, RENDER_COLS, RENDER_ROWS, ShortcutKind};
use crate::render::stages::structs::SolidMatrix;

mod box_surface;
mod ceramic;
mod chaotic_greeble;
mod chaotic_stone;
mod custom_material;
mod debris;
mod material;
mod pipe;
mod pipe_materials;
mod random_machine;
mod random_metal;
mod rocks;
mod tile_extra;
mod tile_geometry;
mod tile_set;
mod tile_tags;
mod tiles;
mod tiny_signs;
mod trash;

pub struct LayersStage {
    pub solid_matrix: SolidMatrix,
    pub shortcuts: HashMap<UVec2, ShortcutKind>,
    pub camera_tile_pos: IVec2,
    pub camera_pixel_pos: UVec2,
    pub camera_index: usize,
    pub material_fixes: bool,
    pub invisible_material_fix: bool,
    pub not_trash_prop_fix: bool,
}

#[derive(Clone, Copy)]
struct DrawItem {
    layer: usize,
    q: usize,
    c: usize,
    ax: usize,
    ay: usize,
    tile: Option<&'static Tile>,
}

impl DrawItem {
    fn cell_rect(self, margin: i32) -> LRect {
        let tile = TILE_SIZE as i32;
        LRect {
            l: self.q as i32 * tile - margin,
            t: self.c as i32 * tile - margin,
            r: (self.q as i32 + 1) * tile + margin,
            b: (self.c as i32 + 1) * tile + margin,
        }
    }
}

#[derive(Clone, Copy)]
struct TileFrame {
    pub(super) width: usize,
    pub(super) height: usize,
    mid_x: usize,
    mid_y: usize,
    border: usize,
}

impl TileFrame {
    pub(super) fn new(tile: &Tile) -> Self {
        let border = tile.bf_tiles * TILE_SIZE;
        Self {
            width: tile.width * TILE_SIZE + border * 2,
            height: tile.height * TILE_SIZE + border * 2,
            mid_x: (tile.width + 1) / 2,
            mid_y: (tile.height + 1) / 2,
            border,
        }
    }

    pub(super) fn dest_x(self, q: usize) -> i32 {
        (q as i32 + 1 - self.mid_x as i32) * TILE_SIZE as i32 - self.border as i32
    }

    pub(super) fn dest_y(self, c: usize) -> i32 {
        (c as i32 + 1 - self.mid_y as i32) * TILE_SIZE as i32 - self.border as i32
    }
}

impl LayersStage {
    //layer stage create layers and draw tile objects
    fn gen_layers(
        &self,
        level: &Level,
        rng: &mut Rng,
        assets: &mut AssetStore,
    ) -> Result<(LayerFrames, Vec<GeneratedProp>)> {
        let width = RENDER_COLS * TILE_SIZE;
        let height = RENDER_ROWS * TILE_SIZE;
        let mut frames = LayerFrames::new(width, height);
        let mut generated_props = Vec::new();
        let prop_db = database::prop_database();
        let trash_props = prop_db.trash_prop_options(self.not_trash_prop_fix);
        let mega_trash_props = prop_db.mega_trash_props();
        tiny_signs::maybe_generate(level, rng, &assets);
        //all the layers are white initially
        let tile_size = TILE_SIZE as i32;
        // safe to use 'as': TILE_SIZE const
        let camera = self.camera_tile_pos;
        let render_cols = RENDER_COLS as i32;
        let render_rows = RENDER_ROWS as i32;
        let x_start = camera.x.max(0) as usize;
        let y_start = camera.y.max(0) as usize;
        let x_end = usize::try_from(camera.x + render_cols)?.min(level.get_width());
        let y_end = usize::try_from(camera.y + render_rows)?.min(level.get_height());

        for layer in (0..3).rev() {
            // C# `setUpLayer` uses a per-layer `frntImg`: tile bases and
            // material tile sets are drawn here, then composited over the
            // base depth at the end of the layer. Base textures, pipes and
            // trash scatter still draw directly onto the base depth below.
            let mut front = ImageRGB::filled(width, height, ColorRGB::WHITE);
            let mut draw_later: Vec<(i32, DrawItem)> = Vec::new();
            let mut draw_last = Vec::new();
            let mut beams = Vec::new();
            let mut shortcut_entrances: Vec<(i32, UVec2)> = Vec::new();
            let mut shortcut_poles: Vec<UVec2> = Vec::new();
            frames
                .vert_img
                .fill_rect(0, 0, width, height, ColorRGB::WHITE);
            frames
                .hori_img
                .fill_rect(0, 0, width, height, ColorRGB::WHITE);

            for tile_x in x_start..x_end {
                for tile_y in y_start..y_end {
                    let camera_x =
                        usize::try_from(tile_x as i32 - camera.x).expect("tile x fits usize");
                    let camera_y =
                        usize::try_from(tile_y as i32 - camera.y).expect("tile y fits usize");
                    //loop variable range guarantee the unwrap is safe
                    let pixel_x =
                        i32::try_from(camera_x).context("tile x fits i32")? * tile_size;
                    let pixel_y =
                        i32::try_from(camera_y).context("tile y fits i32")? * tile_size;
                    let cell = level.get_level_cell(layer, tile_x, tile_y);
                    // push beams
                    let mut beam = 0u8;
                    if cell.has(LevelObject::HORIZONTAL_BEAM) {
                        beam |= 1;
                    }
                    if cell.has(LevelObject::VERTICAL_BEAM) {
                        beam |= 2;
                    }
                    if beam != 0 {
                        beams.push((pixel_x, pixel_y, beam));
                    }

                    // push shortcut entrances
                    if cell.geo == GeoType::ShortcutEntrance && layer == 0 {
                        let key = rng.random(1000);
                        shortcut_entrances.push((key, UVec2::new(tile_x, tile_y)));
                        continue;
                    }

                    if (layer == 0 || layer == 1) && cell.tile_head.is_none() && cell.tile.is_none()
                    {
                        let layer0 = level.get_level_cell(0, tile_x, tile_y);
                        if layer0.has(LevelObject::SHORTCUT)
                            && cell.geo == GeoType::Solid
                            && (layer == 0 || layer0.geo != GeoType::Solid)
                        {
                            shortcut_poles.push(UVec2::new(tile_x, tile_y));
                        }
                    }
                    // push draw_last and draw_later
                    if let Some(tile) = cell.tile_head {
                        let item = DrawItem {
                            layer,
                            q: camera_x,
                            c: camera_y,
                            ax: tile_x,
                            ay: tile_y,
                            tile: Some(tile),
                        };
                        let key = rng.random(999);
                        if tile.has_tag("drawLast") {
                            draw_last.push(item);
                        } else {
                            draw_later.push((key, item));
                        }
                    } else if cell.tile.is_none() {
                        let key = rng.random(999);
                        draw_later.push((
                            key,
                            DrawItem {
                                layer,
                                q: camera_x,
                                c: camera_y,
                                ax: tile_x,
                                ay: tile_y,
                                tile: None,
                            },
                        ));
                    }
                }
            }
            // C# sorts drawlatertiles and shortcutentrences by their random key.
            draw_later.sort_by_key(|(key, item)| (*key, item.ax, item.ay));
            shortcut_entrances.sort_by_key(|(key, position)| (*key, position.x, position.y));
            let (tile_items, material_items): (Vec<_>, Vec<_>) = draw_later
                .into_iter()
                .map(|(_, item)| item)
                .partition(|item| item.tile.is_some());
            let has_box = tile_items
                .iter()
                .chain(draw_last.iter())
                .any(|item| item.tile.is_some_and(|tile| tile.type_ == TileType::Box));

            for item in tile_items {
                let image = assets.load_member(item.tile.unwrap().name.as_str());
                let mut scope = rng.scoped(seed::for_cell(
                    level.tile_seed as u32,
                    level.get_width(),
                    layer,
                    item.ax,
                    item.ay,
                ));
                let rng = &mut *scope;
                draw_tile_image(
                    &mut frames,
                    Some(&mut front),
                    level,
                    image.as_ref(),
                    item,
                    layer,
                    self.camera_tile_pos,
                    rng,
                    assets,
                    0,
                )?;
            }

            let mut material_groups: BTreeMap<usize, Vec<DrawItem>> = BTreeMap::new();
            for item in material_items {
                let cell = level.get_level_cell(layer, item.ax, item.ay);
                let material = level.material_id(cell);
                material_groups.entry(material).or_default().push(item);
            }
            for (material, items) in material_groups {
                let Some(info) = database::material_database().get(material) else {
                    continue;
                };
                let mut scope = rng.scoped(seed::for_layer(level.tile_seed as u32, layer));
                let rng = &mut *scope;
                material::draw_group(
                    &mut frames,
                    &mut front,
                    level,
                    &self.solid_matrix,
                    layer,
                    &items,
                    info,
                    self.camera_tile_pos,
                    self.material_fixes,
                    self.invisible_material_fix,
                    &trash_props,
                    &mega_trash_props,
                    &mut generated_props,
                    rng,
                    assets
                )?;
            }

            let mut pole_set: HashSet<UVec2> = HashSet::new();
            for position in &shortcut_poles {
                pole_set.insert(UVec2::new(position.x, position.y));
            }
            for position in shortcut_poles {
                let ax = position.x;
                let ay = position.y;
                let q = i32::try_from(ax).context("pole x fits i32")? - camera.x;
                let c = i32::try_from(ay).context("pole y fits i32")? - camera.y;
                if q < 0 || c < 0 {
                    continue;
                }
                let member = if pole_set.contains(&UVec2::new(ax.wrapping_sub(1), ay))
                    && pole_set.contains(&UVec2::new(ax + 1, ay))
                {
                    "shortCutHorizontal"
                } else if pole_set.contains(&UVec2::new(ax, ay.wrapping_sub(1)))
                    && pole_set.contains(&UVec2::new(ax, ay + 1))
                {
                    "shortCutVertical"
                } else {
                    "shortCutTile"
                };
                let tile = Tile::synthetic_voxel_struct(member, 1, 1, &[1, 9], 0, 1);
                let image = assets.load_member(member);
                let variation = rng.random(tile.variation_count as i32) as usize;
                for depth in 0..10 {
                    let target = if depth == 0 {
                        &mut front
                    } else {
                        frames.layer_mut(layer, depth)
                    };
                    draw_tile_layer(
                        target,
                        &tile,
                        image.as_ref(),
                        q as usize,
                        c as usize,
                        depth,
                        Some(variation),
                    );
                }
            }

            for item in draw_last {
                let image = assets.load_member(item.tile.unwrap().name.as_str());
                draw_tile_image(
                    &mut frames,
                    Some(&mut front),
                    level,
                    image.as_ref(),
                    item,
                    layer,
                    self.camera_tile_pos,
                    rng,
                    assets,
                    0,
                )?;
            }

            for (_key, position) in shortcut_entrances {
                // Use the shortcut table's own world-space coordinate system.
                // The C#/old renderer subtracts the camera tile position here
                // before querying the table, so the lookup misses and every
                // marker falls back to shortCutArrows. We deliberately use the
                // consistent world-space lookup instead of reproducing that
                // bug; this costs 8 cells against the CC_A02 reference.
                let kind = self
                    .shortcuts
                    .get(&position)
                    .copied()
                    .unwrap_or(ShortcutKind::ShortCut);
                let member = match kind {
                    ShortcutKind::ShortCut => "shortCutArrows",
                    ShortcutKind::PlayerHole => "shortCutDots",
                    _ => "shortCut",
                };
                let ax = position.x;
                let ay = position.y;
                let q = i32::try_from(ax).context("shortcut x fits i32")? - camera.x;
                let c = i32::try_from(ay).context("shortcut y fits i32")? - camera.y;
                if q < 0 || c < 0 {
                    continue;
                }
                let mut variation = 1;
                for (dx, dy) in [(-1isize, 0isize), (0, -1), (1, 0), (0, 1)] {
                    let geo = level.cell_geo(
                        IVec2::new(ax as i32 + dx as i32, ay as i32 + dy as i32),
                        0,
                    );
                    if matches!(geo, GeoType::Air | GeoType::Platform) {
                        break;
                    }
                    variation += 1;
                }
                let tile = Tile::synthetic_voxel_struct(member, 3, 3, &[1, 7, 12], 1, 1);
                let image = assets.load_member(member);
                for depth in 0..20 {
                    let target = if depth == 0 {
                        &mut front
                    } else {
                        &mut frames.layers[depth]
                    };
                    draw_tile_layer(
                        target,
                        &tile,
                        image.as_ref(),
                        q as usize,
                        c as usize,
                        depth,
                        Some(variation),
                    );
                }
            }

            if has_box {
                box_surface::draw_vertical(&mut frames, level, layer);
                box_surface::draw_horizontal(&mut frames, level, layer);
            }

            let beam_layer = frames.layer_mut(layer, 4);
            for (pixel_x, pixel_y, beam) in beams {
                if beam & 1 != 0 {
                    beam_layer.fill_rect(pixel_x, pixel_y + 8, TILE_SIZE, 4, ColorRGB::RED);
                }
                if beam & 2 != 0 {
                    beam_layer.fill_rect(pixel_x + 8, pixel_y, 4, TILE_SIZE, ColorRGB::RED);
                }
            }

            // C# composes the per-layer front image over the base depth at the
            // end of setUpLayer (`frntImg` is copied with BackgroundTransparent).
            let full = LRect {
                l: 0,
                t: 0,
                r: width as i32,
                b: height as i32,
            };
            frames.paint_layer(layer * 10, &front, full, full, None);
        }

        Ok((frames, generated_props))
    }

    #[must_use]
    pub fn render_layers(
        self,
        level: &Level,
        rng: &mut Rng,
        assets: &mut AssetStore,
    ) -> Result<PropsPreStage> {
        let (layers, generated_props) = self.gen_layers(level, rng, assets)?;
        Ok(PropsPreStage {
            layers,
            generated_props,
            camera_tile_pos: self.camera_tile_pos,
            camera_pixel_pos: self.camera_pixel_pos,
            camera_index: self.camera_index,
            solid_matrix: self.solid_matrix,
        })
    }
}

fn draw_tile_image(
    frames: &mut LayerFrames,
    mut front: Option<&mut ImageRGB>,
    level: &Level,
    image: &ImageRGB,
    item: DrawItem,
    layer: usize,
    camera_tile_pos: IVec2,
    rng: &mut Rng,
    assets: &mut AssetStore,
    depth_offset: i32,
) -> Result<()> {
    let Some(tile) = item.tile else {
        return Ok(());
    };
    let frame = TileFrame::new(tile);
    let dest_x = frame.dest_x(item.q);
    let dest_y = frame.dest_y(item.c);
    let variation = match tile.type_ {
        TileType::Box => rng.random(tile.variation_count.max(1) as i32) as usize,
        TileType::VoxelStruct => {
            let mut variation = rng.random(tile.variation_count.max(1) as i32) as usize;
            if tile.has_tag("ramp") {
                let geo = if item.ax < level.get_width() && item.ay < level.get_height() {
                    level.get_level_cell(layer, item.ax, item.ay).geo
                } else {
                    GeoType::Solid
                };
                variation = if geo == GeoType::SlopeLeftUp { 1 } else { 2 };
            }
            variation
        }
        _ => 1,
    };
    let source_x =
        i32::try_from((variation - 1) * frame.width).context("variation offset fits i32")?;
    let frame_width = i32::try_from(frame.width).context("frame width fits i32")?;
    let frame_height = i32::try_from(frame.height).context("frame height fits i32")?;

    let dest = LRect {
        l: dest_x,
        t: dest_y,
        r: dest_x + frame_width,
        b: dest_y + frame_height,
    };
    if tile.type_ == TileType::Box {
        let mid_x = (tile.width as f32 * 0.5 + 0.4999).round() as i32;
        let mid_y = (tile.height as f32 * 0.5 + 0.4999).round() as i32;
        let start_x = item.q as i32 - mid_x + 1;
        let start_y = item.c as i32 - mid_y + 1;
        let tile_size = TILE_SIZE as i32;
        let mut n = 1i32;
        for g in start_x..start_x + tile.width as i32 {
            for h in start_y..start_y + tile.height as i32 {
                let dest_cell = LRect {
                    l: g * tile_size,
                    t: h * tile_size,
                    r: (g + 1) * tile_size,
                    b: (h + 1) * tile_size,
                };
                let vertical = LRect {
                    l: tile_size,
                    t: (n - 1) * tile_size,
                    r: tile_size * 2,
                    b: n * tile_size,
                };
                frames.vert_img.paint(image, vertical, dest_cell, None);
                let horizontal = LRect {
                    l: 0,
                    t: (n - 1) * tile_size,
                    r: tile_size,
                    b: n * tile_size,
                };
                frames.hori_img.paint(image, horizontal, dest_cell, None);
                n += 1;
            }
        }
        let source_y = i32::try_from(tile.width * tile.height * TILE_SIZE)
            .context("box face offset fits i32")?;
        let target = if let Some(front) = front.as_deref_mut() {
            front
        } else {
            frames.layer_mut(layer, 0)
        };
        target.paint(
            image,
            LRect {
                l: source_x,
                t: source_y,
                r: source_x + frame_width,
                b: source_y + frame_height,
            },
            dest,
            None,
        );
    } else if tile.type_ == TileType::VoxelStructRockType {
        tile_geometry::draw_rock_type(frames, tile, image, item, layer, frame, rng);
    } else if tile.type_ == TileType::VoxelStructSandType {
        tile_geometry::draw_sand_type(frames, tile, image, item, layer, frame, rng);
    } else if matches!(
        tile.type_,
        TileType::VoxelStructRandomDisplaceVertical | TileType::VoxelStructRandomDisplaceHorizontal
    ) {
        tile_geometry::draw_random_displace(frames, tile, image, item, layer, frame, rng);
    } else if matches!(
        tile.type_,
        TileType::VoxelStructSeamlessHorizontal | TileType::VoxelStructSeamlessVertical
    ) {
        tile_geometry::draw_seamless(frames, tile, image, item, layer, frame, rng);
    } else {
        let colored = tile.has_tag("colored");
        let effect_color_a = tile.has_tag("effectColorA");
        let effect_color_b = tile.has_tag("effectColorB");
        if colored {
            frames.any_decals = true;
        }
        let base_depth = layer * 10;
        let mut depth = (base_depth as i32 + depth_offset)
            .clamp(0, (LAYER_COUNT - 1) as i32) as usize;
        for (slice, &repeat) in tile.repeats().iter().enumerate() {
            let source_y = i32::try_from(slice * frame_height as usize + 1)
                .context("slice offset fits i32")?;
            let source = LRect {
                l: source_x,
                t: source_y,
                r: source_x + frame_width,
                b: source_y + frame_height,
            };
            for _ in 0..repeat {
                if depth >= LAYER_COUNT {
                    break;
                }
                if depth == base_depth {
                    if let Some(front) = front.as_deref_mut() {
                        front.paint(image, source, dest, None);
                    } else {
                        frames.paint_layer(depth, image, source, dest, None);
                    }
                } else {
                    frames.paint_layer(depth, image, source, dest, None);
                }
                if colored && !effect_color_a && !effect_color_b {
                    frames.paint_decal(depth, image, source, dest, None);
                }
                if effect_color_a {
                    frames.paint_gradient_rect(true, depth, image, source, dest);
                }
                if effect_color_b {
                    frames.paint_gradient_rect(false, depth, image, source, dest);
                }
                depth += 1;
            }
        }
    }
    tile_tags::draw(
        frames,
        front.as_deref_mut(),
        layer,
        item.q,
        item.c,
        tile,
        rng,assets
    );
    tile_extra::draw(
        frames,
        front,
        level,
        layer,
        camera_tile_pos,
        item,
        tile,
        rng,
        assets
    )?;
    Ok(())
}

pub(super) fn draw_tile_layer(
    target: &mut ImageRGB,
    tile: &Tile,
    image: &ImageRGB,
    q: usize,
    c: usize,
    depth: usize,
    forced_variation: Option<usize>,
) {
    let frame = TileFrame::new(tile);
    let dest_x = frame.dest_x(q);
    let dest_y = frame.dest_y(c);
    let Some(slice) = tile.slice_at_depth(depth) else {
        return;
    };
    let variation = forced_variation.unwrap_or_else(|| tile.variation_index(q, c));
    let src = LRect {
        l: ((variation - 1) * frame.width) as i32,
        t: (slice * frame.height + 1) as i32,
        r: ((variation - 1) * frame.width + frame.width) as i32,
        b: (slice * frame.height + frame.height + 1) as i32,
    };
    let dst = LRect {
        l: dest_x,
        t: dest_y,
        r: dest_x + frame.width as i32,
        b: dest_y + frame.height as i32,
    };
    target.paint(image, src, dst, None);
}

pub(super) fn material_open(
    level: &Level,
    ax: i32,
    ay: i32,
    layer: usize,
    mat: &str,
) -> Result<bool> {
    if ax < 0
        || ay < 0
        || ax >= level.get_width() as i32
        || ay >= level.get_height() as i32
    {
        return database::material_database()
            .name_eq_ignore_ascii_case(level.default_material, mat);
    }
    let cell = level.get_level_cell(layer, ax as usize, ay as usize);
    if cell.tile_head.is_some() || cell.tile.is_some() {
        return Ok(false);
    }
    if cell.geo != GeoType::Solid && !cell.geo.is_slope() {
        return Ok(false);
    }
    database::material_database().name_eq_ignore_ascii_case(level.material_id(cell), mat)
}


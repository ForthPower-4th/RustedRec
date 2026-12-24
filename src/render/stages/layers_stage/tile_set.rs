use anyhow::{Context, Result};

use crate::database;
use crate::database::loader;
use crate::database::tile_database::Tile;
use crate::geometry::{IVec2, TILE_SIZE, Vec2};
use crate::image_util::{ColorRGB, ImageRGB, LRect};
use crate::level::{CustomValue, GeoType, Level};
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;

use super::{DrawItem, draw_tile_layer, material_open};

/// `target` receives the base tile set (the front image at depth 0).
/// `texture_target` is the base depth under that front image: C# writes the
/// material texture there and cuts slope cut-outs into it, so the front tile
/// set remains overlaid on the texture.
pub(super) fn draw(
    target: &mut ImageRGB,
    mut texture_target: Option<&mut ImageRGB>,
    level: &Level,
    item: DrawItem,
    depth: usize,
    material_fixes: bool,
) -> Result<()> {
    let cell = level.get_level_cell(item.layer, item.ax, item.ay);
    let material = level.material_id(cell);
    let Some(info) = database::material_database().get(material) else {
        return Ok(());
    };
    let mat = info.name.as_str();
    let geo = cell.geo;
    let tile_size = i32::try_from(TILE_SIZE).context("tile size fits i32")?;
    let ax = item.ax;
    let ay = item.ay;
    let rct = LRect {
        l: i32::try_from(item.q).context("tile x fits i32")? * tile_size,
        t: i32::try_from(item.c).context("tile y fits i32")? * tile_size,
        r: i32::try_from(item.q + 1).context("tile x fits i32")? * tile_size,
        b: i32::try_from(item.c + 1).context("tile y fits i32")? * tile_size,
    };
    if geo == GeoType::Platform {
        if mat == "Invisible" || mat == "Stained Glass" {
            return Ok(());
        }
        let name = if material_fixes
            || (mat != "Sand Block" && mat != "Scaffolding" && mat != "Tiny Signs")
        {
            if mat == "SuperStructure" {
                "tileSetSuperStructure2Floor".to_owned()
            } else {
                format!("tileSet{mat}Floor")
            }
        } else {
            "tileSetBigMetalFloor".to_owned()
        };
        if loader().has_member(&name) {
            let image = loader().load_member(&name);
            let tile = Tile::synthetic_voxel_struct(&name, 1, 1, &[6, 1, 1, 1, 1], 1, 1);
            draw_tile_layer(target, &tile, image.as_ref(), item.q, item.c, depth, None);
        }
        return Ok(());
    }

    if !matches!(
        geo,
        GeoType::Solid
            | GeoType::SlopeRightUp
            | GeoType::SlopeLeftUp
            | GeoType::SlopeRightDown
            | GeoType::SlopeLeftDown
    ) {
        return Ok(());
    }

    if depth == 0 {
        if let Some(modder) = info.texture_tiling() {
            let texture_name = format!("{mat}Texture");
            if loader().has_member(&texture_name) {
                let texture = loader().load_member(&texture_name);
                let source = if mat == "Bricks" || modder == 1 {
                    LRect {
                        l: 0,
                        t: 0,
                        r: 20,
                        b: 20,
                    }
                } else {
                    let source_x = i32::try_from(((ax + 1) % modder) * TILE_SIZE)
                        .context("texture x fits i32")?;
                    let source_y = i32::try_from(((ay + 1) % modder) * TILE_SIZE)
                        .context("texture y fits i32")?;
                    LRect {
                        l: source_x,
                        t: source_y,
                        r: source_x + tile_size,
                        b: source_y + tile_size,
                    }
                };
                if let Some(texture_target) = texture_target.as_deref_mut() {
                    texture_target.paint(texture.as_ref(), source, rct, None);
                } else {
                    target.paint(texture.as_ref(), source, rct, None);
                }
            }
        }
    }

    let tile_set_name = if mat == "Scaffolding" && material_fixes {
        "tileSetScaffoldingDR".to_owned()
    } else if mat == "Invisible" {
        "tileSetSuperStructure".to_owned()
    } else if mat == "SuperStructure" {
        // The material uses the detailed sheet; the older
        // `tileSetSuperStructure` sheet is used for Invisible walls.
        "tileSetSuperStructure2".to_owned()
    } else {
        format!("tileSet{mat}")
    };
    if loader().has_member(&tile_set_name) {
        let tile_set = loader().load_member(&tile_set_name);
        if geo == GeoType::Solid {
            for (dirs, gt_at_v, offset) in [
                (
                    [IVec2::new(-1, 0), IVec2::new(0, -1)],
                    2i32,
                    (0i32, 0i32, -10i32, -10i32),
                ),
                ([IVec2::new(1, 0), IVec2::new(0, -1)], 4, (10, 0, 0, -10)),
                ([IVec2::new(1, 0), IVec2::new(0, 1)], 6, (10, 10, 0, 0)),
                ([IVec2::new(-1, 0), IVec2::new(0, 1)], 8, (0, 10, -10, 0)),
            ] {
                let id = format!(
                    "{}{}",
                    material_open(
                        level,
                        ax as i32 + dirs[0].x,
                        ay as i32 + dirs[0].y,
                        item.layer,
                        mat,
                    )? as u8,
                    material_open(
                        level,
                        ax as i32 + dirs[1].x,
                        ay as i32 + dirs[1].y,
                        item.layer,
                        mat,
                    )? as u8
                );
                let mut gt_at_v = gt_at_v;
                let gt_at_h = match id.as_str() {
                    "00" => 2,
                    "01" => 4,
                    "10" => 6,
                    "11" => {
                        if material_open(
                            level,
                            ax as i32 + dirs[0].x + dirs[1].x,
                            ay as i32 + dirs[0].y + dirs[1].y,
                            item.layer,
                            mat,
                        )? {
                            gt_at_v = 2;
                            10
                        } else {
                            8
                        }
                    }
                    other => panic!("unexpected material ID {other}"),
                };
                if gt_at_h == 4 {
                    if gt_at_v == 6 {
                        gt_at_v = 4;
                    } else if gt_at_v == 8 {
                        gt_at_v = 2;
                    }
                } else if gt_at_h == 6 && (gt_at_v == 4 || gt_at_v == 8) {
                    gt_at_v -= 2;
                }
                let gt = LRect {
                    l: (gt_at_h - 1) * 10 - 5,
                    t: (gt_at_v - 1) * 10 - 5,
                    r: gt_at_h * 10 + 5,
                    b: gt_at_v * 10 + 5,
                };
                let src = if depth == 0 {
                    gt
                } else {
                    LRect {
                        l: gt.l + 120,
                        t: gt.t,
                        r: gt.r + 120,
                        b: gt.b,
                    }
                };
                let dest = LRect {
                    l: rct.l + offset.0 - 5,
                    t: rct.t + offset.1 - 5,
                    r: rct.r + offset.2 + 5,
                    b: rct.b + offset.3 + 5,
                };
                target.paint(tile_set.as_ref(), src, dest, None);
            }
        } else {
            let slope = geo as i32;
            let ask_dirs = if material_fixes {
                [
                    [IVec2::new(-1, 0), IVec2::new(0, 1)],
                    [IVec2::new(0, 1), IVec2::new(1, 0)],
                    [IVec2::new(-1, 0), IVec2::new(0, -1)],
                    [IVec2::new(0, -1), IVec2::new(1, 0)],
                ]
            } else {
                [
                    [IVec2::new(-1, 0), IVec2::new(0, 1)],
                    [IVec2::new(1, 0), IVec2::new(0, 1)],
                    [IVec2::new(-1, 0), IVec2::new(0, -1)],
                    [IVec2::new(1, 0), IVec2::new(0, -1)],
                ]
            };
            let dirs = ask_dirs[(slope - 2) as usize];
            for (ad, dir) in dirs.into_iter().enumerate() {
                let offset_x = if ad == 1 { 60 } else { 0 };
                let offset_y = 30 * (slope - 2);
                let mut gt = LRect {
                    l: 10 + offset_x - 5,
                    t: 90 + offset_y - 5,
                    r: 30 + offset_x + 5,
                    b: 110 + offset_y + 5,
                };
                if material_open(level, ax as i32 + dir.x, ay as i32 + dir.y, item.layer, mat)? {
                    gt.l += 30;
                    gt.r += 30;
                }
                let dest = LRect {
                    l: rct.l - 5,
                    t: rct.t - 5,
                    r: rct.r + 5,
                    b: rct.b + 5,
                };
                if mat == "Scaffolding" && !material_fixes {
                    if matches!(depth, 5 | 6 | 8 | 9) {
                        target.paint(
                            tile_set.as_ref(),
                            LRect {
                                l: gt.l + 120,
                                t: gt.t,
                                r: gt.r + 120,
                                b: gt.b,
                            },
                            dest,
                            None,
                        );
                    }
                } else if mat != "Sand Block" {
                    let src = if depth == 0 {
                        gt
                    } else {
                        LRect {
                            l: gt.l + 120,
                            t: gt.t,
                            r: gt.r + 120,
                            b: gt.b,
                        }
                    };
                    target.paint(tile_set.as_ref(), src, dest, None);
                }
            }
        }
    }

    if depth == 0 && geo.is_slope() {
        let cut_target = texture_target.as_deref_mut().unwrap_or(target);
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let inside = match geo {
                    GeoType::SlopeRightUp => x >= y,
                    GeoType::SlopeLeftUp => x + y < TILE_SIZE,
                    GeoType::SlopeRightDown => x + y >= TILE_SIZE,
                    GeoType::SlopeLeftDown => x <= y,
                    _ => false,
                };
                if inside {
                    let px = rct.l + x as i32;
                    let py = rct.t + y as i32;
                    if px >= 0
                        && py >= 0
                        && (px as usize) < cut_target.width
                        && (py as usize) < cut_target.height
                    {
                        cut_target.data[py as usize * cut_target.width + px as usize] =
                            ColorRGB::WHITE;
                    }
                }
            }
        }
    }
    Ok(())
}

/// The `Stained Glass` material has a dedicated rendering branch in C#
/// `drawATileMaterial` (after the normal tile-set pass). It draws an
/// `SG{var}Socket` at the base depth, then an `SG{var}{color1}{color2}` glass
/// body and an `SG{var}Grad` gradient at the next depth. Slopes and platforms
/// get a white shape mask on both depths, and platforms use an `SGFL` tile.
///
/// `Stained Glass Properties` is read directly from the effect list: its
/// matrix selects the variation/colors, while a zero matrix cell leaves the
/// defaults `SG1`, `A`, `B`.
pub(super) fn draw_stained_glass(
    frames: &mut LayerFrames,
    front: &mut ImageRGB,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    rng: &mut Rng,
) -> Result<()> {
    let tile_size = TILE_SIZE as i32;
    let dp = layer * 10;

    for item in items {
        let cell = level.get_level_cell(layer, item.ax, item.ay);
        let geo = cell.geo;
        if geo == GeoType::Air {
            continue;
        }
        let dest = LRect {
            l: item.q as i32 * tile_size,
            t: item.c as i32 * tile_size,
            r: (item.q as i32 + 1) * tile_size,
            b: (item.c as i32 + 1) * tile_size,
        };
        let (variation, color1, color2) =
            stained_glass_options(level, item.ax, item.ay);

        // Platform base: C# `drawATileTile(..., #nm:"SGFL", #repeatL:[10], ...)`.
        if geo == GeoType::Platform && loader().has_member("SGFL") {
            let image = loader().load_member("SGFL");
            let source = LRect {
                l: 0,
                t: 1,
                r: tile_size,
                b: tile_size + 1,
            };
            // `drawATileTile` consumes `random(tl.rnd)` even when rnd is 1.
            let _ = rng.random(1);
            front.paint(image.as_ref(), source, dest, None);
            for slice in 0..10 {
                frames.paint_layer(dp + slice, image.as_ref(), source, dest, None);
            }
        }

        if !(matches!(
            geo,
            GeoType::Solid
                | GeoType::SlopeRightUp
                | GeoType::SlopeLeftUp
                | GeoType::SlopeRightDown
                | GeoType::SlopeLeftDown
                | GeoType::Platform
        )) {
            continue;
        }

        let socket_name = format!("SG{variation}Socket");
        let body_name = format!("SG{variation}{color1}{color2}");
        let gradient_name = format!("SG{variation}Grad");
        let source = LRect {
            l: 0,
            t: 0,
            r: tile_size,
            b: tile_size,
        };

        if loader().has_member(&socket_name) {
            let socket = loader().load_member(&socket_name);
            let green = Some(ColorRGB::new(0, 255, 0));
            frames.paint_layer(dp, socket.as_ref(), source, dest, green);
            frames.paint_layer(dp + 1, socket.as_ref(), source, dest, green);
        }
        if loader().has_member(&body_name) {
            let body = loader().load_member(&body_name);
            frames.paint_layer(dp + 1, body.as_ref(), source, dest, None);
        }
        if loader().has_member(&gradient_name) {
            let gradient = loader().load_member(&gradient_name);
            frames.paint_gradient_rect(true, dp + 1, gradient.as_ref(), source, dest);
            frames.paint_gradient_rect(false, dp + 1, gradient.as_ref(), source, dest);
        }

        // White shape masks erase the parts outside the slope/platform shape.
        match geo {
            GeoType::SlopeRightUp
            | GeoType::SlopeLeftUp
            | GeoType::SlopeRightDown
            | GeoType::SlopeLeftDown => {
                let left = dest.l as f32;
                let top = dest.t as f32;
                let right = dest.r as f32;
                let bottom = dest.b as f32;
                let triangle = match geo {
                    GeoType::SlopeRightUp => Some((
                        Vec2::new(right, bottom),
                        Vec2::new(left, top),
                        Vec2::new(right, top),
                    )),
                    GeoType::SlopeLeftUp => Some((
                        Vec2::new(left, bottom),
                        Vec2::new(right, top),
                        Vec2::new(left, top),
                    )),
                    GeoType::SlopeRightDown => Some((
                        Vec2::new(right, top),
                        Vec2::new(left, bottom),
                        Vec2::new(right, bottom),
                    )),
                    GeoType::SlopeLeftDown => Some((
                        Vec2::new(left, top),
                        Vec2::new(right, bottom),
                        Vec2::new(left, bottom),
                    )),
                    _ => None,
                };
                if let Some((a, b, c)) = triangle {
                    frames
                        .layer_mut(layer, 0)
                        .fill_triangle(a, b, c, ColorRGB::WHITE);
                    frames
                        .layer_mut(layer, 1)
                        .fill_triangle(a, b, c, ColorRGB::WHITE);
                }
            }
            GeoType::Platform => {
                let mask = LRect {
                    l: dest.l,
                    t: dest.t + tile_size / 2,
                    r: dest.r,
                    b: dest.b,
                };
                for depth in 0..2 {
                    let target = frames.layer_mut(layer, depth);
                    target.fill_rect(
                        mask.l,
                        mask.t,
                        (mask.r - mask.l).max(0) as usize,
                        (mask.b - mask.t).max(0) as usize,
                        ColorRGB::WHITE,
                    );
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Returns the `SG` variation digit and the two glass palette letters (as
/// `A`/`B`/`C` replacements) for a world cell.
fn stained_glass_options(level: &Level, x: usize, y: usize) -> (u8, char, char) {
    let mut variation = 1u8;
    let mut color1 = 'A';
    let mut color2 = 'B';
    for effect in &level.effects {
        if !effect
            .init
            .name
            .eq_ignore_ascii_case("Stained Glass Properties")
        {
            continue;
        }
        if effect.matrix.get_value(x, y) < 1.0 {
            continue;
        }
        if let Some(CustomValue::Choice(choice)) = effect.custom_values.first() {
            variation = (*choice).min(2) as u8 + 1;
        }
        if let Some(CustomValue::Choice(choice)) = effect.custom_values.get(1) {
            color1 = match (*choice).min(2) {
                0 => 'A',
                1 => 'B',
                _ => 'C',
            };
        }
        if let Some(CustomValue::Choice(choice)) = effect.custom_values.get(2) {
            color2 = match (*choice).min(2) {
                0 => 'A',
                1 => 'B',
                _ => 'C',
            };
        }
    }
    (variation, color1, color2)
}

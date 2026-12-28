//! Tile tags that need access to the full layer grid or other tile records.

use anyhow::Result;

use crate::database::tile_database::Tile;
use crate::image_util::{ColorRGB, ImageRGB, LRect};
use crate::level::Level;
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, Vec2, look_at_point, move_to_point, tile_center};
use crate::render::do_render::AssetStore;
use super::DrawItem;
use super::tiles;

fn head_named(level: &Level, layer: usize, x: i32, y: i32, name: &str) -> bool {
    if x < 0 || y < 0 || x >= level.get_width() as i32 || y >= level.get_height() as i32 {
        return false;
    }
    level
        .get_level_cell(layer, x as usize, y as usize)
        .tile_head
        .is_some_and(|tile| tile.name.eq_ignore_ascii_case(name))
}

fn draw_at(
    frames: &mut LayerFrames,
    mut front: Option<&mut ImageRGB>,
    level: &Level,
    layer: usize,
    camera: IVec2,
    pos: IVec2,
    tile: &'static Tile,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    if pos.x < 0 || pos.y < 0 {
        return Ok(());
    }
    if let Some(front) = front.as_deref_mut() {
        tiles::draw_tile_at_front(frames, front, level, layer, camera, pos, tile, rng, assets)
    } else {
        tiles::draw_tile_at(frames, level, layer, camera, pos, tile, rng, assets)
    }
}

fn temple_floor(
    frames: &mut LayerFrames,
    mut front: Option<&mut ImageRGB>,
    level: &Level,
    layer: usize,
    camera: IVec2,
    item: DrawItem,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let Some(tile_category) = tiles::category("Temple Stone") else {
        return Ok(());
    };
    let tiles = tile_category.tiles();
    if tiles.len() < 13 {
        return Ok(());
    }
    let ql = item.ax as i32;
    let cl = item.ay as i32;
    let next_is_floor = head_named(
        level,
        layer,
        item.ax as i32 + 8,
        item.ay as i32,
        "Temple Floor",
    );
    let prev_is_floor = head_named(
        level,
        layer,
        item.ax as i32 - 8,
        item.ay as i32,
        "Temple Floor",
    );
    let (tile_index, x) = if prev_is_floor {
        (12, ql - 4)
    } else {
        (6, ql - 3)
    };
    draw_at(
        frames,
        front.as_deref_mut(),
        level,
        layer,
        camera,
        IVec2::new(x, cl - 1),
        &tiles[tile_index],
        rng, assets
    )?;
    if !next_is_floor {
        draw_at(
            frames,
            front.as_deref_mut(),
            level,
            layer,
            camera,
            IVec2::new(ql + 4, cl - 1),
            &tiles[7],
            rng, assets
        )?;
    }
    Ok(())
}

fn big_western_sign(
    frames: &mut LayerFrames,
    layer: usize,
    item: DrawItem,
    tag: &str,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    let is_b = tag.eq_ignore_ascii_case("Big Western Sign B")
        || tag.eq_ignore_ascii_case("Big Western Sign Tilted B");
    let tilted = tag.eq_ignore_ascii_case("Big Western Sign Tilted")
        || tag.eq_ignore_ascii_case("Big Western Sign Tilted B");
    let source = assets.load_member("bigWesternSigns");
    let rnd = rng.random(20);
    let sprite = LRect {
        l: (rnd - 1) * 36,
        t: 0,
        r: rnd * 36,
        b: 48,
    };
    let middle = tile_center(Vec2::new(
        item.q as f32,
        item.c as f32,
    )) + Vec2::new(10.0, 0.0);
    let mut passes = vec![
        (Vec2::new(-4.0, -4.0), ColorRGB::new(0, 0, 255)),
        (Vec2::new(-3.0, -3.0), ColorRGB::new(0, 0, 255)),
        (Vec2::new(3.0, 3.0), ColorRGB::RED),
        (Vec2::new(4.0, 4.0), ColorRGB::RED),
        (Vec2::new(-2.0, -2.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(-1.0, -1.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(0.0, 0.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(1.0, 1.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(2.0, 2.0), ColorRGB::new(0, 255, 0)),
        (
            Vec2::new(0.0, 0.0),
            if is_b {
                ColorRGB::new(0, 255, 255)
            } else {
                ColorRGB::new(255, 0, 255)
            },
        ),
    ];
    let angle = if tilted {
        -45.1 + rng.random(90) as f32
    } else {
        0.0
    };
    let target = frames.layer_mut(layer, 0);
    for (offset, color) in passes.drain(..) {
        let rect = LRect::from_points(
            middle + offset - Vec2::new(18.0, 24.0),
            middle + offset + Vec2::new(18.0, 24.0),
        );
        let quad = if tilted {
            rect.rotated_quad(angle)
        } else {
            [
                Vec2::new(rect.l as f32, rect.t as f32),
                Vec2::new(rect.r as f32, rect.t as f32),
                Vec2::new(rect.r as f32, rect.b as f32),
                Vec2::new(rect.l as f32, rect.b as f32),
            ]
        };
        target.paint_quad(source.as_ref(), quad, sprite, Some(color));
    }
    let gradient = LRect::from_points(
        middle - Vec2::new(25.0, 30.0),
        middle + Vec2::new(25.0, 30.0),
    );
    let gradient_source = assets.load_member("bigSignGradient");
    if is_b {
        super::tile_tags::paint_gradient_neighbors(
            &mut frames.gradient_b,
            (layer * 10) as i32,
            gradient,
            gradient_source.as_ref(),
        );
    } else {
        super::tile_tags::paint_gradient_neighbors(
            &mut frames.gradient_a,
            (layer * 10) as i32,
            gradient,
            gradient_source.as_ref(),
        );
    }
}

fn larger_sign(
    frames: &mut LayerFrames,
    layer: usize,
    item: DrawItem,
    is_b: bool,
    is_station: bool,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    let source_name = if is_station {
        "largerSignsStation"
    } else {
        "largerSigns"
    };
    let source = assets.load_member(source_name);
    let rnd = rng.random(14);
    let y = if is_station { 1 } else { 0 };
    let segment = LRect {
        l: (rnd - 1) * 80,
        t: y,
        r: rnd * 80,
        b: 100 + y,
    };
    let mut sign = ImageRGB::filled(86, 106, ColorRGB::WHITE);
    sign.paint(
        source.as_ref(),
        segment,
        LRect {
            l: 3,
            t: 3,
            r: 83,
            b: 103,
        },
        None,
    );
    let middle = tile_center(Vec2::new(
        item.q as f32,
        item.c as f32,
    )) + Vec2::new(10.0, 0.0);
    let passes = [
        (Vec2::new(-4.0, -4.0), ColorRGB::new(0, 0, 255)),
        (Vec2::new(-3.0, -3.0), ColorRGB::new(0, 0, 255)),
        (Vec2::new(3.0, 3.0), ColorRGB::RED),
        (Vec2::new(4.0, 4.0), ColorRGB::RED),
        (Vec2::new(-2.0, -2.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(-1.0, -1.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(0.0, 0.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(1.0, 1.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(2.0, 2.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(2.0, 2.0), ColorRGB::new(0, 255, 0)),
    ];
    for (offset, color) in passes {
        let dest = LRect::from_points(
            middle + offset - Vec2::new(43.0, 53.0),
            middle + offset + Vec2::new(43.0, 53.0),
        );
        frames.paint_layer(
            layer * 10 + 0,
            &sign,
            LRect {
                l: 0,
                t: 0,
                r: 86,
                b: 106,
            },
            dest,
            Some(color),
        );
        frames.paint_layer(
            layer * 10 + 1,
            &sign,
            LRect {
                l: 0,
                t: 0,
                r: 86,
                b: 106,
            },
            dest,
            Some(color),
        );
    }
    let dest = LRect::from_points(
        middle - Vec2::new(43.0, 53.0),
        middle + Vec2::new(43.0, 53.0),
    );
    frames.paint_layer(
        layer * 10 + 0,
        &sign,
        LRect {
            l: 0,
            t: 0,
            r: 86,
            b: 106,
        },
        dest,
        Some(ColorRGB::WHITE),
    );
    frames.paint_layer(
        layer * 10 + 1,
        &sign,
        LRect {
            l: 0,
            t: 0,
            r: 86,
            b: 106,
        },
        dest,
        Some(if is_b {
            ColorRGB::new(0, 255, 255)
        } else {
            ColorRGB::new(255, 0, 255)
        }),
    );
    if assets.has_member("largeSignGrad2") {
        let gradient = assets.load_member("largeSignGrad2");
        if is_b {
            super::tile_tags::paint_gradient_neighbors(
                &mut frames.gradient_b,
                (layer * 10 + 1) as i32,
                dest,
                gradient.as_ref(),
            );
        } else {
            super::tile_tags::paint_gradient_neighbors(
                &mut frames.gradient_a,
                (layer * 10 + 1) as i32,
                dest,
                gradient.as_ref(),
            );
        }
    }
}

fn chain_holder(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    item: DrawItem,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    let Some(end) = level.chain_data.get(&(item.ax, item.ay, layer)) else {
        return;
    };
    let ps1 = tile_center(Vec2::new(
        item.q as f32,
        item.c as f32,
    )) + Vec2::new(10.1, 10.1);
    let target_q = item.q as i32 + (end.x as i32 - item.ax as i32);
    let target_c = item.c as i32 + (end.y as i32 - item.ay as i32);
    let ps2 = tile_center(Vec2::new(
        target_q as f32,
        target_c as f32,
    )) + Vec2::new(10.1, 10.1);
    let distance = ps1.distance(ps2);
    let steps = crate::geometry::steps(distance, 12.0);
    let direction = move_to_point(ps1, ps2, 1.0);
    let mut orientation = rng.random(2) - 1;
    let degrees = look_at_point(ps1, ps2);
    let step = rng.random(100) as f32 * 0.01;
    let image = assets.load_member("bigChainSegment");
    let target_layer = (layer * 10 + 2) as usize;
    for index in 1..=steps {
        let pos = ps1 + direction * 12.0 * (index as f32 - step);
        let (half_width, source) = if orientation != 0 {
            orientation = 0;
            (
                6.0,
                LRect {
                    l: 0,
                    t: 0,
                    r: 12,
                    b: 20,
                },
            )
        } else {
            orientation = 1;
            (
                2.0,
                LRect {
                    l: 13,
                    t: 0,
                    r: 16,
                    b: 20,
                },
            )
        };
        let quad = LRect::from_points(
            pos - Vec2::new(half_width, 10.0),
            pos + Vec2::new(half_width, 10.0),
        )
        .rotated_quad(degrees);
        frames.paint_layer_quad(
            target_layer,
            image.as_ref(),
            quad,
            source,
            Some(ColorRGB::RED),
        );
    }
}

fn fanblade(frames: &mut LayerFrames, layer: usize, item: DrawItem, rng: &mut Rng, assets: &mut AssetStore) {
    let dp = match layer {
        0 => 10,
        1 => 20,
        _ => 25,
    };
    let center = tile_center(Vec2::new(
        item.q as f32,
        item.c as f32,
    ));
    let rect = LRect::around(center, Vec2::new(23.0, 23.0));
    let image = assets.load_member("fanBlade");
    let source = image.rect();
    for target in [dp - 2, dp] {
        if (0..30).contains(&target) {
            let angle = rng.random(360) as f32;
            frames.paint_layer_quad(
                target as usize,
                image.as_ref(),
                rect.rotated_quad(angle),
                source,
                Some(ColorRGB::new(0, 255, 0)),
            );
        }
    }
}

fn sawblades(frames: &mut LayerFrames, layer: usize, item: DrawItem, rng: &mut Rng, assets: &mut AssetStore) {
    let targets = match layer {
        0 => [0, 7],
        1 => [9, 17],
        _ => [19, 27],
    };
    let center = tile_center(Vec2::new(
        item.q as f32,
        item.c as f32,
    )) + Vec2::new(10.0, 10.0);
    let rect = LRect::around(center, Vec2::new(90.0, 90.0));
    let image = assets.load_member("sawbladeGraf");
    let source = image.rect();
    for target in targets {
        if (0..30).contains(&target) {
            let angle = rng.random(360) as f32 + 0.001;
            frames.paint_layer_quad(
                target as usize,
                image.as_ref(),
                rect.rotated_quad(angle),
                source,
                Some(ColorRGB::new(0, 0, 255)),
            );
        }
    }
}

fn random_cords(
    frames: &mut LayerFrames,
    layer: usize,
    item: DrawItem,
    tile: &Tile,
    rng: &mut Rng,
    assets: &mut AssetStore

) {
    let dp = match layer {
        0 => rng.random(9),
        1 => 10 + rng.random(9),
        _ => 20 + rng.random(9),
    };
    let center = tile_center(Vec2::new(
        item.q as f32,
        item.c as f32 + tile.height as f32 / 2.0,
    ));
    let rect = LRect::around(center, Vec2::new(50.0, 50.0));
    let image = assets.load_member("randomCords");
    let rnd = rng.random(7);
    let source = LRect {
        l: (rnd - 1) * 100 + 1,
        t: 1,
        r: rnd * 100 + 1,
        b: 101,
    };
    let angle = -30.0 + rng.random(60) as f32;
    frames.paint_layer_quad(
        dp as usize,
        image.as_ref(),
        rect.rotated_quad(angle),
        source,
        None,
    );
}

fn lumiaire(frames: &mut LayerFrames, layer: usize, item: DrawItem, vertical: bool, assets: &AssetStore) {
    let dp = match layer {
        0 => 7,
        1 => 17,
        _ => 27,
    };
    let center = tile_center(Vec2::new(
        item.q as f32,
        item.c as f32,
    )) + Vec2::new(10.0, 10.0);
    let (image_name, gradient_name, half) = if vertical {
        ("LumiaireV", "LumVGrad", Vec2::new(11.0, 29.0))
    } else {
        ("LumiaireH", "LumHGrad", Vec2::new(29.0, 11.0))
    };
    let rect = LRect::from_points(center - half, center + half);
    let image = assets.load_member(image_name);
    let source = image.rect();
    frames.paint_layer(
        dp,
        image.as_ref(),
        source,
        rect,
        Some(ColorRGB::new(255, 0, 255)),
    );
    if assets.has_member(gradient_name) {
        let gradient = assets.load_member(gradient_name);
        frames.paint_gradient(true, dp, gradient.as_ref(), rect);
    }
}

fn station_lamp(frames: &mut LayerFrames, layer: usize, item: DrawItem, assets: &mut AssetStore) {
    let center = tile_center(Vec2::new(
        item.q as f32,
        item.c as f32,
    )) + Vec2::new(11.0, 1.0);
    let rect = LRect::from_points(
        center - Vec2::new(20.0, 10.0),
        center + Vec2::new(20.0, 10.0),
    );
    let image = assets.load_member("StationLamp");
    let source = image.rect();
    frames.paint_layer(
        layer * 10 + 0,
        image.as_ref(),
        source,
        rect,
        Some(ColorRGB::new(255, 0, 255)),
    );
    if assets.has_member("StationLampGradient") {
        let gradient = assets.load_member("StationLampGradient");
        frames.paint_gradient(true, layer * 10 + 1, gradient.as_ref(), rect);
    }
}

fn harvester(frames: &mut LayerFrames, layer: usize, item: DrawItem, tile: &Tile, rng: &mut Rng, assets: &mut AssetStore) {
    let big = tile.name.eq_ignore_ascii_case("Harvester B");
    let (letter, eye) = if big {
        ("B", Vec2::new(75.0, -126.0))
    } else {
        ("A", Vec2::new(37.0, -85.0))
    };
    let mut center = tile_center(Vec2::new(
        item.q as f32,
        item.c as f32,
    ));
    if big {
        center.x += 10.0;
    }
    let image = assets.load_member(&format!("Harvester{letter}Eye"));
    let source = image.rect();
    for side in [-1.0f32, 1.0] {
        let eye_pos = center + Vec2::new(eye.x * side, eye.y);
        let rect = LRect::from_points(
            eye_pos - Vec2::new(image.width as f32 / 2.0, image.height as f32 / 2.0),
            eye_pos + Vec2::new(image.width as f32 / 2.0, image.height as f32 / 2.0),
        );
        let angle = rng.random(360) as f32;
        for depth in 3..=6 {
            frames.paint_layer_quad(
                layer * 10 + depth,
                image.as_ref(),
                rect.rotated_quad(angle),
                source,
                Some(ColorRGB::new(0, 255, 0)),
            );
        }
    }
}

fn big_wheel(frames: &mut LayerFrames, layer: usize, item: DrawItem, rng: &mut Rng, assets: &mut AssetStore) {
    let layers = match layer {
        0 => [0i32, 7],
        1 => [9, 17],
        _ => [19, 27],
    };
    let center = tile_center(
        Vec2::new(item.q as f32, item.c as f32),
    ) + Vec2::new(10.0, 10.0);
    let rect = LRect::around(center, Vec2::new(90.0, 90.0));
    let image = assets.load_member("Big Wheel Graf");
    let source = image.rect();
    for start in layers {
        let angle = rng.random(360) as f32 + 0.001;
        let quad = rect.rotated_quad(angle);
        for target in start..=start + 2 {
            if target >= 0 && target < 30 {
                frames.paint_layer_quad(
                    target as usize,
                    image.as_ref(),
                    quad,
                    source,
                    Some(ColorRGB::new(0, 255, 0)),
                );
            }
        }
    }
}

pub(super) fn draw(
    frames: &mut LayerFrames,
    mut front: Option<&mut ImageRGB>,
    level: &Level,
    layer: usize,
    camera: IVec2,
    item: DrawItem,
    tile: &Tile,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    for tag in tile.tags.iter() {
        if tag.eq_ignore_ascii_case("Temple Floor") {
            temple_floor(
                frames,
                front.as_deref_mut(),
                level,
                layer,
                camera,
                item,
                rng, assets
            )?;
        } else if tag.eq_ignore_ascii_case("Big Wheel") {
            big_wheel(frames, layer, item, rng, assets);
        } else if tag.eq_ignore_ascii_case("fanblade") {
            fanblade(frames, layer, item, rng, assets);
        } else if tag.eq_ignore_ascii_case("sawblades") {
            sawblades(frames, layer, item, rng, assets);
        } else if tag.eq_ignore_ascii_case("randomcords") {
            random_cords(frames, layer, item, tile, rng, assets);
        } else if tag.eq_ignore_ascii_case("lumiaireh") {
            lumiaire(frames, layer, item, false, assets);
        } else if tag.eq_ignore_ascii_case("lumiairev") {
            lumiaire(frames, layer, item, true, assets);
        } else if tag.eq_ignore_ascii_case("station lamp") {
            station_lamp(frames, layer, item, assets);
        } else if tag.eq_ignore_ascii_case("harvester") {
            harvester(frames, layer, item, tile, rng, assets);
        } else if tag.eq_ignore_ascii_case("Chain Holder") {
            chain_holder(frames, level, layer, item, rng, assets);
        } else if [
            "Big Western Sign",
            "Big Western Sign Tilted",
            "Big Western Sign B",
            "Big Western Sign Tilted B",
        ]
        .iter()
        .any(|name| tag.eq_ignore_ascii_case(name))
        {
            big_western_sign(frames, layer, item, tag, rng, assets);
        } else if [
            "Larger Sign",
            "Larger Sign B",
            "Station Larger Sign",
            "Station Larger Sign B",
        ]
        .iter()
        .any(|name| tag.eq_ignore_ascii_case(name))
        {
            let is_b = tag.eq_ignore_ascii_case("Larger Sign B")
                || tag.eq_ignore_ascii_case("Station Larger Sign B");
            let is_station = tag.eq_ignore_ascii_case("Station Larger Sign")
                || tag.eq_ignore_ascii_case("Station Larger Sign B");
            larger_sign(frames, layer, item, is_b, is_station, rng, assets);
        }
    }
    Ok(())
}

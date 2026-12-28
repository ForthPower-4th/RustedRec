use crate::render::do_render::AssetStore;
use crate::database::tile_database::Tile;
use crate::image_util::{ColorRGB, Image8, ImageRGB};
use crate::render::rng::Rng;
use crate::geometry;
use crate::render::stages::structs::{LAYER_COUNT, LayerFrames};
use crate::geometry::Vec2;

/// Draw all tile tags in one pass. A sign's random variation is picked once and
/// reused on every depth it appears on, matching the old/C# drawATileTags.
pub(super) fn draw(
    frames: &mut LayerFrames,
    mut front_img: Option<&mut ImageRGB>,
    layer: usize,
    q: usize,
    c: usize,
    tile: &Tile,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    if tile.tags.is_empty() {
        return;
    }
    let big_sign_gradient = assets.load_member("bigSignGradient");
    let LayerFrames {
        layers,
        gradient_a,
        gradient_b,
        ..
    } = frames;
    for tag in tile.tags.iter() {
        if tag == "Big Sign" || tag == "Big Sign B" {
            if let Some(front) = front_img.as_deref_mut() {
                draw_big_sign(
                    front,
                    gradient_a,
                    gradient_b,
                    layer,
                    q,
                    c,
                    tag == "Big Sign B",
                    big_sign_gradient.as_ref(),
                    rng, assets
                );
            } else {
                draw_big_sign(
                    &mut layers[layer * 10],
                    gradient_a,
                    gradient_b,
                    layer,
                    q,
                    c,
                    tag == "Big Sign B",
                    big_sign_gradient.as_ref(),
                    rng, assets
                );
            }
            continue;
        }
        let (member, front, letter, last_color) = match tag.as_str() {
            "Small Asian Sign" => ("smallAsianSigns", true, 'A', ColorRGB::new(255, 0, 255)),
            "small asian sign on wall" => {
                ("smallAsianSigns", false, 'A', ColorRGB::new(255, 0, 255))
            }
            "Small Asian Sign B" => ("smallAsianSigns", true, 'B', ColorRGB::new(0, 255, 255)),
            "small asian sign on wall B" => {
                ("smallAsianSigns", false, 'B', ColorRGB::new(0, 255, 255))
            }
            "Small Asian Sign Station" => (
                "smallAsianSignsStation",
                true,
                'A',
                ColorRGB::new(255, 0, 255),
            ),
            "Small Asian Sign On Wall Station" => (
                "smallAsianSignsStation",
                false,
                'A',
                ColorRGB::new(255, 0, 255),
            ),
            "Small Asian Sign Station B" => (
                "smallAsianSignsStation",
                true,
                'B',
                ColorRGB::new(0, 255, 255),
            ),
            "Small Asian Sign On Wall Station B" => (
                "smallAsianSignsStation",
                false,
                'B',
                ColorRGB::new(0, 255, 255),
            ),
            _ => continue,
        };
        let selected = rng.random(14);
        let source = assets.load_member(member);
        let middle = geometry::tile_center(Vec2::new(q as f32, c as f32));
        if front {
            if let Some(front_img) = front_img.as_deref_mut() {
                draw_small_sign(front_img, source.as_ref(), selected, middle, last_color);
            } else {
                draw_small_sign(
                    &mut layers[layer * 10],
                    source.as_ref(),
                    selected,
                    middle,
                    last_color,
                );
            }
        } else {
            let (_, rest) = layers.split_at_mut(layer * 10 + 8);
            draw_small_sign(&mut rest[0], source.as_ref(), selected, middle, last_color);
            draw_small_sign(&mut rest[1], source.as_ref(), selected, middle, last_color);
        }
        let gradient_dp = layer as i32 * 10 + if front { 0 } else { 8 };
        let gradient_dst = super::LRect {
            l: middle.x as i32 - 13,
            t: middle.y as i32 - 13,
            r: middle.x as i32 + 13,
            b: middle.y as i32 + 13,
        };
        if letter == 'A' {
            paint_gradient_neighbors(
                gradient_a,
                gradient_dp,
                gradient_dst,
                big_sign_gradient.as_ref(),
            );
        } else {
            paint_gradient_neighbors(
                gradient_b,
                gradient_dp,
                gradient_dst,
                big_sign_gradient.as_ref(),
            );
        }
    }
}

fn draw_small_sign(
    target: &mut ImageRGB,
    source: &ImageRGB,
    selected: i32,
    middle: Vec2,
    last_color: ColorRGB,
) {
    let passes = [
        (-4, -4, ColorRGB::new(0, 0, 255)),
        (-3, -3, ColorRGB::new(0, 0, 255)),
        (3, 3, ColorRGB::RED),
        (4, 4, ColorRGB::RED),
        (-2, -2, ColorRGB::new(0, 255, 0)),
        (-1, -1, ColorRGB::new(0, 255, 0)),
        (0, 0, ColorRGB::new(0, 255, 0)),
        (1, 1, ColorRGB::new(0, 255, 0)),
        (2, 2, ColorRGB::new(0, 255, 0)),
        (0, 0, last_color),
    ];
    for (dx, dy, color) in passes {
        let dest = super::LRect {
            l: middle.x as i32 - 10 + dx,
            t: middle.y as i32 - 9 + dy,
            r: middle.x as i32 + 10 + dx,
            b: middle.y as i32 + 8 + dy,
        };
        let src = super::LRect {
            l: (selected - 1) * 20,
            t: 0,
            r: selected * 20,
            b: 17,
        };
        target.paint(source, src, dest, Some(color));
    }
}

fn draw_big_sign(
    target: &mut ImageRGB,
    gradient_a: &mut [Image8; LAYER_COUNT],
    gradient_b: &mut [Image8; LAYER_COUNT],
    layer: usize,
    q: usize,
    c: usize,
    is_b: bool,
    big_sign_gradient: &ImageRGB,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    let signs1 = assets.load_member("bigSigns1");
    let signs2 = assets.load_member("bigSigns2");
    let rnd1 = rng.random(20);
    let rnd2 = rng.random(20);
    let rnd3 = rng.random(14);
    let middle = geometry::tile_center(Vec2::new(q as f32, c as f32));
    let left = middle.x as i32 - 30;
    let top = middle.y as i32 - 30;
    let src1 = super::LRect {
        l: (rnd1 - 1) * 26,
        t: 0,
        r: rnd1 * 26,
        b: 30,
    };
    let src2 = super::LRect {
        l: (rnd2 - 1) * 26,
        t: 0,
        r: rnd2 * 26,
        b: 30,
    };
    let src3 = super::LRect {
        l: (rnd3 - 1) * 55,
        t: 0,
        r: rnd3 * 55,
        b: 24,
    };
    let mut pass = |dx: i32, dy: i32, color: ColorRGB| {
        target.paint(
            signs1.as_ref(),
            src1,
            super::LRect {
                l: left + 3 + dx,
                t: top + 3 + dy,
                r: left + 29 + dx,
                b: top + 33 + dy,
            },
            Some(color),
        );
        target.paint(
            signs1.as_ref(),
            src2,
            super::LRect {
                l: left + 31 + dx,
                t: top + 3 + dy,
                r: left + 57 + dx,
                b: top + 33 + dy,
            },
            Some(color),
        );
        target.paint(
            signs2.as_ref(),
            src3,
            super::LRect {
                l: left + 3 + dx,
                t: top + 35 + dy,
                r: left + 58 + dx,
                b: top + 59 + dy,
            },
            Some(color),
        );
    };
    let blue = ColorRGB::new(0, 0, 255);
    let green = ColorRGB::new(0, 255, 0);
    for (dx, dy, color) in [
        (-4, -4, blue),
        (-3, -3, blue),
        (3, 3, ColorRGB::RED),
        (4, 4, ColorRGB::RED),
        (-2, -2, green),
        (-1, -1, green),
        (0, 0, green),
        (1, 1, green),
        (2, 2, green),
        (2, 2, green),
    ] {
        pass(dx, dy, color);
    }
    let final_color = if is_b {
        ColorRGB::new(0, 255, 255)
    } else {
        ColorRGB::new(255, 0, 255)
    };
    pass(0, 0, final_color);
    let gradient_dp = layer as i32 * 10;
    let dest = super::LRect {
        l: left,
        t: top,
        r: left + 60,
        b: top + 60,
    };
    if is_b {
        paint_gradient_neighbors(gradient_b, gradient_dp, dest, big_sign_gradient);
    } else {
        paint_gradient_neighbors(gradient_a, gradient_dp, dest, big_sign_gradient);
    }
}

pub(super) fn paint_gradient_neighbors(
    gradient: &mut [Image8; LAYER_COUNT],
    layer_index: i32,
    dest: super::LRect,
    source: &ImageRGB,
) {
    let layer = layer_index.clamp(0, LAYER_COUNT as i32 - 1) as usize;
    gradient[layer].paint_gradient(dest, source);
    if layer + 1 < LAYER_COUNT {
        gradient[layer + 1].paint_gradient(dest, source);
    }
}

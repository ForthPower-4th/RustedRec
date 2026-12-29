//! Ceramic material render types.

use crate::database::effects_database::EffectLayerMode;
use crate::image_util::{ColorRGB, LRect};
use crate::level::{CustomValue, GeoType, Level};
use crate::render::rng::Rng;
use crate::render::seed;
use crate::geometry;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, Vec2};
use crate::render::do_render::AssetStore;
use super::DrawItem;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CeramicVariant {
    Default,
    ColorA,
    ColorB,
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

fn open(
    level: &Level,
    layer: usize,
    x: i32,
    y: i32,
    material_fixes: bool,
) -> bool {
    let geo = level.cell_geo(IVec2::new(x, y), layer);
    geo != GeoType::Solid
        && (!material_fixes
            || !matches!(
                geo,
                GeoType::SlopeRightUp
                    | GeoType::SlopeLeftUp
                    | GeoType::SlopeRightDown
                    | GeoType::SlopeLeftDown
                    | GeoType::Platform
            ))
}

fn layer_range(effect: &crate::level::Effect) -> (usize, usize) {
    // C# reads the `Layers` option from `options[3]`. The Rust effect parser
    // extracts `Layers` into `Effect.layer` (not into `custom_values`), so the
    // 1-based layer range must be derived from that typed field.
    let mode = effect
        .layer
        .unwrap_or(EffectLayerMode::All);
    let indices = mode.layer_indices();
    (indices[0] + 1, indices[indices.len() - 1] + 1)
}

fn ceramic_effects(level: &Level, layer: usize, ax: usize, ay: usize) -> (f32, bool) {
    let mut chaos = 0.0f32;
    let mut do_color = false;
    for effect in &level.effects {
        if !effect.init.name.eq_ignore_ascii_case("Ceramic Chaos") {
            continue;
        }
        let (dmin, dmax) = layer_range(effect);
        let layer_number = layer + 1;
        if (dmin..=dmax).contains(&layer_number) {
            let value = effect.matrix.get_value(ax, ay);
            if value > chaos {
                chaos = value;
            }
        }
        if matches!(effect.custom_values.first(), Some(CustomValue::Choice(1))) {
            do_color = true;
        }
    }
    (chaos * 0.01, do_color)
}

fn draw_cracks(
    frames: &mut LayerFrames,
    layer: usize,
    center: Vec2,
    platform: bool,
    side: Side,
    variant: CeramicVariant,
    do_color: bool,
    chaos: f32,
    rng: &mut Rng,
    _assets: &AssetStore,
    clr: ColorRGB,
) {
    let threshold = chaos * chaos * chaos * 100.0;
    if rng.random(120) as f32 <= threshold {
        return;
    }
    let cx = center.x as i32;
    let cy = center.y as i32;
    let (green, blue) = match (platform, side) {
        (false, Side::Left) => ((cx - 11, cy - 9, 2, 18), (cx - 11, cy - 9, 2, 1)),
        (false, Side::Right) => ((cx + 9, cy - 9, 2, 18), (cx + 9, cy - 9, 2, 1)),
        (false, Side::Top) => ((cx - 9, cy - 11, 18, 2), (cx - 9, cy - 11, 1, 2)),
        (false, Side::Bottom) => ((cx - 9, cy + 9, 18, 2), (cx - 9, cy + 9, 1, 2)),
        (true, Side::Left) => ((cx - 11, cy - 9, 2, 13), (cx - 11, cy - 9, 2, 1)),
        (true, Side::Right) => ((cx + 9, cy - 9, 2, 13), (cx + 9, cy - 9, 2, 1)),
        (true, Side::Top) => ((cx - 9, cy - 11, 18, 2), (cx - 9, cy - 11, 1, 2)),
        (true, Side::Bottom) => return,
    };
    let (main_color, small_color) = match variant {
        CeramicVariant::Default => (ColorRGB::new(0, 255, 0), ColorRGB::new(0, 0, 255)),
        CeramicVariant::ColorA => (ColorRGB::new(255, 0, 255), ColorRGB::new(255, 0, 255)),
        CeramicVariant::ColorB => (ColorRGB::new(0, 255, 255), ColorRGB::new(0, 255, 255)),
    };
    let (gx, gy, gw, gh) = green;
    let (bx, by, bw, bh) = blue;
    for q in 2..=8 {
        let target = &mut frames.layers[layer * 10 + q];
        target.fill_rect(gx, gy, gw, gh, main_color);
        target.fill_rect(bx, by, bw, bh, small_color);
        match variant {
            CeramicVariant::ColorA => {
                frames.gradient_a[layer * 10 + q].fill_rect(gx, gy, gw as usize, gh as usize, 255)
            }
            CeramicVariant::ColorB => {
                frames.gradient_b[layer * 10 + q].fill_rect(gx, gy, gw as usize, gh as usize, 255)
            }
            CeramicVariant::Default => {}
        }
    }
    if do_color && matches!(variant, CeramicVariant::Default) {
        for q in 2..=8 {
            frames.ensure_decals()[layer * 10 + q].fill_rect(gx, gy, gw, gh, clr);
        }
    }
}

fn tile_rect(pos: Vec2, platform: bool) -> LRect {
    let x = pos.x.round() as i32;
    let y = pos.y.round() as i32;
    if platform {
        LRect {
            l: x - 9,
            t: y - 9,
            r: x + 9,
            b: y + 4,
        }
    } else {
        LRect {
            l: x - 9,
            t: y - 9,
            r: x + 9,
            b: y + 9,
        }
    }
}

fn paint_tile(
    frames: &mut LayerFrames,
    layer: usize,
    pos: Vec2,
    suffix: &str,
    platform: bool,
    variant: CeramicVariant,
    do_color: bool,
    chaos: f32,
    rng: &mut Rng,
    assets : &mut AssetStore,
    clr: ColorRGB,
) {
    if chaos != 0.0 {
        let max_random = (300.0 - 298.0 * chaos * chaos * chaos).floor() as i32;
        if rng.random(max_random.max(2)) <= 1 {
            return;
        }
    }

    let mut f = if (rng.random(100) as f32) < chaos * 100.0 {
        let max_random = (1000.0 + 4000.0 * chaos) as i32;
        let mut value = (rng.random(max_random.max(1)) as f32 * chaos).trunc();
        let loops = ((1.0 - chaos) * 4.0) as i32;
        for _ in 1..=loops.max(0) {
            if value <= 0.0 {
                break;
            }
            value = rng.random(value as i32) as f32;
            if value == 1.0 {
                break;
            }
        }
        value
    } else {
        1.0
    };

    let silhouette_name = if platform {
        "ceramicTileSilhFL".to_owned()
    } else {
        format!("ceramicTileSilh{suffix}")
    };
    let base_name = if variant == CeramicVariant::Default {
        if platform {
            "ceramicTileFL".to_owned()
        } else {
            format!("ceramicTile{suffix}")
        }
    } else {
        silhouette_name.clone()
    };
    let base_image = assets.load_member(&base_name);
    let source = LRect {
        l: 0,
        t: 0,
        r: base_image.width as i32,
        b: base_image.height as i32,
    };
    let dest = tile_rect(pos, platform);
    let base_color = match variant {
        CeramicVariant::Default => None,
        CeramicVariant::ColorA => Some(ColorRGB::new(255, 0, 255)),
        CeramicVariant::ColorB => Some(ColorRGB::new(0, 255, 255)),
    };

    if f.abs() > 1.0 {
        f -= 1.0;
        if rng.random(2) == 1 {
            f = -f;
        }
        let quad = dest.rotated_quad(-90.0512 + f * 0.01);
        frames.paint_layer_quad(layer * 10, base_image.as_ref(), quad, source, base_color);
        if variant == CeramicVariant::Default && do_color {
            let silhouette = assets.load_member(&silhouette_name);
            let silhouette_source = LRect {
                l: 0,
                t: 0,
                r: silhouette.width as i32,
                b: silhouette.height as i32,
            };
            frames.paint_decal_quad(
                layer * 10,
                silhouette.as_ref(),
                quad,
                silhouette_source,
                Some(clr),
            );
        }
    } else {
        frames.paint_layer(layer * 10, base_image.as_ref(), source, dest, base_color);
        if variant == CeramicVariant::Default && do_color {
            let silhouette = assets.load_member(&silhouette_name);
            let silhouette_source = LRect {
                l: 0,
                t: 0,
                r: silhouette.width as i32,
                b: silhouette.height as i32,
            };
            frames.paint_decal(
                layer * 10,
                silhouette.as_ref(),
                silhouette_source,
                dest,
                Some(clr),
            );
        }
    }

    if variant != CeramicVariant::Default {
        let gradient_name = if platform {
            "ceramicTileSilh2FL".to_owned()
        } else {
            format!("ceramicTileSilh2{suffix}")
        };
        let gradient_image = assets.load_member(&gradient_name);
        let gradient_source = LRect {
            l: 0,
            t: 0,
            r: gradient_image.width as i32,
            b: gradient_image.height as i32,
        };
        match variant {
            CeramicVariant::ColorA => frames.paint_gradient_rect(
                true,
                layer * 10,
                gradient_image.as_ref(),
                gradient_source,
                dest,
            ),
            CeramicVariant::ColorB => frames.paint_gradient_rect(
                false,
                layer * 10,
                gradient_image.as_ref(),
                gradient_source,
                dest,
            ),
            CeramicVariant::Default => {}
        }
    }
}

pub(super) fn draw(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    item: DrawItem,
    material_fixes: bool,
    variant: CeramicVariant,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    let mut scope = rng.scoped(seed::for_cell(
        level.tile_seed as u32,
        level.get_width(),
        layer,
        item.ax,
        item.ay,
    ));
    let rng = &mut *scope;
    let (chaos, effect_do_color) = ceramic_effects(level, layer, item.ax, item.ay);
    let do_color = variant == CeramicVariant::Default && effect_do_color;
    if do_color {
        frames.ensure_decals();
    }
    let geo = level.get_level_cell(layer, item.ax, item.ay).geo;
    let (suffix, platform) = match geo {
        GeoType::Solid => ("", false),
        GeoType::SlopeRightUp => ("NE", false),
        GeoType::SlopeLeftUp => ("NW", false),
        GeoType::SlopeRightDown => ("SE", false),
        GeoType::SlopeLeftDown => ("SW", false),
        GeoType::Platform => ("FL", true),
        _ => return,
    };
    let center = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
    let cx = center.x as i32;
    let cy = center.y as i32;
    let left = open(
        level,
        layer,
        item.ax as i32 - 1,
        item.ay as i32,
        material_fixes,
    );
    let right = open(
        level,
        layer,
        item.ax as i32 + 1,
        item.ay as i32,
        material_fixes,
    );
    let top = open(
        level,
        layer,
        item.ax as i32,
        item.ay as i32 - 1,
        material_fixes,
    );
    let bottom = open(
        level,
        layer,
        item.ax as i32,
        item.ay as i32 + 1,
        material_fixes,
    );
    let clr = ColorRGB::new(239, 234, 224);
    let mask_color = match variant {
        CeramicVariant::Default if !do_color => ColorRGB::RED,
        _ => ColorRGB::new(0, 255, 0),
    };
    let socket_color = match variant {
        CeramicVariant::Default if !do_color => ColorRGB::new(0, 255, 0),
        _ => ColorRGB::RED,
    };

    if platform {
        let image = assets.load_member("ceramicTileSilhCPFL");
        let dest = LRect {
            l: cx - 10 + i32::from(left),
            t: cy - 10 + i32::from(top),
            r: cx + 10 - i32::from(right),
            b: cy + (10 - i32::from(bottom)) / 2,
        };
        let source = image.rect();
        for depth in 1..=9 {
            frames
                .layer_mut(layer, depth)
                .paint(image.as_ref(), source, dest, Some(mask_color));
        }
        let image = assets.load_member("ceramicTileSocketFL");
        let source = image.rect();
        frames.paint_layer(
            layer * 10 + 1,
            image.as_ref(),
            source,
            LRect {
                l: cx - 8,
                t: cy - 8,
                r: cx + 8,
                b: cy + 4,
            },
            Some(socket_color),
        );
        if left {
            draw_cracks(
                frames,
                layer,
                center,
                true,
                Side::Left,
                variant,
                do_color,
                chaos,
                rng, assets,
                clr,
            );
        }
        if right {
            draw_cracks(
                frames,
                layer,
                center,
                true,
                Side::Right,
                variant,
                do_color,
                chaos,
                rng, assets,
                clr,
            );
        }
        if top {
            draw_cracks(
                frames,
                layer,
                center,
                true,
                Side::Top,
                variant,
                do_color,
                chaos,
                rng, assets,
                clr,
            );
        }
        let dx = rng.random(13) as f32 - 7.0;
        let dy = rng.random(13) as f32 - 7.0;
        let scale = chaos * chaos * chaos * rng.random(100) as f32 * 0.01;
        let pos = center + Vec2::new(dx, dy) * scale;
        paint_tile(frames, layer, pos, "", true, variant, do_color, chaos, rng, assets, clr);
        return;
    }

    let name = |prefix: &str| format!("{prefix}{suffix}");
    if suffix.is_empty() {
        let dest = LRect {
            l: cx - 10 + i32::from(left),
            t: cy - 10 + i32::from(top),
            r: cx + 10 - i32::from(right),
            b: cy + 10 - i32::from(bottom),
        };
        for depth in 1..=9 {
            frames.layer_mut(layer, depth).fill_rect(
                dest.l,
                dest.t,
                (dest.r - dest.l) as usize,
                (dest.b - dest.t) as usize,
                mask_color,
            );
        }
    } else {
        let image = assets.load_member(&name("ceramicTileSilhCP"));
        let dest = LRect {
            l: cx - 10 + i32::from(left),
            t: cy - 10 + i32::from(top),
            r: cx + 10 - i32::from(right),
            b: cy + 10 - i32::from(bottom),
        };
        let source = image.rect();
        for depth in 1..=9 {
            frames
                .layer_mut(layer, depth)
                .paint(image.as_ref(), source, dest, Some(mask_color));
        }
    }

    let socket = assets.load_member(&name("ceramicTileSocket"));
    let source = LRect {
        l: 0,
        t: 0,
        r: socket.width as i32,
        b: socket.height as i32,
    };
    frames.paint_layer(
        layer * 10 + 1,
        socket.as_ref(),
        source,
        LRect {
            l: cx - 8,
            t: cy - 8,
            r: cx + 8,
            b: cy + 8,
        },
        Some(socket_color),
    );

    let h = geo as i32;
    if left && matches!(h, 1 | 2 | 4) {
        draw_cracks(
            frames,
            layer,
            center,
            false,
            Side::Left,
            variant,
            do_color,
            chaos,
            rng, assets,
            clr,
        );
    }
    if right && matches!(h, 1 | 3 | 5) {
        draw_cracks(
            frames,
            layer,
            center,
            false,
            Side::Right,
            variant,
            do_color,
            chaos,
            rng, assets,
            clr,
        );
    }
    if top && matches!(h, 1 | 4 | 5) {
        draw_cracks(
            frames,
            layer,
            center,
            false,
            Side::Top,
            variant,
            do_color,
            chaos,
            rng, assets,
            clr,
        );
    }
    if bottom && matches!(h, 1 | 2 | 3) {
        draw_cracks(
            frames,
            layer,
            center,
            false,
            Side::Bottom,
            variant,
            do_color,
            chaos,
            rng, assets,
            clr,
        );
    }

    let dx = rng.random(13) as f32 - 7.0;
    let dy = rng.random(13) as f32 - 7.0;
    let scale = chaos * chaos * chaos * rng.random(100) as f32 * 0.01;
    let pos = center + Vec2::new(dx, dy) * scale;
    paint_tile(
        frames, layer, pos, suffix, false, variant, do_color, chaos, rng, assets, clr
    );
}

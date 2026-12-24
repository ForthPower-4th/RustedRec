use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::geometry::Vec2;
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::for_each_standard_erosion_point;

pub(in crate::render::stages::effect_stage) fn render_sand(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let plant_color = match params {
        EffectParams::EffectColor(color) => color,
        _ => PlantColor::Dead,
    };
    let cgrad = match plant_color {
        PlantColor::Color1 => 1u8,
        PlantColor::Color2 => 2u8,
        PlantColor::Dead => 0u8,
    };
    let red = ColorRGB::new(255, 0, 0);
    let green = ColorRGB::new(0, 255, 0);
    let blue = ColorRGB::new(0, 0, 255);
    let dark_red = ColorRGB::new(150, 0, 0);
    let dark_green = ColorRGB::new(0, 150, 0);
    let dark_blue = ColorRGB::new(0, 0, 150);

    for_each_effect_tile(context, |context, world_tile, strength| {
        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, _effect, lr, mut point, dmin, dmax| {
                if (lr as i32) < dmin || (lr as i32) > dmax {
                    return Ok(());
                }
                let cl = frames.layers[lr].pixel(point);
                if cl == ColorRGB::WHITE {
                    return Ok(());
                }
                let nw_lr = if rng.random(6) > 1 {
                    (lr as i32).clamp(dmin, dmax) as usize
                } else {
                    (lr as i32 + 1).clamp(dmin, dmax) as usize
                };
                let redc = cgrad == 0 && cl == red;
                let greenc = cgrad == 0 && cl == green;
                let bluec = cgrad == 0 && cl == blue;

                for _ in 0..6 {
                    point += Vec2::new((rng.random(5) - 3) as f32, (rng.random(5) - 3) as f32);
                    // C# saves this into `ofst` but never uses it.
                    let _ = rng.random(2);
                    let rect = LRect::from_point_offset(point, 0, 0, 1, 1);
                    if cgrad == 0 {
                        let colors: &[ColorRGB] = if redc {
                            &[green, blue, dark_green, dark_blue]
                        } else if greenc {
                            &[red, blue, dark_red, dark_blue]
                        } else if bluec {
                            &[red, green, dark_red, dark_green]
                        } else {
                            &[red, green, blue, dark_red, dark_green, dark_blue]
                        };
                        let index = (rng.random(colors.len() as i32) - 1) as usize;
                        frames.layers[nw_lr].fill_lrect(rect, colors[index]);
                    } else if cgrad == 1 {
                        let colors = [ColorRGB::new(255, 0, 255), ColorRGB::new(150, 0, 150)];
                        let index = (rng.random(2) - 1) as usize;
                        frames.layers[nw_lr].fill_lrect(rect, colors[index]);
                        frames.gradient_a[nw_lr].fill_lrect(rect, 0);
                    } else {
                        let colors = [ColorRGB::new(0, 255, 255), ColorRGB::new(0, 150, 150)];
                        let index = (rng.random(2) - 1) as usize;
                        frames.layers[nw_lr].fill_lrect(rect, colors[index]);
                        frames.gradient_b[nw_lr].fill_lrect(rect, 0);
                    }
                }
                Ok(())
            },
        )
    })
}

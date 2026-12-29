//! Port of Drizzle's `newMakeLevel` level-text output.

use std::f64::consts::PI;

use crate::level::{GeoType, Level, LevelObject};

struct PlayCell {
    geo: i32,
    objects: Vec<u32>,
    wall_behind: bool,
}

fn has_flag(bits: usize, flag: u32) -> bool {
    flag >= 1 && bits & (1usize << (flag - 1)) != 0
}

fn fg_geometry(level: &Level, x: i32, y: i32) -> i32 {
    if x < 0
        || y < 0
        || x >= level.get_width() as i32
        || y >= level.get_height() as i32
    {
        return 1;
    }
    level.get_level_cell(0, x as usize, y as usize).geo as i32
}

fn play_cell(level: &Level, x: usize, y: usize) -> PlayCell {
    let foreground = level.get_level_cell(0, x, y);
    let background = level.get_level_cell(1, x, y);
    let bits = foreground.level_object.bits();

    let mut objects: Vec<u32> = (1..=32)
        .filter(|flag| has_flag(bits, *flag))
        .collect();

    let mut geo = foreground.geo as i32;
    if foreground.geo == GeoType::Glass {
        // `changeToPlayMatrix` converts glass to solid and adds object 8.
        geo = 1;
    }

    let needs_shortcut = (has_flag(bits, 6)
        || has_flag(bits, 7)
        || has_flag(bits, 19)
        || has_flag(bits, 21))
        && !has_flag(bits, 5);
    if needs_shortcut {
        objects.push(5);
    }

    if has_flag(bits, 11) {
        geo = 0;
        if y > 0 {
            let left = level.get_level_cell(0, x, y - 1);
            let up = (x > 0).then(|| level.get_level_cell(0, x - 1, y));
            let down =
                (x + 1 < level.get_width()).then(|| level.get_level_cell(0, x + 1, y));
            let up_is_solid = up.is_some_and(|cell| {
                cell.geo == GeoType::Solid && !cell.has(LevelObject::CRACK)
            });
            let down_is_solid = down.is_some_and(|cell| {
                cell.geo == GeoType::Solid && !cell.has(LevelObject::CRACK)
            });
            if left.geo == GeoType::Air && up_is_solid && down_is_solid {
                geo = 6;
            }
        }
    }

    let wall_behind = matches!(background.geo, GeoType::Solid | GeoType::Glass)
        && !background.has(LevelObject::CRACK);

    PlayCell {
        geo,
        objects,
        wall_behind,
    }
}

fn map_token(level: &Level, x: usize, y: usize, cell: &PlayCell) -> String {
    let mut token = String::new();
    token.push_str(match cell.geo {
        1 => "1",
        2..=5 => "2",
        6 => "3",
        7 => "4,3",
        _ => "0",
    });

    for &flag in &cell.objects {
        match flag {
            2 if cell.geo != 1 => token.push_str(",1"),
            1 if cell.geo != 1 => token.push_str(",2"),
            5 => token.push_str(",3"),
            6 => token.push_str(",4"),
            7 => token.push_str(",5"),
            19 => token.push_str(",9"),
            21 => token.push_str(",12"),
            3 => {
                if fg_geometry(level, x as i32, y as i32) == 0
                    && fg_geometry(level, x as i32, y as i32 + 1) == 1
                {
                    token.push_str(",7");
                }
            }
            18 => token.push_str(",8"),
            13 => token.push_str(",10"),
            20 => token.push_str(",11"),
            _ => {}
        }
    }

    if cell.geo != 1 && cell.wall_behind {
        token.push_str(",6");
    }
    token.push('|');
    token
}

fn lingo_number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.4}")
    }
}

fn lingo_decimal(value: f64) -> String {
    format!("{value:.4}")
}

/// Build the Drizzle text representation produced by `newMakeLevel`.
pub(crate) fn build_level_text_into(level: &Level, level_name: &str) -> String{

    let width = level.get_width();
    let height = level.get_height();
    let play_x0 = level.buffer_tiles_left;
    let play_y0 = level.buffer_tiles_top;
    let play_x1 = width.saturating_sub(level.buffer_tiles_right);
    let play_y1 = height.saturating_sub(level.buffer_tiles_bottom);
    let play_width = play_x1.saturating_sub(play_x0);
    let play_height = play_y1.saturating_sub(play_y0);
    let mut result = String::new();
    result.push_str(level_name);
    result.push_str("\r\n");
    result.push_str(&format!("{play_width}*{play_height}"));
    if let Some(water) = &level.has_water {
        result.push_str(&format!(
            "|{}|{}",
            water.water_level,
            usize::from(water.is_water_in_front)
        ));
    }
    result.push_str("\r\n");

    // Lingo/LingoNumber arithmetic is double precision. Computing this in
    // f64 also preserves the sign of tiny values around 90-degree multiples.
    let light_deg = level.light_angle.to_degrees() as f64;
    let light_fac = level.light_distance as f64;
    let light_rad = -2.0 * PI * ((light_deg + 90.0) / 360.0);
    let light_x = -light_rad.cos() * light_fac;
    let light_y = light_rad.sin() * light_fac;
    result.push_str(&format!(
        "{}*{}|0|0\r\n",
        lingo_decimal(light_x),
        lingo_decimal(light_y)
    ));

    let cameras = level.get_cameras();
    for (index, camera) in cameras.iter().enumerate() {
        if index > 0 {
            result.push('|');
        }
        let x = (camera.position.x * 20.0).round() as i64
            - (level.buffer_tiles_left as i64) * 20;
        let y = (camera.position.y * 20.0).round() as i64
            - (level.buffer_tiles_top as i64) * 20;
        result.push_str(&format!("{x},{y}"));
    }
    result.push_str("\r\n");

    result.push_str(if level.default_medium {
        "Border: Solid"
    } else {
        "Border: Passable"
    });
    result.push_str("\r\n");

    for x in play_x0..play_x1 {
        for y in play_y0..play_y1 {
            let cell = level.get_level_cell(0, x, y);
            let bits = cell.level_object.bits();
            if has_flag(bits, 9) {
                result.push_str(&format!(
                    "0,{},{}|",
                    x - play_x0 + 1,
                    y - play_y0 + 1
                ));
            }
            if has_flag(bits, 10) {
                result.push_str(&format!(
                    "1,{},{}|",
                    x - play_x0 + 1,
                    y - play_y0 + 1
                ));
            }
        }
    }
    result.push_str("\r\n\r\n\r\n\r\n");
    result.push_str("0\r\n\r\n");

    for x in play_x0..play_x1 {
        for y in play_y0..play_y1 {
            let cell = play_cell(level, x, y);
            result.push_str(&map_token(level, x, y, &cell));
        }
    }
    result.push_str("\r\n");

    result.push_str("camera angles:");
    for (index, camera) in cameras.iter().enumerate() {
        if index > 0 {
            result.push('|');
        }
        for corner in 0..4 {
            if corner > 0 {
                result.push(';');
            }
            result.push_str(&lingo_number(camera.corner_angles_degrees[corner]));
            result.push(',');
            result.push_str(&lingo_number(camera.corner_offset_exact[corner]));
        }
    }
    result.push_str("\r\n");
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lingo_number_formatting_matches_f4_rules() {
        assert_eq!(lingo_number(18.0), "18");
        assert_eq!(lingo_number(-26.000002), "-26.0000");
        assert_eq!(lingo_number(0.25), "0.2500");
        assert_eq!(lingo_decimal(6.560590), "6.5606");
    }
}

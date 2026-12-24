use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::sync::LazyLock;

use anyhow::{Context, Result};
use log::warn;

use crate::database::get_data_path;

/// Values currently present in `editorConfig.txt`.
///
/// Boolean options are stored as [`DrizzleConfigValue::Bool`]. The two exit
/// button options are string-valued, but the editor only understands DROUGHT,
/// DRY and VANILLA, so they use a small sub-enum instead of a raw String.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrizzleConfigValue {
    Bool(bool),
    ExitButton(ExitButtonMode),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum ExitButtonMode {
    Drought,
    Dry,
    #[default]
    Vanilla,
}

#[derive(Debug, Default, Clone)]
pub(crate) struct DrizzleConfig {
    pub(crate) voxel_struct_random_displace_for_tiles_as_props: bool,
    pub(crate) sky_roots_fix: bool,
    values: HashMap<String, DrizzleConfigValue>,
}

impl DrizzleConfig {
    fn from_text(text: &str) -> Self {
        let mut values = HashMap::new();
        for line in text.lines() {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            values.insert(
                key.trim().to_ascii_lowercase(),
                DrizzleConfigValue::parse(value.trim()),
            );
        }

        let mut configs = Self {
            values,
            voxel_struct_random_displace_for_tiles_as_props: false,
            sky_roots_fix: false,
        };
        configs.voxel_struct_random_displace_for_tiles_as_props = configs.bool_value(
            "voxelStructRandomDisplace for tiles as props",
        ).unwrap_or(false);
        configs.sky_roots_fix = configs.bool_value("Sky roots fix").unwrap_or(false);
        configs
    }

    pub(crate) fn load_from_data_path() -> Result<Self> {
        let path = get_data_path().join("editorConfig.txt");
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                warn!(
                    "{} not found; using default Drizzle configuration",
                    path.display()
                );
                return Ok(Self::default());
            }
            Err(err) => {
                return Err(err).with_context(|| format!("failed to open {}", path.display()));
            }
        };

        let text = BufReader::new(file)
            .lines()
            .collect::<std::io::Result<Vec<_>>>()
            .with_context(|| format!("failed to read {}", path.display()))?
            .join("\n");
        Ok(Self::from_text(&text))
    }

    /// Unknown keys return `None`; known keys that are not boolean values
    /// behave like C#'s `getboolconfig` and return `Some(false)`.
    pub(crate) fn bool_value(&self, key: &str) -> Option<bool> {
        self.values
            .get(&key.to_ascii_lowercase())
            .map(|value| match value {
                DrizzleConfigValue::Bool(value) => *value,
                DrizzleConfigValue::ExitButton(_) => false,
            })
    }
}

impl DrizzleConfigValue {
    fn parse(value: &str) -> Self {
        if value.eq_ignore_ascii_case("TRUE") {
            Self::Bool(true)
        } else if value.eq_ignore_ascii_case("FALSE") {
            Self::Bool(false)
        } else if value.eq_ignore_ascii_case("DROUGHT") {
            Self::ExitButton(ExitButtonMode::Drought)
        } else if value.eq_ignore_ascii_case("DRY") {
            Self::ExitButton(ExitButtonMode::Dry)
        } else {
            // VANILLA, and any unrecognized string, is the C# default.
            Self::ExitButton(ExitButtonMode::Vanilla)
        }
    }
}

pub(crate) static DRIZZLE_CONFIG: LazyLock<DrizzleConfig> = LazyLock::new(|| {
    DrizzleConfig::load_from_data_path().unwrap_or_else(|err| {
        warn!("failed to load Drizzle configuration: {err:#}");
        DrizzleConfig::default()
    })
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bool_and_exit_button_values() {
        let config = DrizzleConfig::from_text(
            "Grime : TRUE\n\
             Sky roots fix : TRUE\n\
             voxelStructRandomDisplace for tiles as props : FALSE\n\
             Exit button : DROUGHT\n\
             Exit render button : DRY\n\
             Unknown string : something else\n",
        );

        assert_eq!(config.bool_value("Grime"), Some(true));
        assert_eq!(config.bool_value("Sky roots fix"), Some(true));
        assert_eq!(
            config.bool_value("voxelStructRandomDisplace for tiles as props"),
            Some(false)
        );
        assert_eq!(config.bool_value("Exit button"), Some(false));
        assert_eq!(config.bool_value("missing"), None);
        assert_eq!(
            config.values.get("exit button"),
            Some(&DrizzleConfigValue::ExitButton(ExitButtonMode::Drought))
        );
        assert_eq!(
            config.values.get("exit render button"),
            Some(&DrizzleConfigValue::ExitButton(ExitButtonMode::Dry))
        );
        assert_eq!(
            config.values.get("unknown string"),
            Some(&DrizzleConfigValue::ExitButton(ExitButtonMode::Vanilla))
        );
        assert!(config.sky_roots_fix);
        assert!(!config.voxel_struct_random_displace_for_tiles_as_props);
    }

    #[test]
    fn later_values_override_earlier_ones() {
        let config = DrizzleConfig::from_text("Grime : TRUE\nGrime : FALSE\n");
        assert_eq!(config.bool_value("Grime"), Some(false));
    }
}

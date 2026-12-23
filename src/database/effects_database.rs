use std::borrow::Cow;
use std::collections::HashMap;

use anyhow::{Context, Result, anyhow, bail};
use log::{info, warn};
use serde::Deserialize;

use crate::database::get_data_path;
use crate::image_util::ColorRGB;
use crate::lingo::{LingoNode, parse_lingo};
use crate::util::DictExt;

// Built-in effects are compiled into Rained as the `Rained.embed.effects`
// resource, so they stay in the crate instead of the mutable `data` directory.
const BUILTIN_EFFECTS_JSON: &str = include_str!("effects.json");

#[derive(Clone, Debug, Default)]
pub enum EffectKind {
    #[default]
    Nn,
    // "nn" is Joar's shorthand for "none".
    StandardErosion {
        repeats: u32,
        affect_open_areas: f32,
    },
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EffectLayerMode {
    All = 0,
    First,
    Second,
    Third,
    FirstAndSecond,
    SecondAndThird,
}

impl EffectLayerMode {
    pub const ALL: &'static [Self] = &[
        Self::All,
        Self::First,
        Self::Second,
        Self::Third,
        Self::FirstAndSecond,
        Self::SecondAndThird,
    ];

    pub fn from_index(index: usize) -> Option<Self> {
        Some(match index {
            0 => Self::All,
            1 => Self::First,
            2 => Self::Second,
            3 => Self::Third,
            4 => Self::FirstAndSecond,
            5 => Self::SecondAndThird,
            _ => return None,
        })
    }

    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "All" => Self::All,
            "1" => Self::First,
            "2" => Self::Second,
            "3" => Self::Third,
            "1:st and 2:nd" => Self::FirstAndSecond,
            "2:nd and 3:rd" => Self::SecondAndThird,
            _ => return None,
        })
    }

    pub fn layer_indices(self) -> &'static [usize] {
        match self {
            Self::All => &[0, 1, 2],
            Self::First => &[0],
            Self::Second => &[1],
            Self::Third => &[2],
            Self::FirstAndSecond => &[0, 1],
            Self::SecondAndThird => &[1, 2],
        }
    }

    pub fn depth_range(self) -> (i32, i32) {
        match self {
            Self::All => (0, 29),
            Self::First => (0, 9),
            Self::Second => (10, 19),
            Self::Third => (20, 29),
            Self::FirstAndSecond => (0, 19),
            Self::SecondAndThird => (10, 29),
        }
    }
}

pub(crate) enum CustomEffectConfig {
    CustomEffectString {
        name: String,
        options: Vec<String>,
        default: String,
    },
    CustomEffectInteger {
        name: String,
        min_inclusive: i32,
        max_inclusive: i32,
    },
}

impl CustomEffectConfig {
    pub fn new_integer(name: String, min_inclusive: i32, max_inclusive: i32) -> Self {
        assert!(min_inclusive <= max_inclusive);
        CustomEffectConfig::CustomEffectInteger {
            name,
            min_inclusive,
            max_inclusive,
        }
    }

    pub fn new_string(name: String, default: String, options: Vec<String>) -> Self {
        assert!(options.contains(&default));
        CustomEffectConfig::CustomEffectString {
            name,
            default,
            options,
        }
    }

    pub fn get_name(&self) -> &str {
        match self {
            CustomEffectConfig::CustomEffectString { name, .. }
            | CustomEffectConfig::CustomEffectInteger { name, .. } => name,
        }
    }
}

pub(crate) struct LayerSettings {
    pub default: EffectLayerMode,
    pub available: Cow<'static, [EffectLayerMode]>,
}

impl LayerSettings {
    fn all(default: EffectLayerMode) -> Self {
        Self {
            default,
            available: Cow::Borrowed(EffectLayerMode::ALL),
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub(crate) enum PlantColor {
    Color1,
    #[default]
    Color2,
    Dead,
}

impl PlantColor {
    pub fn from_index(index: usize) -> Option<Self> {
        Some(match index {
            0 => Self::Color1,
            1 => Self::Color2,
            2 => Self::Dead,
            _ => return None,
        })
    }

    pub fn rgb(self) -> ColorRGB {
        match self {
            Self::Color1 => ColorRGB::new(255, 0, 255),
            Self::Color2 => ColorRGB::new(0, 255, 255),
            Self::Dead => ColorRGB::new(0, 255, 0),
        }
    }

    /// 0 = gradient A, 1 = gradient B, 2 = no gradient ("C").
    pub fn gradient_layer(self) -> usize {
        match self {
            Self::Color1 => 0,
            Self::Color2 => 1,
            Self::Dead => 2,
        }
    }
}

#[derive(Default)]
pub(crate) struct EffectInit {
    pub name: String,
    pub kind: EffectKind,

    pub cross_screen: bool,
    pub binary: bool, // if the brush should only place 0s or 100s
    pub single: bool, // if the brush size is fixed to 1 pixel
    // Properties that only standard erosion effects use.
    pub fill_with: f32,
    pub deprecated: bool,

    // `None`: `useLayers` is false, layer configuration is unsupported.
    pub layer_settings: Option<LayerSettings>,
    pub support_3d: bool,
    // `None`: `usePlantColors` is false, plant colors are unsupported.
    pub default_plant_color: Option<PlantColor>,
    // `None`: `useDecalAffect` is false, decal affect is unsupported.
    pub decal_affect_default: Option<bool>,
    pub supports_in_bounds: bool,

    pub custom_configs: Vec<CustomEffectConfig>,
}

pub(crate) struct EffectsDatabase {
    // Append-only arena; the dictionary stores indices into it.
    effects: Vec<EffectInit>,
    dictionary: HashMap<String, usize>,
}

impl EffectsDatabase {
    /// Builds the effects database from the embedded catalog and the user
    /// file `data/Effects/Init.txt`. This is the only entry point of the
    /// effects loading pipeline.
    pub fn init_effects() -> Result<Self> {
        let database = Self::new()
            .init_builtin_effects()?
            .init_deprecated_effects()
            .init_custom_effects()?;

        info!(
            "Loaded effects database: {} effects",
            database.dictionary.len()
        );
        Ok(database)
    }

    pub fn get_effect_with_name(&self, name: &str) -> Option<&EffectInit> {
        let &index = self.dictionary.get(name)?;
        self.effects.get(index)
    }

    fn new() -> Self {
        Self {
            effects: Vec::new(),
            dictionary: HashMap::new(),
        }
    }

    fn init_builtin_effects(mut self) -> Result<Self> {
        let json_groups: Vec<JsonEffectGroup> = serde_json::from_str(BUILTIN_EFFECTS_JSON)
            .context("internal effects JSON is invalid")?;

        for group in json_groups {
            for effect in group.effects {
                self.add_effect(EffectInit::from_internal_json(effect)?);
            }
        }

        Ok(self)
    }

    fn init_deprecated_effects(mut self) -> Self {
        self.add_effect(EffectInit {
            name: "Slag".to_owned(),
            deprecated: true,
            layer_settings: Some(LayerSettings::all(EffectLayerMode::All)),
            ..Default::default()
        });
        self.add_effect(EffectInit {
            name: "Corruption No Eye".to_owned(),
            deprecated: true,
            layer_settings: Some(LayerSettings::all(EffectLayerMode::All)),
            ..Default::default()
        });
        self.add_effect(EffectInit {
            name: "Restore As Pipes".to_owned(),
            deprecated: true,
            binary: true,
            single: true,
            layer_settings: Some(LayerSettings::all(EffectLayerMode::All)),
            ..Default::default()
        });
        self.add_effect(EffectInit {
            name: "Scales".to_owned(),
            kind: EffectKind::StandardErosion {
                repeats: 200,
                affect_open_areas: 0.05,
            },
            deprecated: true,
            layer_settings: Some(LayerSettings::all(EffectLayerMode::All)),
            ..Default::default()
        });

        self
    }

    fn init_custom_effects(self) -> Result<Self> {
        let init_path = get_data_path().join("Effects").join("Init.txt");
        if !init_path.exists() {
            info!("Effects/Init.txt not found");
            return Ok(self);
        }

        let text = std::fs::read_to_string(&init_path)
            .with_context(|| format!("failed to read {}", init_path.display()))?;
        Ok(self.init_custom_effects_text(&text))
    }

    fn init_custom_effects_text(mut self, text: &str) -> Self {
        let mut has_category = false;

        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }

            if line.starts_with('-') {
                has_category = true;
                continue;
            }

            if !has_category {
                warn!(
                    "Could not add effect at line {}: the first category header is missing",
                    index + 1
                );
                continue;
            }

            match EffectInit::from_custom_line(line) {
                Ok(init) => self.add_effect(init),
                Err(err) => warn!("Could not add effect at line {}: {err:#}", index + 1),
            }
        }

        self
    }

    fn add_effect(&mut self, init: EffectInit) {
        let index = self.effects.len();

        // The name is stored both in the arena entry and as the dictionary key;
        // this is the only string clone needed by the pipeline.
        if self.dictionary.insert(init.name.clone(), index).is_some() {
            warn!(
                "Duplicate effect `{}` overrides the previous one",
                init.name
            );
        }

        self.effects.push(init);
    }
}
// these 2 struct are used for read in effect.json to initialize effect database
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonEffectGroup {
    effects: Vec<JsonEffect>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonEffect {
    name: String,
    #[serde(rename = "type")]
    type_name: String,
    #[serde(default)]
    cross_screen: bool,
    #[serde(default)]
    binary: bool,
    #[serde(default)]
    single: bool,
    repeats: Option<u32>,
    affect_open_areas: Option<f32>,
    #[serde(default)]
    fill_with: f32,
    #[serde(default)]
    properties: Vec<serde_json::Value>,
}

/// One option entry from the built-in effects JSON.
///
/// The raw shape is `[name, options, default]`: `options` lists the selectable
/// values for choice options and is empty for integer options.
struct InternalProperty {
    name: String,
    options: Vec<String>,
    /// Raw default value; string for choice options, number for integer options.
    default: serde_json::Value,
}

impl InternalProperty {
    /// Splits the raw `[name, options, default]` JSON triple into named parts.
    fn from_json(property: serde_json::Value) -> Result<Self> {
        let serde_json::Value::Array(property) = property else {
            bail!("Property field is not an array");
        };
        let [name, options_node, default] =
            property.try_into().map_err(|v: Vec<serde_json::Value>| {
                anyhow!(
                    "an option must be a 3-element list, got {} elements",
                    v.len()
                )
            })?;

        let name = name
            .as_str()
            .map(str::to_owned)
            .context("option name must be a string")?;
        let options = options_node
            .as_array()
            .context("option values must be a list")?
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .map(str::to_owned)
                    .context("option value must be a string")
            })
            .collect::<Result<Vec<_>>>()?;

        Ok(Self {
            name,
            options,
            default,
        })
    }
}

impl EffectInit {
    fn new(name: String, kind: EffectKind) -> Self {
        Self {
            name,
            kind,
            ..Default::default()
        }
    }

    fn from_internal_json(effect: JsonEffect) -> Result<Self> {
        let kind = match effect.type_name.as_str() {
            "nn" => EffectKind::Nn,
            "standardErosion" => EffectKind::StandardErosion {
                repeats: effect
                    .repeats
                    .context("internal effects JSON: standardErosion is missing `repeats`")?,
                affect_open_areas: effect.affect_open_areas.context(
                    "internal effects JSON: standardErosion is missing `affectOpenAreas`",
                )?,
            },
            other => bail!("internal effects JSON: unknown effect type `{other}`"),
        };

        effect.properties.into_iter().try_fold(
            Self {
                name: effect.name,
                kind,
                cross_screen: effect.cross_screen,
                binary: effect.binary,
                single: effect.single,
                fill_with: effect.fill_with,
                ..Default::default()
            },
            Self::with_internal_property,
        )
    }

    fn with_internal_property(self, property: serde_json::Value) -> Result<Self> {
        let property = InternalProperty::from_json(property).context(format!(
            "internal effects JSON: invalid option of `{}`",
            self.name
        ))?;

        let default_str = property.default.as_str();

        if property.name == "Layers" && matches!(property.options.as_slice(), [_, ..]) {
            let available = property
                .options
                .iter()
                .map(|option| {
                    EffectLayerMode::from_name(option)
                        .with_context(|| format!("invalid layer `{option}`"))
                })
                .collect::<Result<Vec<_>>>()?;
            let default_index = property
                .options
                .iter()
                .position(|option| Some(option.as_str()) == default_str)
                .context("the default layer is not one of the available layers")?;
            let default = available[default_index];

            return Ok(Self {
                layer_settings: Some(LayerSettings {
                    default,
                    available: Cow::Owned(available),
                }),
                ..self
            });
        }

        if property.name == "3D"
            && matches!(property.options.as_slice(), [off, on] if off == "Off" && on == "On")
            && default_str == Some("Off")
        {
            return Ok(Self {
                support_3d: true,
                ..self
            });
        }

        if property.name == "Affect Gradients and Decals"
            && matches!(property.options.as_slice(), [yes, no] if yes == "Yes" && no == "No")
        {
            return Ok(Self {
                decal_affect_default: Some(default_str == Some("Yes")),
                ..self
            });
        }

        if property.name == "Color"
            && matches!(
                property.options.as_slice(),
                [color1, color2, dead]
                    if color1 == "Color1" && color2 == "Color2" && dead == "Dead"
            )
        {
            let color = match default_str {
                Some("Color1") => PlantColor::Color1,
                Some("Color2") => PlantColor::Color2,
                Some("Dead") => PlantColor::Dead,
                _ => bail!("invalid default plant color `{default_str:?}`"),
            };
            return Ok(Self {
                default_plant_color: Some(color),
                ..self
            });
        }

        if property.name == "Require In-Bounds" && matches!(property.options.as_slice(), [_, _]) {
            return Ok(Self {
                supports_in_bounds: true,
                ..self
            });
        }

        if let Some(default) = default_str {
            let config =
                CustomEffectConfig::new_string(property.name, default.to_owned(), property.options);
            let custom_configs = self
                .custom_configs
                .into_iter()
                .chain(std::iter::once(config))
                .collect();
            return Ok(Self {
                custom_configs,
                ..self
            });
        }

        if property.name == "Leaf Density" && self.name == "Ivy" {
            let config = CustomEffectConfig::new_integer(property.name, 1, 100);
            let custom_configs = self
                .custom_configs
                .into_iter()
                .chain(std::iter::once(config))
                .collect();
            return Ok(Self {
                custom_configs,
                ..self
            });
        }

        bail!("unimplemented option `{}`", property.name)
    }

    fn from_custom_line(line: &str) -> Result<Self> {
        let mut attrs: Vec<(String, LingoNode)> = parse_lingo(line)?
            .try_into()
            .context("effect line is not a property list")?;

        let name: String = attrs.take("nm").context("missing `#nm`")?.try_into()?;
        let type_name: String = attrs.take("tp").context("missing `#tp`")?.try_into()?;
        let type_name = type_name.to_ascii_lowercase();

        let pick_color = match attrs.take("pickColor") {
            Some(node) => i32::try_from(node)?,
            None => 0,
        };
        let can_3d = match attrs.take("can3D") {
            Some(node) => i32::try_from(node)?,
            None => 0,
        };

        let individual = type_name == "individual";
        let wall = type_name == "wall";
        let is_plant_type = matches!(type_name.as_str(), "grower" | "hanger" | "clinger");

        if !matches!(
            type_name.as_str(),
            "standardplant"
                | "grower"
                | "hanger"
                | "clinger"
                | "standardclinger"
                | "individual"
                | "individualhanger"
                | "individualclinger"
                | "wall"
                | "texture"
        ) {
            warn!("Effect `{name}` has an unrecognized `#tp` value `{type_name}`");
        }

        let custom_configs = if type_name == "clinger" || type_name == "standardclinger" {
            vec![CustomEffectConfig::new_string(
                "Side".to_owned(),
                "Random".to_owned(),
                vec!["Left".to_owned(), "Right".to_owned(), "Random".to_owned()],
            )]
        } else {
            Vec::new()
        };

        Ok(Self {
            default_plant_color: (pick_color == 1).then_some(PlantColor::Color2),
            layer_settings: Some(LayerSettings::all(if individual {
                EffectLayerMode::First
            } else {
                EffectLayerMode::All
            })),
            binary: individual,
            single: individual,
            cross_screen: is_plant_type,
            supports_in_bounds: is_plant_type,
            support_3d: wall && can_3d == 2,
            custom_configs,
            ..Self::new(name, EffectKind::Nn)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_effects_are_registered() {
        let database = EffectsDatabase::init_effects().unwrap();

        assert_eq!(database.dictionary.len(), 120);
        assert_eq!(database.effects.len(), 120);

        let slime = database.get_effect_with_name("Slime").unwrap();
        assert!(matches!(
            slime.kind,
            EffectKind::StandardErosion { repeats: 130, .. }
        ));

        let ivy = database.get_effect_with_name("Ivy").unwrap();
        let leaf_density = ivy
            .custom_configs
            .iter()
            .find(|config| config.get_name() == "Leaf Density")
            .unwrap();
        assert!(matches!(
            leaf_density,
            CustomEffectConfig::CustomEffectInteger {
                min_inclusive: 1,
                max_inclusive: 100,
                ..
            }
        ));

        assert!(database.get_effect_with_name("Scales").is_some());
    }
}

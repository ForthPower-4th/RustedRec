use anyhow::{anyhow, bail, Context, Result};
use num_enum::TryFromPrimitive;

use crate::database::effects_database::{CustomEffectConfig, PlantColor};
use crate::level::{CustomValue, Effect};

/// The effective custom parameters of one Effect instance.
///
/// The variants are grouped by custom-config set, not by effect name: effects
/// with the same custom options share one variant, and every effect with no
/// extra custom values uses [`EffectParams::NoCustom`].
///
/// Common options such as `Require In-Bounds` stay on [`Effect`] and are not
/// part of this custom-value enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EffectParams {
    NoCustom,
    Fatness(EffectFatness),
    Size(EffectSize),
    CeramicColor(EffectCeramicColor),
    MeatBlobs {
        blob_size: EffectBlobSize,
        grow_on_walls: bool,
        needs_attach: bool,
    },
    PatternDepth {
        layer: u8,
        mode: EffectPatternMode,
    },
    NoiseSmoothness(u8),
    DetailColorRotate {
        detail_color: PlantColor,
        rotate: bool,
    },
    StainedGlass {
        variation: u8,
        color1: PlantColor,
        color2: PlantColor,
    },
    EffectColor(PlantColor),
    FatnessEffectColor {
        fatness: EffectFatness,
        effect_color: PlantColor,
    },
    SizeEffectColor {
        size: EffectSize,
        effect_color: PlantColor,
    },
    Ivy {
        color_intensity: EffectColorIntensity,
        fruit_density: EffectFruitDensity,
        leaf_density: u8,
    },
    MushroomStubs {
        mushroom_size: EffectMushroomSize,
        mushroom_width: EffectMushroomWidth,
    },
    MosaicPlants {
        color_intensity: EffectColorIntensity,
        has_flowers: bool,
        detail_color: PlantColor,
    },
    Cobwebs {
        effect_color: PlantColor,
        color_intensity: EffectColorIntensity,
    },
    Fingers {
        finger_thickness: EffectFingerThickness,
        finger_length: EffectFingerLength,
    },
    LampColor(PlantColor),
    Frond {
        frond_size: EffectFrondSize,
        frond_color: PlantColor,
    },
    SmokeWeeds {
        head_size: EffectHeadSize,
        flowers: bool,
    },
}

// These option-value enums are only constructed by `unpack_effect_params`.
// Effect handlers receive the already-decoded enum; num_enum generates the
// index conversion, so no hand-written `from_index` methods are needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectColorIntensity {
    High,
    #[default]
    Medium,
    Low,
    None,
    Random,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectFruitDensity {
    High,
    Medium,
    Low,
    #[default]
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectFatness {
    OnePixel,
    #[default]
    TwoPixels,
    ThreePixels,
    Random,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectSize {
    #[default]
    Small,
    Fat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectCeramicColor {
    None,
    #[default]
    Colored,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectBlobSize {
    #[default]
    Big,
    Medium,
    Small,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectPatternMode {
    #[default]
    Increase,
    Decrease,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectMushroomSize {
    Small,
    #[default]
    Medium,
    Random,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectMushroomWidth {
    Small,
    #[default]
    Medium,
    Wide,
    Random,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectFingerThickness {
    Small,
    #[default]
    Medium,
    Fat,
    Random,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectFingerLength {
    Short,
    #[default]
    Medium,
    Tall,
    Random,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectFrondSize {
    None,
    Small,
    #[default]
    Large,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, TryFromPrimitive, num_enum::Default)]
#[repr(u8)]
pub(super) enum EffectHeadSize {
    Small,
    #[default]
    Large,
    Giant,
}

pub(super) fn unpack_effect_params(effect: &Effect) -> Result<EffectParams> {
    let schema: Vec<&str> = effect
        .init
        .custom_configs
        .iter()
        .map(|config| config.get_name())
        .collect();

    match schema.as_slice() {
        [] => Ok(EffectParams::NoCustom),
        ["Fatness"] => Ok(EffectParams::Fatness(decode(
            effect,
            "Fatness",
            EffectFatness::try_from(option_choice(effect, "Fatness")?),
        )?)),
        ["Size"] => Ok(EffectParams::Size(decode(
            effect,
            "Size",
            EffectSize::try_from(option_choice(effect, "Size")?),
        )?)),
        ["Ceramic Color"] => Ok(EffectParams::CeramicColor(decode(
            effect,
            "Ceramic Color",
            EffectCeramicColor::try_from(option_choice(effect, "Ceramic Color")?),
        )?)),
        ["Blob Size", "Should grow on layer behind", "Needs to be attached to walls"] => {
            Ok(EffectParams::MeatBlobs {
                blob_size: decode(
                    effect,
                    "Blob Size",
                    EffectBlobSize::try_from(option_choice(effect, "Blob Size")?),
                )?,
                grow_on_walls: option_bool(effect, "Should grow on layer behind", "Yes")?,
                needs_attach: option_bool(effect, "Needs to be attached to walls", "Yes")?,
            })
        }
        ["Layer", "Mode"] => Ok(EffectParams::PatternDepth {
            layer: option_choice(effect, "Layer")? + 1,
            mode: decode(
                effect,
                "Mode",
                EffectPatternMode::try_from(option_choice(effect, "Mode")?),
            )?,
        }),
        ["Noise Smoothness"] => Ok(EffectParams::NoiseSmoothness(
            option_choice(effect, "Noise Smoothness")? + 1,
        )),
        ["Detail Color", "Rotate"] => Ok(EffectParams::DetailColorRotate {
            detail_color: decode(
                effect,
                "Detail Color",
                PlantColor::try_from(option_choice(effect, "Detail Color")?),
            )?,
            rotate: option_bool(effect, "Rotate", "On")?,
        }),
        ["Variation", "Color 1", "Color 2"] => Ok(EffectParams::StainedGlass {
            variation: option_choice(effect, "Variation")? + 1,
            color1: decode(
                effect,
                "Color 1",
                PlantColor::try_from(option_choice(effect, "Color 1")?),
            )?,
            color2: decode(
                effect,
                "Color 2",
                PlantColor::try_from(option_choice(effect, "Color 2")?),
            )?,
        }),
        ["Effect Color"] => Ok(EffectParams::EffectColor(decode(
            effect,
            "Effect Color",
            PlantColor::try_from(option_choice(effect, "Effect Color")?),
        )?)),
        ["Fatness", "Effect Color"] => Ok(EffectParams::FatnessEffectColor {
            fatness: decode(
                effect,
                "Fatness",
                EffectFatness::try_from(option_choice(effect, "Fatness")?),
            )?,
            effect_color: decode(
                effect,
                "Effect Color",
                PlantColor::try_from(option_choice(effect, "Effect Color")?),
            )?,
        }),
        ["Size", "Effect Color"] => Ok(EffectParams::SizeEffectColor {
            size: decode(
                effect,
                "Size",
                EffectSize::try_from(option_choice(effect, "Size")?),
            )?,
            effect_color: decode(
                effect,
                "Effect Color",
                PlantColor::try_from(option_choice(effect, "Effect Color")?),
            )?,
        }),
        ["Color Intensity", "Fruit Density", "Leaf Density"] => Ok(EffectParams::Ivy {
            color_intensity: decode(
                effect,
                "Color Intensity",
                EffectColorIntensity::try_from(option_choice(effect, "Color Intensity")?),
            )?,
            fruit_density: decode(
                effect,
                "Fruit Density",
                EffectFruitDensity::try_from(option_choice(effect, "Fruit Density")?),
            )?,
            leaf_density: option_integer(effect, "Leaf Density")?,
        }),
        ["Mushroom Size", "Mushroom Width"] => Ok(EffectParams::MushroomStubs {
            mushroom_size: decode(
                effect,
                "Mushroom Size",
                EffectMushroomSize::try_from(option_choice(effect, "Mushroom Size")?),
            )?,
            mushroom_width: decode(
                effect,
                "Mushroom Width",
                EffectMushroomWidth::try_from(option_choice(effect, "Mushroom Width")?),
            )?,
        }),
        ["Color Intensity", "Flowers", "Detail Color"] => Ok(EffectParams::MosaicPlants {
            color_intensity: decode(
                effect,
                "Color Intensity",
                EffectColorIntensity::try_from(option_choice(effect, "Color Intensity")?),
            )?,
            has_flowers: option_bool(effect, "Flowers", "On")?,
            detail_color: decode(
                effect,
                "Detail Color",
                PlantColor::try_from(option_choice(effect, "Detail Color")?),
            )?,
        }),
        ["Effect Color", "Color Intensity"] => Ok(EffectParams::Cobwebs {
            effect_color: decode(
                effect,
                "Effect Color",
                PlantColor::try_from(option_choice(effect, "Effect Color")?),
            )?,
            color_intensity: decode(
                effect,
                "Color Intensity",
                EffectColorIntensity::try_from(option_choice(effect, "Color Intensity")?),
            )?,
        }),
        ["Finger Thickness", "Finger Length"] => Ok(EffectParams::Fingers {
            finger_thickness: decode(
                effect,
                "Finger Thickness",
                EffectFingerThickness::try_from(option_choice(effect, "Finger Thickness")?),
            )?,
            finger_length: decode(
                effect,
                "Finger Length",
                EffectFingerLength::try_from(option_choice(effect, "Finger Length")?),
            )?,
        }),
        ["Lamp Color"] => Ok(EffectParams::LampColor(decode(
            effect,
            "Lamp Color",
            PlantColor::try_from(option_choice(effect, "Lamp Color")?),
        )?)),
        ["Frond Size", "Frond Color"] => Ok(EffectParams::Frond {
            frond_size: decode(
                effect,
                "Frond Size",
                EffectFrondSize::try_from(option_choice(effect, "Frond Size")?),
            )?,
            frond_color: decode(
                effect,
                "Frond Color",
                PlantColor::try_from(option_choice(effect, "Frond Color")?),
            )?,
        }),
        ["Head Size", "Flowers"] => Ok(EffectParams::SmokeWeeds {
            head_size: decode(
                effect,
                "Head Size",
                EffectHeadSize::try_from(option_choice(effect, "Head Size")?),
            )?,
            flowers: option_bool(effect, "Flowers", "On")?,
        }),
        _ => bail!(
            "effect '{}' has an unsupported custom parameter layout",
            effect.init.name
        ),
    }
}

fn option_index(effect: &Effect, name: &str) -> Option<usize> {
    effect
        .init
        .custom_configs
        .iter()
        .position(|config| config.get_name() == name)
}

fn option_choice(effect: &Effect, name: &str) -> Result<u8> {
    let effect_name = effect.init.name.as_str();
    let index = option_index(effect, name).context(format!("cannot index Effect {effect_name}"))?;
    match effect.custom_values.get(index) {
        Some(CustomValue::Choice(choice)) => u8::try_from(*choice).map_err(|_| {
            anyhow!(
                "effect '{}' has an out-of-range '{name}' option index {choice}",
                effect.init.name
            )
        }),
        _ => bail!(
            "effect '{}' has an invalid '{name}' option value",
            effect.init.name
        ),
    }
}

fn option_text<'a>(effect: &'a Effect, name: &str) -> Result<&'a str> {
    let effect_name = effect.init.name.as_str();
    let index = option_index(effect, name).context(format!("cannot index Effect {effect_name}"))?;
    let CustomEffectConfig::CustomEffectString { options, .. } =
        &effect.init.custom_configs[index]
    else {
        bail!("effect '{}' option '{name}' is not a string option", effect.init.name);
    };
    let choice = option_choice(effect, name)?;
    options.get(choice as usize).map(String::as_str).ok_or_else(|| {
        anyhow!(
            "effect '{}' has an invalid '{name}' option index {choice}",
            effect.init.name
        )
    })
}

fn option_bool(effect: &Effect, name: &str, yes: &str) -> Result<bool> {
    Ok(option_text(effect, name)? == yes)
}

fn option_integer(effect: &Effect, name: &str) -> Result<u8> {
    let effect_name = effect.init.name.as_str(); 
    let index = option_index(effect, name).context(format!("cannot index Effect {effect_name}"))?;
    match effect.custom_values.get(index) {
        Some(CustomValue::Num(value)) => u8::try_from(*value).map_err(|_| {
            anyhow!(
                "effect '{}' has an out-of-range '{name}' option value {value}",
                effect.init.name
            )
        }),
        _ => bail!(
            "effect '{}' has an invalid '{name}' option value",
            effect.init.name
        ),
    }
}

fn decode<T, E>(effect: &Effect, name: &str, value: Result<T, E>) -> Result<T> {
    value.map_err(|_| {
        anyhow!(
            "effect '{}' has an unrecognized '{name}' option value",
            effect.init.name
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::effects_database::PlantColor;

    fn decode(name: &str) -> EffectParams {
        let init = crate::database::effects_database()
            .get_effect_with_name(name)
            .unwrap_or_else(|| panic!("missing effect {name}"));
        let effect = Effect::new(1, 1, init);
        unpack_effect_params(&effect).unwrap_or_else(|err| panic!("{name}: {err:#}"))
    }

    #[test]
    fn defaults_match_option_defaults() {
        assert_eq!(EffectColorIntensity::default(), EffectColorIntensity::Medium);
        assert_eq!(EffectFruitDensity::default(), EffectFruitDensity::None);
        assert_eq!(EffectFatness::default(), EffectFatness::TwoPixels);
        assert_eq!(EffectSize::default(), EffectSize::Small);
        assert_eq!(EffectCeramicColor::default(), EffectCeramicColor::Colored);
        assert_eq!(EffectBlobSize::default(), EffectBlobSize::Big);
        assert_eq!(EffectPatternMode::default(), EffectPatternMode::Increase);
        assert_eq!(EffectMushroomSize::default(), EffectMushroomSize::Medium);
        assert_eq!(EffectMushroomWidth::default(), EffectMushroomWidth::Medium);
        assert_eq!(
            EffectFingerThickness::default(),
            EffectFingerThickness::Medium
        );
        assert_eq!(EffectFingerLength::default(), EffectFingerLength::Medium);
        assert_eq!(EffectFrondSize::default(), EffectFrondSize::Large);
        assert_eq!(EffectHeadSize::default(), EffectHeadSize::Large);
    }

    #[test]
    fn decodes_all_custom_parameter_layouts() {
        macro_rules! assert_variant {
            ($name:literal, $pattern:pat) => {
                assert!(
                    matches!(decode($name), $pattern),
                    "{} decoded to {:?}",
                    $name,
                    decode($name)
                );
            };
        }

        assert_variant!("Slime", EffectParams::NoCustom);
        assert_variant!("Wires", EffectParams::Fatness(_));
        assert_variant!("Chains", EffectParams::Size(_));
        assert_variant!("Ceramic Chaos", EffectParams::CeramicColor(_));
        assert_variant!("Meat Blobs", EffectParams::MeatBlobs { .. });
        assert_variant!("Pattern Depth", EffectParams::PatternDepth { .. });
        assert_variant!("Pattern Chaos", EffectParams::NoiseSmoothness(_));
        assert_variant!("Little Flowers", EffectParams::DetailColorRotate { .. });
        assert_variant!("Stained Glass Properties", EffectParams::StainedGlass { .. });
        assert_variant!("Colored Barnacles", EffectParams::EffectColor(_));
        assert_variant!("Colored Wires", EffectParams::FatnessEffectColor { .. });
        assert_variant!("Colored Chains", EffectParams::SizeEffectColor { .. });
        assert_variant!("Ivy", EffectParams::Ivy { .. });
        assert_variant!("Mushroom Stubs", EffectParams::MushroomStubs { .. });
        assert_variant!("Mosaic Plants", EffectParams::MosaicPlants { .. });
        assert_variant!("Cobwebs", EffectParams::Cobwebs { .. });
        assert_variant!("Fingers", EffectParams::Fingers { .. });
        assert_variant!("Head Lamp", EffectParams::LampColor(_));
        assert_variant!("Spud Buds", EffectParams::Frond { .. });
        assert_variant!("Smoke Weeds", EffectParams::SmokeWeeds { .. });
    }

    #[test]
    fn decodes_typed_values() {
        assert_eq!(
            decode("Wires"),
            EffectParams::Fatness(EffectFatness::TwoPixels)
        );
        assert_eq!(decode("Chains"), EffectParams::Size(EffectSize::Small));
        assert_eq!(
            decode("Colored Barnacles"),
            EffectParams::EffectColor(PlantColor::Color2)
        );
        assert_eq!(
            decode("Stained Glass Properties"),
            EffectParams::StainedGlass {
                variation: 1,
                color1: PlantColor::Color1,
                color2: PlantColor::Color2,
            }
        );
        assert_eq!(
            decode("Little Flowers"),
            EffectParams::DetailColorRotate {
                detail_color: PlantColor::Color2,
                rotate: false,
            }
        );
        assert_eq!(
            decode("Meat Blobs"),
            EffectParams::MeatBlobs {
                blob_size: EffectBlobSize::Big,
                grow_on_walls: false,
                needs_attach: true,
            }
        );
        assert!(matches!(
            decode("Ivy"),
            EffectParams::Ivy {
                color_intensity: EffectColorIntensity::Medium,
                fruit_density: EffectFruitDensity::None,
                ..
            }
        ));
        assert_eq!(
            decode("Mosaic Plants"),
            EffectParams::MosaicPlants {
                color_intensity: EffectColorIntensity::Medium,
                has_flowers: false,
                detail_color: PlantColor::Color1,
            }
        );
        assert!(matches!(
            decode("Cobwebs"),
            EffectParams::Cobwebs {
                effect_color: PlantColor::Dead,
                color_intensity: EffectColorIntensity::Medium,
            }
        ));
        assert!(matches!(
            decode("Smoke Weeds"),
            EffectParams::SmokeWeeds {
                head_size: EffectHeadSize::Large,
                flowers: false,
            }
        ));
    }
}

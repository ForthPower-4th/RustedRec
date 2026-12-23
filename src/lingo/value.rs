use anyhow::{Context, Result, anyhow, bail};

use crate::image_util::ColorRGB;
use crate::geometry::{IVec2, UVec2, Vec2};
use crate::util::{LingoRect, PropEffectColor};

/// A parsed lingo value; numbers keep their raw text.
#[derive(Debug, Clone, PartialEq)]
pub enum LingoNode {
    Number(String),
    String(String),
    Color(u8, u8, u8),
    Point(String, String),
    Rect(String, String, String, String),
    List(Vec<LingoNode>),
    Dict(Vec<(String, LingoNode)>),
    Void,
}

/// Generate `TryFrom` for one node shape: every target type reports the same
/// "expected X, found Y" message, and the owning conversion reuses the reference
/// one so a node is never matched twice.
macro_rules! impl_try_from_lingo {
    (owned $ty:ty, $expected:literal, $pat:pat => $conv:expr) => {
        impl TryFrom<LingoNode> for $ty {
            type Error = anyhow::Error;

            fn try_from(node: LingoNode) -> Result<Self> {
                match node {
                    $pat => $conv,
                    other => bail!("expected {}, found {other:?}", $expected),
                }
            }
        }
    };
    ($ty:ty, $expected:literal, $pat:pat => $conv:expr) => {
        impl TryFrom<&LingoNode> for $ty {
            type Error = anyhow::Error;

            fn try_from(node: &LingoNode) -> Result<Self> {
                match node {
                    $pat => $conv,
                    other => bail!("expected {}, found {other:?}", $expected),
                }
            }
        }

        impl TryFrom<LingoNode> for $ty {
            type Error = anyhow::Error;

            fn try_from(node: LingoNode) -> Result<Self> {
                <$ty as TryFrom<&LingoNode>>::try_from(&node)
            }
        }
    };
}

impl_try_from_lingo!(owned Vec<(String, LingoNode)>, "a dictionary",
    LingoNode::Dict(entries) => Ok(entries));

impl_try_from_lingo!(owned String, "a string",
    LingoNode::String(value) => Ok(value));

impl TryFrom<&LingoNode> for String {
    type Error = anyhow::Error;

    fn try_from(node: &LingoNode) -> Result<Self> {
        match node {
            LingoNode::String(value) => Ok(value.clone()),
            other => bail!("expected a string, found {other:?}"),
        }
    }
}

impl_try_from_lingo!(ColorRGB, "a color",
    LingoNode::Color(r, g, b) => Ok(ColorRGB::new(*r, *g, *b)));

impl_try_from_lingo!(i32, "a number",
    LingoNode::Number(raw) => parse_i32(raw));

impl_try_from_lingo!(usize, "a number",
    LingoNode::Number(raw) => parse_usize(raw));

impl_try_from_lingo!(f64, "a number",
    LingoNode::Number(raw) => parse_float(raw));

impl_try_from_lingo!(f32, "a number", LingoNode::Number(raw) => {
    let value = parse_float(raw)?;
    if value.abs() > f32::MAX as f64 {
        bail!("{value} is out of range for f32");
    }
    Ok(value as f32)
});

impl_try_from_lingo!(u32, "a number", LingoNode::Number(raw) => {
    let value = parse_i32(raw)?;
    u32::try_from(value).map_err(|_| anyhow!("{value} is out of range for u32"))
});

impl_try_from_lingo!(u8, "a number", LingoNode::Number(raw) => {
    let value = parse_i32(raw)?;
    u8::try_from(value).map_err(|_| anyhow!("{value} is out of range for u8"))
});

impl_try_from_lingo!(i8, "a number", LingoNode::Number(raw) => {
    let value = parse_i32(raw)?;
    i8::try_from(value).map_err(|_| anyhow!("{value} is out of range for i8"))
});

impl_try_from_lingo!(bool, "a number",
    LingoNode::Number(raw) => Ok(parse_i32(raw)? != 0));

impl TryFrom<&LingoNode> for PropEffectColor {
    type Error = anyhow::Error;

    fn try_from(node: &LingoNode) -> Result<Self> {
        match node {
            LingoNode::Number(raw) => match parse_i32(raw)? {
                0 => Ok(Self::Dead),
                1 => Ok(Self::Color1),
                2 => Ok(Self::Color2),
                other => bail!("{other} is not a valid `PropEffectColor`"),
            },
            LingoNode::String(value) => match value.to_ascii_lowercase().as_str() {
                "dead" => Ok(Self::Dead),
                "color1" => Ok(Self::Color1),
                "color2" => Ok(Self::Color2),
                other => bail!("`{other}` is not a valid `PropEffectColor`"),
            },
            other => bail!("expected an effect color, found {other:?}"),
        }
    }
}

impl TryFrom<LingoNode> for PropEffectColor {
    type Error = anyhow::Error;

    fn try_from(node: LingoNode) -> Result<Self> {
        PropEffectColor::try_from(&node)
    }
}

impl<T> TryFrom<LingoNode> for Vec<T>
where
    T: TryFrom<LingoNode>,
    T::Error: Into<anyhow::Error>,
{
    type Error = anyhow::Error;

    fn try_from(node: LingoNode) -> Result<Self> {
        let items = match node {
            LingoNode::List(items) => items,
            other => bail!("expected a list, found {other:?}"),
        };
        items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                T::try_from(item)
                    .map_err(Into::into)
                    .with_context(|| format!("item {index}"))
            })
            .collect()
    }
}

impl<T, const N: usize> TryFrom<LingoNode> for [T; N]
where
    T: TryFrom<LingoNode>,
    T::Error: Into<anyhow::Error>,
{
    type Error = anyhow::Error;

    fn try_from(node: LingoNode) -> Result<Self> {
        let items = Vec::<T>::try_from(node)?;
        let len = items.len();
        items
            .try_into()
            .map_err(|_| anyhow!("expected a list of length {N}, but got {len}"))
    }
}

impl_try_from_lingo!(IVec2, "a point",
    LingoNode::Point(x, y) => Ok(IVec2::new(parse_i32(x)?, parse_i32(y)?)));

impl_try_from_lingo!(UVec2, "a point",
    LingoNode::Point(x, y) => Ok(UVec2::new(parse_usize(x)?, parse_usize(y)?)));

impl_try_from_lingo!(Vec2, "a point", LingoNode::Point(x, y) => Ok(Vec2::new(
    parse_float(x)? as f32,
    parse_float(y)? as f32,
)));
impl_try_from_lingo!(LingoRect, "a rect", LingoNode::Rect(x, y, width, height) => Ok(LingoRect::new(
    parse_float(x)? as f32,
    parse_float(y)? as f32,
    parse_float(width)? as f32,
    parse_float(height)? as f32,
)));

impl TryFrom<&LingoNode> for LingoNode {
    type Error = anyhow::Error;

    fn try_from(node: &LingoNode) -> Result<Self> {
        Ok(node.clone())
    }
}

impl<'a, T> TryFrom<&'a LingoNode> for Vec<T>
where
    T: TryFrom<&'a LingoNode>,
    T::Error: Into<anyhow::Error>,
{
    type Error = anyhow::Error;

    fn try_from(node: &'a LingoNode) -> Result<Self> {
        let items = match node {
            LingoNode::List(items) => items,
            other => bail!("expected a list, found {other:?}"),
        };
        items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                T::try_from(item)
                    .map_err(Into::into)
                    .with_context(|| format!("item {index}"))
            })
            .collect()
    }
}

impl<'a, T, const N: usize> TryFrom<&'a LingoNode> for [T; N]
where
    T: TryFrom<&'a LingoNode>,
    T::Error: Into<anyhow::Error>,
{
    type Error = anyhow::Error;

    fn try_from(node: &'a LingoNode) -> Result<Self> {
        let items = Vec::<T>::try_from(node)?;
        let len = items.len();
        items
            .try_into()
            .map_err(|_| anyhow!("expected a list of length {N}, but got {len}"))
    }
}

/// Numbers stay text until a type asks for them: integer text is read exactly,
/// so a huge value reports its own digits instead of a float that lost them.
fn parse_i32(raw: &str) -> Result<i32> {
    if let Ok(value) = raw.parse::<i128>() {
        return i32::try_from(value).map_err(|_| anyhow!("{value} is out of range for i32"));
    }

    // Fractional text: C# `(int)` truncates toward zero.
    let value = parse_float(raw)?.trunc();
    if value < i32::MIN as f64 || value > i32::MAX as f64 {
        bail!("{value} is out of range for i32");
    }
    Ok(value as i32)
}

fn parse_usize(raw: &str) -> Result<usize> {
    if let Ok(value) = raw.parse::<i128>() {
        return usize::try_from(value).map_err(|_| anyhow!("{value} is out of range for usize"));
    }

    let value = parse_float(raw)?.trunc();
    // `usize::MAX as f64` rounds up to 2^64 on 64-bit; `>=` keeps `as` from saturating.
    if value < 0.0 || value >= usize::MAX as f64 {
        bail!("{value} is out of range for usize");
    }
    Ok(value as usize)
}

pub(crate) fn parse_float(raw: &str) -> Result<f64> {
    let value = raw
        .parse::<f64>()
        .map_err(|_| anyhow!("invalid number `{raw}`"))?;
    if !value.is_finite() {
        bail!("number `{raw}` is not finite");
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_keeps_raw_text_and_has_int_and_float_views() {
        assert_eq!(i32::try_from(LingoNode::Number("1".into())).unwrap(), 1);
        assert_eq!(f64::try_from(LingoNode::Number("1".into())).unwrap(), 1.0);
        assert_eq!(i32::try_from(LingoNode::Number("1.5".into())).unwrap(), 1);
        assert_eq!(f64::try_from(LingoNode::Number("1.5".into())).unwrap(), 1.5);
        assert_eq!(i32::try_from(LingoNode::Number("-2.9".into())).unwrap(), -2);
        assert_eq!(
            f64::try_from(LingoNode::Number("-2.9".into())).unwrap(),
            -2.9
        );
    }

    #[test]
    fn list_dict_color_and_string_conversions() {
        let dict = Vec::<(String, LingoNode)>::try_from(LingoNode::Dict(vec![
            ("a".into(), LingoNode::Number("1".into())),
            ("b".into(), LingoNode::String("text".into())),
            ("c".into(), LingoNode::Color(1, 2, 3)),
        ]))
        .expect("dict conversion");
        assert_eq!(dict.len(), 3);
        assert_eq!(i32::try_from(dict[0].1.clone()).unwrap(), 1);
        assert_eq!(String::try_from(dict[1].1.clone()).unwrap(), "text");
        assert_eq!(
            ColorRGB::try_from(dict[2].1.clone()).unwrap(),
            ColorRGB::new(1, 2, 3)
        );

        let list = Vec::<String>::try_from(LingoNode::List(vec![
            LingoNode::String("a".into()),
            LingoNode::String("b".into()),
        ]))
        .expect("string list conversion");
        assert_eq!(list, vec!["a".to_owned(), "b".to_owned()]);
    }

    #[test]
    fn wrong_variant_names_what_was_expected() {
        let err = i32::try_from(LingoNode::String("text".to_owned())).unwrap_err();
        assert!(err.to_string().contains("expected a number"), "{err}");

        let err = Vec::<i32>::try_from(LingoNode::Number("1".into())).unwrap_err();
        assert!(err.to_string().contains("expected a list"), "{err}");
    }

    #[test]
    fn list_conversion_names_the_failing_item() {
        let node = LingoNode::List(vec![
            LingoNode::Number("1".into()),
            LingoNode::String("oops".into()),
        ]);
        let err = Vec::<i32>::try_from(node).unwrap_err();
        assert!(err.to_string().contains("item 1"), "{err}");

        let err =
            <[i32; 3]>::try_from(LingoNode::List(vec![LingoNode::Number("1".into())])).unwrap_err();
        assert!(err.to_string().contains("length 3, but got 1"), "{err}");
    }

    #[test]
    fn integer_text_is_not_routed_through_float() {
        let err = i32::try_from(LingoNode::Number("9999999999".into())).unwrap_err();
        assert!(
            err.to_string()
                .contains("9999999999 is out of range for i32"),
            "{err}"
        );

        assert_eq!(
            i32::try_from(LingoNode::Number("2147483647.5".into())).unwrap(),
            i32::MAX
        );
        assert_eq!(
            i32::try_from(LingoNode::Number("-2147483648.5".into())).unwrap(),
            i32::MIN
        );

        assert!(u32::try_from(LingoNode::Number("-1".into())).is_err());
        assert!(u8::try_from(LingoNode::Number("300".into())).is_err());
    }

    #[test]
    fn usize_has_its_own_range() {
        assert_eq!(usize::try_from(LingoNode::Number("42".into())).unwrap(), 42);
        assert_eq!(usize::try_from(LingoNode::Number("1.9".into())).unwrap(), 1);
        assert!(usize::try_from(LingoNode::Number("-1".into())).is_err());

        let err = usize::try_from(LingoNode::Number("-1".into())).unwrap_err();
        assert!(err.to_string().contains("out of range for usize"), "{err}");

        // 64-bit only.
        #[cfg(target_pointer_width = "64")]
        assert_eq!(
            usize::try_from(LingoNode::Number("9999999999".into())).unwrap(),
            9_999_999_999usize
        );
    }

    #[test]
    fn conversions_from_references_do_not_consume_the_node() {
        let number = LingoNode::Number("42".into());
        assert_eq!(i32::try_from(&number).unwrap(), 42);
        assert_eq!(usize::try_from(&number).unwrap(), 42);
        assert_eq!(f64::try_from(&number).unwrap(), 42.0);
        assert!(bool::try_from(&LingoNode::Number("1".into())).unwrap());

        let text = LingoNode::String("hello".into());
        assert_eq!(String::try_from(&text).unwrap(), "hello");

        let color = LingoNode::Color(1, 2, 3);
        assert_eq!(ColorRGB::try_from(&color).unwrap(), ColorRGB::new(1, 2, 3));

        let point = LingoNode::Point("3".into(), "4".into());
        assert_eq!(IVec2::try_from(&point).unwrap(), IVec2::new(3, 4));
        assert_eq!(UVec2::try_from(&point).unwrap(), UVec2::new(3, 4));
        assert!(UVec2::try_from(&LingoNode::Point("3".into(), "-1".into())).is_err());

        let flags = LingoNode::List(vec![
            LingoNode::Number("2".into()),
            LingoNode::Number("4".into()),
        ]);
        let values: Vec<usize> = Vec::try_from(&flags).unwrap();
        assert_eq!(values, vec![2, 4]);

        let nested = LingoNode::List(vec![flags.clone()]);
        let lists: Vec<Vec<usize>> = Vec::try_from(&nested).unwrap();
        assert_eq!(lists, vec![vec![2, 4]]);

        let pair = LingoNode::List(vec![
            LingoNode::Point("1".into(), "2".into()),
            LingoNode::String("Rock B".into()),
        ]);
        let [point, name]: [LingoNode; 2] = <[LingoNode; 2]>::try_from(&pair).unwrap();
        assert_eq!(IVec2::try_from(&point).unwrap(), IVec2::new(1, 2));
        assert_eq!(String::try_from(&name).unwrap(), "Rock B");
        assert!(<[LingoNode; 3]>::try_from(&pair).is_err());
    }
}

//! The colours of a colour set, as its `Contents.json` writes them.

use crate::formats::json::Json;

/// A colour as `Assets.car` stores it. The components are the ones of the set:
/// the system converts them when it draws.
#[derive(Debug, Clone, PartialEq)]
pub struct Color {
    pub space: Space,
    /// Red, green and blue, or white, then alpha.
    pub components: Vec<f64>,
    /// The name of a system colour, such as `systemBlueColor`, which counts instead
    /// of the components.
    pub system: Option<String>,
}

/// A colour space, as `Assets.car` numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    Srgb = 1,
    GrayGamma22 = 2,
    DisplayP3 = 3,
    ExtendedSrgb = 4,
    ExtendedLinearSrgb = 5,
    ExtendedGray = 6,
}

/// What `actool` gives a system colour it has no components for. The system finds the
/// colour by its name and does not read them.
const STAND_IN: [f64; 4] = [0.567, 0.464, 1.0, 1.0];

/// Read the `color` of an entry.
pub fn read(color: &Json) -> Result<Color, String> {
    let text = |key: &str| color.get(key).and_then(Json::as_str);
    if let Some(name) = text("reference") {
        if !matches!(text("platform"), None | Some("ios" | "universal")) {
            return Err(format!("iOS has no system colour `{name}`"));
        }
        return Ok(Color {
            space: Space::Srgb,
            components: STAND_IN.to_vec(),
            system: Some(name.to_string()),
        });
    }
    let space = match text("color-space") {
        Some("srgb") => Space::Srgb,
        Some("gray-gamma-22") => Space::GrayGamma22,
        Some("display-p3") => Space::DisplayP3,
        Some("extended-srgb") => Space::ExtendedSrgb,
        Some("extended-linear-srgb") => Space::ExtendedLinearSrgb,
        Some("extended-gray") => Space::ExtendedGray,
        Some(other) => return Err(format!("the colour space `{other}` is not supported")),
        None => return Err("it has no colour space".to_string()),
    };
    let names: &[&str] = match space {
        Space::GrayGamma22 | Space::ExtendedGray => &["white", "alpha"],
        _ => &["red", "green", "blue", "alpha"],
    };
    let components = names
        .iter()
        .map(|name| {
            // One that is not there is 0, alpha too.
            let value = color.get("components").and_then(|all| all.get(name));
            value.map_or(Ok(0.0), |value| {
                component(value).ok_or_else(|| format!("its {name} is not a number"))
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(Color {
        space,
        components,
        system: None,
    })
}

/// A component in one of the forms Xcode offers: `0.500`, `0x80`, or `128` of 255.
fn component(value: &Json) -> Option<f64> {
    let text = match value {
        // Without quotes there is only the first form, and `1` is all of it.
        Json::Number(text) => return single(text),
        Json::String(text) => text.trim(),
        _ => return None,
    };
    if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        // Of the most that as many digits can say.
        if digits.len() > 8 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        let most = 16f64.powi(digits.len() as i32) - 1.0;
        return Some(f64::from(u32::from_str_radix(digits, 16).ok()?) / most);
    }
    if text.contains('.') {
        return single(text);
    }
    text.parse::<i32>()
        .ok()
        .map(|steps| f64::from(steps) / 255.0)
}

/// A decimal number, which `actool` reads in single precision.
fn single(text: &str) -> Option<f64> {
    let number = text.parse::<f32>().ok().filter(|number| number.is_finite());
    number.map(f64::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::json;

    fn parse(text: &str) -> Result<Color, String> {
        read(&json::parse(text).unwrap())
    }

    /// The components of an sRGB colour, whose red, green and blue are the JSON values.
    fn srgb([red, green, blue]: [&str; 3]) -> Result<Vec<f64>, String> {
        parse(&format!(
            r#"{{"color-space":"srgb","components":
                {{"red":{red},"green":{green},"blue":{blue},"alpha":"1.000"}}}}"#
        ))
        .map(|color| color.components)
    }

    #[test]
    fn a_component_is_read_as_the_compiler_reads_it() {
        // Each from a catalogue `actool` compiled.
        for (written, expected) in [
            (
                [r#""0.123456789""#, r#"".5""#, r#""-0.5""#],
                [0.12345679104328156, 0.5, -0.5],
            ),
            (
                [r#""0XFF""#, r#""0xab""#, r#""0x0""#],
                [1.0, 0.6705882352941176, 0.0],
            ),
            (
                [r#""0xF""#, r#""0x100""#, r#"" 0.5 ""#],
                [1.0, 0.06251526251526252, 0.5],
            ),
            (
                [r#""256""#, r#""51""#, r#""-5""#],
                [1.003921568627451, 0.2, -0.0196078431372549],
            ),
            (["0.7", "1", "51"], [0.699999988079071, 1.0, 51.0]),
        ] {
            let mut expected = expected.to_vec();
            expected.push(1.0);
            assert_eq!(srgb(written).unwrap(), expected, "{written:?}");
        }
    }

    #[test]
    fn a_component_that_is_not_a_number_is_an_error() {
        for text in [
            "",
            "abc",
            "0x",
            "0x123456789",
            "0xZZ",
            "0x+1",
            "0x\u{e9}",
            "50%",
            "1.2.3",
            "9999999999",
            "nan.",
        ] {
            let error = srgb([r#""1.0""#, &format!("{text:?}"), "1"]);
            assert_eq!(error.unwrap_err(), "its green is not a number", "{text:?}");
        }
        srgb(["null", "1", "1"]).unwrap_err();
    }

    #[test]
    fn grey_has_a_white_and_a_missing_component_is_zero() {
        let grey = parse(r#"{"color-space":"extended-gray","components":{"white":"0.500"}}"#);
        let expected = Color {
            space: Space::ExtendedGray,
            components: vec![0.5, 0.0],
            system: None,
        };
        assert_eq!(grey, Ok(expected));
    }

    #[test]
    fn a_colour_space_that_is_not_known_is_an_error() {
        let error = parse(r#"{"color-space":"lab"}"#).unwrap_err();
        assert_eq!(error, "the colour space `lab` is not supported");
        parse("{}").unwrap_err();
    }

    #[test]
    fn a_system_colour_keeps_its_name() {
        let color = parse(r#"{"platform":"ios","reference":"labelColor"}"#).unwrap();
        assert_eq!(color.system.as_deref(), Some("labelColor"));
        parse(r#"{"platform":"osx","reference":"controlAccentColor"}"#).unwrap_err();
    }
}

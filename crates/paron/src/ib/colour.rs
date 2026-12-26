//! Colours of an Interface Builder document, in the space a nib stores them in.
//!
//! A document names a colour space for each colour. A nib knows two: extended sRGB, and
//! grey with a gamma of 2.2. `ibtool` converts the others with the colour management of
//! macOS, and this module gives the same numbers, to the last bit. That is why it works
//! in single precision and has its own logarithm and exponential: the ones of a maths
//! library are more exact, and so give another last digit.
//!
//! The constants were fitted to what macOS returns: the colour is the input, the
//! converted colour the output. The logarithm and the exponential give the same bits for
//! each of the millions of values tried, and so do whole colours in every space.

use super::storyboard::{number_attribute, same};
use crate::formats::xml::Element;

/// A colour as a nib stores it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour {
    pub components: Components,
    pub alpha: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Components {
    Grey(f64),
    Rgb([f64; 3]),
}

/// Where a document has a colour, which decides how `ibtool` reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// A view of a storyboard: the numbers count to ten significant digits.
    Storyboard,
    Xib,
    /// The document's `<resources>`: `ibtool` converts the colour in one step, and has
    /// `deviceRGB` for the same as sRGB.
    Resources,
    /// A setting of a view of a storyboard that is numbers: ten significant digits and one
    /// step.
    Numbers,
}

/// The colour a `<color>` element describes.
pub fn read(element: &Element, place: Place) -> Result<Colour, String> {
    let in_resources = matches!(place, Place::Resources | Place::Numbers);
    let number = |name| -> Result<f64, String> {
        let value = number_attribute(element, name)?.unwrap_or(0.0);
        Ok(match place {
            Place::Storyboard | Place::Numbers => significant(value, 10),
            Place::Xib | Place::Resources => value,
        })
    };
    let solid = |value: f64| value.clamp(0.0, 1.0);
    let alpha = number("alpha")?;
    let white = || number("white").map(solid);
    let rgb = [number("red")?, number("green")?, number("blue")?];
    let space = ["colorSpace", "customColorSpace"]
        .iter()
        .filter_map(|name| element.attribute(name))
        .collect::<Vec<_>>()
        .join(" ");
    // `ibtool` keeps a colour of these spaces in four bytes when it fits, and gives a wrong
    // one when a number is too large for its byte.
    let fits = |part: f64| part >= 0.0 && same(f64::from((part * 255.0) as f32).fract(), 0.0);
    if element.attribute("red").is_some()
        && space.starts_with("custom")
        && (alpha > 1.0 || rgb.iter().any(|part| *part > 1.0) && rgb.iter().all(|part| fits(*part)))
    {
        let key = element.attribute("key").unwrap_or("colour");
        return Err(format!(
            "the {key} has a component over 1, which is not supported"
        ));
    }
    let (rgb, alpha) = (rgb.map(solid), solid(alpha));
    let components = match space.as_str() {
        "custom sRGB" => Components::Rgb(rgb),
        "deviceRGB" if in_resources => {
            // The packed one is converted, though the spaces are the same. What is left
            // of the curves is a power of 1, which is not exact.
            Components::Rgb(if is_packed(&rgb, alpha) {
                rgb.map(|component| power(component as f32, 1.0).into())
            } else {
                rgb
            })
        }
        "deviceRGB" => convert(rgb, decode, &[SRGB_TO_P3, P3_TO_SRGB]),
        "custom displayP3" => convert(rgb, decode, &[P3_TO_SRGB]),
        "calibratedRGB" if in_resources => convert(rgb, decode_calibrated, &[CALIBRATED_TO_SRGB]),
        "calibratedRGB" => convert(rgb, decode_calibrated, &[CALIBRATED_TO_P3, P3_TO_SRGB]),
        "custom adobeRGB1998" if in_resources => convert(rgb, decode_adobe, &[ADOBE_TO_SRGB]),
        "custom adobeRGB1998" => convert(rgb, decode_adobe, &[ADOBE_TO_P3, P3_TO_SRGB]),
        "custom genericGamma22GrayColorSpace" => Components::Grey(white()?),
        "deviceWhite" => {
            let white = white()?;
            Components::Grey(if is_packed(&[white], alpha) {
                f64::from(white as f32)
            } else {
                white
            })
        }
        "calibratedWhite" => Components::Grey(encode(decode_calibrated(white()? as f32)).into()),
        _ => {
            let key = element.attribute("key").unwrap_or("colour");
            return Err(format!(
                "the {key} has the colour space \"{space}\", which is not supported yet"
            ));
        }
    };
    Ok(Colour { components, alpha })
}

/// The red, green, blue and alpha of the colour a `<color>` element describes, in sRGB.
pub fn read_parts(element: &Element, place: Place) -> Result<[f64; 4], String> {
    let space = element.attribute("colorSpace");
    let mut element = element.clone();
    if space == Some("deviceRGB") {
        // Nothing is converted here, also not a packed colour.
        let srgb = [("colorSpace", "custom"), ("customColorSpace", "sRGB")];
        let srgb = srgb.map(|(name, value)| (name.to_string(), value.to_string()));
        element.attributes.extend(srgb);
    }
    let mut colour = read(&element, place)?;
    if let (Some("custom" | "deviceWhite"), Components::Grey(white)) =
        (space, &mut colour.components)
    {
        // The curves are the same, but the way there and back is not exact.
        *white = encode(decode(*white as f32)).into();
    }
    Ok(parts(&colour))
}

/// The red, green, blue and alpha of a colour, without what is outside sRGB.
pub fn parts(colour: &Colour) -> [f64; 4] {
    let [red, green, blue] = match colour.components {
        Components::Grey(white) => [white; 3],
        Components::Rgb(components) => components.map(|component| component.clamp(0.0, 1.0)),
    };
    [red, green, blue, colour.alpha]
}

/// Whether a number is a whole number of steps.
fn in_steps(value: f64, steps: f64) -> bool {
    same((value * steps).round() / steps, value)
}

/// Whether macOS keeps a device colour in its small form, which has single precision. It
/// does when the components are steps of 1/65535, 1/255 or a hundredth.
fn is_packed(components: &[f64], alpha: f64) -> bool {
    let all_in_steps =
        |steps| in_steps(alpha, steps) && components.iter().all(|c| in_steps(*c, steps));
    let first = components[0];
    let percent = f64::from((first * 100.0) as f32);
    if components.iter().all(|component| same(*component, first))
        && (all_in_steps(65535.0) || same(percent / 100.0, first) && in_steps(alpha, 1.0))
    {
        return true;
    }
    all_in_steps(if components.len() == 1 { 100.0 } else { 255.0 })
}

/// What `ibtool` gives a system colour: its look in light mode. It has a table of them, and
/// does not read the values in the document. This is the table of Xcode 27.2.
pub fn system(name: &str) -> Option<Colour> {
    let grey = |white, alpha| Colour {
        components: Components::Grey(white),
        alpha,
    };
    let rgb = |components: [u8; 3], alpha| Colour {
        components: Components::Rgb(components.map(|c| significant(f64::from(c) / 255.0, 10))),
        alpha: significant(alpha, 10),
    };
    Some(match name {
        "darkTextColor" | "labelColor" => grey(0.0, 1.0),
        "groupTableViewBackgroundColor"
        | "secondarySystemBackgroundColor"
        | "systemGray6Color"
        | "systemGroupedBackgroundColor"
        | "tertiarySystemGroupedBackgroundColor" => rgb([242, 242, 247], 1.0),
        "lightTextColor" => grey(1.0, 0.6),
        "linkColor" => rgb([0, 122, 255], 1.0),
        "opaqueSeparatorColor" => rgb([198, 198, 200], 1.0),
        "placeholderTextColor" | "tertiaryLabelColor" => rgb([60, 60, 67], 76.0 / 255.0),
        "quaternaryLabelColor" => rgb([60, 60, 67], 45.0 / 255.0),
        "quaternarySystemFillColor" => rgb([116, 116, 128], 0.08),
        "scrollViewTexturedBackgroundColor" => rgb([111, 113, 121], 1.0),
        "secondaryLabelColor" => rgb([60, 60, 67], 0.6),
        "secondarySystemFillColor" => rgb([120, 120, 128], 0.16),
        "secondarySystemGroupedBackgroundColor"
        | "systemBackgroundColor"
        | "tableBackgroundColor"
        | "tableCellGroupedBackgroundColor"
        | "tertiarySystemBackgroundColor" => grey(1.0, 1.0),
        "separatorColor" => rgb([60, 60, 67], 0.12),
        "systemBlueColor" | "tintColor" => rgb([0, 136, 255], 1.0),
        "systemBrownColor" => rgb([172, 127, 94], 1.0),
        "systemCyanColor" => rgb([0, 192, 232], 1.0),
        "systemFillColor" => rgb([120, 120, 128], 0.2),
        "systemGray2Color" => rgb([174, 174, 178], 1.0),
        "systemGray3Color" => rgb([199, 199, 204], 1.0),
        "systemGray4Color" => rgb([209, 209, 214], 1.0),
        "systemGray5Color" => rgb([229, 229, 234], 1.0),
        "systemGrayColor" => rgb([142, 142, 147], 1.0),
        "systemGreenColor" => rgb([52, 199, 89], 1.0),
        "systemIndigoColor" => rgb([97, 85, 245], 1.0),
        "systemMintColor" => rgb([0, 200, 179], 1.0),
        "systemOrangeColor" => rgb([255, 141, 40], 1.0),
        "systemPinkColor" => rgb([255, 45, 85], 1.0),
        "systemPurpleColor" => rgb([203, 48, 224], 1.0),
        "systemRedColor" => rgb([255, 56, 60], 1.0),
        "systemTealColor" => rgb([0, 195, 208], 1.0),
        "systemYellowColor" => rgb([255, 204, 0], 1.0),
        "tertiarySystemFillColor" => rgb([118, 118, 128], 0.12),
        "underPageBackgroundColor" => rgb([181, 183, 189], 1.0),
        "viewFlipsideBackgroundColor" => rgb([31, 33, 36], 1.0),
        _ => return None,
    })
}

/// The number to so many significant digits.
pub fn significant(value: f64, digits: usize) -> f64 {
    format!("{value:.*e}", digits - 1)
        .parse()
        .expect("a formatted number")
}

type Matrix = [[f32; 3]; 3];

const P3_TO_SRGB: Matrix = [
    [1.225_002_8, -0.224_975_53, -2.723_318_5e-5],
    [-0.042_092_215, 1.042_070_7, 2.146_464e-5],
    [-0.019_624_917, -0.078_609_95, 1.098_234_9],
];

const SRGB_TO_P3: Matrix = [
    [0.822_426_1, 0.177_557, 1.689_172_1e-5],
    [0.033_219_83, 0.966_798_25, -1.806_962_6e-5],
    [0.017_074_177, 0.072_374_78, 0.910_551_1],
];

const CALIBRATED_TO_P3: Matrix = [
    [0.846_630_1, 0.146_494_12, 0.006_875_693_3],
    [0.052_814_99, 0.915_651_56, 0.031_533_465],
    [0.017_304_77, 0.066_852_52, 0.915_842_7],
];

const CALIBRATED_TO_SRGB: Matrix = [
    [1.025_241_7, -0.026_545_243, 0.001_303_552_5],
    [0.019_400_764, 0.948_008_84, 0.032_590_352],
    [-0.001_762_130_3, -0.001_434_493_7, 1.003_196_6],
];

const ADOBE_TO_P3: Matrix = [
    [1.150_089, -0.150_081_77, -7.263_957_7e-6],
    [0.046_412_338, 0.953_587_53, 1.011_908_64e-7],
    [0.023_897_132, 0.026_487_237, 0.949_615_6],
];

const ADOBE_TO_SRGB: Matrix = [
    [1.398_419_7, -0.398_385, -3.478_200_6e-5],
    [-4.435_633_3e-5, 1.000_023_6, 2.079_762_6e-5],
    [2.578_752_5e-5, -0.042_926_9, 1.042_901_2],
];

/// A colour in extended sRGB, where a component can be a little under 0 or over 1.
///
/// The path is the matrices to the spaces on the way, and the last one to sRGB. A space
/// on the way loses what it cannot show.
fn convert(colour: [f64; 3], curve: fn(f32) -> f32, path: &[Matrix]) -> Components {
    let (last, on_the_way) = path.split_last().expect("a path to sRGB");
    let light = on_the_way.iter().fold(
        colour.map(|component| curve(component as f32)),
        |light, matrix| {
            multiply(matrix, light).map(|component| decode(encode(component).clamp(0.0, 1.0)))
        },
    );
    Components::Rgb(multiply(last, light).map(|component| encode(component).into()))
}

/// The light a component of sRGB or Display P3 stands for.
fn decode(component: f32) -> f32 {
    let size = component.abs();
    let light = if size < 0.040_45 {
        size * (1.0 / 12.92_f64) as f32
    } else {
        power(
            size.mul_add((1.0 / 1.055_f64) as f32, (0.055 / 1.055_f64) as f32),
            2.4,
        )
    };
    light.copysign(component)
}

/// The reverse of [`decode`].
fn encode(light: f32) -> f32 {
    /// 1.055 to the power 2.4, which puts the factor of the curve under its root.
    const SCALE: f32 = 1.137_119;
    let size = light.abs();
    let component = if size < 0.003_130_805 {
        size * 12.92
    } else {
        power(size * SCALE, (1.0 / 2.4_f64) as f32) - 0.055
    };
    component.copysign(light)
}

/// The light a component of a calibrated colour stands for: a gamma of 1.8 that is a
/// straight line near black.
fn decode_calibrated(component: f32) -> f32 {
    power(component, 1.8).max(component * 0.0625)
}

fn decode_adobe(component: f32) -> f32 {
    power(component, 2.2)
}

/// The order of the operations matters: another one rounds differently.
fn multiply(matrix: &Matrix, [x, y, z]: [f32; 3]) -> [f32; 3] {
    matrix.map(|[a, b, c]| z.mul_add(c, x.mul_add(a, b * y)))
}

fn power(base: f32, exponent: f32) -> f32 {
    if base == 0.0 {
        return 0.0;
    }
    exp2(exponent * log2(base))
}

/// The logarithm of a positive number, by a polynomial in its distance from the nearest
/// power of two.
fn log2(value: f32) -> f32 {
    const BELOW: [f32; 7] = [
        std::f32::consts::LOG2_E,
        -0.721_343_2,
        0.481_121_87,
        -0.356_322_85,
        0.328_215_24,
        -0.061_156_06,
        0.571_991_2,
    ];
    const ABOVE: [f32; 7] = [
        std::f32::consts::LOG2_E,
        -0.721_344_35,
        0.480_769_34,
        -0.358_686_42,
        0.273_611_58,
        -0.179_910_29,
        0.068_463_914,
    ];
    let bits = value.to_bits();
    let mut exponent = f32::from((bits >> 23) as u16) - 127.0;
    let mut mantissa = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if mantissa > std::f32::consts::SQRT_2 {
        mantissa *= 0.5;
        exponent += 1.0;
    }
    let x = mantissa - 1.0;
    let [c0, c1, c2, c3, c4, c5, c6] = if x < 0.0 { BELOW } else { ABOVE };
    let square = x * x;
    let even = c6
        .mul_add(square, c4)
        .mul_add(square, c2)
        .mul_add(square, c0);
    let odd = c5.mul_add(square, c3).mul_add(square, c1);
    exponent + odd.mul_add(x, even) * x
}

/// Two to the given power, by a polynomial in the part after the point.
fn exp2(value: f32) -> f32 {
    const TERMS: [f32; 6] = [
        std::f32::consts::LN_2,
        0.240_227_22,
        0.055_495_847,
        0.009_652_687,
        0.001_268_653,
        0.000_208_404_8,
    ];
    let whole = value.floor();
    let x = value - whole;
    let sum = TERMS
        .iter()
        .rev()
        .fold(0.0, |sum: f32, term| sum.mul_add(x, *term));
    (1.0 + sum * x) * 2f32.powi(whole as i32)
}

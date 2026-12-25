//! The colours of a gradient in an SVG.
//!
//! The framework that draws an SVG for `actool` mixes the colours of a gradient in the
//! profile "Generic RGB" of macOS, and `resvg` mixes them in sRGB. From red to blue, the
//! colour in the middle is `#8322a1` and not `#800080`. More stops, with the right colours,
//! give `resvg` the same gradient.

use std::array;
use std::fmt::Write;

type Rgb = [f64; 3];

/// From linear sRGB to linear Generic RGB, from the profiles of macOS.
const TO_GENERIC: [Rgb; 3] = [
    [0.97485, 0.02731, -0.00215],
    [-0.02002, 1.05419, -0.03422],
    [0.00168, 0.00156, 0.99674],
];
/// The inverse.
const TO_SRGB: [Rgb; 3] = [
    [1.025251, -0.026562, 0.0013],
    [0.019413, 0.948044, 0.03259],
    [-0.001758, -0.001439, 1.003217],
];
const GENERIC_GAMMA: f64 = 1.8;

/// How many parts the way from one stop to the next is cut into.
const PARTS: u32 = 32;

/// Add stops to the gradients in `svg`, which `usvg` wrote: each stop is on its own line and
/// has a colour as `#rrggbb`.
pub fn with_apple_colors(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len() * 2);
    let mut previous: Option<Stop> = None;
    for line in svg.lines() {
        let stop = Stop::read(line);
        match (&previous, &stop) {
            (Some(from), Some(to)) => {
                for part in 1..=PARTS {
                    from.mix(to, f64::from(part) / f64::from(PARTS))
                        .write(&mut out);
                }
            }
            (None, Some(first)) => first.write(&mut out),
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
        previous = stop;
    }
    out
}

#[derive(Debug, Clone, Copy)]
struct Stop {
    offset: f64,
    /// sRGB.
    color: Rgb,
    opacity: f64,
}

impl Stop {
    fn read(line: &str) -> Option<Self> {
        let line = line.trim_start().strip_prefix("<stop ")?;
        let attribute = |name: &str| {
            let (_, rest) = line.split_once(&format!("{name}=\""))?;
            Some(rest.split_once('"')?.0)
        };
        let color = attribute("stop-color")?.strip_prefix('#')?;
        let color = u32::from_str_radix(color, 16).ok()?;
        let [_, color @ ..] = color.to_be_bytes();
        Some(Self {
            offset: attribute("offset")?.parse().ok()?,
            color: color.map(|part| f64::from(part) / 255.0),
            opacity: match attribute("stop-opacity") {
                Some(opacity) => opacity.parse().ok()?,
                None => 1.0,
            },
        })
    }

    fn write(&self, out: &mut String) {
        let [red, green, blue] = self.color.map(|part| (part * 255.0).round() as u8);
        let (offset, opacity) = (self.offset, self.opacity);
        let _ = writeln!(
            out,
            "<stop offset=\"{offset}\" stop-color=\"#{red:02x}{green:02x}{blue:02x}\" \
             stop-opacity=\"{opacity}\"/>"
        );
    }

    fn mix(&self, to: &Self, part: f64) -> Self {
        let between = |from: f64, to: f64| from + (to - from) * part;
        let (a, b) = (to_generic(self.color), to_generic(to.color));
        Self {
            offset: between(self.offset, to.offset),
            color: to_srgb(array::from_fn(|i| between(a[i], b[i]))),
            opacity: between(self.opacity, to.opacity),
        }
    }
}

fn to_generic(color: Rgb) -> Rgb {
    let linear = color.map(|part| {
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    apply(&TO_GENERIC, linear).map(|part| part.clamp(0.0, 1.0).powf(1.0 / GENERIC_GAMMA))
}

fn to_srgb(color: Rgb) -> Rgb {
    apply(&TO_SRGB, color.map(|part| part.powf(GENERIC_GAMMA))).map(|part| {
        let part = part.clamp(0.0, 1.0);
        if part <= 0.0031308 {
            part * 12.92
        } else {
            1.055 * part.powf(1.0 / 2.4) - 0.055
        }
    })
}

fn apply(matrix: &[Rgb; 3], color: Rgb) -> Rgb {
    matrix.map(|row| {
        row.iter()
            .zip(color)
            .map(|(factor, part)| factor * part)
            .sum()
    })
}

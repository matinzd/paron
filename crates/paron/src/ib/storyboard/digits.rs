//! Numbers as text, with the digits that `ibtool` writes.

use super::Frame;
use crate::ib::colour;

/// Whether two numbers are the same one. A margin of error would be wrong here:
/// `ibtool` leaves a value out only when nothing is lost by it.
#[expect(clippy::float_cmp, reason = "the values must be exactly equal")]
pub(in crate::ib) fn same(a: f64, b: f64) -> bool {
    a == b
}

/// A point or a size as text, as the loader reads it.
pub(super) fn pair_text(first: f64, second: f64) -> String {
    format!("{{{}, {}}}", all_digits(first), all_digits(second))
}

pub(super) fn rect_text((x, y, width, height): Frame) -> String {
    format!("{{{}, {}}}", pair_text(x, y), pair_text(width, height))
}

/// A number as text with seventeen significant digits, as `%.17g` writes it.
pub(super) fn all_digits(value: f64) -> String {
    let scientific = format!("{value:.16e}");
    let (digits, exponent) = scientific.split_once('e').expect("an exponent");
    let exponent: i32 = exponent.parse().expect("a number");
    let trim = |text: &str| match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').to_string(),
        false => text.to_string(),
    };
    if (-4..17).contains(&exponent) {
        return trim(&format!("{value:.*}", (16 - exponent) as usize));
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{}e{sign}{:02}", trim(digits), exponent.abs())
}

/// A number as text with three significant digits, as `%.3g` writes it.
pub(super) fn three_digits(value: f64) -> String {
    let value = colour::significant(value, 3);
    if value == 0.0 || value.abs() >= 1e-4 {
        return value.to_string();
    }
    let text = format!("{value:e}");
    let (digits, exponent) = text.split_once("e-").expect("a small number");
    format!("{digits}e-{exponent:0>2}")
}

//! The kinds of measurements, such as lengths, with their units.

use serde_json::{Value, json};

use super::constants::Constant;
use super::types::integer;
use super::{Problem, unsupported};

/// The units, made by `scripts/record-app-intents.sh`. Each line has the kind, its number, the name
/// of the unit in Swift, and the symbol, which can have a space in it.
const UNITS: &str = include_str!("units.txt");

struct Unit {
    kind: &'static str,
    number: u8,
    name: &'static str,
    symbol: &'static str,
}

fn units() -> impl Iterator<Item = Unit> {
    let lines = UNITS.lines().filter(|it| !it.starts_with('#'));
    lines.filter_map(|it| {
        let mut parts = it.splitn(4, ' ');
        Some(Unit {
            kind: parts.next()?,
            number: parts.next()?.parse().ok()?,
            name: parts.next()?,
            symbol: parts.next()?,
        })
    })
}

/// The number of the kind in `Foundation.Measurement<Foundation.UnitLength>`.
pub(super) fn kind(type_name: &str) -> Option<u8> {
    let name = type_name
        .strip_prefix("Foundation.Measurement<Foundation.Unit")?
        .strip_suffix('>')?;
    units().find(|it| it.kind == name).map(|it| it.number)
}

const ADJUSTS_FOR_LOCALE: &str = "LNValueTypeMetadataKeyMeasurementUnitAdjustsForLocale";

/// What the description says about each parameter of this kind.
pub(super) fn details(kind: u8) -> [(String, Value); 2] {
    let key = "LNValueTypeMetadataKeyMeasurementUnitType";
    [
        (key.into(), integer(kind.into())),
        (ADJUSTS_FOR_LOCALE.into(), integer(0)),
    ]
}

/// What the description says about an argument that only a measurement has, such as
/// `unit: .meters`.
pub(super) fn argument(
    kind: u8,
    label: &str,
    value: Constant<'_>,
) -> Result<Option<(&'static str, Value)>, Problem> {
    let unit = || symbol(kind, value.case().unwrap_or_default());
    let yes_or_no = || Ok::<_, Problem>(integer(value.boolean()?.into()));
    Ok(Some(match label {
        "unit" => ("LNValueTypeMetadataKeyMeasurementUnitSymbol", unit()?),
        "defaultUnit" => (
            "LNValueTypeMetadataKeyMeasurementDefaultUnitSymbol",
            unit()?,
        ),
        "unitAdjustForLocale" | "defaultUnitAdjustForLocale" => (ADJUSTS_FOR_LOCALE, yes_or_no()?),
        "supportsNegativeNumbers" => (
            "LNValueTypeMetadataKeyMeasurementSupportsNegativeNumbers",
            yes_or_no()?,
        ),
        _ => return Ok(None),
    }))
}

/// The symbol of a unit, as the description has it.
fn symbol(kind: u8, name: &str) -> Result<Value, Problem> {
    match units().find(|it| it.number == kind && it.name == name) {
        Some(it) => Ok(json!({ "string": { "wrapper": it.symbol } })),
        None => unsupported(format!("the unit '{name}' is not supported")),
    }
}

#[test]
fn a_unit_that_is_not_known_is_refused() {
    let length = |name| symbol(1, name).ok();
    assert!(length("meters").is_some());
    // It is the unit of another kind.
    assert!(length("kilograms").is_none());
}

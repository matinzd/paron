//! How the system shows a type and its values: `TypeDisplayRepresentation` and
//! `DisplayRepresentation`.

use serde_json::{Value, json};

use super::constants::Constant;
use super::{Problem, not_constant, unsupported, wrong};

/// Add the name of a type, from a `TypeDisplayRepresentation` or a text in its place.
pub(super) fn add_type_name(out: &mut Value, value: Constant<'_>) -> Result<(), Problem> {
    if value.is_text() {
        out["displayTypeName"] = value.localized()?;
        return Ok(());
    }
    if value.made_type() != Some("AppIntents.TypeDisplayRepresentation") {
        return not_constant("typeDisplayRepresentation");
    }
    let arguments: Vec<_> = value.arguments().collect();
    // Apple's tool takes a text that is alone in the call for the format too.
    if let [("name", name)] = arguments[..]
        && name.is_text()
    {
        out["numericFormatTypeName"] = name.localized()?;
    }
    for (label, value) in arguments {
        match label {
            "name" | "" | "stringLiteral" => {
                if !value.is_text() && value.made_type().is_none() {
                    return wrong(
                        "'TypeDisplayRepresentation' must be initialized with a call to its \
                         initializer",
                    );
                }
                out["displayTypeName"] = value.localized()?;
            }
            "numericFormat" => out["numericFormatTypeName"] = value.localized()?,
            "synonyms" => out["synonyms"] = value.texts(label)?,
            _ => {
                return unsupported(format!(
                    "the argument '{label}' of its name is not supported"
                ));
            }
        }
    }
    Ok(())
}

/// The title of a value, from a `DisplayRepresentation` or a text in its place.
pub(super) fn representation(value: Constant<'_>, name: &str) -> Result<Value, Problem> {
    if value.is_text() {
        return Ok(json!({ "title": value.localized()? }));
    }
    if value.made_type() != Some("AppIntents.DisplayRepresentation") {
        return wrong(format!(
            "'DisplayRepresentation' for key '{name}' must be directly initialized"
        ));
    }
    let mut out = json!({});
    for (label, value) in value.arguments() {
        match label {
            "title" | "" | "stringLiteral" => out["title"] = value.localized()?,
            "subtitle" => out[label] = value.localized()?,
            "synonyms" => {
                let texts = value.texts(label)?;
                if texts != json!([]) {
                    out[label] = texts;
                }
            }
            "image" => {
                if let Some(image) = image(value) {
                    out["image"] = image.clone();
                    out["imageV2"] = image;
                }
            }
            _ => {
                return unsupported(format!(
                    "the argument '{label}' of a title is not supported"
                ));
            }
        }
    }
    Ok(out)
}

/// A picture with a name. Apple's tool leaves out another one, and its style.
fn image(value: Constant<'_>) -> Option<Value> {
    let (label, name) = value.arguments().next()?;
    let name = name.literal()?;
    match label {
        "systemName" => Some(json!({ "systemImageName": { "_0": name } })),
        "named" => Some(json!({ "imageName": { "_0": name, "displayStyle": 0 } })),
        _ => None,
    }
}

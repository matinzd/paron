//! What an element of the document says for a property.

use super::{point, rect, text};
use crate::formats::xml::Element;
use crate::formats::xmlplist::decode_base64;
use crate::ib::nib::Value;

pub(super) fn id_of(element: &Element) -> Result<&str, String> {
    element
        .attribute("id")
        .ok_or_else(|| format!("a <{}> has no id", element.name))
}

/// A numeric attribute, if the element has it.
pub(in crate::ib) fn number_attribute(
    element: &Element,
    name: &str,
) -> Result<Option<f64>, String> {
    element
        .attribute(name)
        .map(|text| {
            text.parse()
                .map_err(|error| format!("<{}> has {name}=\"{text}\": {error}", element.name))
        })
        .transpose()
}

/// An inset, which the document gives as the edges of a rectangle: top, left,
/// bottom, right.
pub(super) fn inset(element: &Element, key: &str) -> Result<Option<Value>, String> {
    let Some(inset) = keyed(element, "inset", key) else {
        return Ok(None);
    };
    let edge = |name| number_attribute(inset, name).map(|edge| edge.unwrap_or(0.0));
    Ok(Some(rect(
        edge("minY")?,
        edge("minX")?,
        edge("maxY")?,
        edge("maxX")?,
    )))
}

pub(super) fn size_of(element: &Element, key: &str) -> Result<Option<Value>, String> {
    let Some(size) = keyed(element, "size", key) else {
        return Ok(None);
    };
    let side = |name| number_attribute(size, name).map(|side| side.unwrap_or(0.0));
    Ok(Some(point(side("width")?, side("height")?)))
}

/// A property that is text. One with a line break or a space at its end is in a
/// child of its own.
pub(super) fn text_of(element: &Element, key: &str) -> Result<Option<String>, String> {
    if let Some(text) = element.attribute(key) {
        return Ok(Some(text.to_string()));
    }
    let Some(child) = keyed(element, "string", key).or(keyed(element, "mutableString", key)) else {
        return Ok(None);
    };
    decoded(child)
        .map(Some)
        .map_err(|error| format!("the {key} of a <{}> {error}", element.name))
}

/// The text of an element. One that starts or ends with a space is in base64, without the
/// `=` at its end. `ibtool` finds no text in one that has them.
pub(super) fn decoded(element: &Element) -> Result<String, &'static str> {
    if element.attribute("base64-UTF8") != Some("YES") {
        return Ok(element.text.clone());
    }
    if element.text.contains('=') {
        return Ok(String::new());
    }
    decode_base64(&element.text)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(|text| text::as_written(&text))
        .ok_or("is not valid base64")
}

/// The child of a kind that gives the property `key`.
pub(super) fn keyed<'a>(element: &'a Element, kind: &'a str, key: &str) -> Option<&'a Element> {
    element.children_named(kind).find(|child| child.is_for(key))
}

/// The position of an attribute's value among its choices, where `|` separates two
/// names of one, unless it is the first,
/// which is what an object has already.
pub(super) fn choice(
    element: &Element,
    name: &str,
    choices: &[&str],
) -> Result<Option<Value>, String> {
    let Some(value) = element.attribute(name) else {
        return Ok(None);
    };
    match choices
        .iter()
        .position(|choice| choice.split('|').any(|name| name == value))
    {
        Some(0) => Ok(None),
        Some(position) => Ok(Some(Value::Small(position as u8))),
        None => Err(format!("{name}=\"{value}\" is not supported yet")),
    }
}

/// Whether an element says a property is nil, rather than saying nothing.
pub(super) fn is_nil(element: &Element, key: &str) -> bool {
    element.children_named("nil").any(|nil| nil.is_for(key))
}

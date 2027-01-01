//! The values that a document sets by the name of a property.

use super::{
    Graph, at, colour_of, controls, image_object, keyed, number, number_attribute, pair_text,
    rect_text, text_of,
};
use crate::formats::xml::{self, Element};
use crate::ib::nib::Value;

/// The properties an element sets by name, which the loader does last.
pub(super) fn runtime_attributes(
    graph: &mut Graph,
    element: &Element,
    object: usize,
) -> Result<(), String> {
    let declared = element
        .children_named("userDefinedRuntimeAttributes")
        .flat_map(|attributes| &attributes.children);
    controls::size_attribute(graph, element, object);
    for attribute in declared {
        let path = attribute
            .attribute("keyPath")
            .ok_or("a user-defined runtime attribute has no key path")?;
        let value = runtime_value(graph, attribute)
            .map_err(|error| format!("the runtime attribute '{path}': {error}"))?;
        graph.runtime_attribute(object, path, value);
    }
    Ok(())
}

fn runtime_value(graph: &mut Graph, attribute: &Element) -> Result<Value, String> {
    let text = attribute.attribute("value");
    // The rest are in a child of their own.
    let part = |name: &str| {
        let child = attribute
            .children
            .iter()
            .find(|child| child.is_for("value"))
            .ok_or("it has no value")?;
        number_attribute(child, name)?.ok_or_else(|| format!("its value has no {name}"))
    };
    let mut boxed = |kind, key, text: String| {
        let text = graph.string(&text);
        at(graph.add(
            "NSValue",
            vec![("NS.special", Value::Small(kind)), (key, at(text))],
        ))
    };
    Ok(match attribute.attribute("type").unwrap_or_default() {
        "nil" => Value::Nil,
        "boolean" => {
            let value = u8::from(text.is_some_and(xml::is_yes));
            at(graph.add("NSNumber", vec![("NS.intval", Value::Small(value))]))
        }
        "number" => {
            let value = part("value")?;
            let value = match keyed(attribute, "integer", "value") {
                Some(_) => ("NS.intval", number(value as i64)),
                None => ("NS.dblval", Value::Double(value)),
            };
            at(graph.add("NSNumber", vec![value]))
        }
        "string" => {
            let text = text_of(attribute, "value")?.unwrap_or_default();
            let is_mutable = keyed(attribute, "mutableString", "value").is_some();
            let class = match is_mutable && text.contains(|letter| letter < ' ') {
                true => "NSMutableString",
                false => "NSString",
            };
            let bytes = Value::Bytes(text.into_bytes());
            at(graph.add(class, vec![("NS.bytes", bytes)]))
        }
        "point" => boxed(1, "NS.pointval", pair_text(part("x")?, part("y")?)),
        "size" => boxed(2, "NS.sizeval", pair_text(part("width")?, part("height")?)),
        "rect" => boxed(
            3,
            "NS.rectval",
            rect_text((part("x")?, part("y")?, part("width")?, part("height")?)),
        ),
        "range" => {
            let mut whole = |name| {
                let value = number(part(name)? as i64);
                Ok::<_, String>(at(graph.add("NSNumber", vec![("NS.intval", value)])))
            };
            let (length, location) = (whole("length")?, whole("location")?);
            at(graph.add(
                "NSValue",
                vec![
                    ("NS.special", Value::Small(4)),
                    ("NS.rangeval.length", length),
                    ("NS.rangeval.location", location),
                ],
            ))
        }
        "color" => at(colour_of(graph, attribute, "value")?.ok_or("it has no colour")?),
        "image" => at(image_object(
            graph,
            attribute,
            text.ok_or("it names no image")?,
            attribute.attribute("catalog"),
            false,
        )?),
        other => return Err(format!("the type '{other}' is not supported yet")),
    })
}

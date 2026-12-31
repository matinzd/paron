//! Image views, images and symbols.

use super::{
    Attributes, Graph, Look, at, choice, describe_colour, described_colour, font_size, keyed,
    number, number_attribute, text_style, variation,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

pub(super) fn image_view_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let image = image_of(graph, element, "image")?;
    attributes.extend(image.map(|image| ("UIImage", at(image))));
    let highlighted = image_of(graph, element, "highlightedImage")?;
    attributes.extend(highlighted.map(|image| ("UIHighlightedImage", at(image))));
    if element.attribute("highlighted") == Some("YES") {
        attributes.push(("UIHighlighted", Value::Double(1.0)));
    }
    if element.attribute("adjustsImageSizeForAccessibilityContentSizeCategory") == Some("YES") {
        attributes.push((
            "UIAdjustsImageSizeForAccessibilityContentSizeCategory",
            Value::Empty,
        ));
    }
    let symbol = symbol_configuration(graph, element, "preferredSymbolConfiguration")?;
    attributes.extend(symbol.map(|symbol| ("UIPreferredSymbolConfiguration", at(symbol))));
    if element.attribute("adjustsImageWhenAncestorFocused") == Some("YES") {
        attributes.push(("UIAdjustsImageWhenAncestorFocused", Value::Empty));
    }
    Ok(())
}

/// The image an element names for `key`, in an attribute or in a reference that
/// also says how to draw it.
pub(super) fn image_of(
    graph: &mut Graph,
    element: &Element,
    key: &str,
) -> Result<Option<usize>, String> {
    if let Some(name) = element.attribute(key) {
        let catalogue = variation::catalogue(element, key);
        return image_object(graph, element, name, catalogue, false).map(Some);
    }
    let Some(reference) = keyed(element, "imageReference", key) else {
        return Ok(None);
    };
    let name = reference
        .attribute("image")
        .ok_or_else(|| format!("the {key} names no image"))?;
    let catalogue = reference.attribute("catalog");
    image_object(graph, reference, name, catalogue, true).map(Some)
}

/// Whether the document has the image itself, as some old ones do. `ibtool` does not copy
/// it into the nib.
pub(super) fn is_inside(image: &Element) -> bool {
    keyed(image, "mutableData", "keyedArchiveRepresentation").is_some()
}

/// An image that `element` names, which the loader finds by that name: one of the
/// program's, or a symbol of the system. A reference also says how to draw a symbol.
pub(super) fn image_object(
    graph: &mut Graph,
    element: &Element,
    name: &str,
    catalogue: Option<&str>,
    is_reference: bool,
) -> Result<usize, String> {
    // An element that names two images has one `catalog` for both, so the
    // document's resources can say that this one is not in it.
    let described = graph.context.resources.and_then(|resources| {
        resources
            .children_named("image")
            .find(|image| image.attribute("name") == Some(name))
    });
    let name = match described.is_some_and(is_inside) {
        true => "_IBBrokenImage_",
        false => name,
    };
    let described = described.map(|image| image.attribute("catalog"));
    let is_system = catalogue == Some("system") && described.is_none_or(|of| of == catalogue);
    let name = at(graph.string(name));
    // The loader takes the size from the image itself.
    let size = if is_system { 0.0 } else { 1.0 };
    let mut attributes = vec![
        ("UIImageWidth", Value::Number(size)),
        ("UIImageHeight", Value::Number(size)),
        ("UIResourceName", name.clone()),
        (
            "UISystemSymbolResourceName",
            if is_system { name } else { Value::Nil },
        ),
    ];
    let mut scale = None;
    let mut colours = Vec::new();
    if is_reference && is_system {
        if let Some(value) = number_attribute(element, "variableValue")? {
            attributes.push(("UIImageVariableValue", Value::Double(value)));
        }
        scale = symbol_scale(element, "symbolScale")?;
        // `ibtool` leaves the other modes out.
        match element.attribute("renderingMode") {
            Some("original") => attributes.push(("UIRenderingMode", Value::Small(1))),
            Some("template") => attributes.push(("UIRenderingMode", Value::Small(2))),
            Some("hierarchical") => colours = hierarchical_colours(graph, element)?,
            _ => {}
        }
    }
    // Equal images are one object, with one configuration that no other object shares.
    let look = Look {
        attributes,
        scale,
        colours,
    };
    if let Some((_, image)) = graph.images.iter().find(|(other, _)| *other == look) {
        return Ok(*image);
    }
    let mut symbol = Attributes::new();
    symbol.extend(look.scale.clone().map(|scale| ("UISymbolScale", scale)));
    if !look.colours.is_empty() {
        let colours = graph.collection("NSArray", &look.colours);
        symbol.extend([
            ("UIHierarchicalColors", at(colours)),
            ("UIDerivativeHierarchicalColors", Value::Flag),
            ("UISpecifiedPrefersMulticolor", Value::Empty),
            ("UIPrefersMulticolor", Value::Flag),
            ("UISpecifiedPrefersMonochrome", Value::Empty),
            ("UIPrefersMonochrome", Value::Flag),
        ]);
    }
    let symbol = match symbol.is_empty() {
        true => Value::Nil,
        false => at(graph.add("UIImageSymbolConfiguration", symbol)),
    };
    let mut attributes = look.attributes.clone();
    attributes.push(("UISymbolImageConfiguration", symbol));
    attributes.push(("UIResourceCatalogName", Value::Nil));
    let image = graph.add("UIImageNibPlaceholder", attributes);
    graph.images.push((look, image));
    Ok(image)
}

/// The colours of the layers of a symbol, the first one for the layer in front.
fn hierarchical_colours(graph: &mut Graph, reference: &Element) -> Result<Vec<usize>, String> {
    let colours = reference.children_named("hierarchicalColors");
    let colours = colours.flat_map(|colours| colours.children_named("color"));
    colours
        .map(|colour| {
            let place = graph.context.colour_place();
            let (name, colour) = describe_colour(graph, colour, None, place)?;
            Ok(described_colour(graph, name, &colour))
        })
        .collect()
}

fn symbol_scale(element: &Element, name: &str) -> Result<Option<Value>, String> {
    match element.attribute(name) {
        Some("default") => Ok(Some(number(-1))),
        _ => choice(element, name, &["unspecified", "small", "medium", "large"]),
    }
}

/// Whether a `<preferredSymbolConfiguration>` says anything. An empty one is not in the nib.
pub(super) fn asks_for_a_symbol(symbol: &Element) -> bool {
    let has = |name: &str| {
        symbol
            .attribute(name)
            .is_some_and(|value| value != "unspecified")
    };
    let kind = symbol.attribute("configurationType");
    matches!(kind, Some("font" | "pointSize")) || has("scale") || has("weight")
}

const SYMBOL_WEIGHTS: [&str; 10] = [
    "unspecified",
    "ultraLight",
    "thin",
    "light",
    "regular",
    "medium",
    "semibold",
    "bold",
    "heavy",
    "black",
];

/// The size and weight an element asks for its symbols in.
pub(super) fn symbol_configuration(
    graph: &mut Graph,
    element: &Element,
    key: &str,
) -> Result<Option<usize>, String> {
    let symbol = keyed(element, "preferredSymbolConfiguration", key);
    let Some(symbol) = symbol.filter(|symbol| asks_for_a_symbol(symbol)) else {
        return Ok(None);
    };
    let kind = symbol.attribute("configurationType");
    let mut attributes = Vec::new();
    let scale = symbol_scale(symbol, "scale")?;
    attributes.extend(scale.map(|scale| ("UISymbolScale", scale)));
    let mut weight = choice(symbol, "weight", &SYMBOL_WEIGHTS)?;
    let mut size = number_attribute(symbol, "pointSize")?.filter(|_| kind == Some("pointSize"));
    let font = symbol.child("fontDescription");
    if let Some(font) = font.filter(|_| kind == Some("font")) {
        if let Some(style) = font.attribute("style") {
            let (style, ..) = text_style(style)?;
            let own_weight = match style {
                "UICTFontTextStyleHeadline" => 6,
                _ => 4,
            };
            let weight = weight.unwrap_or(Value::Small(own_weight));
            attributes.push(("UISymbolWeight", weight));
            attributes.push(("UITextStyle", at(graph.string(style))));
            return Ok(Some(graph.add("UIImageSymbolConfiguration", attributes)));
        }
        size = match font.attribute("type") {
            // The other fonts of the system have 12 when they give no size.
            Some("italicSystem") => number_attribute(font, "pointSize")?,
            _ => Some(font_size(Some(font), 0.0)?),
        };
        let of_font = match font.attribute("type") {
            Some("boldSystem") => Some(Value::Small(7)),
            Some("system") => choice(font, "weight", &SYMBOL_WEIGHTS)?,
            // Also for a bold font that the document names.
            Some("italicSystem") | None => None,
            Some(other) => return Err(format!("the font type '{other}' is not supported yet")),
        };
        weight = weight.or(of_font).or(Some(Value::Small(4)));
    }
    if let Some(size) = size.filter(|size| *size != 0.0) {
        attributes.push(("UIPointSize", Value::Number(size as f32)));
    }
    attributes.extend(weight.map(|weight| ("UISymbolWeight", weight)));
    Ok(Some(graph.add("UIImageSymbolConfiguration", attributes)))
}

/// `contentMode="left"` and friends, as UIRuntime's numbers. Xcode writes one of them with a
/// capital letter. `ibtool` ignores a name that it does not know.
pub(super) fn content_mode(name: &str) -> Option<u8> {
    Some(match name {
        "scaleToFill" => 0,
        "scaleAspectFit" => 1,
        "scaleAspectFill" => 2,
        "redraw" => 3,
        "center" => 4,
        "top" => 5,
        "bottom" => 6,
        "left" => 7,
        "right" => 8,
        "TopLeft" => 9,
        "topRight" => 10,
        "bottomLeft" => 11,
        "bottomRight" => 12,
        _ => return None,
    })
}

//! Text fields.

use super::text::attributed_text;
use super::{
    Attributes, Graph, at, choice, colour_of, control_attributes, font_object, image_of, input,
    label_colour, point, text, text_alignment, text_of, truth,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

pub(super) fn text_field_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let is = |name: &str| element.attribute(name) == Some("YES");
    control_attributes(graph, element, attributes)?;
    // The text of such a field has the font and the colour, and the field itself has none.
    let source = graph.context.text_source();
    let is_attributed = text::takes_attributed(element, source);
    let attributed = match text::has_attributed(element, source) {
        true => attributed_text(graph, element, "attributedText")?,
        false => None,
    };
    if is("adjustsFontForContentSizeCategory") {
        attributes.push(("UIAdjustsFontForContentSizeCategory", Value::Empty));
    }

    let font = match is_attributed {
        true => attributed.as_ref().and_then(|text| text.first("NSFont")),
        false => Some(font_object(graph, element.child("fontDescription"), 12.0)?),
    };
    attributes.extend(font.map(|font| ("UIFont", at(font))));
    if let Some(placeholder) = text_of(element, "placeholder")? {
        attributes.push((
            "UIPlaceholder",
            at(graph.text(element, "placeholder", &placeholder)?),
        ));
    }
    let alignment = match is_attributed {
        true => attributed.as_ref().and_then(|text| text.alignment()),
        false => Some(text_alignment(element)),
    };
    attributes.push(("UITextAlignment", Value::Small(alignment.unwrap_or(0))));
    let colour = match (is_attributed, &attributed) {
        (true, Some(attributed)) => {
            let text = attributed.field_object(graph)?;
            attributes.push(("UIAttributedText", at(text)));
            let text = text::mutable_string(graph, &attributed.text());
            attributes.push(("UIText", at(text)));
            attributed.first("NSColor")
        }
        (true, None) => None,
        (false, _) => {
            if let Some(text) = text_of(element, "text")?.filter(|text| !text.is_empty()) {
                attributes.push(("UIText", at(graph.text(element, "text", &text)?)));
            }
            let colour = colour_of(graph, element, "textColor")?;
            Some(colour.unwrap_or_else(|| label_colour(graph)))
        }
    };
    attributes.extend(colour.map(|colour| ("UITextColor", at(colour))));
    let background = image_of(graph, element, "background")?;
    attributes.extend(background.map(|image| ("UITextFieldBackground", at(image))));
    let disabled = image_of(graph, element, "disabledBackground")?;
    attributes.extend(disabled.map(|image| ("UITextFieldDisabledBackground", at(image))));
    let border = choice(
        element,
        "borderStyle",
        &["none", "line", "bezel", "roundedRect"],
    )?;
    attributes.extend(border.map(|border| ("UIBorderStyle", border)));
    if is("clearsOnBeginEditing") {
        attributes.push(("UIClearsOnBeginEditing", Value::Empty));
    }
    if element.attribute("adjustsFontSizeToFit") != Some("NO") {
        attributes.push(("UIAdjustsFontSizeToFit", Value::Empty));
    }
    if is("allowsEditingTextAttributes") {
        attributes.push(("UIAllowsEditingTextAttributes", Value::Empty));
    }
    let minimum = element
        .attribute("minimumFontSize")
        .and_then(|size| size.parse::<f32>().ok())
        .filter(|size| *size > 0.0);
    attributes.extend(minimum.map(|size| ("UIMinimumFontSize", Value::Number(size))));
    let clear_button = choice(
        element,
        "clearButtonMode",
        &["never", "whileEditing", "unlessEditing", "always"],
    )?;
    attributes.extend(clear_button.map(|mode| ("UIClearButtonMode", mode)));
    attributes.push(("UIClearButtonOffset", point(3.0, 1.0)));
    input::traits(graph, element, attributes)?;
    attributes.push((
        "UIDisableTextColorUpdateOnTraitCollectionChange",
        truth(attributed.is_none()),
    ));
    if element.attribute("borderStyle") == Some("roundedRect") || background.is_some() {
        attributes.push(("UIRoundedRectBackgroundCornerRadius", Value::Double(0.0)));
    }
    Ok(())
}

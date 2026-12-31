//! Labels, and the alignment of their text.

use super::text::attributed_text;
use super::{
    Attributes, Graph, at, black, colour_of, font_object, font_size, is_nil, keyed, label_colour,
    number, number_attribute, plain_font, point, size_of, text_of,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

pub(super) fn label_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let is = |name: &str| element.attribute(name) == Some("YES");
    let is_attributed = is("usesAttributedText");
    let attributed = match is_attributed {
        true => attributed_text(graph, element, "attributedText")?,
        false => None,
    };
    let text = match &attributed {
        Some(attributed) => Some(graph.string(&attributed.text())),
        None if is_attributed => None,
        None => match text_of(element, "text")? {
            Some(text) => Some(graph.text(element, "text", &text)?),
            None => None,
        },
    };
    let text = text.map_or(Value::Nil, at);
    attributes.push(("UIText", text));
    if is("adjustsFontForContentSizeCategory") {
        attributes.push(("UIAdjustsFontForContentSizeCategory", Value::Empty));
    }
    if is("showsExpansionTextWhenTruncated") {
        attributes.push(("UIShowsExpansionTextWhenTruncated", Value::Empty));
    }
    let (font, colour) = match &attributed {
        Some(text) => (
            at(match text.first("NSFont") {
                Some(font) => font,
                None => plain_font(graph),
            }),
            text.first_colour(),
        ),
        None if is_attributed => (Value::Nil, None),
        None => (
            at(font_object(graph, element.child("fontDescription"), 17.0)?),
            colour_of(graph, element, "textColor")?,
        ),
    };
    attributes.push(("UIFont", font));
    let colour = colour.unwrap_or_else(|| label_colour(graph));
    attributes.push(("UITextColor", at(colour)));
    if !is_nil(element, "highlightedColor") {
        let highlighted = match colour_of(graph, element, "highlightedColor")? {
            Some(colour) => colour,
            None => black(graph),
        };
        attributes.push(("UIHighlightedColor", at(highlighted)));
    }
    if let Some(colour) = colour_of(graph, element, "shadowColor")? {
        attributes.push(("UIShadowColor", at(colour)));
    }
    let offset = size_of(element, "shadowOffset")?.unwrap_or(point(0.0, -1.0));
    if offset != point(0.0, 0.0) {
        attributes.push(("UIShadowOffset", offset));
    }
    if let Some(lines) = number_attribute(element, "numberOfLines")? {
        attributes.push(("UINumberOfLines", number(lines as i64)));
    }
    match element.attribute("baselineAdjustment") {
        Some("alignBaselines") => {}
        Some("none") => attributes.push(("UIBaselineAdjustment", Value::Small(2))),
        _ => attributes.push(("UIBaselineAdjustment", Value::Small(1))),
    }
    let mut minimum_scale = None;
    if element.attribute("adjustsFontSizeToFit") != Some("NO") {
        attributes.push(("UIAdjustsFontSizeToFit", Value::Empty));
        // The document gives either; the label wants both.
        let size = match &attributed {
            Some(text) => text.font_size(graph).unwrap_or(17.0),
            None if is_attributed => 17.0,
            None => font_size(element.child("fontDescription"), 17.0)?,
        };
        let scale = number_attribute(element, "minimumScaleFactor")?.filter(|scale| *scale > 0.0);
        let minimum = number_attribute(element, "minimumFontSize")?.filter(|size| *size > 0.0);
        minimum_scale = scale.or(minimum.map(|minimum| minimum / size));
        // Without a font there is no size to scale.
        let has_font = !is_attributed || attributed.is_some();
        // Interface Builder has a scaled size in quarters of a point.
        let quarters = |scale: f64| (f64::from(scale as f32) * size * 4.0).round() / 4.0;
        let scaled = scale.map(|scale| has_font.then(|| quarters(scale)));
        if let Some(size) = scaled.unwrap_or(minimum).filter(|size| *size > 0.0) {
            attributes.push(("UIMinimumFontSize", Value::Number(size as f32)));
        }
    }
    let line_break = match element.attribute("lineBreakMode") {
        Some("wordWrap") => 0,
        Some("characterWrap") => 1,
        Some("clip") => 2,
        Some("headTruncation") => 3,
        Some("middleTruncation") => 5,
        _ => 4,
    };
    if line_break != 4 {
        attributes.push(("UILineBreakMode", Value::Small(line_break)));
    }
    let strategy = keyed(element, "lineBreakStrategy", "lineBreakStrategy")
        .filter(|strategy| strategy.attribute("standard") != Some("YES"))
        .map(|strategy| {
            let bit = |name, bit| u8::from(strategy.attribute(name) == Some("YES")) * bit;
            bit("pushOut", 1) | bit("hangulWordPriority", 2)
        });
    attributes.extend(strategy.map(|bits| ("UILineBreakStrategy", Value::Small(bits))));
    let alignment = match &attributed {
        Some(text) => text.alignment().unwrap_or(4),
        None if is_attributed => 0,
        None => text_alignment(element),
    };
    attributes.push(("UITextAlignment", Value::Small(alignment)));
    if element.attribute("enabled") == Some("NO") {
        attributes.push(("UIEnabled", Value::Flag));
    }
    if let Some(text) = &attributed {
        let text = text.label_object(graph, element, line_break, strategy)?;
        attributes.push(("UIAttributedText", at(text)));
    }
    if is("enablesMarqueeWhenAncestorFocused") {
        attributes.push(("UIEnablesMarqueeWhenAncestorFocused", Value::Empty));
    }
    if let Some(scale) = minimum_scale {
        attributes.push(("UIMinimumScaleFactor", Value::Number(scale as f32)));
    }
    if is("adjustsLetterSpacingToFitWidth") {
        attributes.push(("UIAdjustsLetterSpacingToFit", Value::Empty));
    }
    if let Some(width) =
        number_attribute(element, "preferredMaxLayoutWidth")?.filter(|width| *width > 0.0)
    {
        attributes.push(("UIPreferredMaxLayoutWidth", Value::Number(width as f32)));
    }
    attributes.push((
        "UIDisableUpdateTextColorOnTraitCollectionChange",
        if is_attributed || is_nil(element, "textColor") {
            Value::Flag
        } else {
            Value::Empty
        },
    ));
    if element.attribute("sizingRule") == Some("oversize") {
        attributes.push(("UILetterformAwareSizingRule", Value::Small(1)));
    }
    Ok(())
}

/// `textAlignment`, as `NSTextAlignment`'s numbers.
pub(super) fn text_alignment(element: &Element) -> u8 {
    match element.attribute("textAlignment") {
        Some("center") => 1,
        Some("right") => 2,
        Some("justified") => 3,
        Some("natural") => 4,
        _ => 0,
    }
}

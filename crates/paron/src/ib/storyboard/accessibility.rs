//! What a view says to VoiceOver and to the tests of an app.

use super::{Graph, at, keyed, number, text_of};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// What an element tells assistive technology, and tests that look for it.
pub(super) fn accessibility(
    graph: &mut Graph,
    element: &Element,
    object: usize,
) -> Result<(), String> {
    /// The bit each trait is, in `UIAccessibilityTraits`.
    const TRAITS: [(&str, i64); 16] = [
        ("button", 1),
        ("link", 1 << 1),
        ("image", 1 << 2),
        ("selected", 1 << 3),
        ("playsSound", 1 << 4),
        ("keyboardKey", 1 << 5),
        ("staticText", 1 << 6),
        ("summaryElement", 1 << 7),
        ("notEnabled", 1 << 8),
        ("updatesFrequently", 1 << 9),
        ("searchField", 1 << 10),
        ("startsMediaSession", 1 << 11),
        ("adjustable", 1 << 12),
        ("allowsDirectInteraction", 1 << 13),
        ("causesPageTurn", 1 << 14),
        ("header", 1 << 16),
    ];
    /// The elements that a `.strings` file can translate the accessibility texts of.
    const TRANSLATED: [&str; 11] = [
        "button",
        "imageView",
        "label",
        "pickerView",
        "progressView",
        "slider",
        "switch",
        "tableViewCell",
        "textField",
        "textView",
        "view",
    ];
    let Some(settings) = keyed(element, "accessibility", "accessibilityConfiguration") else {
        return Ok(());
    };
    let is_translated = TRANSLATED.contains(&element.name.as_str());
    // The misspelling is in the format.
    let mut attributes = vec![("UIAccessibileObject", at(object))];
    for (name, key) in [
        ("hint", "UIAccessibilityHint"),
        ("identifier", "UIAccessibilityIdentifier"),
        ("label", "UIAccessibilityLabel"),
    ] {
        if let Some(text) = text_of(settings, name)? {
            let text = match name {
                "hint" if is_translated => graph.text(element, "accessibilityHint", &text)?,
                "label" if is_translated => graph.text(element, "accessibilityLabel", &text)?,
                _ => graph.string(&text),
            };
            attributes.push((key, at(text)));
        }
    }
    if let Some(traits) = settings.child("accessibilityTraits") {
        let bits = TRAITS
            .iter()
            .filter(|(name, _)| traits.attribute(name) == Some("YES"))
            .map(|(_, bit)| bit)
            .sum();
        let bits = graph.add("NSNumber", vec![("NS.intval", number(bits))]);
        attributes.push(("UIAccessibilityTraits", at(bits)));
    }
    if let Some(is_element) = keyed(settings, "bool", "isElement") {
        let value = u8::from(is_element.attribute("value") == Some("YES"));
        let value = graph.add("NSNumber", vec![("NS.intval", Value::Small(value))]);
        attributes.push(("UIIsAccessibilityElement", at(value)));
    }
    let settings = graph.add("UIRuntimeAccessibilityConfiguration", attributes);
    graph.accessibility.push(settings);
    Ok(())
}

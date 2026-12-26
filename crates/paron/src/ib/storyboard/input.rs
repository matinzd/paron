//! Where the user types: text views and search bars, and the keyboard they get.

use super::{
    Attributes, ColourName, Graph, Scope, VIEW_PARTS, at, boolean, choice, colour_attributes,
    colour_of, decoded, font_object, image_of, inlined, keyed, label_colour, named_colour,
    number_attribute, read_colour, refuse_others, scroll, text, text_alignment, text_of, tint,
};
use crate::formats::xml::Element;
use crate::ib::colour::{self, Colour};
use crate::ib::nib::Value;

const THREE_WAY: &[&str] = &["default", "no", "yes"];

/// The settings of the keyboard, each with the values it has.
const KEYBOARD: [(&str, &str, &[&str]); 6] = [
    (
        "autocapitalizationType",
        "UIAutocapitalizationType",
        &["none", "words", "sentences", "allCharacters"],
    ),
    ("autocorrectionType", "UIAutocorrectionType", THREE_WAY),
    ("spellCheckingType", "UISpellCheckingType", THREE_WAY),
    (
        "keyboardAppearance",
        "UIKeyboardAppearance",
        &["default", "alert|dark", "light"],
    ),
    (
        "keyboardType",
        "UIKeyboardType",
        &[
            "default",
            "alphabet",
            "numbersAndPunctuation",
            "URL",
            "numberPad",
            "phonePad",
            "namePhonePad",
            "emailAddress",
            "decimalPad",
            "twitter",
            "webSearch",
            "ASCIICapableNumberPad",
        ],
    ),
    (
        "returnKeyType",
        "UIReturnKeyType",
        &[
            "default",
            "go",
            "google",
            "join",
            "next",
            "route",
            "search",
            "send",
            "yahoo",
            "done",
            "emergencyCall",
            "continue",
        ],
    ),
];

/// Which keyboard a text field, a text view or a search bar gets, and what it does to what
/// is typed. Each writes the settings of the keyboard in its own order.
pub(super) fn traits(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let traits = element.child("textInputTraits");
    let is_yes = |name| traits.is_some_and(|traits| traits.attribute(name) == Some("YES"));
    let value = |name, choices| match traits {
        Some(traits) => choice(traits, name, choices),
        None => Ok(None),
    };
    let is_search_bar = element.name == "searchBar";
    let is_text_view = element.name == "textView";
    let is_secure = is_yes("secureTextEntry");
    let order = match element.name.as_str() {
        "searchBar" => [4, 2, 1, 0, 3, 5],
        "textView" => [0, 1, 2, 4, 3, 5],
        _ => [0, 1, 2, 3, 4, 5],
    };
    for (name, key, choices) in order.map(|setting| KEYBOARD[setting]) {
        let value = value(name, choices)?;
        let value = match name {
            // A password is not corrected, whatever the document says.
            "autocorrectionType" if is_secure && !is_search_bar => Some(Value::Small(1)),
            // A new text view starts sentences with a capital letter, and a password none.
            "autocapitalizationType" if is_text_view => match value {
                Some(Value::Small(2)) if !is_secure => None,
                _ if is_secure => Some(Value::Small(0)),
                value => value.or(Some(Value::Small(0))),
            },
            _ => value,
        };
        attributes.extend(value.map(|value| (key, value)));
    }
    for (name, key) in [
        (
            "enablesReturnKeyAutomatically",
            "UIEnablesReturnKeyAutomatically",
        ),
        ("secureTextEntry", "UISecureTextEntry"),
    ] {
        if is_yes(name) || is_search_bar {
            attributes.push((key, boolean(is_yes(name))));
        }
    }
    if let Some(content) = traits.and_then(|traits| traits.attribute("textContentType")) {
        attributes.push(("UITextContentType", at(graph.string(content))));
    }
    for (name, key) in [
        ("smartInsertDeleteType", "UITextSmartInsertDeleteType"),
        ("smartQuotesType", "UITextSmartQuotesType"),
        ("smartDashesType", "UITextSmartDashesType"),
    ] {
        let value = value(name, THREE_WAY)?;
        attributes.extend(value.map(|value| (key, value)));
    }
    if is_secure && !is_search_bar {
        attributes.push(("UITextInlinePredictionType", Value::Small(1)));
    }
    Ok(())
}

/// The bits of `UIDataDetectorTypes`.
const DETECTORS: [(&str, u8); 7] = [
    ("phoneNumber", 1),
    ("link", 2),
    ("address", 4),
    ("calendarEvent", 8),
    ("shipmentTrackingNumber", 16),
    ("flightNumber", 32),
    ("lookupSuggestion", 64),
];

/// What a view finds in its text to tap on, if the document says it.
pub(super) fn detectors(element: &Element) -> Option<u8> {
    let types = keyed(element, "dataDetectorType", "dataDetectorTypes")?;
    let found = DETECTORS
        .iter()
        .filter(|(name, _)| types.attribute(name) == Some("YES"));
    Some(found.map(|(_, bit)| bit).sum())
}

/// What a text view has after what every view has. It scrolls, too.
pub(super) fn text_view(
    graph: &mut Graph,
    scope: &Scope,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let known = ["fontDescription", "textInputTraits", "dataDetectorType"];
    refuse_others(element, &[&VIEW_PARTS[..], &known].concat(), &["text"])?;
    scroll::attributes(graph, element, attributes)?;
    let is = |name: &str, value: &str| element.attribute(name) == Some(value);

    // One that takes attributed text has no other text, font or colour.
    let source = graph.context.text_source();
    let is_attributed = text::takes_attributed(element, source);
    let attributed = match text::has_attributed(element, source) {
        true => text::attributed_text(graph, element, "attributedText")?,
        false => None,
    };
    let attributed = attributed.filter(|text| !text.text().is_empty());
    let (font, colour, alignment) = match (is_attributed, &attributed) {
        (true, Some(attributed)) => {
            let text = text::long_string(graph, &attributed.text());
            attributes.push(("UIText", at(text)));
            attributes.push(("UIAttributedText", at(attributed.view_object(graph)?)));
            let alignment = attributed.alignment().unwrap_or(4);
            (
                attributed.first_font(),
                attributed.first_colour(),
                alignment,
            )
        }
        (true, None) => (None, Some(label_colour(graph)), 4),
        (false, _) => {
            let font = font_object(graph, element.child("fontDescription"), 17.0)?;
            let colour = colour_of(graph, element, "textColor")?;
            let alignment = text_alignment(element);
            if let Some(text) = text_of(element, "text")?.filter(|text| !text.is_empty()) {
                let (string, styled) = view_text(graph, element, &text)?;
                attributes.push(("UIText", at(string)));
                let look = text::plain(graph, styled, font, colour, alignment);
                attributes.push(("UIAttributedText", at(look)));
            }
            (Some(font), colour, alignment)
        }
    };
    for (name, key) in [
        (
            "allowsEditingTextAttributes",
            "UIAllowsEditingTextAttributes",
        ),
        (
            "adjustsFontForContentSizeCategory",
            "UIAdjustsFontForContentSizeCategory",
        ),
    ] {
        if is(name, "YES") {
            attributes.push((key, Value::Empty));
        }
    }
    attributes.extend(font.map(|font| ("UIFont", at(font))));
    attributes.extend(colour.map(|colour| ("UITextColor", at(colour))));
    attributes.push(("UITextAlignment", Value::Small(alignment)));
    if is("editable", "NO") {
        attributes.push(("UIEditable", Value::Flag));
    }
    let detectors = detectors(element).unwrap_or(0);
    if detectors != 0 {
        attributes.push(("UIDataDetectorTypes", Value::Small(detectors)));
    }
    if is("selectable", "NO") {
        attributes.push(("UISelectable", Value::Flag));
    }
    if is("findInteractionEnabled", "YES") {
        attributes.push(("UIFindInteractionEnabled", Value::Empty));
    }
    traits(graph, element, attributes)?;
    let text_kit = match element.attribute("layoutManager") {
        Some("textKit1") => Some(1),
        Some("textKit2") => Some(2),
        _ => None,
    };
    attributes.extend(text_kit.map(|kind| ("UITextViewTextKitCodingFlavor", Value::Small(kind))));

    let highlight = highlight(graph, scope, element)?;
    attributes.push(("UITextHighlightAttributes", at(highlight)));
    let input = element.child("textInputTraits");
    if input.is_some_and(|input| input.attribute("secureTextEntry") == Some("YES")) {
        attributes.push(("UITextMathExpressionCompletionType", Value::Small(1)));
        attributes.push(("UITextAllowsTextAnimationsType", Value::Small(1)));
    }
    attributes.push(("UITextAllowsNumberPadPopover", Value::Empty));
    Ok(())
}

/// The text of a text view: as it is, and as its attributed text has it.
///
/// `ibtool` does not translate the text of a class of the app. It tells texts apart by their
/// pointers, so a short text is one object for all the text views of a nib, with the
/// translation of the first one. A longer text has no translation in the attributed text.
fn view_text(graph: &mut Graph, element: &Element, text: &str) -> Result<(usize, usize), String> {
    let is_short = is_in_pointer(text);
    if let (true, Some(string)) = (is_short, graph.short_texts.get(text)) {
        return Ok((*string, *string));
    }
    let is_translated = graph.context.is_base && element.attribute("customClass").is_none();
    let string = match is_translated {
        true => graph.text(element, "text", text)?,
        false => text::long_string(graph, text),
    };
    if is_short {
        graph.short_texts.insert(text.to_string(), string);
        return Ok((string, string));
    }
    Ok((string, text::long_string(graph, text)))
}

/// Whether macOS keeps a text in the pointer to it, and not in memory of its own.
fn is_in_pointer(text: &str) -> bool {
    /// The characters by how often they are used. Texts of the first half can be longer.
    const COMMON: &str = "eilotrm.apdnsIc ufkMShjTRxgC4013bDNvwyUL2O856P-B79AFKEWV_zGJ/HYX";
    let is_of = |characters: &str| text.chars().all(|character| characters.contains(character));
    match text.len() {
        0..=7 => text.is_ascii(),
        8..=9 => is_of(COMMON),
        10..=11 => is_of(&COMMON[..32]),
        _ => false,
    }
}

/// How a text view shows a text that is highlighted: in its tint, or else in the one of the
/// view it is in. `ibtool` does not look further than that.
fn highlight(graph: &mut Graph, scope: &Scope, element: &Element) -> Result<usize, String> {
    let holder = element.attribute("id");
    let holder = holder.and_then(|id| scope.text_view_holders.get(id));
    let mut colour = tint(graph, scope, element)?;
    if let (None, Some(holder)) = (colour, holder) {
        colour = tint(graph, scope, holder)?;
    }
    let mut system = |name| {
        let colour = colour::system(name).ok_or("a colour of a highlighted text is not known")?;
        Ok::<_, String>(named_colour(graph, name, colour.components, colour.alpha))
    };
    let colour = match colour {
        Some(colour) => colour,
        None => system("systemBlueColor")?,
    };
    let outline = system("secondarySystemFillColor")?;
    let entries = [
        graph.string("NSColor"),
        colour,
        graph.string("NSTextHighlightOutlineColor"),
        outline,
    ];
    // Each text view has one of its own.
    Ok(graph.push("NSDictionary", inlined(&entries), false))
}

/// What a search bar has after what every view has.
pub(super) fn search_bar(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let known = ["textInputTraits", "scopeButtonTitles"];
    let keys = [
        "text",
        "placeholder",
        "prompt",
        "backgroundImage",
        "scopeBarBackgroundImage",
        "searchTextPositionAdjustment",
        "searchFieldBackgroundPositionAdjustment",
    ];
    refuse_others(element, &[&VIEW_PARTS[..], &known].concat(), &keys)?;
    let is = |name: &str, value: &str| element.attribute(name) == Some(value);

    let styles = ["default", "black|blackOpaque", "blackTranslucent"];
    let style = choice(element, "barStyle", &styles)?;
    attributes.extend(style.map(|style| ("UIBarStyle", style)));
    for (name, key) in [
        ("showsCancelButton", "UIShowsCancelButton"),
        ("showsBookmarkButton", "UIShowsBookmarkButton"),
        ("showsScopeBar", "UIShowsScopeBar"),
        ("showsSearchResultsButton", "UIShowSearchResultsButton"),
    ] {
        if is(name, "YES") {
            attributes.push((key, Value::Empty));
        }
    }
    let translucence = if is("translucent", "NO") { 2 } else { 1 };
    attributes.push(("UISearchBarTranslucence", Value::Small(translucence)));

    if let Some(titles) = element.child("scopeButtonTitles") {
        let titles: Vec<usize> = titles
            .children
            .iter()
            .enumerate()
            .map(|(index, title)| {
                let property = format!("scopeButtonTitles[{index}]");
                let title = decoded(title)
                    .map_err(|error| format!("the {property} of a <searchBar> {error}"))?;
                graph.text(element, &property, &title)
            })
            .collect::<Result<_, _>>()?;
        if !titles.is_empty() {
            let titles = graph.collection("NSArray", &titles);
            attributes.push(("UIScopeButtonTitles", at(titles)));
        }
    }
    for (name, key) in [
        ("prompt", "UIPrompt"),
        ("text", "UIText"),
        ("placeholder", "UIPlaceholder"),
    ] {
        let text = match text_of(element, name)? {
            None if name == "text" => String::new(),
            None => continue,
            Some(text) => text,
        };
        attributes.push((key, at(graph.text(element, name, &text)?)));
    }
    let colour = opaque_colour(graph, element, "barTintColor")?;
    attributes.extend(colour.map(|colour| ("UIBarTintColor", at(colour))));
    traits(graph, element, attributes)?;

    for (name, key) in [
        ("backgroundImage", "UIBackgroundImage"),
        ("scopeBarBackgroundImage", "UIScopeBarBackgroundImage"),
    ] {
        let image = image_of(graph, element, name)?;
        attributes.extend(image.map(|image| (key, at(image))));
    }
    for (name, key) in [
        (
            "searchTextPositionAdjustment",
            "UISearchTextPositionAdjustment",
        ),
        (
            "searchFieldBackgroundPositionAdjustment",
            "UISearchFieldBackgroundPositionAdjustment",
        ),
    ] {
        let Some(offset) = keyed(element, "offsetWrapper", name) else {
            continue;
        };
        let across = number_attribute(offset, "horizontal")?.unwrap_or(0.0);
        let down = number_attribute(offset, "vertical")?.unwrap_or(0.0);
        if (across, down) != (0.0, 0.0) {
            let offset = graph.string(&format!("{{{across}, {down}}}"));
            attributes.push((key, at(offset)));
        }
    }
    let style = choice(
        element,
        "searchBarStyle",
        &["default", "prominent", "minimal"],
    )?;
    attributes.extend(style.map(|style| ("UISearchBarStyle", style)));
    if is("enabled", "NO") {
        attributes.push(("UISearchBarDisabled", Value::Empty));
    }
    Ok(())
}

/// The system colours that are the same in light and dark mode.
const FIXED_COLOURS: [&str; 8] = [
    "blackColor",
    "clearColor",
    "darkTextColor",
    "lightTextColor",
    "scrollViewTexturedBackgroundColor",
    "underPageBackgroundColor",
    "viewFlipsideBackgroundColor",
    "whiteColor",
];

/// The colour of a bar, which UIKit makes opaque. It is an object of its own, and one that
/// goes by the mode refers to the colour it was made of.
fn opaque_colour(graph: &mut Graph, element: &Element, key: &str) -> Result<Option<usize>, String> {
    let Some((name, colour)) = read_colour(graph, element, key)? else {
        return Ok(None);
    };
    let is_dynamic = matches!(name, ColourName::System(name) if !FIXED_COLOURS.contains(&name));
    let base = match is_dynamic {
        true => colour_of(graph, element, key)?,
        false => None,
    };
    let modified = base.map(|base| {
        [
            ("UIDynamicModifiedBaseColor", at(base)),
            ("UIDynamicModifiedAlphaComponent", Value::Double(1.0)),
            ("UIDynamicModifiedContrast", Value::Eight([0xff; 8])),
            ("UIDynamicModifiedProminence", Value::Eight([0xff; 8])),
        ]
    });
    let colour = Colour {
        alpha: 1.0,
        ..colour
    };
    let attributes = colour_attributes(modified.into_iter().flatten().collect(), &colour);
    Ok(Some(graph.push("UIColor", attributes, false)))
}

#[cfg(test)]
mod tests {
    use super::is_in_pointer;

    #[test]
    fn a_text_is_in_its_pointer_as_macos_has_it() {
        // Measured with 226 texts. `S` is among the common characters, and `D` is not.
        let short = ["", "Two\ntwo", "a<b>c&d", "Some text", "Dear Diary"].map(is_in_pointer);
        assert_eq!(short, [true, true, true, true, false]);
        assert!(is_in_pointer("Some texts."));
        assert!(!is_in_pointer("Some texts.."));
        assert!(!is_in_pointer("Big texts."));
        assert!(!is_in_pointer("é"));
    }
}

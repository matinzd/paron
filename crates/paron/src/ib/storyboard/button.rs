//! Buttons, and what every control has.

use super::text::attributed_text;
use super::{
    Attributes, ColourName, Context, Graph, PlugIn, all_digits, at, black, choice, clear,
    colour_attributes, colour_of, content_mode, font_object, image_of, inlined, inset, keyed, menu,
    number, number_attribute, picker, read_colour, size_of, symbol_configuration, text_of, truth,
};
use crate::formats::xml::Element;
use crate::ib::colour::{Colour, Components};
use crate::ib::nib::Value;

/// What every control has: its state, where its content sits, and what it shows.
pub(super) fn control_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    for (name, value, key) in [
        ("highlighted", "YES", "UIHighlighted"),
        ("selected", "YES", "UISelected"),
        ("enabled", "NO", "UIDisabled"),
    ] {
        if element.attribute(name) == Some(value) {
            attributes.push((key, Value::Empty));
        }
    }
    let vertical = choice(
        element,
        "contentVerticalAlignment",
        &["center", "top", "bottom", "fill"],
    )?;
    if let Some(alignment) = vertical {
        attributes.push(("UIContentVerticalAlignment", alignment.clone()));
        attributes.push(("UIContentVerticalAlignment2", alignment));
    }
    let horizontal = choice(
        element,
        "contentHorizontalAlignment",
        &["center", "left", "right", "fill", "leading", "trailing"],
    )?;
    // In the middle, the date goes to the right.
    let horizontal = horizontal.or(picker::is_compact(element).then_some(Value::Small(5)));
    attributes.extend(horizontal.map(|alignment| ("UIContentHorizontalAlignment", alignment)));
    let is = |name: &str| element.attribute(name) == Some("YES");
    let has_pointer = match element.name.as_str() {
        "button" => is("pointerInteraction"),
        name => name == "segmentedControl",
    };
    if has_pointer {
        attributes.push(("UIPointerInteractionEnabled", Value::Empty));
    }
    if is("showsMenuAsPrimaryAction") {
        attributes.push(("UIContextMenuIsPrimary", Value::Empty));
    }
    if let Some(tip) = text_of(element, "toolTip")? {
        attributes.push(("UIToolTip", at(graph.string(&tip))));
    }
    Ok(())
}

pub(super) fn button_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let is = |name: &str| element.attribute(name) == Some("YES");
    control_attributes(graph, element, attributes)?;

    let kind = match element.attribute("buttonType") {
        Some("custom") | None => 0,
        Some("system" | "roundedRect") => 1,
        Some("detailDisclosure") => 2,
        Some("infoLight") => 3,
        Some("infoDark") => 4,
        Some("contactAdd") => 5,
        Some("plain") => 6,
        Some("close") => 7,
        Some(other) => return Err(format!("the button type '{other}' is not supported yet")),
    };
    // The others draw a symbol of their own, and have no text.
    let has_title = matches!(kind, 0 | 1 | 6);
    // With a configuration, the titles and the font of the button itself are not used.
    let configuration = keyed(element, "buttonConfiguration", "configuration");
    if has_title && kind != 6 && configuration.is_none() {
        let content = button_content(graph, element)?;
        attributes.extend(content.map(|content| ("UIButtonStatefulContent", at(content))));
    }
    let line_break = choice(
        element,
        "lineBreakMode",
        &[
            "wordWrap",
            "characterWrap",
            "clip",
            "headTruncation",
            "tailTruncation",
            "middleTruncation",
        ],
    )?;
    match (line_break, element.attribute("lineBreakMode")) {
        (_, None | Some("middleTruncation")) => {}
        (mode, Some(_)) => {
            attributes.push(("UILineBreakMode", mode.unwrap_or(Value::Small(0))));
        }
    }
    if is("reversesTitleShadowWhenHighlighted") {
        attributes.push(("UIReversesTitleShadowWhenHighlighted", Value::Empty));
    }
    if is("showsTouchWhenHighlighted") {
        attributes.push(("UIShowsTouchWhenHighlighted", Value::Empty));
    }
    if element.attribute("adjustsImageWhenHighlighted") != Some("NO") {
        attributes.push(("UIAdjustsImageWhenHighlighted", Value::Empty));
    }
    if element.attribute("adjustsImageWhenDisabled") != Some("NO") {
        attributes.push(("UIAdjustsImageWhenDisabled", Value::Empty));
    }
    if kind != 0 {
        attributes.push(("UIButtonType", Value::Small(kind)));
    }
    if is("adjustsImageSizeForAccessibilityContentSizeCategory") {
        attributes.push((
            "UIAdjustsImageSizeForAccessibilityContentSizeCategory",
            Value::Empty,
        ));
    }
    if has_title && configuration.is_none() {
        let size = title_size(graph.context, element);
        let font = font_object(graph, element.child("fontDescription"), size)?;
        attributes.push(("UIFont", at(font)));
    }
    let role = choice(
        element,
        "role",
        &["normal", "primary", "cancel", "destructive"],
    )?;
    attributes.extend(role.map(|role| ("UIButtonRole", role)));
    for (name, key) in [
        ("contentEdgeInsets", "UIContentEdgeInsets"),
        ("titleEdgeInsets", "UITitleEdgeInsets"),
    ] {
        attributes.extend(inset(element, name)?.map(|inset| (key, inset)));
    }
    let shadow = size_of(element, "titleShadowOffset")?;
    attributes.extend(shadow.map(|offset| ("UITitleShadowOffset", offset)));
    let inset = inset(element, "imageEdgeInsets")?;
    attributes.extend(inset.map(|inset| ("UIImageEdgeInsets", inset)));
    let style = choice(
        element,
        "preferredBehavioralStyle",
        &["automatic", "pad", "mac"],
    )?;
    attributes.extend(style.map(|style| ("UIBehavioralStyle", style)));
    if is("springLoaded") {
        attributes.push(("UISpringLoaded", Value::Empty));
    }
    if let Some(menu) = menu::of(element) {
        attributes.push(("UIButtonMenu", at(menu::object(graph, menu, element)?)));
    }
    if is("changesSelectionAsPrimaryAction") {
        attributes.push(("UIButtonChangesSelectionAsPrimaryAction", Value::Empty));
    }
    let configuration = match configuration {
        Some(configuration) => at(button_configuration(graph, element, configuration)?),
        None => Value::Nil,
    };
    attributes.push(("UIButtonConfiguration", configuration));
    Ok(())
}

/// The look of a button in one of the four styles: plain, gray, tinted and filled.
fn button_configuration(
    graph: &mut Graph,
    button: &Element,
    element: &Element,
) -> Result<usize, String> {
    if element.attribute("style").is_none() {
        return Err("a <buttonConfiguration> without a style is not supported".to_string());
    }
    let pick = |name, choices: &[&str]| {
        choice(element, name, choices).map(|value| value.unwrap_or(Value::Small(0)))
    };
    let style = pick("style", &["plain", "gray", "tinted", "filled"])?;
    let corners = match element.attribute("cornerStyle") {
        Some("fixed") => number(-1),
        _ => pick(
            "cornerStyle",
            &["dynamic", "small", "medium", "large", "capsule"],
        )?,
    };
    let size = pick("buttonSize", &["medium", "small", "mini", "large"])?;
    // What UIKit gives a button with these settings. It works them out again when it
    // draws the button, because the document does not set them.
    let radius = match (&size, &corners) {
        (Value::Small(1 | 2), _) => 14.0,
        (Value::Small(3), Value::Small(0)) => 25.0,
        (Value::Small(3), _) => 25.0 * 0.35,
        (_, Value::Small(0)) => 17.0,
        _ => 17.0 * 0.35,
    };
    let base = read_colour(graph, element, "baseBackgroundColor")?;
    let tint = read_colour(graph, button, "tintColor")?;
    // The tint is behind the button whatever the style, and wins over the base colour. Two
    // that are equal are one object, which stays as it is unless the system names it.
    let is_base = tint == base && !matches!(tint, Some((ColourName::System(_), _)));
    let colour = match (tint.filter(|_| !is_base), base, &style) {
        (Some((_, tint)), ..) => Colour {
            alpha: 0.18,
            ..tint
        },
        (None, Some((_, base)), _) => base,
        (None, None, style) => {
            let (rgb, alpha) = match style {
                Value::Small(1) => ([120.0, 120.0, 128.0], 0.16),
                Value::Small(2) => ([0.0, 136.0, 255.0], 0.18),
                _ => ([0.0, 136.0, 255.0], 1.0),
            };
            Colour {
                components: Components::Rgb(rgb.map(|part| part / 255.0)),
                alpha,
            }
        }
    };
    // A plain button has nothing behind it, which its tint can say too.
    let is_plain = style == Value::Small(0) && base.is_none();
    let is_clear = matches!(tint, Some((ColourName::System("clearColor"), _)));
    let own_clear = match is_plain && is_clear {
        true => colour_of(graph, button, "tintColor")?,
        false => None,
    };
    let colour = match own_clear {
        Some(clear) => clear,
        None if is_plain && tint.is_none() => clear(graph),
        None => graph.push("UIColor", colour_attributes(Vec::new(), &colour), false),
    };
    let background = button_background(graph, Some(element), radius, colour)?;

    let mut colour = |name| colour_of(graph, element, name).map(|it| it.map_or(Value::Nil, at));
    let base_background = colour("baseBackgroundColor")?;
    let base_foreground = colour("baseForegroundColor")?;
    let image = image_of(graph, element, "image")?;
    let symbol = symbol_configuration(graph, element, "preferredSymbolConfigurationForImage")?;
    let title = configured_text(
        graph,
        button,
        element,
        "title",
        "titleFontDescription",
        "attributedTitle",
    )?;
    let subtitle = configured_text(
        graph,
        button,
        element,
        "subtitle",
        "subtitleFontDescription",
        "attributedSubtitle",
    )?;
    let placement = match element.attribute("imagePlacement") {
        None | Some("leading") => 2,
        Some("top") => 1,
        Some("bottom") => 4,
        Some("trailing") => 8,
        Some("all") => 15,
        Some(other) => return Err(format!("imagePlacement=\"{other}\" is not supported yet")),
    };
    let padding = |name, default| {
        number_attribute(element, name)
            .map(|padding| Value::Number(padding.unwrap_or(default) as f32))
    };
    let mut attributes = vec![
        ("UIButtonConfigurationButtonStyle", style),
        ("UIButtonConfigurationBackground", at(background)),
        ("UIButtonConfigurationCornerStyle", corners),
        ("UIButtonConfigurationButtonSize", size),
        (
            "UIButtonConfigurationMacIdiomStyle",
            pick(
                "macIdiomStyle",
                &["automatic", "bordered", "borderless", "borderlessTinted"],
            )?,
        ),
        ("UIButtonConfigurationBaseBackgroundColor", base_background),
        ("UIButtonConfigurationBaseForegroundColor", base_foreground),
        ("UIButtonConfigurationImage", image.map_or(Value::Nil, at)),
        (
            "UIButtonConfigurationPreferredSymbolConfigurationForImage",
            symbol.map_or(Value::Nil, at),
        ),
        ("UIButtonConfigurationSymbolContentTransition", Value::Nil),
        (
            "UIButtonConfigurationShowsActivityIndicator",
            truth(element.attribute("showsActivityIndicator") == Some("YES")),
        ),
        ("UIButtonConfigurationTitle", at(title)),
        ("UIButtonConfigurationSubtitle", at(subtitle)),
    ];
    if let Some(insets) = keyed(element, "directionalEdgeInsets", "contentInsets") {
        let mut edges = Vec::new();
        for edge in ["top", "leading", "bottom", "trailing"] {
            edges.push(all_digits(number_attribute(insets, edge)?.unwrap_or(0.0)));
        }
        let insets = graph.string(&format!("{{{}}}", edges.join(", ")));
        attributes.push(("UIButtonConfigurationContentInset", at(insets)));
    }
    attributes.extend([
        (
            "UIButtonConfigurationImagePlacement",
            Value::Small(placement),
        ),
        (
            "UIButtonConfigurationImagePadding",
            padding("imagePadding", 0.0)?,
        ),
        (
            "UIButtonConfigurationTitlePadding",
            padding("titlePadding", 1.0)?,
        ),
        (
            "UIButtonConfigurationTitleAlignment",
            pick(
                "titleAlignment",
                &["automatic", "leading", "center", "trailing"],
            )?,
        ),
    ]);
    Ok(graph.add("UIButtonConfiguration", attributes))
}

/// The size of the system font of a button that has no other font.
pub(super) fn title_size(context: Context, button: &Element) -> f64 {
    let has_configuration = keyed(button, "buttonConfiguration", "configuration").is_some();
    match button.attribute("buttonType") {
        _ if has_configuration => 16.0,
        _ if context.plug_in < PlugIn::BUTTON_FONTS => 17.0,
        Some("system" | "roundedRect") => 15.0,
        _ => 18.0,
    }
}

/// What is behind a button with a configuration: `colour` and corners of `radius`, unless
/// the document sets its own. The nib says for each setting whether the document did.
pub(super) fn button_background(
    graph: &mut Graph,
    configuration: Option<&Element>,
    radius: f64,
    colour: usize,
) -> Result<usize, String> {
    let is_button = configuration.is_some();
    let element =
        configuration.and_then(|element| keyed(element, "backgroundConfiguration", "background"));
    let numbers = |name| match element {
        Some(element) => number_attribute(element, name),
        None => Ok(None),
    };
    let (own_colour, stroke, image) = match element {
        Some(element) => (
            colour_of(graph, element, "backgroundColor")?,
            colour_of(graph, element, "strokeColor")?,
            image_of(graph, element, "image")?,
        ),
        None => (None, None, None),
    };
    let own_radius = numbers("cornerRadius")?;
    let outset = numbers("strokeOutset")?;
    let mode = element
        .and_then(|element| element.attribute("imageContentMode"))
        .and_then(content_mode);
    let stroke = stroke.unwrap_or_else(|| clear(graph));
    let insets = at(graph.string("{0, 0, 0, 0}"));
    let zero = || Value::Small(0);
    Ok(graph.add(
        "UIBackgroundConfiguration",
        vec![
            ("customView", Value::Nil),
            ("hasCustomized-customView", Value::Flag),
            ("cornerRadius", Value::Double(own_radius.unwrap_or(radius))),
            ("hasCustomized-cornerRadius", truth(own_radius.is_some())),
            ("maskedCorners", Value::Small(15)),
            ("hasCustomized-maskedCorners", Value::Flag),
            ("backgroundColor", at(own_colour.unwrap_or(colour))),
            ("hasCustomized-backgroundColor", truth(own_colour.is_some())),
            ("backgroundColorTransformerIdentifier", zero()),
            (
                "hasCustomized-backgroundColorTransformerIdentifier",
                Value::Flag,
            ),
            ("visualEffect", Value::Nil),
            ("hasCustomized-visualEffect", Value::Flag),
            ("visualEffectGroupName", Value::Nil),
            ("hasCustomized-visualEffectGroupName", Value::Flag),
            ("visualEffectblurClippingMode", zero()),
            ("image", image.map_or(Value::Nil, at)),
            ("hasCustomized-image", truth(image.is_some())),
            ("imageContentMode", Value::Small(mode.unwrap_or(0))),
            ("hasCustomized-imageContentMode", truth(mode.is_some())),
            ("backgroundInsets", insets),
            ("hasCustomized-backgroundInsets", Value::Flag),
            ("edgesAddingLayoutMarginsToBackgroundInsets", zero()),
            (
                "hasCustomized-edgesAddingLayoutMarginsToBackgroundInsets",
                Value::Flag,
            ),
            ("strokeColor", at(stroke)),
            ("hasCustomized-strokeColor", truth(is_button)),
            ("strokeColorTransformerIdentifier", zero()),
            (
                "hasCustomized-strokeColorTransformerIdentifier",
                Value::Flag,
            ),
            (
                "strokeWidth",
                Value::Double(numbers("strokeWidth")?.unwrap_or(is_button.into())),
            ),
            ("hasCustomized-strokeWidth", truth(is_button)),
            ("strokeOutset", Value::Double(outset.unwrap_or(0.0))),
            ("hasCustomized-strokeOutset", truth(outset.is_some())),
            ("strokeLocation", zero()),
            // The style of a cell in a plain table.
            ("defaultStyle", Value::Small((!is_button).into())),
            (
                "defaultStyle_v2",
                Value::Small(if is_button { 0 } else { 11 }),
            ),
        ],
    ))
}

/// The title or subtitle of a button configuration, with its font.
fn configured_text(
    graph: &mut Graph,
    button: &Element,
    element: &Element,
    key: &str,
    font_key: &str,
    attributed_key: &str,
) -> Result<usize, String> {
    if let Some(text) = attributed_text(graph, element, attributed_key)? {
        if !graph.context.is_base {
            return text.object(graph);
        }
        // `ibtool` keeps only the characters, and does not let them be translated.
        let string = graph.string(&text.text());
        let no_look = graph.collection("NSDictionary", &[]);
        return Ok(graph.add(
            "NSAttributedString",
            vec![("NSString", at(string)), ("NSAttributes", at(no_look))],
        ));
    }
    let text = text_of(element, key)?.unwrap_or_default();
    let string = graph.text(button, &format!("configuration.{key}"), &text)?;
    let mut attributes = vec![("NSString", at(string))];
    if !text.is_empty() {
        let mut entries = Vec::new();
        if let Some(description) = keyed(element, "fontDescription", font_key) {
            entries.push(graph.string("NSFont"));
            entries.push(font_object(graph, Some(description), 17.0)?);
        }
        let entries = graph.collection("NSDictionary", &entries);
        attributes.push(("NSAttributes", at(entries)));
    }
    Ok(graph.add("NSAttributedString", attributes))
}

/// What a button shows in each state: the state's number, then its content. `None` if the
/// document says nothing about any of them.
fn button_content(graph: &mut Graph, element: &Element) -> Result<Option<usize>, String> {
    let mut entries = Vec::new();
    for (name, number) in [
        ("normal", 0),
        ("highlighted", 1),
        ("disabled", 2),
        ("selected", 4),
        ("focused", 8),
    ] {
        let state = element
            .children_named("state")
            .find(|state| state.is_for(name));
        let mut content = Vec::new();
        if let Some(state) = state {
            if let Some(title) = text_of(state, "title")? {
                let title = graph.text(element, &format!("{name}Title"), &title)?;
                content.push(("UITitle", at(title)));
            }
            if let Some(title) = attributed_text(graph, state, "attributedTitle")? {
                content.push(("UIAttributedTitle", at(title.object(graph)?)));
            }
            let image = image_of(graph, state, "image")?;
            content.extend(image.map(|image| ("UIImage", at(image))));
            let symbol = symbol_configuration(graph, state, "preferredSymbolConfiguration")?;
            content.extend(symbol.map(|symbol| ("UIImageSymbolConfiguration", at(symbol))));
            let background = image_of(graph, state, "backgroundImage")?;
            content.extend(background.map(|image| ("UIBackgroundImage", at(image))));
        }
        for (key, name) in [
            ("UITitleColor", "titleColor"),
            ("UIShadowColor", "titleShadowColor"),
        ] {
            let colour = match state {
                Some(state) => colour_of(graph, state, name)?,
                None => None,
            };
            let colour = match colour {
                None if number == 0 && graph.context.plug_in < PlugIn::PLAIN_BUTTONS => {
                    Some(black(graph))
                }
                colour => colour,
            };
            content.extend(colour.map(|colour| (key, at(colour))));
        }
        if !content.is_empty() {
            entries.push(graph.add("NSNumber", vec![("NS.intval", Value::Small(number))]));
            entries.push(graph.add("UIButtonContent", content));
        }
    }
    Ok((!entries.is_empty()).then(|| graph.push("NSMutableDictionary", inlined(&entries), false)))
}

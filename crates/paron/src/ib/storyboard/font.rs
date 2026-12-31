//! Fonts: the ones of the system, the ones with a name, and the text styles.

use super::{Graph, at, inlined, number, number_attribute};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// A text style's name, its size at the user's default setting, and its size at the
/// smallest one, which is what `ibtool` writes.
const TEXT_STYLES: [(&str, f64, f64); 11] = [
    ("UICTFontTextStyleTitle0", 34.0, 31.0),
    ("UICTFontTextStyleTitle1", 28.0, 25.0),
    ("UICTFontTextStyleTitle2", 22.0, 19.0),
    ("UICTFontTextStyleTitle3", 20.0, 17.0),
    ("UICTFontTextStyleHeadline", 17.0, 14.0),
    ("UICTFontTextStyleBody", 17.0, 14.0),
    ("UICTFontTextStyleCallout", 16.0, 13.0),
    ("UICTFontTextStyleSubhead", 15.0, 12.0),
    ("UICTFontTextStyleFootnote", 13.0, 12.0),
    ("UICTFontTextStyleCaption1", 12.0, 11.0),
    ("UICTFontTextStyleCaption2", 11.0, 11.0),
];

pub(super) fn known_text_style(name: &str) -> Option<(&'static str, f64, f64)> {
    let mut styles = TEXT_STYLES.into_iter();
    styles.find(|(known, ..)| *known == name)
}

pub(super) fn text_style(name: &str) -> Result<(&'static str, f64, f64), String> {
    known_text_style(name).ok_or_else(|| format!("the text style '{name}' is not supported yet"))
}

/// The size of the font an element asks for, or `default` if it asks for none.
pub(super) fn font_size(description: Option<&Element>, default: f64) -> Result<f64, String> {
    let Some(description) = description else {
        return Ok(default);
    };
    if let Some(style) = description.attribute("style") {
        return Ok(known_text_style(style).map_or(0.0, |(_, size, _)| size));
    }
    let size = number_attribute(description, "pointSize")?;
    if font_name(description).is_some() {
        return Ok(size.unwrap_or(0.0));
    }
    Ok(size.filter(|size| *size > 0.0).unwrap_or(12.0))
}

/// The font that an element asks for by its name, if that is not the font of the system.
fn font_name(description: &Element) -> Option<&str> {
    let name = description.attribute("name")?;
    let is_system = description.attribute("type").is_some() || name == ".AppleSystemUIFont";
    (!is_system).then_some(name)
}

/// The font an element asks for: one of the program's by name, a text style, or
/// the system font in some weight.
pub(super) fn font_object(
    graph: &mut Graph,
    description: Option<&Element>,
    default: f64,
) -> Result<usize, String> {
    let asked = |name: &str| description.and_then(|description| description.attribute(name));
    let size = font_size(description, default)?;

    if let Some(style) = asked("style") {
        let Some((style, _, smallest)) = known_text_style(style) else {
            return Ok(empty_font(graph));
        };
        let (name, traits) = match style {
            "UICTFontTextStyleHeadline" => (".SFUI-Semibold", 2),
            _ => (".SFUI-Regular", 0),
        };
        let style = graph.string(style);
        let first = ("UIIBTextStyle", at(style));
        // The system decides the size, from the user's setting.
        return Ok(font(graph, name, first, 0.0, smallest, traits));
    }

    if let Some(name) = description.and_then(font_name) {
        return Ok(named_font(graph, name, size));
    }
    let kind = match asked("type") {
        Some("boldSystem") => "bold",
        Some("italicSystem") => "italic",
        Some("system") | None => asked("weight").unwrap_or("regular"),
        Some(other) => return Err(format!("the font type '{other}' is not supported yet")),
    };
    system_font(graph, kind, size)
}

/// What a font has that does not follow a text style.
const NO_SCALING: [(&str, Value); 3] = [
    ("UIFontTextStyleForScaling", Value::Nil),
    ("UIFontPointSizeForScaling", Value::Double(0.0)),
    ("UIFontMaximumPointSizeAfterScaling", Value::Double(0.0)),
];

/// The font of a text style that does not exist: `ibtool` writes one that says nothing.
fn empty_font(graph: &mut Graph) -> usize {
    let descriptor = graph.push(
        "UIFontDescriptor",
        vec![
            ("UIFontDescriptorAttributes", Value::Nil),
            ("UIFontDescriptorOptions", Value::Small(0)),
        ],
        false,
    );
    let mut attributes = vec![
        ("UIFontName", Value::Nil),
        ("UIFontDescriptor", at(descriptor)),
        ("UIFontPointSize", Value::Double(0.0)),
    ];
    attributes.extend(NO_SCALING);
    attributes.extend([
        ("UIFontTraits", Value::Small(0)),
        ("UISystemFont", Value::Flag),
        ("NSName", Value::Nil),
        ("NSSize", Value::Double(0.0)),
    ]);
    graph.push("UIFont", attributes, false)
}

/// The fonts of iOS that a document can name, each after its `UIFontTraits`.
const SYSTEM_FONTS: &str = include_str!("../system_fonts.txt");

/// The traits of a font of iOS. `ibtool` does not know the other fonts.
fn system_font_traits(name: &str) -> Option<u8> {
    SYSTEM_FONTS
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(_, font)| *font == name)
        .and_then(|(traits, _)| traits.parse().ok())
}

/// A font by its name: one of iOS, or one of the program.
pub(super) fn named_font(graph: &mut Graph, name: &str, size: f64) -> usize {
    // The font that iOS has in place of this one.
    let name = match name {
        "STHeitiSC-Light" => "PingFangSC-Light",
        name => name,
    };
    let known = system_font_traits(name);
    let point_size = graph.add("NSNumber", vec![("NS.dblval", Value::Double(size))]);
    let entries = [
        graph.string("NSFontNameAttribute"),
        graph.string(name),
        graph.string("NSFontSizeAttribute"),
        point_size,
    ];
    let entries = graph.collection("NSDictionary", &entries);
    let options = known.map_or(Value::Small(0), |_| number(0x8000_0000));
    let descriptor = graph.add(
        "UIFontDescriptor",
        vec![
            ("UIFontDescriptorAttributes", at(entries)),
            ("UIFontDescriptorOptions", options),
        ],
    );
    let name = graph.string(name);
    let mut attributes = vec![
        ("UIFontName", at(name)),
        ("UIFontDescriptor", at(descriptor)),
        ("UIFontPointSize", Value::Double(size)),
    ];
    if known.is_some() {
        attributes.extend(NO_SCALING);
    }
    attributes.extend([
        ("UIFontTraits", Value::Small(known.unwrap_or(0))),
        ("UISystemFont", Value::Flag),
        ("NSName", at(name)),
        ("NSSize", Value::Double(size)),
    ]);
    graph.add("UIFont", attributes)
}

/// The font of an attributed text that gives none. It looks like the usual font, but its
/// descriptor has no options and shares nothing with the others.
pub(super) fn plain_font(graph: &mut Graph) -> usize {
    if let Some(font) = graph.plain_font {
        return font;
    }
    let entries = [
        graph.string("NSCTFontUIUsageAttribute"),
        graph.string("CTFontRegularUsage"),
        graph.string("NSFontSizeAttribute"),
        graph.add("NSNumber", vec![("NS.dblval", Value::Double(17.0))]),
    ];
    let entries = graph.push("NSDictionary", inlined(&entries), false);
    let descriptor = graph.add(
        "UIFontDescriptor",
        vec![
            ("UIFontDescriptorAttributes", at(entries)),
            ("UIFontDescriptorOptions", Value::Small(0)),
        ],
    );
    let first = ("UIFontDescriptor", at(descriptor));
    let font = font(graph, ".SFUI-Regular", first, 17.0, 17.0, 0);
    graph.plain_font = Some(font);
    font
}

/// The font of the system, in a weight or italic.
pub(super) fn system_font(graph: &mut Graph, kind: &str, size: f64) -> Result<usize, String> {
    let point_size = graph.add("NSNumber", vec![("NS.dblval", Value::Double(size))]);
    // The face, what the system calls its use, and `UIFontTraits`.
    let (name, usage, traits) = match kind {
        "ultraLight" => (".SFUI-Ultralight", "CTFontUltraLightUsage", 16),
        "thin" => (".SFUI-Thin", "CTFontThinUsage", 4),
        "light" => (".SFUI-Light", "CTFontLightUsage", 8),
        "regular" => (".SFUI-Regular", "CTFontRegularUsage", 0),
        "medium" => (".SFUI-Medium", "CTFontMediumUsage", 0),
        "semibold" => (".SFUI-Semibold", "CTFontDemiUsage", 2),
        "bold" => (".SFUI-Bold", "CTFontEmphasizedUsage", 2),
        "heavy" => (".SFUI-Heavy", "CTFontHeavyUsage", 2),
        "black" => (".SFUI-Black", "CTFontBlackUsage", 2),
        "italic" => (".SFUI-RegularItalic", "CTFontObliqueUsage", 1),
        other => return Err(format!("the font weight '{other}' is not supported yet")),
    };
    let mut entries = Vec::new();
    if kind == "italic" {
        let italic = graph.add("NSNumber", vec![("NS.intval", Value::Small(1))]);
        let symbolic = graph.string("NSCTFontSymbolicTrait");
        entries.push(graph.string("NSCTFontTraitsAttribute"));
        entries.push(graph.collection("NSDictionary", &[symbolic, italic]));
    }
    entries.push(graph.string("NSCTFontUIUsageAttribute"));
    entries.push(graph.string(usage));
    if kind == "bold" {
        entries.push(graph.string("NSCTFontUIUsageOverrideAttribute"));
        entries.push(graph.string("CTFontBoldUsage"));
    }
    entries.push(graph.string("NSFontSizeAttribute"));
    entries.push(point_size);
    let class = match kind {
        "bold" => "NSMutableDictionary",
        _ => "NSDictionary",
    };
    let entries = graph.collection(class, &entries);
    let descriptor = graph.add(
        "UIFontDescriptor",
        vec![
            ("UIFontDescriptorAttributes", at(entries)),
            ("UIFontDescriptorOptions", number(0x8000_8404)),
        ],
    );
    let first = ("UIFontDescriptor", at(descriptor));
    Ok(font(graph, name, first, size, size, traits))
}

/// A font of the system: its face, what describes it, and its sizes.
pub(super) fn font(
    graph: &mut Graph,
    name: &str,
    description: (&'static str, Value),
    point_size: f64,
    size: f64,
    traits: u8,
) -> usize {
    let name = graph.string(name);
    let mut attributes = vec![
        ("UIFontName", at(name)),
        description,
        ("UIFontPointSize", Value::Double(point_size)),
    ];
    attributes.extend(NO_SCALING);
    attributes.extend([
        ("UIFontTraits", Value::Small(traits)),
        ("UISystemFont", Value::Empty),
        ("NSName", at(name)),
        ("NSSize", Value::Double(size)),
    ]);
    graph.add("UIFont", attributes)
}

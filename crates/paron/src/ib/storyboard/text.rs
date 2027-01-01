//! Attributed text: the runs of an `<attributedString>`, and how a label, a text field
//! and a button hold them.

use std::collections::BTreeSet;

use super::{
    Attributes, Graph, PlugIn, at, choice, colour_of, inlined, keyed, named_font, number,
    number_attribute, system_font, text_of,
};
use crate::formats::xml::{self, Element};
use crate::ib::nib::Value;

/// The text of an `<attributedString>`: each part with the same look, one after another.
pub(super) struct AttributedText<'a> {
    runs: Vec<Run<'a>>,
}

/// A part of the text, and what it says about its look, by name.
struct Run<'a> {
    text: String,
    objects: Vec<(&'static str, usize)>,
    paragraph: Option<&'a Element>,
}

/// What `ibtool` takes from the attributes of a fragment, beside its paragraph style.
const COLOURS: [&str; 3] = ["NSBackgroundColor", "NSColor", "NSStrokeColor"];
const NUMBERS: [&str; 6] = [
    "NSBaselineOffset",
    "NSKern",
    "NSLigature",
    "NSStrikethrough",
    "NSStrokeWidth",
    "NSUnderline",
];
const PARAGRAPH: &str = "NSParagraphStyle";

/// How far the shadow of a label is from its text: the width and the height.
const DEFAULT_OFFSET: (f64, f64) = (0.0, -1.0);

/// Give every text the characters that `ibtool` writes. It takes a text of only spaces and
/// line breaks as an empty one, but not in an attribute.
pub(super) fn settle(element: &mut Element) {
    for value in element.attributes.values_mut() {
        *value = as_written(value);
    }
    element.text = match element.text.trim_ascii() {
        "" => String::new(),
        _ => as_written(&element.text),
    };
    element.children.iter_mut().for_each(settle);
}

/// The text with a line feed for each other kind of line break, and without a byte order mark
/// at its start. `ibtool` does not change the line breaks of a text that has nothing else.
pub(super) fn as_written(text: &str) -> String {
    let text = text.trim_start_matches('\u{feff}');
    match text.trim_ascii() {
        "" => text.to_string(),
        _ => text.replace("\r\n", "\n").replace('\r', "\n"),
    }
}

/// The text an element has for `key`, if it has an attributed one.
pub(super) fn attributed_text<'a>(
    graph: &mut Graph,
    element: &'a Element,
    key: &str,
) -> Result<Option<AttributedText<'a>>, String> {
    let Some(element) = keyed(element, "attributedString", key) else {
        return Ok(None);
    };
    let mut runs: Vec<Run> = Vec::new();
    for fragment in element.children_named("fragment") {
        let text = text_of(fragment, "content")?.unwrap_or_default();
        if text.is_empty() {
            continue;
        }
        let run = match fragment.child("attributes") {
            Some(attributes) => run(graph, text, attributes)?,
            None => Run {
                text,
                objects: Vec::new(),
                paragraph: None,
            },
        };
        match runs.last_mut() {
            Some(last) if last.looks_like(&run)? => last.text.push_str(&run.text),
            _ => runs.push(run),
        }
    }
    Ok(Some(AttributedText { runs }))
}

fn run<'a>(graph: &mut Graph, text: String, attributes: &'a Element) -> Result<Run<'a>, String> {
    let mut objects = Vec::new();
    for name in COLOURS {
        let colour = colour_of(graph, attributes, name)?;
        objects.extend(colour.map(|colour| (name, colour)));
    }
    for name in NUMBERS {
        let real = keyed(attributes, "real", name);
        let Some(element) = real.or(keyed(attributes, "integer", name)) else {
            continue;
        };
        let value = number_attribute(element, "value")?.unwrap_or(0.0);
        let value = match real {
            Some(_) => ("NS.dblval", Value::Double(value)),
            None => ("NS.intval", number(value as i64)),
        };
        objects.push((name, graph.add("NSNumber", vec![value])));
    }
    if let Some(font) = keyed(attributes, "font", "NSFont") {
        objects.push(("NSFont", font_of(graph, font)?));
    }
    Ok(Run {
        text,
        objects,
        paragraph: keyed(attributes, "paragraphStyle", PARAGRAPH),
    })
}

impl Run<'_> {
    fn looks_like(&self, other: &Run) -> Result<bool, String> {
        let style = |run: &Run| run.paragraph.map(own_paragraph).transpose();
        Ok(self.objects == other.objects && style(self)? == style(other)?)
    }

    fn object(&self, name: &str) -> Option<usize> {
        let found = self.objects.iter().find(|(key, _)| *key == name);
        found.map(|(_, object)| *object)
    }
}

/// A font of the system by its own name, without the point. `ibtool` takes the weight, but not
/// the slant, and any other name is the regular font.
fn own_font(graph: &mut Graph, name: &str, size: f64) -> Result<usize, String> {
    let face = name.strip_prefix("AppleSystemUIFont").unwrap_or_default();
    if let Some(style) = name.strip_prefix("LucidaGrandeUI") {
        return Ok(named_font(graph, &format!("LucidaGrande{style}"), size));
    }
    let (design, style) = face.split_once('-').unwrap_or((face, "Regular"));
    match design {
        // iOS has no fonts with these names, but `ibtool` writes them.
        "Monospaced" | "Compact" | "CompactRounded" => {
            let name = format!(".AppleSystemUIFont{design}-{style}");
            return Ok(named_font(graph, &name, size));
        }
        "Rounded" | "Serif" => {
            return Err(format!(
                "the font .{name} in a text, which stops `ibtool` too"
            ));
        }
        _ => {}
    }
    let weight = match face.strip_suffix("Italic").unwrap_or(face) {
        "UltraLight" => "ultraLight",
        "Thin" => "thin",
        "Light" => "light",
        "Medium" => "medium",
        "Demi" => "semibold",
        "Bold" | "Emphasized" => "bold",
        "Heavy" => "heavy",
        "Black" => "black",
        _ => "regular",
    };
    system_font(graph, weight, size)
}

/// A font of the text. The document names these another way than the font of a label.
fn font_of(graph: &mut Graph, font: &Element) -> Result<usize, String> {
    let size = number_attribute(font, "size")?.filter(|size| *size > 0.0);
    if let Some(name) = font.attribute("name") {
        let size = size.unwrap_or(12.0);
        // The names of the system's own fonts start with a point.
        return match name.strip_prefix('.') {
            Some(own) => own_font(graph, own, size),
            None => Ok(named_font(graph, name, size)),
        };
    }
    // Each with the size it has when the document gives none.
    let (kind, default) = match font.attribute("metaFont") {
        Some("system" | "message" | "menu") => ("regular", Some(13.0)),
        Some("controlContent" | "cellTitle") => ("regular", Some(12.0)),
        Some("smallSystem" | "toolTip" | "palette") => ("regular", Some(11.0)),
        Some("label") => ("regular", Some(10.0)),
        Some("miniSystem") => ("regular", Some(9.0)),
        Some("menuBar") => ("regular", Some(14.0)),
        Some("user") => return Ok(named_font(graph, "Helvetica", size.unwrap_or(12.0))),
        Some("systemBold") => ("bold", Some(13.0)),
        Some("systemUltraLight") => ("ultraLight", None),
        Some("systemThin") => ("thin", None),
        Some("systemLight") => ("light", None),
        Some("systemMedium") => ("medium", None),
        Some("systemSemibold") => ("semibold", None),
        Some("systemHeavy") => ("heavy", None),
        Some("systemBlack") => ("black", None),
        other => {
            return Err(format!(
                "the font '{}' of attributed text is not supported yet",
                other.unwrap_or_default()
            ));
        }
    };
    let size = size.or(default);
    let size = size.ok_or("a font of attributed text has no size")?;
    system_font(graph, kind, size)
}

/// A paragraph style, as the document has it.
fn own_paragraph(element: &Element) -> Result<Attributes, String> {
    let line_break = choice(
        element,
        "lineBreakMode",
        &[
            "wordWrapping",
            "charWrapping",
            "clipping",
            "truncatingHead",
            "truncatingTail",
            "truncatingMiddle",
        ],
    )?;
    paragraph(element, line_break)
}

fn paragraph(element: &Element, line_break: Option<Value>) -> Result<Attributes, String> {
    let mut attributes = Vec::new();
    attributes.extend(mac_alignment(text_alignment(element)));
    attributes.extend(line_break.map(|mode| ("NSLineBreakMode", mode)));
    for (key, name) in [
        ("NSLineSpacing", "lineSpacing"),
        ("NSParagraphSpacing", "paragraphSpacing"),
        ("NSHeadIndent", "headIndent"),
        ("NSFirstLineHeadIndent", "firstLineHeadIndent"),
        ("NSTailIndent", "tailIndent"),
        ("NSMinLineHeight", "minimumLineHeight"),
        ("NSMaxLineHeight", "maximumLineHeight"),
        ("NSLineHeightMultiple", "lineHeightMultiple"),
        ("NSParagraphSpacingBefore", "paragraphSpacingBefore"),
        ("NSHyphenationFactor", "hyphenationFactor"),
    ] {
        let value = number_attribute(element, name)?.filter(|value| *value != 0.0);
        attributes.extend(value.map(|value| (key, Value::Double(value))));
    }
    attributes.push(("NSTabStops", Value::Nil));
    if !matches!(
        element.attribute("baseWritingDirection"),
        None | Some("natural")
    ) {
        attributes.push(("NSWritingDirection", Value::Number(1.0)));
    }
    Ok(attributes)
}

/// An alignment as a paragraph style has it: numbered as on a Mac, where the right is
/// before the center. The left is what it has already.
fn mac_alignment(alignment: u8) -> Option<(&'static str, Value)> {
    let alignment = match alignment {
        0 => return None,
        1 => 2,
        2 => 1,
        other => other,
    };
    Some(("NSAlignment", Value::Small(alignment)))
}

/// `NSTextAlignment`'s number on iOS. A style that gives none has the natural one.
fn text_alignment(paragraph: &Element) -> u8 {
    match paragraph.attribute("alignment") {
        Some("left") => 0,
        Some("center") => 1,
        Some("right") => 2,
        Some("justified") => 3,
        _ => 4,
    }
}

impl AttributedText<'_> {
    pub(super) fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }

    /// What the first part that has it says. The control takes this for itself.
    pub(super) fn first(&self, name: &str) -> Option<usize> {
        self.runs.iter().find_map(|run| run.object(name))
    }

    /// The colour of the first character, which a label takes.
    pub(super) fn first_colour(&self) -> Option<usize> {
        self.runs.first()?.object("NSColor")
    }

    /// The font of the first character, which a text view takes.
    pub(super) fn first_font(&self) -> Option<usize> {
        self.runs.first()?.object("NSFont")
    }

    /// The size of the first font.
    pub(super) fn font_size(&self, graph: &Graph) -> Option<f64> {
        let font = &graph.objects[self.first("NSFont")?];
        font.attributes
            .iter()
            .find_map(|attribute| match attribute {
                ("NSSize", Value::Double(size)) => Some(*size),
                _ => None,
            })
    }

    fn first_paragraph(&self) -> Option<&Element> {
        self.runs.iter().find_map(|run| run.paragraph)
    }

    /// The alignment of the first paragraph style, which the control takes too.
    pub(super) fn alignment(&self) -> Option<u8> {
        self.first_paragraph().map(text_alignment)
    }

    /// The text of a button, as the document has it.
    pub(super) fn object(&self, graph: &mut Graph) -> Result<usize, String> {
        let text = graph.string(&self.text());
        self.styled(graph, text, None)
    }

    /// The text of a refresh control, which has its first paragraph style for all of it.
    pub(super) fn refresh_object(&self, graph: &mut Graph) -> Result<usize, String> {
        let mut styles = self.runs.iter().map(|run| (run, run.paragraph));
        let Some((first, Some(style))) = styles.find(|(_, style)| style.is_some()) else {
            return self.object(graph);
        };
        if self.runs.iter().all(|run| run.paragraph == Some(style)) {
            return self.object(graph);
        }
        let style = shared_paragraph(graph, first, own_paragraph(style)?);
        let mut looks = Vec::new();
        for run in &self.runs {
            let mut objects = run.objects.clone();
            objects.push((PARAGRAPH, style));
            looks.push((run.text.as_str(), look(graph, objects)));
        }
        let text = graph.string(&self.text());
        Ok(attributed_string(graph, "NSAttributedString", text, &looks))
    }

    /// The text of a text view.
    pub(super) fn view_object(&self, graph: &mut Graph) -> Result<usize, String> {
        let text = long_string(graph, &self.text());
        self.styled(graph, text, None)
    }

    /// The text of a text field, which gives it a `shadow`.
    pub(super) fn field_object(&self, graph: &mut Graph) -> Result<usize, String> {
        let shadow = graph.field_shadow.unwrap_or_else(|| {
            let shadow = vec![
                ("NSShadowVert", Value::Double(-DEFAULT_OFFSET.1)),
                ("NSShadowColor", Value::Nil),
            ];
            graph.push("NSShadow", shadow, false)
        });
        graph.field_shadow = Some(shadow);
        let text = graph.string(&self.text());
        self.styled(graph, text, Some(shadow))
    }

    fn styled(
        &self,
        graph: &mut Graph,
        text: usize,
        shadow: Option<usize>,
    ) -> Result<usize, String> {
        let mut looks = Vec::new();
        for run in &self.runs {
            let mut objects = run.objects.clone();
            if let Some(style) = run.paragraph {
                objects.push((
                    PARAGRAPH,
                    shared_paragraph(graph, run, own_paragraph(style)?),
                ));
            }
            objects.extend(shadow.map(|shadow| ("NSShadow", shadow)));
            looks.push((run.text.as_str(), look(graph, objects)));
        }
        Ok(attributed_string(graph, "NSAttributedString", text, &looks))
    }

    /// The text of a label. A label has one paragraph style for all of its text, with its
    /// own line breaks. Its shadow is in the text too, unless
    /// it is the usual one and the text has one look.
    pub(super) fn label_object(
        &self,
        graph: &mut Graph,
        label: &Element,
        line_break: u8,
        strategy: Option<u8>,
    ) -> Result<usize, String> {
        let style = match self.first_paragraph() {
            Some(style) => {
                let line_break = (line_break != 0).then_some(Value::Small(line_break));
                let mut style = paragraph(style, line_break)?;
                let strategy = strategy.map_or(Value::Long(0xffff), Value::Small);
                style.push(("NSLineBreakStrategy", strategy));
                Some(graph.add("NSMutableParagraphStyle", style))
            }
            None => None,
        };
        let has_shadow = self.runs.len() > 1
            || keyed(label, "color", "shadowColor").is_some()
            || shadow_offset(label)? != DEFAULT_OFFSET;
        let shadow = match has_shadow {
            true => Some(label_shadow(graph, label)?),
            false => None,
        };
        let mut looks = Vec::new();
        for run in &self.runs {
            let mut objects = run.objects.clone();
            objects.extend(style.map(|style| (PARAGRAPH, style)));
            objects.extend(shadow.map(|shadow| ("NSShadow", shadow)));
            looks.push((run.text.as_str(), look(graph, objects)));
        }
        let text = mutable_string(graph, &self.text());
        Ok(attributed_string(
            graph,
            "NSMutableAttributedString",
            text,
            &looks,
        ))
    }
}

/// The paragraph style of a part of a text. Parts that look the same have one, also in
/// another text of the nib. Parts with only the same style each have their own.
fn shared_paragraph(graph: &mut Graph, run: &Run, style: Attributes) -> usize {
    let known = graph.paragraphs.iter().find(|(objects, paragraph)| {
        *objects == run.objects && graph.objects[*paragraph].attributes == style
    });
    if let Some((_, paragraph)) = known {
        return *paragraph;
    }
    let paragraph = graph.push("NSParagraphStyle", style, false);
    graph.paragraphs.push((run.objects.clone(), paragraph));
    paragraph
}

/// The text of a text view that has one look, as attributed text.
pub(super) fn plain(
    graph: &mut Graph,
    text: usize,
    font: usize,
    colour: Option<usize>,
    alignment: u8,
) -> usize {
    let mut style: Attributes = mac_alignment(alignment).into_iter().collect();
    style.push(("NSTabStops", Value::Nil));
    let style = graph.add("NSMutableParagraphStyle", style);
    let mut objects = vec![("NSFont", font), (PARAGRAPH, style)];
    objects.extend(colour.map(|colour| ("NSColor", colour)));
    let look = look(graph, objects);
    attributed_string(graph, "NSAttributedString", text, &[("", look)])
}

/// The dictionary that says how a run looks. It has its keys by name.
fn look(graph: &mut Graph, mut objects: Vec<(&'static str, usize)>) -> usize {
    objects.sort();
    let mut entries = Vec::new();
    for (name, object) in objects {
        entries.extend([graph.string(name), object]);
    }
    graph.collection("NSDictionary", &entries)
}

/// A text of a text view. `ibtool` writes one that takes more than 512 bytes in memory as a
/// text that can change.
pub(super) fn long_string(graph: &mut Graph, text: &str) -> usize {
    /// The characters after ASCII that macOS keeps in one byte. With any other one in a
    /// text, each takes two.
    const MAC_ROMAN: &str = "ÄÅÇÉÑÖÜáàâäãåçéèêëíìîïñóòôöõúùûü†°¢£§•¶ß®©™´¨≠ÆØ∞±≤≥¥µ∂∑∏π∫ªºΩæø\
        ¿¡¬√ƒ≈∆«»…\u{a0}ÀÃÕŒœ–—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔ\u{f8ff}ÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ";
    let is_narrow = text
        .chars()
        .all(|character| character.is_ascii() || MAC_ROMAN.contains(character));
    let size = match is_narrow {
        true => text.chars().count(),
        false => text.encode_utf16().count() * 2,
    };
    match size > 512 {
        true => mutable_string(graph, text),
        false => graph.string(text),
    }
}

pub(super) fn mutable_string(graph: &mut Graph, text: &str) -> usize {
    let bytes = Value::Bytes(text.as_bytes().to_vec());
    graph.push("NSMutableString", vec![("NS.bytes", bytes)], false)
}

/// The shadow of a label, which counts up where the label counts down.
fn label_shadow(graph: &mut Graph, label: &Element) -> Result<usize, String> {
    let (width, height) = shadow_offset(label)?;
    let sides = [("NSShadowHoriz", width), ("NSShadowVert", -height)];
    let sides = sides.into_iter().filter(|(_, side)| *side != 0.0);
    let mut attributes: Attributes = sides
        .map(|(key, side)| (key, Value::Double(side)))
        .collect();
    let colour = colour_of(graph, label, "shadowColor")?;
    attributes.push(("NSShadowColor", colour.map_or(Value::Nil, at)));
    Ok(graph.add("NSShadow", attributes))
}

fn shadow_offset(label: &Element) -> Result<(f64, f64), String> {
    let Some(offset) = keyed(label, "size", "shadowOffset") else {
        return Ok(DEFAULT_OFFSET);
    };
    let side = |name| number_attribute(offset, name).map(|side| side.unwrap_or(0.0));
    Ok((side("width")?, side("height")?))
}

/// Text and the look of each part of it. Parts with the same look refer to it once, and a
/// table says how many characters each has and which look: two numbers, of seven bits a byte.
fn attributed_string(
    graph: &mut Graph,
    class: &str,
    text: usize,
    parts: &[(&str, usize)],
) -> usize {
    let mut attributes = vec![("NSString", at(text))];
    let mut looks: Vec<usize> = Vec::new();
    let mut lengths: Vec<(usize, usize)> = Vec::new();
    for (text, look) in parts {
        let known = looks.iter().position(|other| other == look);
        let position = known.unwrap_or_else(|| {
            looks.push(*look);
            looks.len() - 1
        });
        let length = text.encode_utf16().count();
        match lengths.last_mut() {
            Some((last, look)) if *look == position => *last += length,
            _ => lengths.push((length, position)),
        }
    }
    match looks[..] {
        [] => {}
        [look] => attributes.push(("NSAttributes", at(look))),
        _ => {
            let mut table = Vec::new();
            for (length, look) in lengths {
                push_varint(&mut table, length);
                push_varint(&mut table, look);
            }
            let looks = graph.push("NSMutableArray", inlined(&looks), false);
            let table = vec![("NS.bytes", Value::Bytes(table))];
            let table = graph.push("NSMutableData", table, false);
            attributes.push(("NSAttributes", at(looks)));
            attributes.push(("NSAttributeInfo", at(table)));
        }
    }
    graph.push(class, attributes, false)
}

fn push_varint(bytes: &mut Vec<u8>, mut value: usize) {
    while value >= 0x80 {
        bytes.push(value as u8 | 0x80);
        value >>= 7;
    }
    bytes.push(value as u8);
}

/// The settings of a paragraph style that an app does not get.
const PARAGRAPH_LOSES: [&str; 3] = [
    "allowsDefaultTighteningForTruncation",
    "baseWritingDirection",
    "tighteningFactorForTruncation",
];

/// The kind of document that a text is in.
#[derive(Clone, Copy)]
pub(super) struct Source {
    pub(super) plug_in: PlugIn,
    pub(super) is_xib: bool,
}

/// Whether the user can give parts of the text of a text field or a text view another look.
fn allows_editing(element: &Element) -> bool {
    ["textField", "textView"].contains(&element.name.as_str())
        && element.flag("allowsEditingTextAttributes", false)
}

/// Whether a label, a text field or a text view takes attributed text, and so no other text,
/// font or colour. One in a storyboard does if the user can change the look of its text.
pub(super) fn takes_attributed(element: &Element, source: Source) -> bool {
    has_attributed(element, source) || (allows_editing(element) && !source.is_xib)
}

/// Whether the nib has the attributed text of a label, a text field or a text view.
pub(super) fn has_attributed(element: &Element, source: Source) -> bool {
    element.flag("usesAttributedText", false)
        || (allows_editing(element) && source.plug_in < PlugIn::PLAIN_FIELDS)
}

/// What the attributed text of a document says that its nib does not hold. `ibtool` leaves
/// it out too, and says nothing.
pub(super) fn left_out(element: &Element, source: Source, warnings: &mut Vec<String>) {
    let text = keyed(element, "attributedString", "attributedText");
    if matches!(element.name.as_str(), "label" | "textField" | "textView")
        && takes_attributed(element, source)
        && text.is_none_or(|_| !has_attributed(element, source))
    {
        let children = element.children.iter().map(|child| child.attribute("key"));
        let mut lost: Vec<&str> = children
            .flatten()
            .chain(element.attribute("text").map(|_| "text"))
            .filter(|key| ["attributedText", "fontDescription", "text", "textColor"].contains(key))
            .collect();
        lost.sort();
        if !lost.is_empty() {
            warnings.push(format!(
                "a <{}> that takes attributed text has none, so it loses its {}",
                element.name,
                lost.join(", ")
            ));
        }
    }
    for child in &element.children {
        if child.name == "attributedString" && !child.is_for("userComments") {
            let has_one_style = matches!(element.name.as_str(), "label" | "refreshControl");
            warnings.extend(lost_attributes(child, has_one_style));
        }
        left_out(child, source, warnings);
    }
}

/// The attributed texts of button configurations that lose their look because the document
/// is in `Base.lproj`. `ibtool` does the same, and says nothing.
pub(super) fn lost_in_base(element: &Element, warnings: &mut Vec<String>) {
    if element.name == "buttonConfiguration" {
        let titles = ["attributedTitle", "attributedSubtitle"];
        for text in titles
            .into_iter()
            .filter_map(|key| keyed(element, "attributedString", key))
        {
            let mut looks = parts(text).filter_map(|part| part.child("attributes"));
            if looks.any(|look| look.children.iter().any(is_in_a_nib)) {
                let content = parts(text).filter_map(|part| text_of(part, "content").ok()?);
                warnings.push(format!(
                    "the text {:?} of a button configuration loses its fonts and colours, \
                     because the document is in Base.lproj",
                    content.collect::<String>()
                ));
            }
        }
    }
    for child in &element.children {
        lost_in_base(child, warnings);
    }
}

/// Whether a nib holds an attribute of a text, outside `Base.lproj`.
fn is_in_a_nib(attribute: &Element) -> bool {
    let key = attribute.attribute("key").unwrap_or(&attribute.name);
    [PARAGRAPH, "NSFont"].contains(&key) || COLOURS.contains(&key) || NUMBERS.contains(&key)
}

/// The fragments that are in the nib: the ones that have text.
fn parts(text: &Element) -> impl Iterator<Item = &Element> {
    text.children_named("fragment")
        .filter(|part| matches!(text_of(part, "content"), Ok(Some(text)) if !text.is_empty()))
}

fn lost_attributes(element: &Element, has_one_style: bool) -> Option<String> {
    let mut names = BTreeSet::new();
    let mut styles: Vec<&Element> = Vec::new();
    for attributes in parts(element).filter_map(|part| part.child("attributes")) {
        for attribute in &attributes.children {
            let key = attribute.attribute("key").unwrap_or(&attribute.name);
            // The font before the system replaced it says nothing about the look.
            if !is_in_a_nib(attribute) && key != "NSOriginalFont" {
                names.insert(key);
            }
        }
        if let Some(style) = keyed(attributes, "paragraphStyle", PARAGRAPH) {
            let lists = style.children.iter().filter(|it| !it.children.is_empty());
            names.extend(lists.map(|list| list.name.as_str()));
            // The nib has a direction, and UIKit reads it as the natural one.
            let is_lost = |name: &str| match style.attribute(name) {
                None | Some("natural") => false,
                Some(value) if name.starts_with("allows") => xml::is_yes(value),
                Some(value) => value.parse() != Ok(0.0),
            };
            names.extend(PARAGRAPH_LOSES.into_iter().filter(|name| is_lost(name)));
            styles.push(style);
        }
    }
    // The others keep every style.
    if has_one_style && styles.windows(2).any(|pair| pair[0] != pair[1]) {
        names.insert("every paragraph style after the first");
    }
    if names.is_empty() {
        return None;
    }
    let text: String = parts(element)
        .filter_map(|part| text_of(part, "content").ok()?)
        .collect();
    Some(format!(
        "the text \"{}\" loses what a compiled interface does not hold: {}",
        text.escape_debug(),
        names.into_iter().collect::<Vec<_>>().join(", ")
    ))
}

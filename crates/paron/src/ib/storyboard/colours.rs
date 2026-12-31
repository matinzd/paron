//! The colours of the elements, and the objects that a nib has for them.

use std::collections::BTreeSet;

use super::{
    Attributes, Graph, Node, at, is_inside, keyed, known_text_style, menu, same, table,
    three_digits, variation,
};
use crate::formats::xml::Element;
use crate::ib::colour;
use crate::ib::colour::{Colour, Components, Place};
use crate::ib::nib::Value;

/// What names a colour, beside its components.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum ColourName<'a> {
    None,
    System(&'a str),
    /// One of an asset catalogue. The program looks it up by its name, and takes the
    /// components when the catalogue does not have it.
    Catalogue(&'a str),
}

/// The colour an element gives a property, if it gives one.
pub(super) fn colour_of(
    graph: &mut Graph,
    element: &Element,
    key: &str,
) -> Result<Option<usize>, String> {
    let colour = read_colour(graph, element, key)?;
    Ok(colour.map(|(name, colour)| described_colour(graph, name, &colour)))
}

pub(super) fn described_colour(graph: &mut Graph, name: ColourName, colour: &Colour) -> usize {
    let names = match name {
        ColourName::None => Vec::new(),
        ColourName::System(name) => vec![("UISystemColorName", at(graph.string(name)))],
        ColourName::Catalogue(name) => vec![
            ("UIDynamicCatalogName", at(graph.string(name))),
            ("UIDynamicCatalogUseNibBundle", Value::Empty),
        ],
    };
    if let ColourName::Catalogue(_) = name {
        // Two colours with one name are one object. The components of a view's colour win over
        // the ones that a text has for every colour.
        let is_known = *colour != colour::UNKNOWN;
        let mut objects = graph.objects.iter();
        let same_name =
            |node: &Node| node.class == "UIColor" && node.attributes.starts_with(&names);
        if let Some(index) = objects.position(same_name) {
            if is_known {
                graph.objects[index].attributes = colour_attributes(names, colour);
            }
            return index;
        }
    }
    colour_object(graph, names, colour)
}

pub(super) fn read_colour<'a>(
    graph: &Graph,
    element: &'a Element,
    key: &str,
) -> Result<Option<(ColourName<'a>, Colour)>, String> {
    let Some(colour) = keyed(element, "color", key) else {
        return Ok(None);
    };
    if key == "tintColor" && system_name(colour) == Some("tintColor") {
        // A tint of "the tint" is no tint: a view takes the one of the view around it.
        return Ok(None);
    }
    // White follows the light or dark appearance here.
    let background = match (key, element.name.as_str()) {
        ("backgroundColor", "tableView")
            if variation::changes(element, key)
                && system_name(colour) == Some(SYSTEM_BACKGROUND) =>
        {
            None
        }
        ("backgroundColor", "textView" | "collectionView") => Some(SYSTEM_BACKGROUND),
        ("backgroundColor", "tableView") if !table::is_grouped(element) => {
            Some("tableBackgroundColor")
        }
        _ => None,
    };
    let is_in_text = element.name == "attributes";
    let is_matched = graph.context.is_colour_matched;
    let place = match is_in_text && !(is_matched && has_named_colour(element)) {
        true => Place::Attributes,
        false => graph.context.colour_place(),
    };
    let mut described = describe_colour(graph, colour, background, place)?;
    if is_in_text && is_matched && is_named(colour) && !graph.context.is_xib() {
        described.1 = colour::UNKNOWN;
    }
    if key == "backgroundColor" && table::says_its_own_background(element, described) {
        return Ok(None);
    }
    Ok(Some(described))
}

/// Whether one of the colours in an element is of an asset catalogue.
fn has_named_colour(element: &Element) -> bool {
    element.children_named("color").any(is_named)
}

fn is_named(colour: &Element) -> bool {
    colour.attribute("name").is_some() && colour.attribute("colorSpace").is_none()
}

/// What the system calls the background of its views.
const SYSTEM_BACKGROUND: &str = "systemBackgroundColor";

/// The name of a colour of the system.
fn system_name(colour: &Element) -> Option<&str> {
    // Xcode 11 wrote its own name, and beside it the one that older versions know.
    let attributes = [
        "systemColor",
        "xcode11CocoaTouchSystemColor",
        "cocoaTouchSystemColor",
    ];
    attributes
        .iter()
        .find_map(|attribute| colour.attribute(attribute))
}

/// The parts of a colour of an element, for a setting that is numbers and not an object.
pub(super) fn colour_parts(
    graph: &Graph,
    element: &Element,
    key: &str,
) -> Result<Option<[f64; 4]>, String> {
    let Some(described) = keyed(element, "color", key) else {
        return Ok(None);
    };
    if system_name(described).is_some() {
        let (_, colour) = describe_colour(graph, described, None, graph.context.colour_place())?;
        return Ok(Some(colour::parts(&colour)));
    }
    let named = described.attribute("name");
    let named = named.filter(|_| described.attribute("colorSpace").is_none());
    let place = match graph.context.is_xib() {
        true => Place::Resources,
        false => Place::Numbers,
    };
    let (described, place) = match named {
        Some(name) if !graph.context.is_colour_matched => {
            let described = in_resources(graph, name)?;
            let colour = colour::read_unmatched_resource(described, place)?;
            return Ok(Some(colour::parts(&colour)));
        }
        Some(name) => (in_resources(graph, name)?, Place::Resources),
        None => (described, place),
    };
    colour::read_parts(described, place, graph.context.is_colour_matched).map(Some)
}

/// The colour of an asset catalogue, as the document has it.
fn in_resources<'a>(graph: &Graph<'a>, name: &str) -> Result<&'a Element, String> {
    let resources = graph.context.resources.into_iter();
    resources
        .flat_map(|resources| resources.children_named("namedColor"))
        .find(|colour| colour.attribute("name") == Some(name))
        .and_then(|colour| colour.child("color"))
        .ok_or_else(|| format!("the document's resources lack the colour {name}"))
}

/// Name the colours and the text styles that do not exist, and that `ibtool` does not mention. Where
/// `ibtool` stops for one, there is an error and no warning.
pub(super) fn warn_of_missing(document: &Element, warnings: &mut Vec<String>) {
    let resources = document.children_named("resources");
    let images = resources.flat_map(|resources| resources.children_named("image"));
    for image in images.filter(|image| is_inside(image)) {
        warnings.push(format!(
            "the image {} is only in the document, so the app does not show it: add it to an asset \
             catalogue",
            image.attribute("name").unwrap_or_default()
        ));
    }
    let resources = document.children_named("resources");
    let named = resources.flat_map(|resources| resources.children_named("namedColor"));
    let named: BTreeSet<_> = named
        .filter_map(|colour| colour.attribute("name"))
        .collect();
    let is_matched = document.attribute("colorMatched") == Some("YES");
    let storyboard = document.child("scenes").map(|_| document);
    for element in std::iter::once(document).chain(menu::descendants(document)) {
        let id = element.attribute("id").unwrap_or("the document");
        let colours = element.children_named("color").filter(|it| is_named(it));
        for colour in colours.filter(|it| is_matched && can_be_missing(storyboard, it)) {
            let name = colour.attribute("name").unwrap_or_default();
            if !named.contains(name) {
                warnings.push(format!(
                    "the document does not have the components of the colour {name} of {id}, so \
                     the app needs the colour in its asset catalogue"
                ));
            }
        }
        let is_symbol = element.name == "preferredSymbolConfiguration";
        let font = element.child("fontDescription").filter(|_| !is_symbol);
        let style = font.and_then(|font| font.attribute("style"));
        if let Some(style) = style.filter(|style| known_text_style(style).is_none()) {
            warnings.push(format!(
                "the text style {style} of {id} does not exist, so its text has no font"
            ));
        }
    }
}

/// Whether `ibtool` goes on when the document does not have a colour of an asset catalogue. It
/// does for the tint of a storyboard and the background of a view, and stops for the others.
fn can_be_missing(storyboard: Option<&Element>, colour: &Element) -> bool {
    let tint = storyboard.and_then(|document| keyed(document, "color", "tintColor"));
    colour.is_for("backgroundColor") || tint.is_some_and(|tint| std::ptr::eq(tint, colour))
}

/// What a `<color>` says. `background` is what white and the background of the system are
/// called where it is.
pub(super) fn describe_colour<'a>(
    graph: &Graph,
    element: &'a Element,
    background: Option<&'static str>,
    place: Place,
) -> Result<(ColourName<'a>, Colour), String> {
    let is_matched = graph.context.is_colour_matched;
    if let Some(name) = system_name(element) {
        let name = background
            .filter(|_| name == SYSTEM_BACKGROUND)
            .unwrap_or(name);
        let colour = colour::system(name)
            .ok_or_else(|| format!("the system colour {name} is not one this version knows"))?;
        return Ok((ColourName::System(name), colour));
    }
    if let Some(name) = element.attribute("name").filter(|_| is_named(element)) {
        let described = match in_resources(graph, name) {
            Err(_) if is_matched && can_be_missing(graph.context.document, element) => {
                return Ok((ColourName::Catalogue(name), colour::UNKNOWN));
            }
            described => described?,
        };
        if !is_matched {
            // `ibtool` converts it like one without a name, and so loses the name.
            let colour = colour::read_unmatched_resource(described, place)?;
            return Ok((ColourName::None, colour));
        }
        let colour = colour::read(described, Place::Resources, true)?;
        return Ok((ColourName::Catalogue(name), colour));
    }
    let mut colour = colour::read(element, place, is_matched)?;
    let name = match plain_name(&mut colour) {
        Some("whiteColor") => ColourName::System(background.unwrap_or("whiteColor")),
        Some(name) => ColourName::System(name),
        None => ColourName::None,
    };
    Ok((name, colour))
}

/// The name of white, black and clear, which `ibtool` gives a grey that is within the
/// precision of a component of one of them.
fn plain_name(colour: &mut Colour) -> Option<&'static str> {
    let Components::Grey(white) = &mut colour.components else {
        return None;
    };
    let near = |a: f64, b: f64| (a - b).abs() <= f32::EPSILON.into();
    let plain = [
        ("whiteColor", 1.0, 1.0),
        ("blackColor", 0.0, 1.0),
        ("clearColor", 0.0, 0.0),
    ];
    let (name, exact_white, exact_alpha) = plain
        .into_iter()
        .find(|plain| near(*white, plain.1) && near(colour.alpha, plain.2))?;
    (*white, colour.alpha) = (exact_white, exact_alpha);
    Some(name)
}

/// The colour of a text that has none of its own.
pub(super) fn black(graph: &mut Graph) -> usize {
    named_grey(graph, "blackColor", 1.0)
}

pub(super) fn clear(graph: &mut Graph) -> usize {
    named_grey(graph, "clearColor", 0.0)
}

fn named_grey(graph: &mut Graph, name: &str, alpha: f64) -> usize {
    named_colour(graph, name, Components::Grey(0.0), alpha)
}

pub(super) fn named_colour(
    graph: &mut Graph,
    name: &str,
    components: Components,
    alpha: f64,
) -> usize {
    let colour = Colour { components, alpha };
    let name = ("UISystemColorName", at(graph.string(name)));
    colour_object(graph, vec![name], &colour)
}

/// The colour of a label that has none of its own.
pub(super) fn label_colour(graph: &mut Graph) -> usize {
    named_grey(graph, "labelColor", 1.0)
}

/// A colour with the attributes that name it.
pub(super) fn colour_object(graph: &mut Graph, names: Attributes, colour: &Colour) -> usize {
    graph.add("UIColor", colour_attributes(names, colour))
}

pub(super) fn colour_attributes(mut attributes: Attributes, colour: &Colour) -> Attributes {
    let (parts, text, space): (Vec<_>, _, _) = match colour.components {
        Components::Grey(white) => (vec![("UIWhite", "UIWhite-Double", white)], "NSWhite", 4),
        Components::Rgb([red, green, blue]) => (
            vec![
                ("UIRed", "UIRed-Double", red),
                ("UIGreen", "UIGreen-Double", green),
                ("UIBlue", "UIBlue-Double", blue),
            ],
            "NSRGB",
            2,
        ),
    };
    let count = parts.len() as u8 + 1;
    attributes.push(("UIColorComponentCount", Value::Small(count)));
    let mut digits: Vec<String> = parts.iter().map(|part| three_digits(part.2)).collect();
    if !same(colour.alpha, 1.0) {
        digits.push(three_digits(colour.alpha));
    }
    let alpha = ("UIAlpha", "UIAlpha-Double", colour.alpha);
    for (key, exact_key, value) in parts.into_iter().chain([alpha]) {
        // In single precision, and again in double when that loses some.
        attributes.push((key, Value::Number(value as f32)));
        if !same(f64::from(value as f32), value) {
            attributes.push((exact_key, Value::Double(value)));
        }
    }
    attributes.push((text, Value::Bytes(digits.join(" ").into_bytes())));
    attributes.push(("NSColorSpace", Value::Small(space)));
    attributes
}

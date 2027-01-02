//! The constraints of Auto Layout.

use super::{
    Graph, at, collection, declared_constraints, id_of, name_class, number, number_attribute, same,
    variation,
};
use crate::formats::xml::{self, Element};
use crate::ib::nib::Value;

/// Whether a document uses Auto Layout. In a storyboard that does not say so, `ibtool` leaves the
/// constraints out without a word, with the guides beside them. In a xib it keeps them.
pub(super) fn is_on(document: &Element) -> bool {
    document.flag("useAutolayout", false)
}

fn leaves_out_constraints(document: &Element) -> bool {
    document.child("scenes").is_some() && !is_on(document)
}

/// Leave out what only Auto Layout needs, when it is not on.
pub(super) fn settle(document: &mut Element) {
    if is_on(document) {
        return;
    }
    if leaves_out_constraints(document) {
        remove(document);
    }
    add_masks(document);
}

/// Give a view without a mask the one that keeps its height, and its place between the top and the
/// bottom.
fn add_masks(element: &mut Element) {
    let is_view = element
        .children_named("rect")
        .any(|rect| rect.is_for("frame"));
    if is_view && element.child("autoresizingMask").is_none() {
        let mask = "<autoresizingMask key=\"autoresizingMask\" flexibleMinY=\"YES\" \
                    flexibleMaxY=\"YES\"/>";
        element.children.push(xml::parse(mask).expect("parses"));
    }
    element.children.iter_mut().for_each(add_masks);
}

fn remove(element: &mut Element) {
    for name in [
        "preferredMaxLayoutWidth",
        "translatesAutoresizingMaskIntoConstraints",
    ] {
        element.attributes.remove(name);
    }
    // A cell with an old content view keeps its own.
    if !collection::has_old_content_view(element) {
        let has_constraints = declared_constraints(element).next().is_some();
        element
            .children
            .retain(|child| !["constraints", "layoutGuides"].contains(&child.name.as_str()));
        for variation in &mut element.children {
            if variation.name == "variation" {
                let parts = &mut variation.children;
                parts.retain(|part| part.name != "mask" || !part.is_for("constraints"));
            }
        }
        // The cell still gets the constraints that `ibtool` adds for the ones it leaves out.
        if has_constraints && element.name == "collectionViewCellContentView" {
            let placeholder = "<constraints><constraint placeholder=\"YES\"/></constraints>";
            let placeholder = xml::parse(placeholder).expect("parses");
            element.children.push(placeholder);
        }
    }
    element.children.iter_mut().for_each(remove);
}

/// How many constraints [`settle`] leaves out.
fn lost(element: &Element) -> usize {
    let keeps_its_own = collection::has_old_content_view(element);
    let children = element.children.iter();
    let children = children.filter(|child| !(keeps_its_own && child.name == "constraints"));
    let inside: usize = children.map(lost).sum();
    inside + usize::from(element.name == "constraint")
}

/// Say that a document has constraints for nothing.
pub(super) fn left_out(document: &Element, warnings: &mut Vec<String>) {
    let count = lost(document);
    if count > 0 && leaves_out_constraints(document) {
        warnings.push(format!(
            "Auto Layout is off, because the document does not have useAutolayout=\"YES\", so \
             constraints are left out, as with Xcode: {count}"
        ));
    }
}

/// An attribute a constraint relates: its `NSLayoutAttribute` number, the plain
/// attribute behind a margin one, and which way that margin lies.
pub(super) fn layout_attribute(name: &str) -> Result<(u8, u8, f64), String> {
    let plain = |number| (number, number, 0.0);
    Ok(match name {
        "left" => plain(1),
        "right" => plain(2),
        "top" => plain(3),
        "bottom" => plain(4),
        "leading" => plain(5),
        "trailing" => plain(6),
        "width" => plain(7),
        "height" => plain(8),
        "centerX" => plain(9),
        "centerY" => plain(10),
        "baseline" => plain(11),
        "firstBaseline" => plain(12),
        "leftMargin" => (13, 1, 1.0),
        "rightMargin" => (14, 2, -1.0),
        "topMargin" => (15, 3, 1.0),
        "bottomMargin" => (16, 4, -1.0),
        "leadingMargin" => (17, 5, 1.0),
        "trailingMargin" => (18, 6, -1.0),
        "centerXWithinMargins" => (19, 9, 1.0),
        "centerYWithinMargins" => (20, 10, 1.0),
        other => {
            return Err(format!(
                "Interface Builder has no layout attribute '{other}'. The last baseline is \
                 'baseline'"
            ));
        }
    })
}

/// Fill in one constraint; `owner` is the view that holds it, which is what a
/// constraint relates when it names no first item.
///
/// Every attribute is written twice. The `V2` keys carry what the storyboard
/// says; the plain ones say the same without margins, for a system that has none.
pub(super) fn constraint(
    graph: &mut Graph,
    element: &Element,
    owner: usize,
) -> Result<usize, String> {
    let id = id_of(element)?;
    let name = |key| element.attribute(key);
    let item = |graph: &Graph, item: &str| {
        graph.ids.get(item).copied().ok_or_else(|| {
            format!("the constraint {id} refers to {item}, which is not supported yet")
        })
    };

    let first = match name("firstItem") {
        Some(first) => item(graph, first)?,
        None => owner,
    };
    let attribute = name("firstAttribute")
        .ok_or_else(|| format!("the constraint {id} has no firstAttribute"))?;
    let (attribute, plain, side) = layout_attribute(attribute)?;
    let mut plain_offset = -side * graph.margin(first, plain);
    let mut related = vec![first];
    let mut attributes = vec![
        ("NSFirstItem", at(first)),
        ("NSFirstAttributeV2", Value::Small(attribute)),
        ("NSFirstAttribute", Value::Small(plain)),
    ];
    match name("relation") {
        None | Some("equal") => {}
        Some("lessThanOrEqual") => attributes.push(("NSRelation", number(-1))),
        Some("greaterThanOrEqual") => attributes.push(("NSRelation", number(1))),
        Some(other) => return Err(format!("the constraint {id} has the relation '{other}'")),
    }
    if let Some(text) = name("multiplier") {
        // `ibtool` takes 1 for what it cannot read: see `warnings`.
        let multiplier = ratio(text).unwrap_or(1.0);
        if !same(multiplier.into(), 1.0) {
            attributes.push(("NSMultiplier", Value::Double(multiplier.into())));
        }
    }
    if let Some(second) = name("secondItem") {
        let attribute = name("secondAttribute")
            .ok_or_else(|| format!("the constraint {id} has no secondAttribute"))?;
        let (attribute, plain, side) = layout_attribute(attribute)?;
        let second = item(graph, second)?;
        plain_offset += side * graph.margin(second, plain);
        related.push(second);
        attributes.push(("NSSecondItem", at(second)));
        attributes.push(("NSSecondAttributeV2", Value::Small(attribute)));
        attributes.push(("NSSecondAttribute", Value::Small(plain)));
    }

    // Standard spacing is a name the system resolves; the number beside it is
    // only what the canvas shows.
    let own = variation::with_constant(graph.context.size_classes, element)?;
    let symbolic = match (own.attribute("symbolic"), own.attribute("symbolType")) {
        (None, None) => false,
        (Some(value), None) if xml::is_yes(value) => true,
        (_, Some("standard")) => true,
        _ => {
            return Err(format!(
                "the constraint {id} uses spacing that is not supported yet"
            ));
        }
    };
    let constant = if symbolic {
        attributes.push(("NSSymbolicConstant", at(graph.string("NSSpace"))));
        0.0
    } else {
        number_attribute(own, "constant")?.unwrap_or(0.0)
    };
    if constant != 0.0 {
        attributes.push(("NSConstantV2", Value::Double(constant)));
    }
    attributes.push(("NSShouldBeArchived", Value::Empty));
    match number_attribute(element, "priority")? {
        None | Some(1000.0) => {}
        Some(priority) => attributes.push(("NSPriority", number(priority as i64))),
    }
    if let Some(identifier) = name("identifier") {
        attributes.push(("NSLayoutIdentifier", at(graph.string(identifier))));
    }
    if constant + plain_offset != 0.0 {
        attributes.push(("NSConstant", Value::Double(constant + plain_offset)));
    }

    name_class(graph, element, "NSLayoutConstraint", &mut attributes);

    let object = graph.ids[id];
    // The nib lists what a constraint further out relates before its siblings.
    for item in &mut related {
        *item = graph.listed_instead.get(item).copied().unwrap_or(*item);
    }
    graph.contents.insert(object, related);
    graph.fill(object, attributes);
    variation::constraint(graph, element, object)?;
    Ok(object)
}

/// A multiplier: a number, a ratio such as `16:9` or `1/3`, or a percentage. `ibtool` keeps
/// it to single precision, and reads only digits above zero: not `-1`, `.5` or `1e2`.
pub(super) fn ratio(text: &str) -> Option<f32> {
    let number = |text: &str| {
        let text = text.trim();
        let (whole, fraction) = text.split_once('.').unwrap_or((text, "0"));
        let is_digits = |it: &str| !it.is_empty() && it.bytes().all(|it| it.is_ascii_digit());
        let is_zero = text.bytes().all(|it| matches!(it, b'0' | b'.'));
        if !is_digits(whole) || !is_digits(fraction) || is_zero {
            return None;
        }
        text.parse::<f32>().ok()
    };
    if let Some((width, height)) = text.split_once([':', '/']) {
        return Some(number(width)? / number(height)?);
    }
    match text.trim().strip_suffix('%') {
        Some(percentage) => Some(number(percentage)? / 100.0),
        None => number(text),
    }
}

/// A constraint of the system, which makes an attribute of two objects equal.
pub(super) fn system_constraint(
    graph: &mut Graph,
    name: &str,
    attribute: u8,
    first: usize,
    second: usize,
) -> usize {
    let identifier = graph.string(name);
    graph.add(
        "NSLayoutConstraint",
        vec![
            ("NSFirstItem", at(first)),
            ("NSFirstAttributeV2", Value::Small(attribute)),
            ("NSFirstAttribute", Value::Small(attribute)),
            ("NSSecondItem", at(second)),
            ("NSSecondAttributeV2", Value::Small(attribute)),
            ("NSSecondAttribute", Value::Small(attribute)),
            ("NSShouldBeArchived", Value::Flag),
            ("NSLayoutIdentifier", at(identifier)),
        ],
    )
}

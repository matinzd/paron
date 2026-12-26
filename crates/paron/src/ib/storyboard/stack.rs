//! Stack views: how they arrange the views inside them.

use super::{
    Attributes, Graph, SizeClasses, VIEW_PARTS, at, boolean, choice, has_margins, number_attribute,
    refuse_others, subviews, variation,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// What a stack view that arranges anything places without their frames: itself and what
/// it arranges, by identifier.
pub(super) fn arranged(classes: SizeClasses, view: &Element) -> Vec<&str> {
    if view.name != "stackView" {
        return Vec::new();
    }
    // A variation that is not supported stops the build when the view is built.
    let absent = variation::absent_views(classes, view).unwrap_or_default();
    let views = subviews(view).iter();
    let mut arranged: Vec<&str> = views.filter_map(|view| view.attribute("id")).collect();
    arranged.retain(|id| !absent.contains(id));
    if !arranged.is_empty() {
        arranged.extend(view.attribute("id"));
    }
    arranged
}

/// What the document calls the values of an enumeration, in the order of UIKit.
pub(super) fn choices(name: &str) -> &'static [&'static str] {
    match name {
        "axis" => &["horizontal", "vertical"],
        "distribution" => &[
            "fill",
            "fillEqually",
            "fillProportionally",
            "equalSpacing",
            "equalCentering",
        ],
        _ => &[
            "fill",
            "leading|top",
            "firstBaseline",
            "center",
            "trailing|bottom",
            "lastBaseline",
        ],
    }
}

/// The space between the views, if the document says it.
pub(super) fn spacing(element: &Element) -> Result<Option<f64>, String> {
    match element.attribute("spacingType") {
        // The space of the system, which UIKit finds by this number.
        Some("standard") => Ok(Some(f64::from(f32::MIN_POSITIVE))),
        _ => number_attribute(element, "spacing"),
    }
}

/// What a stack view has after what every view has. `children` are the objects of the
/// views inside it.
pub(super) fn attributes(
    graph: &mut Graph,
    element: &Element,
    children: &[usize],
    attributes: &mut Attributes,
) -> Result<(), String> {
    refuse_others(element, &[&VIEW_PARTS[..], &["subviews"]].concat(), &[])?;
    if !children.is_empty() {
        let arranged = graph.collection("NSArray", children);
        attributes.push(("UIStackViewArrangedSubviews", at(arranged)));
    }
    let first = Value::Small(0);
    let axis = choice(element, "axis", choices("axis"))?;
    let distribution = choice(element, "distribution", choices("distribution"))?;
    let alignment = choice(element, "alignment", choices("alignment"))?;
    let spacing = spacing(element)?.unwrap_or(0.0);
    let is_to_baseline = element.attribute("baselineRelativeArrangement") == Some("YES");
    attributes.extend([
        ("UIStackViewAxis", axis.unwrap_or(first.clone())),
        (
            "UIStackViewDistribution",
            distribution.unwrap_or(first.clone()),
        ),
        ("UIStackViewAlignment", alignment.unwrap_or(first)),
        ("UIStackViewSpacing", Value::Double(spacing)),
        ("UIStackViewBaselineRelative", boolean(is_to_baseline)),
        (
            "UIStackViewLayoutMarginsRelative",
            boolean(has_margins(element)),
        ),
    ]);
    Ok(())
}

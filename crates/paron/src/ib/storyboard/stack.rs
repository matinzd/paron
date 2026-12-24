//! Stack views: how they arrange the views inside them.

use super::{
    Attributes, Graph, VIEW_PARTS, at, boolean, choice, keyed, number_attribute, refuse_others,
    subviews,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// What a stack view that arranges anything places without their frames: itself and what
/// it arranges, by identifier.
pub(super) fn arranged(view: &Element) -> impl Iterator<Item = &str> {
    let arranged = match view.name.as_str() {
        "stackView" => subviews(view),
        _ => &[],
    };
    let stack = (!arranged.is_empty()).then_some(view);
    let placed = stack.into_iter().chain(arranged);
    placed.filter_map(|view| view.attribute("id"))
}

/// Whether the document says how much space a view keeps around what it holds.
fn has_margins(view: &Element) -> bool {
    keyed(view, "edgeInsets", "layoutMargins").is_some()
        || keyed(view, "directionalEdgeInsets", "directionalLayoutMargins").is_some()
}

/// The margins of a stack view that has none of its own.
pub(super) fn stock_margins(view: &Element) -> Option<Value> {
    (view.name == "stackView" && !has_margins(view)).then(|| super::rect(0.0, 0.0, 0.0, 0.0))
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
    let axis = choice(element, "axis", &["horizontal", "vertical"])?;
    let distribution = choice(
        element,
        "distribution",
        &[
            "fill",
            "fillEqually",
            "fillProportionally",
            "equalSpacing",
            "equalCentering",
        ],
    )?;
    let alignment = choice(
        element,
        "alignment",
        &[
            "fill",
            "leading|top",
            "firstBaseline",
            "center",
            "trailing|bottom",
            "lastBaseline",
        ],
    )?;
    let spacing = match element.attribute("spacingType") {
        // The space of the system, which UIKit finds by this number.
        Some("standard") => f64::from(f32::MIN_POSITIVE),
        _ => number_attribute(element, "spacing")?.unwrap_or(0.0),
    };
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

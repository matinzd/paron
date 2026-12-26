//! The layout guides that a controller had before iOS 11: the edge of the bars at its top and
//! at its bottom, which the safe area replaced.
//!
//! In a nib they are hidden views inside the view of the controller. When the view loads,
//! UIKit replaces the constraints in `_UILayoutGuideConstraintsToRemove` by its own.

use super::{Attributes, Graph, Scene, at, id_of, number};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// The guides of a controller.
fn guides<'a>(scene: &Scene<'a>) -> impl Iterator<Item = &'a Element> {
    let declared = scene.controller.children_named("layoutGuides");
    declared.flat_map(|guides| &guides.children)
}

/// Reserve an object for each guide of a controller, by its id.
pub(super) fn declare(graph: &mut Graph, scene: &Scene) -> Result<(), String> {
    for guide in guides(scene) {
        let object = graph.reserve("_UILayoutGuide");
        graph.ids.insert(id_of(guide)?.to_string(), object);
    }
    Ok(())
}

/// What the view of a controller holds for its guides.
#[derive(Default)]
pub(super) struct Built {
    pub(super) guides: Vec<usize>,
    pub(super) constraints: Vec<usize>,
}

/// Fill in the guides of a controller, for its `view`. A view without a safe area has both of
/// them, also when the document does not say so.
pub(super) fn build(
    graph: &mut Graph,
    scene: &Scene,
    view: usize,
    has_safe_area: bool,
) -> Result<Built, String> {
    let mut guides = guides(scene)
        .map(|guide| {
            let kind = guide.attribute("type").unwrap_or_default();
            Ok((kind, graph.ids[id_of(guide)?]))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let is_missing = |kind| !has_safe_area && guides.iter().all(|(other, _)| *other != kind);
    let (no_top, no_bottom) = (is_missing("top"), is_missing("bottom"));
    if no_top {
        guides.insert(0, ("top", graph.reserve("_UILayoutGuide")));
    }
    if no_bottom {
        guides.push(("bottom", graph.reserve("_UILayoutGuide")));
    }

    let mut built = Built::default();
    for (kind, guide) in guides {
        let (identifier, edge) = match kind {
            // The top of the guide is the one of the view.
            "top" => ("_UIViewControllerTop", equal(graph, 3, guide, view)),
            "bottom" => ("_UIViewControllerBottom", equal(graph, 4, view, guide)),
            other => return Err(format!("a layout guide of the type '{other}'")),
        };
        let leading = equal(graph, 5, guide, view);
        let height = none(graph, "NSLayoutConstraint", 8, guide, None);
        let width = none(graph, "_UILayoutSupportConstraint", 7, guide, Some(999));
        let removed = match kind {
            "top" => [leading, edge, height],
            _ => [leading, height, edge],
        };
        let own = graph.collection("NSMutableArray", &[width]);
        let to_remove = graph.collection("NSArray", &removed);
        let identifier = graph.string(identifier);
        graph.fill(
            guide,
            vec![
                ("UIDeepDrawRect", Value::Empty),
                ("UIOpaque", Value::Empty),
                ("UIHidden", Value::Empty),
                ("UIAutoresizeSubviews", Value::Empty),
                (
                    "UIViewDoesNotTranslateAutoresizingMaskIntoConstraints",
                    Value::Empty,
                ),
                ("UIViewAutolayoutConstraints", at(own)),
                ("UIViewSemanticContentAttribute", Value::Small(0)),
                ("UIViewLargeContentStoredProperties", Value::Nil),
                ("_UILayoutGuideIdentifier", at(identifier)),
                ("_UILayoutGuideConstraintsToRemove", at(to_remove)),
            ],
        );
        built.guides.push(guide);
        built.constraints.extend(removed);
    }
    Ok(built)
}

/// A constraint that makes an attribute of two objects equal.
fn equal(graph: &mut Graph, attribute: u8, first: usize, second: usize) -> usize {
    graph.add(
        "NSLayoutConstraint",
        equal_attributes(attribute, first, second),
    )
}

/// What such a constraint says.
pub(super) fn equal_attributes(attribute: u8, first: usize, second: usize) -> Attributes {
    vec![
        ("NSFirstItem", at(first)),
        ("NSFirstAttributeV2", Value::Small(attribute)),
        ("NSFirstAttribute", Value::Small(attribute)),
        ("NSSecondItem", at(second)),
        ("NSSecondAttributeV2", Value::Small(attribute)),
        ("NSSecondAttribute", Value::Small(attribute)),
        ("NSShouldBeArchived", Value::Empty),
    ]
}

/// A constraint that makes the width or the height of a guide zero.
fn none(
    graph: &mut Graph,
    class: &str,
    attribute: u8,
    guide: usize,
    priority: Option<i64>,
) -> usize {
    let mut attributes: Attributes = vec![
        ("NSFirstItem", at(guide)),
        ("NSFirstAttributeV2", Value::Small(attribute)),
        ("NSFirstAttribute", Value::Small(attribute)),
        ("NSShouldBeArchived", Value::Empty),
    ];
    attributes.extend(priority.map(|priority| ("NSPriority", number(priority))));
    graph.add(class, attributes)
}

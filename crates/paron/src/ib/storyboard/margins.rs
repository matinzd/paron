//! The margins of a view.

use super::{Attributes, keyed, number_attribute, rect};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// The space between the edges of a view and its margins.
#[derive(Clone, Copy)]
pub(super) struct Margins {
    pub(super) top: f64,
    pub(super) left: f64,
    pub(super) bottom: f64,
    pub(super) right: f64,
}

impl Margins {
    /// What the plain form of a margin constraint assumes of a view that says nothing.
    pub(super) const STANDARD: Margins = Margins::equal(8.0);

    pub(super) const fn equal(size: f64) -> Margins {
        Margins {
            top: size,
            left: size,
            bottom: size,
            right: size,
        }
    }

    /// The margins of a view that has some of its own.
    pub(super) fn of(element: &Element) -> Result<Option<Margins>, String> {
        // This one has none, whatever the document says.
        if element.name == "navigationBar" {
            return Ok(Some(Margins::equal(0.0)));
        }
        let directional = directional_margins(element);
        let Some(margins) = directional.or(keyed(element, "edgeInsets", "layoutMargins")) else {
            let has_none = ["stackView", "mapView"].contains(&element.name.as_str());
            return Ok(has_none.then_some(Margins::equal(0.0)));
        };
        Margins::read(margins, directional.is_some()).map(Some)
    }

    /// What an element that says the four of them has.
    pub(super) fn read(margins: &Element, is_directional: bool) -> Result<Margins, String> {
        let (left, right) = match is_directional {
            true => ("leading", "trailing"),
            false => ("left", "right"),
        };
        let edge = |name| number_attribute(margins, name).map(|edge| edge.unwrap_or(0.0));
        Ok(Margins {
            top: edge("top")?,
            left: edge(left)?,
            bottom: edge("bottom")?,
            right: edge(right)?,
        })
    }
}

/// The margins that start and end where the text does. Plain ones win, if a view that changes
/// with the size class has both.
pub(super) fn directional_margins(element: &Element) -> Option<&Element> {
    keyed(element, "directionalEdgeInsets", "directionalLayoutMargins")
        .filter(|_| keyed(element, "edgeInsets", "layoutMargins").is_none())
}

/// Whether the document says how much space a view keeps around what it holds.
pub(super) fn has_margins(element: &Element) -> bool {
    directional_margins(element).is_some()
        || keyed(element, "edgeInsets", "layoutMargins").is_some()
}

/// The space a view keeps around what it holds.
pub(super) fn margins(element: &Element, attributes: &mut Attributes) -> Result<(), String> {
    if let Some(margins) = Margins::of(element)? {
        let margins = rect(margins.top, margins.left, margins.bottom, margins.right);
        attributes.push(("UIViewLayoutMargins", margins));
    }
    if element.attribute("layoutMarginsFollowReadableWidth") == Some("YES") {
        attributes.push(("UIViewLayoutMarginsFollowReadableWidth", Value::Empty));
    }
    if element.attribute("preservesSuperviewLayoutMargins") == Some("YES") {
        attributes.push(("UIViewPreservesSuperviewMargins", Value::Empty));
        // One bit for each edge.
        attributes.push(("UIViewPreservesSpecificSuperviewMargins", Value::Small(15)));
    }
    if element.name == "navigationBar" || directional_margins(element).is_some() {
        attributes.push(("UIViewLayoutMarginsAreDirectional", Value::Empty));
    }
    if element.attribute("insetsLayoutMarginsFromSafeArea") == Some("NO") {
        attributes.push(("UIViewInsetsLayoutMarginsFromSafeArea", Value::Small(0)));
    }
    Ok(())
}

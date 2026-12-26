//! Scroll views: how they scroll, and the guides for their content and their frame.

use super::{
    Attributes, Graph, VIEW_PARTS, at, choice, id_of, inset, number_attribute, picker,
    refuse_others, same, system_constraint,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// A layout guide that only a view that scrolls has.
pub(super) struct Guide<'a> {
    pub(super) element: &'a Element,
    pub(super) class: &'static str,
}

/// The guides a scroll view declares, apart from its safe area.
pub(super) fn guides(view: &Element) -> impl Iterator<Item = Guide<'_>> {
    let declared = view.children_named("viewLayoutGuide");
    declared
        .filter(|_| ["scrollView", "textView"].contains(&view.name.as_str()))
        .filter_map(|element| {
            let class = match element.attribute("key")? {
                "contentLayoutGuide" => "_UIScrollViewLayoutGuide",
                "frameLayoutGuide" => "UILayoutGuide",
                _ => return None,
            };
            Some(Guide { element, class })
        })
}

/// Fill in a guide of a scroll view, with the constraints that pin it to the view until
/// the view moves it.
pub(super) fn fill_guide(graph: &mut Graph, guide: &Guide, view: usize) -> Result<(), String> {
    let object = graph.ids[id_of(guide.element)?];
    let (identifier, sides): (&str, &[(&str, u8)]) = match guide.class {
        "UILayoutGuide" => (
            "UIScrollView-frameLayoutGuide",
            &[("minX", 1), ("minY", 3), ("width", 7), ("height", 8)],
        ),
        _ => (
            "UIScrollView-contentLayoutGuide",
            &[("minX", 1), ("minY", 3)],
        ),
    };
    let sides: Vec<usize> = sides
        .iter()
        .map(|(side, attribute)| {
            let name = format!("{identifier}-{side}");
            system_constraint(graph, &name, *attribute, object, view)
        })
        .collect();
    let system_constraints = graph.collection("NSArray", &sides);
    let identifier = graph.string(identifier);
    graph.fill(
        object,
        vec![
            ("UILayoutGuideOwningView", at(view)),
            ("UILayoutGuideIdentifier", at(identifier)),
            ("UILayoutGuideOwningViewIsLocked", Value::Empty),
            ("UILayoutGuideShouldBeArchived", Value::Flag),
            ("UILayoutGuideAllowsNegativeDimensions", Value::Flag),
            ("UILayoutGuideSystemConstraints", at(system_constraints)),
        ],
    );
    Ok(())
}

/// What a scroll view, and a table view or a text view because it scrolls, has after what every view has.
pub(super) fn attributes(
    graph: &Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    if element.name == "scrollView" {
        refuse_others(element, &[&VIEW_PARTS[..], &["subviews"]].concat(), &[])?;
    }
    let insets = inset(element, "scrollIndicatorInsets")?;
    attributes.extend(insets.map(|insets| ("UIScrollIndicatorInsets", insets)));
    attributes.push((
        "UIScrollViewIndicatorInsetAdjustmentBehavior",
        Value::Small(1),
    ));
    let style = choice(element, "indicatorStyle", &["default", "black", "white"])?;
    attributes.extend(style.map(|style| ("UIIndicatorStyle", style)));
    // `ibtool` leaves this out for a table.
    let hides_vertical = if element.name == "tableView" {
        ""
    } else {
        "NO"
    };
    for (name, value, key, written) in [
        ("bounces", "NO", "UIBounceEnabled", Value::Flag),
        (
            "showsHorizontalScrollIndicator",
            "NO",
            "UIShowsHorizontalScrollIndicator",
            Value::Flag,
        ),
        (
            "showsVerticalScrollIndicator",
            hides_vertical,
            "UIShowsVerticalScrollIndicator",
            Value::Flag,
        ),
        ("scrollEnabled", "NO", "UIScrollDisabled", Value::Empty),
        (
            "delaysContentTouches",
            "NO",
            "UIDelaysContentTouches",
            Value::Flag,
        ),
        (
            "canCancelContentTouches",
            "NO",
            "UICanCancelContentTouches",
            Value::Flag,
        ),
        ("pagingEnabled", "YES", "UIPagingEnabled", Value::Empty),
    ] {
        if element.attribute(name) == Some(value) {
            attributes.push((key, written));
        }
    }
    if element.attribute("bouncesZoom") != Some("NO") {
        attributes.push(("UIBouncesZoom", Value::Empty));
    }
    for (name, key) in [
        ("alwaysBounceVertical", "UIAlwaysBounceVertical"),
        ("alwaysBounceHorizontal", "UIAlwaysBounceHorizontal"),
        ("directionalLockEnabled", "UIDirectionalLockEnabled"),
    ] {
        if element.attribute(name) == Some("YES") {
            attributes.push((key, Value::Empty));
        }
    }
    for (name, key) in [
        ("minimumZoomScale", "UIMinimumZoomScale"),
        ("maximumZoomScale", "UIMaximumZoomScale"),
    ] {
        let scale = number_attribute(element, name)?.filter(|scale| !same(*scale, 1.0));
        attributes.extend(scale.map(|scale| (key, Value::Number(scale as f32))));
    }
    if let Some(control) = picker::refresh_control_of(element) {
        attributes.push(("UIRefreshControl", at(graph.ids[id_of(control)?])));
    }
    if element.name == "collectionView" && element.attribute("dataMode") != Some("none") {
        attributes.push(("UIDelegate", Value::Nil));
    }
    let dismissal = choice(
        element,
        "keyboardDismissMode",
        &["none", "onDrag", "interactive"],
    )?;
    attributes.extend(dismissal.map(|mode| ("UIKeyboardDismissMode", mode)));
    let adjustment = choice(
        element,
        "contentInsetAdjustmentBehavior",
        &["automatic", "scrollableAxes", "never", "always"],
    )?;
    attributes.push((
        "UIScrollViewContentInsetAdjustmentBehavior",
        adjustment.unwrap_or(Value::Small(0)),
    ));
    Ok(())
}

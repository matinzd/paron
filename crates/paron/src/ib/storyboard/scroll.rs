//! Scroll views: how they scroll.

use super::{
    Attributes, Graph, VIEW_PARTS, at, choice, id_of, inset, number_attribute, picker,
    refuse_others, same,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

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

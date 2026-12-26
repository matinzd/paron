//! Gesture recognizers, which are beside the controller of a scene or the view of a xib.
//!
//! A view has them through the outlet collection `gestureRecognizers`. In a storyboard they
//! are in the nib of the controller, and the nib of the view only refers to them.

use super::{
    Attributes, Graph, Value, at, boolean, custom_class, declared_connections, id_of, number,
    number_attribute, refuse_others, runtime_attributes, same,
};
use crate::formats::xml::Element;

/// What the elements are called, and the class of each.
const CLASSES: [(&str, &str); 8] = [
    ("gestureRecognizer", "UIGestureRecognizer"),
    ("panGestureRecognizer", "UIPanGestureRecognizer"),
    ("pinchGestureRecognizer", "UIPinchGestureRecognizer"),
    ("pongPressGestureRecognizer", "UILongPressGestureRecognizer"),
    ("rotationGestureRecognizer", "UIRotationGestureRecognizer"),
    (
        "screenEdgePanGestureRecognizer",
        "UIScreenEdgePanGestureRecognizer",
    ),
    ("swipeGestureRecognizer", "UISwipeGestureRecognizer"),
    ("tapGestureRecognizer", "UITapGestureRecognizer"),
];

pub(super) fn is_recognizer(element: &Element) -> bool {
    class(element).is_some()
}

/// The stock class of a recognizer.
pub(super) fn class(element: &Element) -> Option<&'static str> {
    let mut classes = CLASSES.iter();
    let found = classes.find(|(name, _)| *name == element.name);
    found.map(|(_, class)| *class)
}

/// The recognizers among the objects of a scene or a xib.
pub(super) fn beside(objects: &Element) -> impl Iterator<Item = &Element> {
    objects.children.iter().filter(|it| is_recognizer(it))
}

/// Add a recognizer to the nib. Returns its stock class and its object.
pub(super) fn add(graph: &mut Graph, element: &Element) -> Result<(&'static str, usize), String> {
    let stock = class(element).ok_or_else(|| format!("<{}> is no recognizer", element.name))?;
    let is_edge = element.name == "screenEdgePanGestureRecognizer";
    let known = [
        "connections",
        "eventButtonMask",
        "pressTypeMask",
        "userDefinedRuntimeAttributes",
    ];
    refuse_others(element, &known, if is_edge { &["edges"] } else { &[] })?;
    // `ibtool` keeps the last one.
    let mut triggers =
        declared_connections(element).filter(|it| ["action", "segue"].contains(&it.name.as_str()));
    if triggers.nth(1).is_some() {
        return Err(format!(
            "the <{}> {} has more than one action or segue, and it can only have one",
            element.name,
            id_of(element)?
        ));
    }

    let mut attributes = Attributes::new();
    let is = |name: &str, stock: bool| element.attribute(name).map_or(stock, |it| it == "YES");
    for (key, is_changed, value) in [
        (
            "UIGestureRecognizer.disabled",
            !is("enabled", true),
            Value::Empty,
        ),
        (
            "UIGestureRecognizer.cancelsTouchesInView",
            !is("cancelsTouchesInView", true),
            Value::Flag,
        ),
        (
            "UIGestureRecognizer.delaysTouchesBegan",
            is("delaysTouchesBegan", false),
            Value::Empty,
        ),
        (
            "UIGestureRecognizer.delaysTouchesEnded",
            !is("delaysTouchesEnded", true),
            Value::Flag,
        ),
    ] {
        attributes.extend(is_changed.then_some((key, value)));
    }
    // The edge of the screen does not answer to a pointer.
    attributes.push((
        "UIGestureRecognizer.allowedTouchTypes",
        Value::Small(if is_edge { 11 } else { 15 }),
    ));
    let presses = presses(graph, element)?;
    attributes.extend(presses.map(|it| ("UIGestureRecognizer.allowedPressTypes", at(it))));
    // `ibtool` does not look at the setting with this name.
    attributes.push((
        "UIGestureRecognizer.requiresExclusiveTouchType",
        boolean(is("delaysTouchesEnded", true)),
    ));

    let count = |name| number_attribute(element, name).map(|count| count.map(|it| it as i64));
    match element.name.as_str() {
        "tapGestureRecognizer" => {
            let taps = count("numberOfTapsRequired")?.unwrap_or(1);
            let touches = count("numberOfTouchesRequired")?.unwrap_or(1);
            let taps = tap(graph, element, taps, touches)?;
            attributes.push(("UITapGestureRecognizer._imp", at(taps)));
        }
        "pongPressGestureRecognizer" => {
            let taps = count("numberOfTapsRequired")?.unwrap_or(0);
            let touches = count("numberOfTouchesRequired")?.unwrap_or(1);
            let taps = tap(graph, element, taps, touches)?;
            attributes.push(("UILongPressGestureRecognizer._imp", at(taps)));
            if touches != 1 {
                let key = "UILongPressGestureRecognizer.numberOfTouchesRequired";
                attributes.push((key, number(touches)));
            }
            for (name, key, stock) in [
                (
                    "minimumPressDuration",
                    "UILongPressGestureRecognizer.minimumPressDuration",
                    0.5,
                ),
                (
                    "allowableMovement",
                    "UILongPressGestureRecognizer.allowableMovement",
                    10.0,
                ),
            ] {
                let value = number_attribute(element, name)?.filter(|value| !same(*value, stock));
                attributes.extend(value.map(|value| (key, Value::Number(value as f32))));
            }
        }
        "panGestureRecognizer" | "screenEdgePanGestureRecognizer" => {
            for (name, key, stock) in [
                (
                    "minimumNumberOfTouches",
                    "UIPanGestureRecognizer.minimumNumberOfTouches",
                    1,
                ),
                (
                    "maximumNumberOfTouches",
                    "UIPanGestureRecognizer.maximumNumberOfTouches",
                    u32::MAX.into(),
                ),
            ] {
                let touches = count(name)?.filter(|touches| *touches != stock);
                attributes.extend(touches.map(|touches| (key, number(touches))));
            }
            attributes.push((
                "UIPanGestureRecognizer.allowedScrollTypesMask",
                Value::Small(0),
            ));
            if is_edge {
                let edges = flags(element, "rectEdge", &["top", "left", "bottom", "right"])?;
                let edges = edges.iter().fold(0, |mask, edge| mask | 1 << edge);
                let key = "UIScreenEdgePanGestureRecognizer.edges";
                attributes.push((key, Value::Small(edges)));
            }
        }
        "swipeGestureRecognizer" => {
            let touches = count("numberOfTouchesRequired")?.filter(|touches| *touches != 1);
            let key = "UISwipeGestureRecognizer.numberOfTouchesRequired";
            attributes.extend(touches.map(|touches| (key, number(touches))));
            let direction = match element.attribute("direction") {
                None | Some("right") => None,
                Some("left") => Some(2),
                Some("up") => Some(4),
                Some("down") => Some(8),
                Some(other) => {
                    return Err(format!("the swipe direction '{other}' is not supported"));
                }
            };
            let key = "UISwipeGestureRecognizer.direction";
            attributes.extend(direction.map(|direction| (key, Value::Small(direction))));
        }
        _ => {}
    }

    let custom = custom_class(element, graph.context.module);
    if let Some(custom) = &custom {
        attributes.push(("UIClassName", at(graph.string(custom))));
        attributes.push(("UIOriginalClassName", at(graph.string(stock))));
    }
    let class = custom.map_or(stock, |_| "UIClassSwapper");
    let object = graph.push(class, attributes, false);
    graph.ids.insert(id_of(element)?.to_string(), object);
    runtime_attributes(graph, element, object)?;
    Ok((stock, object))
}

/// What counts the taps of a recognizer.
fn tap(graph: &mut Graph, element: &Element, taps: i64, touches: i64) -> Result<usize, String> {
    let mut attributes = Attributes::new();
    if taps != 1 {
        attributes.push(("UITapRecognizer.numberOfTapsRequired", number(taps)));
    }
    if touches != 1 {
        attributes.push(("UITapRecognizer.numberOfTouchesRequired", number(touches)));
    }
    let buttons = flags(element, "eventButtonMask", &["primary", "secondary"])?;
    let buttons = buttons.iter().fold(0, |mask, button| mask | 1 << button);
    if buttons > 1 && element.name == "tapGestureRecognizer" {
        attributes.push(("UITapRecognizer.buttonMaskRequired", Value::Small(buttons)));
    }
    Ok(graph.push("UITapRecognizer", attributes, false))
}

/// The buttons of a remote control that a recognizer answers to.
fn presses(graph: &mut Graph, element: &Element) -> Result<Option<usize>, String> {
    let names = [
        "upArrow",
        "downArrow",
        "leftArrow",
        "rightArrow",
        "select",
        "menu",
        "playPause",
    ];
    let presses = flags(element, "pressTypeMask", &names)?;
    if presses.is_empty() {
        return Ok(None);
    }
    let presses: Vec<usize> = presses
        .into_iter()
        .map(|press| graph.add("NSNumber", vec![("NS.intval", Value::Small(press as u8))]))
        .collect();
    Ok(Some(graph.collection("NSArray", &presses)))
}

/// The positions of the names that a part of an element says `YES` to.
fn flags(element: &Element, part: &str, names: &[&str]) -> Result<Vec<usize>, String> {
    let Some(part) = element.child(part) else {
        return Ok(Vec::new());
    };
    let mut flags = Vec::new();
    for (name, value) in &part.attributes {
        match names.iter().position(|known| known == name) {
            Some(flag) if value == "YES" => flags.push(flag),
            None if name != "key" => {
                return Err(format!(
                    "'{name}' of a <{}> is not supported yet",
                    part.name
                ));
            }
            _ => {}
        }
    }
    flags.sort();
    Ok(flags)
}

/// Add a warning for each setting of a recognizer that is not in the nib. `ibtool` leaves out
/// the same, and says nothing.
pub(super) fn left_out(element: &Element, warnings: &mut Vec<String>) {
    let lost = [
        "allowedScrollTypesMask",
        "name",
        "rotation",
        "rotationInDegrees",
        "scale",
    ];
    let lost = lost.iter().filter(|name| element.attribute(name).is_some());
    let mut lost: Vec<&str> = lost.copied().collect();
    if element.child("eventButtonMask").is_some() && element.name != "tapGestureRecognizer" {
        lost.push("buttonMaskRequired");
    }
    if element.attribute("requiresExclusiveTouchType") == Some("NO") {
        lost.push("requiresExclusiveTouchType");
    }
    if is_recognizer(element) && !lost.is_empty() {
        warnings.push(format!(
            "left out, because a nib has no place for it: {} of a <{}> {}",
            lost.join(", "),
            element.name,
            element.attribute("id").unwrap_or_default()
        ));
    }
    for child in &element.children {
        left_out(child, warnings);
    }
}

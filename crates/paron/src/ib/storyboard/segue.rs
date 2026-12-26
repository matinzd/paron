//! Segues: the templates that UIKit makes them from, the events that perform them, and what
//! a popover points at.

use super::{
    Graph, Scene, at, control_event, custom_class, gesture, id_of, number, previewing,
    refuse_others,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// What a popover points at: its property in the document, and the outlet of the segue in the
/// nib.
const ANCHORS: [(&str, &str); 2] = [
    ("popoverAnchorView", "anchorView"),
    ("popoverAnchorBarButtonItem", "anchorBarButtonItem"),
];

/// The outlets from the popover segues of a scene to what they point at: the name, the segue
/// and the view or button, from the last to the first. A view is in another nib than the segue.
pub(super) fn anchors<'a>(scene: &Scene<'a>) -> Vec<(&'static str, &'a str, &'a str)> {
    let segues = scene.segues().into_iter().rev();
    let popovers = segues.filter(|segue| segue.attribute("kind") == Some("popoverPresentation"));
    popovers
        .flat_map(|segue| {
            let id = segue.attribute("id").unwrap_or_default();
            ANCHORS
                .iter()
                .filter_map(move |(property, name)| Some((*name, id, segue.attribute(property)?)))
        })
        .collect()
}

/// The event of a control that performs its segue.
pub(super) fn trigger(control: &Element) -> Result<i64, String> {
    match control.name.as_str() {
        "barButtonItem" => Ok(0),
        _ if gesture::is_recognizer(control) => Ok(0),
        "button" => control_event("touchUpInside"),
        "textField" => control_event("editingDidEnd"),
        "colorWell" | "control" | "datePicker" | "pageControl" | "pasteControl"
        | "refreshControl" | "segmentedControl" | "slider" | "stepper" | "switch" => {
            control_event("valueChanged")
        }
        other => Err(format!("a <segue> from a <{other}> is not supported yet")),
    }
}

/// The templates of these segues, which their connections find by identifier.
pub(super) fn templates(graph: &mut Graph, segues: &[&Element]) -> Result<Vec<usize>, String> {
    let mut templates = Vec::new();
    for segue in segues {
        let template = template(graph, segue)?;
        graph.ids.insert(id_of(segue)?.to_string(), template);
        templates.push(template);
    }
    Ok(templates)
}

/// The class of the template of a segue.
pub(super) fn class(segue: &Element) -> Result<&'static str, String> {
    Ok(match segue.attribute("kind").unwrap_or_default() {
        "show" | "showDetail" => "UIStoryboardShowSegueTemplate",
        "presentation" => "UIStoryboardPresentationSegueTemplate",
        "popoverPresentation" => "UIStoryboardPopoverPresentationSegueTemplate",
        "custom" => "UIStoryboardSegueTemplate",
        "embed" => "UIStoryboardEmbedSegueTemplate",
        "push" | "replace" => "UIStoryboardPushSegueTemplate",
        "modal" => "UIStoryboardModalSegueTemplate",
        "unwind" => "UIStoryboardUnwindSegueTemplate",
        previewing::KIND => "UIStoryboardPreviewingSegueTemplate",
        other => return Err(format!("a <segue> of kind '{other}' is not supported yet")),
    })
}

/// The template a segue is made from each time it is performed.
fn template(graph: &mut Graph, segue: &Element) -> Result<usize, String> {
    refuse_others(segue, &["connections"], &["popoverArrowDirection"])?;
    if let Some(connections) = segue.child("connections") {
        // `left_out` tells about the views that still get touches beside a popover.
        let is_other = |it: &&Element| {
            let property = it.attribute("property").unwrap_or_default();
            !["popoverPassthroughViews", "passthroughViews"].contains(&property)
        };
        if let Some(other) = connections.children.iter().find(is_other) {
            return Err(format!(
                "a <{}> of the <segue> {} is not supported yet",
                other.name,
                id_of(segue)?
            ));
        }
    }
    let name = |key| segue.attribute(key);
    let kind = name("kind").unwrap_or_default();
    let class = class(segue)?;

    let mut attributes = Vec::new();
    if let Some(identifier) = name("identifier") {
        attributes.push(("UIIdentifier", at(graph.string(identifier))));
    }
    // An embed segue is always one of UIKit, and `ibtool` leaves out what does not fit it.
    match custom_class(segue, graph.context.module) {
        Some(_) if kind == "embed" => {}
        Some(class) => attributes.push(("UISegueClassName", at(graph.string(&class)))),
        None if kind == "custom" => return Err("a custom <segue> has no class".to_string()),
        None => {}
    }
    let destination = match kind {
        "unwind" => Value::Nil,
        _ => at(graph.string(&graph.context.destination(segue)?.name)),
    };
    attributes.push(("UIDestinationViewControllerIdentifier", destination));
    if name("animates") == Some("NO") && kind != "embed" {
        attributes.push(("UIAnimates", Value::Flag));
    }
    if kind == "embed" {
        attributes.push(("UIPerformOnViewLoad", Value::Empty));
    }
    if let Some(selector) = name("destinationCreationSelector") {
        let selector = graph.string(selector);
        attributes.push((
            "UICustomPrepareForChildViewControllersSegueName",
            at(selector),
        ));
    }
    match kind {
        "show" => {
            let action = graph.string("showViewController:sender:");
            attributes.push(("UIActionName", at(action)));
        }
        "showDetail" => {
            let action = graph.string("showDetailViewController:sender:");
            attributes.push(("UIActionName", at(action)));
        }
        "embed" => attributes.push(("UIContainerView", Value::Nil)),
        "push" | "replace" => {
            let index = name("splitViewControllerTargetIndex").and_then(|it| it.parse().ok());
            let index = index.filter(|index| (-1..=1).contains(index));
            let context = Value::Small(index.is_some().into());
            attributes.push(("UIDestinationContainmentContext", context));
            attributes.push(("UISplitViewControllerIndex", number(index.unwrap_or(0))));
        }
        "unwind" => {
            let action = name("unwindAction").ok_or("an unwind <segue> has no action")?;
            attributes.push(("UIAction", at(graph.string(action))));
        }
        "presentation" | "modal" => {
            if let Some(style) = name("modalPresentationStyle") {
                attributes.push(("UIModalPresentationStyle", presentation_style(style)?));
            }
            if let Some(style) = name("modalTransitionStyle") {
                attributes.push(("UIModalTransitionStyle", transition_style(style)?));
            }
        }
        "popoverPresentation" => {
            if ANCHORS.iter().all(|(property, _)| name(property).is_none()) {
                return Err(format!(
                    "the popover <segue> {} has nothing to point at, which stops ibtool too",
                    id_of(segue)?
                ));
            }
            let directions = Value::Small(arrow_directions(segue));
            attributes.push(("UIPermittedArrowDirections", directions));
            // The one that commits a preview has a list of its own, without views.
            let views = match name("key") {
                Some("commit") => at(graph.collection("NSArray", &[])),
                _ => Value::Nil,
            };
            attributes.push(("UIPassthroughViews", views));
            attributes.push(("UIAnchorBarButtonItem", Value::Nil));
            attributes.push(("UIAnchorView", Value::Nil));
        }
        _ => {}
    }
    Ok(graph.add(class, attributes))
}

/// What the nib of a controller and its segues does not have, though the document says it.
pub(super) fn left_out(element: &Element, warnings: &mut Vec<String>) {
    let settings = match element.name.as_str() {
        "segue" => left_out_of_segue(element),
        // The photo library is where a new one starts.
        "imagePickerController" => match element.attribute("sourceType") {
            None | Some("photoLibrary") => Vec::new(),
            Some(_) => vec!["sourceType"],
        },
        super::controller::PLACEHOLDER => left_out_of_placeholder(element),
        _ => Vec::new(),
    };
    if !settings.is_empty() {
        warnings.push(format!(
            "left out, because a nib has no place for it: {} of the <{}> {}",
            settings.join(", "),
            element.name,
            element.attribute("id").unwrap_or_default()
        ));
    }
    for child in &element.children {
        left_out(child, warnings);
    }
}

/// The settings that the kind of a segue has no use for.
fn left_out_of_segue(segue: &Element) -> Vec<&str> {
    let kind = segue.attribute("kind").unwrap_or_default();
    let is_unused = |setting: &&str| {
        let is_used = match *setting {
            "modalPresentationStyle" | "modalTransitionStyle" => {
                ["presentation", "modal"].contains(&kind)
            }
            "popoverAnchorView" | "popoverAnchorBarButtonItem" => kind == "popoverPresentation",
            "splitViewControllerTargetIndex" => ["push", "replace"].contains(&kind),
            _ => kind != "embed",
        };
        !is_used && segue.attribute(setting).is_some()
    };
    let settings = [
        "animates",
        "customClass",
        "modalPresentationStyle",
        "modalTransitionStyle",
        "popoverAnchorBarButtonItem",
        "popoverAnchorView",
        "splitViewControllerTargetIndex",
    ];
    let mut unused: Vec<&str> = settings.into_iter().filter(is_unused).collect();
    unused.extend(
        segue
            .child("connections")
            .map(|_| "popoverPassthroughViews"),
    );
    unused
}

/// What the controller of another storyboard gets there, and not from its placeholder.
fn left_out_of_placeholder(placeholder: &Element) -> Vec<&str> {
    const KNOWN: [&str; 10] = [
        "bundleIdentifier",
        "customClass",
        "customModule",
        "customModuleProvider",
        "id",
        "referencedIdentifier",
        "sceneMemberID",
        "storyboardIdentifier",
        "storyboardName",
        "userLabel",
    ];
    let names = placeholder.attributes.keys().map(String::as_str);
    let mut unused: Vec<&str> = names.filter(|name| !KNOWN.contains(name)).collect();
    unused.extend(placeholder.child("toolbarItems").map(|_| "toolbarItems"));
    unused
}

/// The sides at which the arrow of a popover can be, as `UIPopoverArrowDirection`.
fn arrow_directions(segue: &Element) -> u8 {
    let directions = segue.child("popoverArrowDirection");
    let is = |name| directions.is_some_and(|it| it.attribute(name) == Some("YES"));
    [("up", 1), ("down", 2), ("left", 4), ("right", 8)]
        .into_iter()
        .filter_map(|(name, bit)| is(name).then_some(bit))
        .sum()
}

/// The `UIModalTransitionStyle` a name stands for.
pub(super) fn transition_style(name: &str) -> Result<Value, String> {
    Ok(Value::Small(match name {
        "coverVertical" => 0,
        "flipHorizontal" => 1,
        "crossDissolve" => 2,
        "partialCurl" => 3,
        other => {
            return Err(format!(
                "the modal transition '{other}' is not supported yet"
            ));
        }
    }))
}

/// The `UIModalPresentationStyle` a name stands for.
pub(super) fn presentation_style(name: &str) -> Result<Value, String> {
    Ok(number(match name {
        "automatic" => -2,
        "none" => 0,
        "fullScreen" => 0,
        "pageSheet" => 1,
        "formSheet" => 2,
        "currentContext" => 3,
        "custom" => 4,
        "overFullScreen" => 5,
        "overCurrentContext" => 6,
        "popover" => 7,
        "blurOverFullScreen" => 8,
        other => {
            return Err(format!(
                "the modal presentation '{other}' is not supported yet"
            ));
        }
    }))
}

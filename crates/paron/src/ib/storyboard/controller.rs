//! What a view controller of UIKit or another framework says about itself.

use super::{Attributes, Graph, at, choice, keyed, number, number_attribute, point, segue};
use crate::formats::xml::{Element, parse};
use crate::ib::nib::Value;

/// The elements that are compiled as the controller of a scene.
pub(super) const COMPILED: [&str; 12] = [
    "viewController",
    "navigationController",
    "tabBarController",
    "tableViewController",
    "collectionViewController",
    "splitViewController",
    "pageViewController",
    "avPlayerViewController",
    "glkViewController",
    "hostingController",
    "imagePickerController",
    "lookAroundViewController",
];

/// A scene that stands for one of another storyboard.
pub(super) const PLACEHOLDER: &str = "viewControllerPlaceholder";

/// The relationships of a split view controller, by the order that `ibtool` lists their
/// controllers in for the program. The one for a small screen is not in the list.
const COLUMNS: [&str; 3] = [
    "masterViewController",
    "supplementaryViewController",
    "detailViewController",
];
pub(super) const COMPACT: &str = "compactViewController";

/// Whether an element is the controller of a scene, also if it is not compiled yet.
pub(super) fn is_controller(element: &Element) -> bool {
    element.name.ends_with("Controller") || element.name == PLACEHOLDER
}

/// The class Interface Builder starts from for a controller element, whatever
/// `customClass` says.
pub(super) fn stock_class(controller: &Element) -> String {
    match controller.name.as_str() {
        "avPlayerViewController" => "AVPlayerViewController".to_string(),
        "glkViewController" => "GLKViewController".to_string(),
        "lookAroundViewController" => "MKLookAroundViewController".to_string(),
        // Its class is always one of the app.
        "hostingController" | PLACEHOLDER => "UIViewController".to_string(),
        name => {
            let mut name = name.to_string();
            name[..1].make_ascii_uppercase();
            format!("UI{name}")
        }
    }
}

/// The class that decides where a controller is among the others. The one of a hosting
/// controller is not in the nib.
pub(super) fn sorting_class(controller: &Element) -> String {
    match controller.name.as_str() {
        "hostingController" => "UIHostingController".to_string(),
        _ => stock_class(controller),
    }
}

/// Give each image picker a navigation bar, because it always has one in the nib.
pub(super) fn add_navigation_bars(element: &mut Element) -> Result<(), String> {
    if element.name == "imagePickerController" && element.child("navigationBar").is_none() {
        let bar = format!(
            "<navigationBar key=\"navigationBar\" contentMode=\"scaleToFill\" \
             insetsLayoutMarginsFromSafeArea=\"NO\" id=\"{}-bar\"><rect key=\"frame\" x=\"0\" \
             y=\"0\" width=\"0\" height=\"0\"/><autoresizingMask key=\"autoresizingMask\"/>\
             </navigationBar>",
            super::escape(super::id_of(element)?)
        );
        element.children.push(parse(&bar)?);
    }
    element
        .children
        .iter_mut()
        .try_for_each(add_navigation_bars)
}

/// The names of the relationships in which a controller can hold others.
pub(super) fn relationships(controller: &Element) -> &'static [&'static str] {
    match controller.name.as_str() {
        "navigationController" => &["rootViewController"],
        "tabBarController" => &["viewControllers"],
        "splitViewController" => &[COLUMNS[0], COLUMNS[1], COLUMNS[2], COMPACT],
        _ => &[],
    }
}

/// The position of a column of a split view controller in the list for the program.
pub(super) fn column(relationship: &str) -> usize {
    COLUMNS
        .iter()
        .position(|name| *name == relationship)
        .unwrap_or(COLUMNS.len())
}

/// The identifiers a controller goes by.
pub(super) fn identifiers(graph: &mut Graph, element: &Element, attributes: &mut Attributes) {
    let identifier = element.attribute("storyboardIdentifier");
    if let Some(identifier) = identifier {
        attributes.push(("UIStoryboardIdentifier", at(graph.string(identifier))));
    }
    let shared = element.attribute("useStoryboardIdentifierAsRestorationIdentifier") == Some("YES");
    let restoration = element
        .attribute("restorationIdentifier")
        .or(identifier.filter(|_| shared));
    if let Some(identifier) = restoration {
        attributes.push(("UIRestorationIdentifier", at(graph.string(identifier))));
    }
}

/// How a controller is presented and laid out.
pub(super) fn presentation(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let is = |name: &str| element.attribute(name) == Some("YES");
    if element.attribute("autoresizesArchivedViewToFullSize") == Some("NO") {
        attributes.push(("UIAutoresizesArchivedViewToFullSize", Value::Flag));
    }
    if is("wantsFullScreenLayout") {
        attributes.push(("UIWantsFullScreenLayout", Value::Empty));
    }
    if is("definesPresentationContext") {
        attributes.push(("UIDefinesPresentationContext", Value::Empty));
    }
    if is("providesPresentationContextTransitionStyle") {
        attributes.push(("UIProvidesPresentationContextTransitionStyle", Value::Empty));
    }
    match element.attribute("modalTransitionStyle") {
        None | Some("coverVertical") => {}
        Some(name) => attributes.push(("UIModalTransitionStyle", segue::transition_style(name)?)),
    }
    match element.attribute("modalPresentationStyle") {
        None | Some("automatic" | "none") => {}
        Some(name) => {
            attributes.push(("UIModalPresentationStyle", segue::presentation_style(name)?))
        }
    }
    if is("hidesBottomBarWhenPushed") {
        attributes.push(("UIHidesBottomBarWhenPushed", Value::Empty));
    }
    if let Some(size) = keyed(element, "value", "contentSizeForViewInPopover") {
        let side = |name| number_attribute(size, name).map(|side| side.unwrap_or(0.0));
        let size = point(side("width")?, side("height")?);
        attributes.push(("UIPreferredContentSize", size));
    }
    if let Some(edges) = element.child("extendedEdge") {
        let is_extended = |(_, name): &(usize, &str)| edges.attribute(name) == Some("YES");
        let names = ["top", "left", "bottom", "right"].into_iter().enumerate();
        let edges: i64 = names.filter(is_extended).map(|(bit, _)| 1 << bit).sum();
        if edges != 0b1111 {
            attributes.push(("UIKeyEdgesForExtendedLayout", number(edges)));
        }
    }
    if is("extendedLayoutIncludesOpaqueBars") {
        attributes.push(("UIKeyExtendedLayoutIncludesOpaqueBars", Value::Small(1)));
    }
    if element.attribute("automaticallyAdjustsScrollViewInsets") == Some("NO") {
        attributes.push(("UIKeyAutomaticallyAdjustsScrollViewInsets", Value::Small(0)));
    }
    if let Some(name) = element.attribute("interactionActivityTrackingBaseName") {
        let name = at(graph.string(name));
        attributes.push(("UIViewControllerInteractionActivityTrackingBaseName", name));
    }
    Ok(())
}

/// What a split view controller has after what every controller has. `compact` is the one for a
/// small screen.
pub(super) fn split_view(
    element: &Element,
    has_supplementary: bool,
    compact: Option<usize>,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let style = match element.attribute("allowDoubleColumnStyle") {
        _ if has_supplementary => Some(2),
        Some("YES") => Some(1),
        _ => None,
    };
    attributes.extend(style.map(|style| ("UISplitViewControllerStyle", Value::Small(style))));
    attributes.extend(compact.map(|it| ("UISplitViewControllerCompactColumnVC", at(it))));
    for (name, key) in [
        (
            "maximumPrimaryColumnWidth",
            "UISplitViewControllerMaximumPrimaryColumnWidth",
        ),
        (
            "minimumPrimaryColumnWidth",
            "UISplitViewControllerMinimumPrimaryColumnWidth",
        ),
        (
            "preferredPrimaryColumnWidthFraction",
            "UISplitViewControllerPreferredPrimaryColumnWidthFraction",
        ),
        (
            "maximumSupplementaryColumnWidth",
            "UISplitViewControllerMaximumSupplementaryColumnWidth",
        ),
        (
            "minimumSupplementaryColumnWidth",
            "UISplitViewControllerMinimumSupplementaryColumnWidth",
        ),
        (
            "preferredSupplementaryColumnWidthFraction",
            "UISplitViewControllerPreferredSupplementaryColumnWidthFraction",
        ),
    ] {
        let width = number_attribute(element, name)?;
        attributes.extend(width.map(|width| (key, Value::Double(width))));
    }
    if element.attribute("presentsWithGesture") == Some("NO") {
        attributes.push(("UISplitViewControllerPresentsWithGesture", Value::Flag));
    }
    let edge = choice(element, "primaryEdge", &["leading", "trailing"])?;
    let edge = edge.unwrap_or(Value::Small(0));
    attributes.push(("UISplitViewControllerPrimaryEdge", edge));
    for (name, key, names) in [
        (
            "primaryBackgroundStyle",
            "UISplitViewControllerPrimaryBackgroundStyle",
            &["none", "sidebar"][..],
        ),
        (
            "preferredDisplayMode",
            "UISplitViewControllerPreferredDisplayMode",
            &[
                "automatic",
                "secondaryOnly",
                "beside",
                "over",
                "twoBeside",
                "twoOver",
                "twoDisplace",
            ],
        ),
        (
            "behavior",
            "UISplitViewControllerPreferredSplitBehavior",
            &["automatic", "tile", "overlay", "displace"],
        ),
    ] {
        attributes.extend(choice(element, name, names)?.map(|value| (key, value)));
    }
    Ok(())
}

/// What a controller that shows something by itself has after what every controller has.
pub(super) fn attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let is = |name: &str, value: &str| element.attribute(name) == Some(value);
    let of =
        |name, names| Ok::<_, String>(choice(element, name, names)?.unwrap_or(Value::Small(0)));
    match element.name.as_str() {
        "pageViewController" => {
            // The spine is in the middle of a new one.
            let spine = element.attribute("spineLocation").unwrap_or("mid");
            if spine == "mid" && !is("doubleSided", "YES") {
                return Err(format!(
                    "the pages of {} have a spine in the middle but only one side, which stops \
                     ibtool too",
                    super::id_of(element)?
                ));
            }
            attributes.push((
                "UITransitionStyle",
                of("transitionStyle", &["pageCurl", "scroll"])?,
            ));
            let orientation = of("navigationOrientation", &["horizontal", "vertical"])?;
            attributes.push(("UINavigationOrientation", orientation));
            let spine = match spine {
                "mid" => Value::Small(2),
                _ => of("spineLocation", &["none", "min", "mid", "max"])?,
            };
            attributes.push(("UISpineLocation", spine));
            if is("doubleSided", "YES") {
                attributes.push(("UIDoubleSided", Value::Empty));
            }
            let spacing = number_attribute(element, "pageSpacing")?.unwrap_or_default();
            attributes.push(("UIPageSpacing", number(spacing as i64)));
        }
        "avPlayerViewController" => {
            let has_controls = super::boolean(!is("showsPlaybackControls", "NO"));
            attributes.push(("AVShowsPlaybackControls", has_controls));
            let gravity = element.attribute("videoGravity");
            let gravity = gravity.unwrap_or("AVLayerVideoGravityResizeAspect");
            attributes.push(("AVVideoLayerGravity", at(graph.string(gravity))));
        }
        "glkViewController" => {
            let frames = number_attribute(element, "preferredFramesPerSecond")?;
            let frames = number(frames.filter(|it| *it > 0.0).map_or(1, |it| it as i64));
            attributes.push(("GLKViewControllerPreferredFramesPerSecondCoderKey", frames));
            for (name, key) in [
                (
                    "pauseOnWillResignActive",
                    "GLKViewControllerPauseOnWillResignActiveCoderKey",
                ),
                (
                    "resumeOnDidBecomeActive",
                    "GLKViewControllerResumeOnDidBecomeActiveCoderKey",
                ),
            ] {
                attributes.push((key, super::boolean(!is(name, "NO"))));
            }
        }
        "lookAroundViewController" => {
            for (name, key) in [
                ("navigationEnabled", "MKNavigationEnabled"),
                ("showsRoadLabels", "MKShowsRoadLabels"),
            ] {
                attributes.push((key, super::boolean(is(name, "YES"))));
            }
            attributes.push(("MKPointOfInterestFilter", Value::Nil));
        }
        _ => {}
    }
    Ok(())
}

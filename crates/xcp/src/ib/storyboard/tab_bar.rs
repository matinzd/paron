//! The bar of a tab bar controller, and the item each of its tabs has in it.

use super::{
    Graph, Scope, at, choice, colour_of, frame_of, id_of, image_of, inlined, inset, item_of, keyed,
    name_class, number, number_attribute, runtime_attributes, text_of, view_attributes,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// The height the system gives a bar. The one in the document is not used.
const HEIGHT: f64 = 54.0;

/// Reserve the bar of a tab bar controller, if the document describes one.
pub(super) fn reserve(graph: &mut Graph, controller: &Element) -> Option<usize> {
    let bar = controller.child("tabBar")?;
    Some(graph.reserve(class_of(bar, "UITabBar")))
}

/// The class to list for an object: its own, or the one that the loader swaps for the
/// document's `customClass`.
fn class_of<'a>(element: &Element, stock: &'a str) -> &'a str {
    match element.attribute("customClass") {
        Some(_) => "UIClassSwapper",
        None => stock,
    }
}

fn refuse_others(element: &Element, known: &[&str]) -> Result<(), String> {
    let refused = element
        .children
        .iter()
        .find(|child| !known.contains(&child.name.as_str()));
    match refused {
        Some(refused) => Err(format!(
            "a <{}> of a <{}> is not supported yet",
            refused.name, element.name
        )),
        None => Ok(()),
    }
}

/// Fill in the bar, which shows the items of the tabs.
pub(super) fn fill(
    graph: &mut Graph,
    controller: &Element,
    owner: usize,
    bar: usize,
    tabs: &[usize],
) -> Result<(), String> {
    let element = controller.child("tabBar").expect("the bar was reserved");
    let known = [
        "rect",
        "autoresizingMask",
        "color",
        "imageReference",
        "userDefinedRuntimeAttributes",
    ];
    refuse_others(element, &known)?;
    graph.ids.insert(id_of(element)?.to_string(), bar);
    runtime_attributes(graph, element, bar)?;

    let (_, y, _, _) = frame_of(element);
    let frame = (0.0, y, 0.0, HEIGHT);
    let (mut attributes, _) = view_attributes(graph, &Scope::default(), element, frame, bar, &[])?;
    let items: Vec<usize> = tabs
        .iter()
        .filter_map(|tab| item_of(graph, *tab, "UITabBarItem"))
        .collect();
    // Bars without items share an empty list, but with no other object.
    let list = inlined(&items);
    let shared = (0..graph.objects.len())
        .filter(|_| items.is_empty())
        .filter_map(|object| item_of(graph, object, "UIItems"))
        .find(|items| graph.objects[*items].attributes == list);
    let items = shared.unwrap_or_else(|| graph.push("NSArray", list, false));
    attributes.extend([("UIDelegate", at(owner)), ("UIItems", at(items))]);
    for (key, name) in [
        ("UIBarTintColor", "barTintColor"),
        ("UISelectedImageTintColor", "selectedImageTintColor"),
    ] {
        let colour = colour_of(graph, element, name)?;
        attributes.extend(colour.map(|colour| (key, at(colour))));
    }
    for (key, name) in [
        ("UISelectionIndicatorImage", "selectionIndicatorImage"),
        ("UIBackgroundImage", "backgroundImage"),
    ] {
        let image = image_of(graph, element, name)?;
        attributes.extend(image.map(|image| (key, at(image))));
    }
    let positioning = choice(
        element,
        "itemPositioning",
        &["automatic", "fill", "centered"],
    )?;
    attributes.extend(positioning.map(|positioning| ("UITabBarItemPositioning", positioning)));
    for (key, name) in [
        ("UITabBarItemWidth", "itemWidth"),
        ("UITabBarItemSpacing", "itemSpacing"),
    ] {
        let size = number_attribute(element, name)?;
        attributes.extend(size.map(|size| (key, Value::Number(size as f32))));
    }
    let translucence = match element.attribute("translucent") {
        Some("NO") => 2,
        _ => 1,
    };
    attributes.push(("UIBarTranslucence", Value::Small(translucence)));
    let style = choice(
        element,
        "barStyle",
        &["default", "black|blackOpaque", "blackTranslucent"],
    )?;
    attributes.extend(style.map(|style| ("UIBarStyle", style)));
    name_class(graph, element, "UITabBar", &mut attributes);
    graph.fill(bar, attributes);
    Ok(())
}

/// The items the system draws, in the order of `UITabBarItem.SystemItem`.
const SYSTEM_ITEMS: [&str; 12] = [
    "more",
    "favorites",
    "featured",
    "topRated",
    "recents",
    "contacts",
    "history",
    "bookmarks",
    "search",
    "downloads",
    "mostRecent",
    "mostViewed",
];

/// What a tab bar shows for a controller, if its element says or if it is a tab.
pub(super) fn item(
    graph: &mut Graph,
    controller: &Element,
    is_tab: bool,
) -> Result<Option<usize>, String> {
    let Some(element) = controller.child("tabBarItem") else {
        return Ok(is_tab.then(|| {
            let mut attributes = vec![("UIEnabled", Value::Empty)];
            let title = controller.attribute("title");
            attributes.extend(title.map(|title| ("UITitle", at(graph.string(title)))));
            attributes.push(("UISpringLoaded", Value::Empty));
            graph.add("UITabBarItem", attributes)
        }));
    };
    let known = [
        "color",
        "imageReference",
        "inset",
        "offsetWrapper",
        "string",
        "userDefinedRuntimeAttributes",
    ];
    refuse_others(element, &known)?;

    let mut attributes = Vec::new();
    let image = |graph: &mut Graph, key, name| -> Result<_, String> {
        Ok(image_of(graph, element, name)?.map(|image| (key, at(image))))
    };
    attributes.extend(image(
        graph,
        "_UIBarItemLargeContentSizeImageCodingKey",
        "largeContentSizeImage",
    )?);
    if let Some(name) = element.attribute("systemItem") {
        let system = SYSTEM_ITEMS
            .iter()
            .position(|item| *item == name)
            .ok_or_else(|| format!("the tab bar item '{name}' is not supported yet"))?;
        attributes.push(("UISystemItem", Value::Small(system as u8)));
    }
    if element.attribute("enabled") != Some("NO") {
        attributes.push(("UIEnabled", Value::Empty));
    }
    let tag = number_attribute(element, "tag")?.filter(|tag| *tag != 0.0);
    attributes.extend(tag.map(|tag| ("UITag", number(tag as i64))));
    if let Some(title) = text_of(element, "title")? {
        attributes.push(("UITitle", at(graph.string(&title))));
    }
    if let Some(badge) = text_of(element, "badgeValue")? {
        attributes.push(("UIBadgeValue", at(graph.string(&badge))));
    }
    let colour = colour_of(graph, element, "badgeColor")?;
    attributes.extend(colour.map(|colour| ("UIBadgeColor", at(colour))));
    attributes.extend(image(graph, "UIImage", "image")?);
    attributes.extend(image(graph, "UISelectedTemplateImage", "selectedImage")?);
    attributes.extend(inset(element, "imageInsets")?.map(|inset| ("UIImageInsets", inset)));
    attributes.extend(image(graph, "UILandscapeImagePhone", "landscapeImage")?);
    if let Some(offset) = keyed(element, "offsetWrapper", "titlePositionAdjustment") {
        let side = |name| number_attribute(offset, name).map(|side| side.unwrap_or(0.0));
        let offset = format!("{{{}, {}}}", side("horizontal")?, side("vertical")?);
        attributes.push(("UITitlePositionAdjustment", at(graph.string(&offset))));
    }
    if element.attribute("springLoaded") == Some("YES") {
        attributes.push(("UISpringLoaded", Value::Empty));
    }
    name_class(graph, element, "UITabBarItem", &mut attributes);
    let item = graph.add(class_of(element, "UITabBarItem"), attributes);
    runtime_attributes(graph, element, item)?;
    Ok(Some(item))
}

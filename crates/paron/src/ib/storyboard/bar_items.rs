//! The buttons in a navigation bar and in a toolbar, and the bars themselves.
//!
//! The buttons of a controller, and the views in them, are in the nib of the controller.
//! The ones of a bar that is itself a view are in the nib of that view.

use super::{
    Attributes, Graph, Scope, at, build_tree, choice, class_of, colour_of, declared_connections,
    font_object, frame_of, guides, id_of, image_of, inlined, inset, keyed, menu, name_class,
    number, number_attribute, rect, refuse_others, runtime_attributes, tab_bar, text_of,
    view_attributes, view_guides,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// The height the system gives the bar of a controller. The one in the document is not used.
const HEIGHT: f64 = 54.0;

/// The elements that are part of a bar and are no views.
const PARTS: [&str; 4] = [
    "barButtonItem",
    "barButtonItemGroup",
    "navigationItem",
    "tabBarItem",
];

pub(super) fn is_part(element: &Element) -> bool {
    PARTS.contains(&element.name.as_str())
}

// ---- What is in what ----

fn list<'a>(element: &'a Element, name: &str) -> &'a [Element] {
    element.child(name).map_or(&[], |list| &list.children)
}

/// The buttons on one side of a navigation bar: the ones in the list, or the only one.
fn side<'a>(item: &'a Element, name: &str) -> Vec<&'a Element> {
    let only = keyed(item, "barButtonItem", name.trim_end_matches('s'));
    list(item, name).iter().chain(only).collect()
}

/// The view that a part of a bar has under a key.
fn view_in<'a>(part: &'a Element, key: &str) -> Option<&'a Element> {
    let mut children = part.children.iter();
    children.find(|child| child.attribute("key") == Some(key))
}

/// Refuse another element in a place that takes one kind.
pub(super) fn expect(element: &Element, name: &str) -> Result<(), String> {
    match element.name == name {
        true => Ok(()),
        false => Err(format!(
            "a <{}> in the place of a <{name}> is not supported",
            element.name
        )),
    }
}

/// What a bar or a part of one holds, in the order `ibtool` takes connections.
pub(super) fn held(element: &Element) -> Vec<&Element> {
    match element.name.as_str() {
        "navigationBar" | "tabBar" | "toolbar" => list(element, "items").iter().collect(),
        "navigationItem" => {
            let back = keyed(element, "barButtonItem", "backBarButtonItem");
            let mut held: Vec<&Element> = back.into_iter().collect();
            held.extend(side(element, "leftBarButtonItems"));
            held.extend(view_in(element, "titleView"));
            held.extend(list(element, "centerItemGroups"));
            held.extend(side(element, "rightBarButtonItems"));
            held
        }
        "barButtonItemGroup" => {
            let first = keyed(element, "barButtonItem", "representativeItem");
            first
                .into_iter()
                .chain(list(element, "barButtonItems"))
                .collect()
        }
        "barButtonItem" => view_in(element, "customView").into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The place of an element among the ones beside it, for the order of the segues.
pub(super) fn segue_rank(element: &Element) -> usize {
    match element.attribute("key").unwrap_or(&element.name) {
        "backgroundView" | "tableHeaderView" | "backBarButtonItem" | "representativeItem" => 0,
        "tableFooterView" | "leftBarButtonItem" | "leftBarButtonItems" => 1,
        "toolbarItems" | "centerItemGroups" => 3,
        "navigationItem" => 4,
        "rightBarButtonItem" | "rightBarButtonItems" => 5,
        _ => 2,
    }
}

/// What the bars of a controller show for it.
fn shown(controller: &Element) -> Vec<&Element> {
    let items = list(controller, "toolbarItems").iter();
    items.chain(controller.child("navigationItem")).collect()
}

/// What the bars of a controller show for it and everything inside, in the order `ibtool`
/// takes the connections in its nib. It has what one element holds from the last to the first.
pub(super) fn order(controller: &Element) -> Vec<&Element> {
    let mut order = Vec::new();
    let mut next = shown(controller);
    let mut pending = Vec::new();
    loop {
        next.reverse();
        order.extend(&next);
        pending.append(&mut next);
        let Some(element) = pending.pop() else {
            return order;
        };
        next = super::held_views(element);
    }
}

/// The bars of a controller itself, which have connections of their own.
pub(super) fn bars(controller: &Element) -> impl Iterator<Item = &Element> {
    let children = controller.children.iter();
    children.filter(|child| ["navigationBar", "tabBar", "toolbar"].contains(&child.name.as_str()))
}

/// The objects of a controller that are in its own nib, by identifier: itself, its bars and
/// what they show for it.
pub(super) fn in_controller_nib(controller: &Element) -> impl Iterator<Item = &str> {
    let kinds = [
        "navigationBar",
        "navigationItem",
        "tabBar",
        "tabBarItem",
        "toolbar",
        "toolbarItems",
    ];
    let children = controller.children.iter();
    let bars = children.filter(move |child| kinds.contains(&child.name.as_str()));
    let all = bars.flat_map(|bar| [vec![bar], menu::descendants(bar)].concat());
    std::iter::once(controller)
        .chain(all)
        .filter_map(|element| element.attribute("id"))
}

/// The views in the bars of a controller or in one bar, without the ones inside those. They are
/// in the order of the lists of what changes with the size classes.
pub(super) fn views<'a>(parts: impl IntoIterator<Item = &'a Element>) -> Vec<&'a Element> {
    let views = parts.into_iter().flat_map(|part| {
        let mut held = match is_part(part) {
            true => held(part),
            false => return vec![part],
        };
        if part.name == "navigationItem" {
            held.sort_by_key(|part| match part.name.as_str() {
                "barButtonItemGroup" => 1,
                "barButtonItem" => 2,
                _ => 0,
            });
        }
        views(held)
    });
    views.collect()
}

/// The views in what the bars of a controller show for it.
pub(super) fn views_of_controller(controller: &Element) -> Vec<&Element> {
    let item = controller.child("navigationItem").into_iter();
    views(item.chain(list(controller, "toolbarItems")))
}

// ---- The items ----

/// What a navigation bar shows for one screen.
pub(super) fn navigation_item(
    graph: &mut Graph,
    element: &Element,
    bar: Option<usize>,
) -> Result<usize, String> {
    let lists = [
        "leftBarButtonItems",
        "rightBarButtonItems",
        "centerItemGroups",
        "userDefinedRuntimeAttributes",
        "connections",
        "string",
        "nil",
    ];
    let keys = [
        "backBarButtonItem",
        "leftBarButtonItem",
        "rightBarButtonItem",
        "titleView",
    ];
    expect(element, "navigationItem")?;
    refuse_others(element, &lists, &keys)?;
    let object = graph.reserve(class_of(element, "UINavigationItem"));
    graph.ids.insert(id_of(element)?.to_string(), object);

    let mut attributes = super::navigation_title(graph, element)?;
    if let Some(prompt) = text_of(element, "prompt")? {
        attributes.push(("UIPrompt", at(graph.text(element, "prompt", &prompt)?)));
    }
    let back = keyed(element, "barButtonItem", "backBarButtonItem");
    let back = back.map(|back| button(graph, back)).transpose()?;
    attributes.extend(back.map(|back| ("UIBackBarButtonItem", at(back))));
    if element.attribute("leftItemsSupplementBackButton") == Some("YES") {
        attributes.push(("UILeftItemsSupplementBackButton", Value::Empty));
    }
    let mut buttons = |list, only| {
        if element.child(list).is_some() && keyed(element, "barButtonItem", only).is_some() {
            return Err(format!("a <navigationItem> has both {list} and {only}"));
        }
        let buttons = side(element, list).into_iter();
        buttons.map(|item| button(graph, item)).collect()
    };
    let left: Vec<usize> = buttons("leftBarButtonItems", "leftBarButtonItem")?;
    let right: Vec<usize> = buttons("rightBarButtonItems", "rightBarButtonItem")?;
    let first = |buttons: &[usize]| buttons.first().map(|first| at(*first));
    attributes.extend(first(&left).map(|first| ("UILeftBarButtonItem", first)));
    attributes.extend(first(&right).map(|first| ("UIRightBarButtonItem", first)));
    if !left.is_empty() {
        let left = graph.collection("NSArray", &left);
        attributes.push(("UILeftBarButtonItems", at(left)));
    }
    let title_view = view_in(element, "titleView")
        .map(|view| self::view(graph, view))
        .transpose()?;
    attributes.extend(title_view.map(|view| ("UITitleView", at(view))));
    let groups = list(element, "centerItemGroups")
        .iter()
        .map(|element| group(graph, element))
        .collect::<Result<Vec<_>, _>>()?;
    let center = graph.collection("NSArray", &groups);
    attributes.push(("UICenterItemGroups", at(center)));
    if let Some(identifier) = element.attribute("customizationIdentifier") {
        let identifier = graph.string(identifier);
        attributes.push(("UICustomizationIdentifier", at(identifier)));
    }
    let style = choice(element, "style", &["navigator", "browser", "editor"])?;
    attributes.extend(style.map(|style| ("UIStyle", style)));
    if !right.is_empty() {
        let right = graph.collection("NSArray", &right);
        attributes.push(("UIRightBarButtonItems", at(right)));
    }
    let modes = ["automatic", "always", "never"];
    let large_title = choice(element, "largeTitleDisplayMode", &modes)?;
    attributes.push((
        "UILargeTitleDisplayMode",
        large_title.unwrap_or(Value::Small(0)),
    ));
    attributes.extend(bar.map(|bar| ("UINavigationBar", at(bar))));
    name_class(graph, element, "UINavigationItem", &mut attributes);
    graph.fill(object, attributes);
    runtime_attributes(graph, element, object)?;

    let mut contents: Vec<usize> = back.into_iter().chain(title_view).collect();
    contents.extend([groups, left, right].concat());
    graph.contents.insert(object, contents);
    Ok(object)
}

/// A group of buttons in the center of a navigation bar.
///
/// `ibtool` makes up a new identifier each time for one without its own. This takes the id
/// in the document, so that the same document always gives the same nib.
fn group(graph: &mut Graph, element: &Element) -> Result<usize, String> {
    expect(element, "barButtonItemGroup")?;
    refuse_others(element, &["barButtonItems"], &["representativeItem"])?;
    let buttons = list(element, "barButtonItems")
        .iter()
        .map(|item| button(graph, item))
        .collect::<Result<Vec<_>, _>>()?;
    let mut attributes = Attributes::new();
    if !buttons.is_empty() {
        let array = graph.collection("NSArray", &buttons);
        attributes.push(("UIBarButtonItems", at(array)));
    }
    let first = keyed(element, "barButtonItem", "representativeItem");
    let first = first.map(|item| button(graph, item)).transpose()?;
    attributes.extend(first.map(|first| ("UIRepresentativeItem", at(first))));
    let disposition = match element.attribute("customizationDisposition") {
        Some("fixed") => None,
        Some("movable") => Some(1),
        None | Some("removable") => Some(2),
        Some("optional") => Some(3),
        Some(other) => {
            return Err(format!(
                "a <barButtonItemGroup> with customizationDisposition=\"{other}\" is not \
                 supported yet"
            ));
        }
    };
    if let Some(disposition) = disposition {
        let id = id_of(element)?;
        let identifier = match element.attribute("customizationIdentifier") {
            Some(identifier) => identifier.to_string(),
            None => format!("com.apple.ib.barbuttonitemgroup.dynamic.{id}"),
        };
        attributes.push(("UICustomizationIdentifier", at(graph.string(&identifier))));
        attributes.push(("UICustomizationDisposition", Value::Small(disposition)));
    }
    let object = graph.add("UIBarButtonItemGroup", attributes);
    graph.ids.insert(id_of(element)?.to_string(), object);
    let contents = first.into_iter().chain(buttons).collect();
    graph.contents.insert(object, contents);
    Ok(object)
}

/// The buttons the system draws, in the order of `UIBarButtonItem.SystemItem`.
const SYSTEM_ITEMS: [&str; 24] = [
    "done",
    "cancel",
    "edit",
    "save",
    "add",
    "flexibleSpace",
    "fixedSpace",
    "compose",
    "reply",
    "action",
    "organize",
    "bookmarks",
    "search",
    "refresh",
    "stop",
    "camera",
    "trash",
    "play",
    "pause",
    "rewind",
    "fastForward",
    "undo",
    "redo",
    "pageCurl",
];

/// The buttons of a toolbar, or the ones a controller has for the toolbar.
pub(super) fn buttons(
    graph: &mut Graph,
    element: &Element,
    name: &str,
) -> Result<Vec<usize>, String> {
    let buttons = list(element, name).iter();
    buttons.map(|item| button(graph, item)).collect()
}

/// A button in a bar.
pub(super) fn button(graph: &mut Graph, element: &Element) -> Result<usize, String> {
    expect(element, "barButtonItem")?;
    // `left_out` has a warning for the ones that are not in the nib.
    let known = [
        "accessibility",
        "color",
        "connections",
        "imageReference",
        "inset",
        "nil",
        "offsetWrapper",
        "string",
        "textAttributes",
        "userDefinedRuntimeAttributes",
    ];
    refuse_others(element, &known, &["customView", "menu"])?;
    // `ibtool` keeps the last one.
    let performs = |connection: &&Element| {
        connection.name != "outlet" && connection.name != "outletCollection"
    };
    if declared_connections(element).filter(performs).count() > 1 {
        return Err(format!(
            "the <barButtonItem> {} has more than one action or segue, and it can only have one",
            id_of(element)?
        ));
    }
    let view = view_in(element, "customView")
        .map(|view| self::view(graph, view))
        .transpose()?;
    let menu = menu::of(element)
        .map(|menu| menu::object(graph, menu, element))
        .transpose()?;

    let mut attributes = Attributes::new();
    large_image(graph, element, &mut attributes)?;
    attributes.extend(view.map(|view| ("UICustomView", at(view))));
    if element.attribute("enabled") != Some("NO") {
        attributes.push(("UIEnabled", Value::Empty));
    }
    let system = element.attribute("systemItem");
    if let Some(name) = system {
        let system = SYSTEM_ITEMS
            .iter()
            .position(|item| *item == name)
            .ok_or_else(|| format!("the bar button item '{name}' is not supported yet"))?;
        attributes.push(("UIIsSystemItem", Value::Empty));
        attributes.push(("UISystemItem", Value::Small(system as u8)));
    }
    match element.attribute("style") {
        Some("plain") => {}
        None | Some("bordered") => attributes.push(("UIStyle", Value::Small(1))),
        Some("done") => attributes.push(("UIStyle", Value::Small(2))),
        Some(other) => {
            return Err(format!(
                "the style '{other}' of a <barButtonItem> is not supported yet"
            ));
        }
    }
    if matches!(system, Some("flexibleSpace" | "fixedSpace")) {
        attributes.push(("UIHidesSharedBG", Value::Empty));
    }
    let is = |name: &str| element.attribute(name) == Some("YES");
    if is("hidden") {
        attributes.push(("UIItemHidden", Value::Empty));
    }
    let tag = number_attribute(element, "tag")?.filter(|tag| *tag != 0.0);
    attributes.extend(tag.map(|tag| ("UITag", number(tag as i64))));
    if let Some(title) = text_of(element, "title")?.filter(|title| !title.is_empty()) {
        attributes.push(("UITitle", at(graph.text(element, "title", &title)?)));
    }
    let width = number_attribute(element, "width")?.filter(|width| *width != 0.0);
    attributes.extend(width.map(|width| ("UIWidth", Value::Number(width as f32))));
    let image = image_of(graph, element, "image")?;
    attributes.extend(image.map(|image| ("UIImage", at(image))));
    small_images(graph, element, &mut attributes)?;
    let tint = colour_of(graph, element, "tintColor")?;
    attributes.extend(tint.map(|tint| ("UITintColor", at(tint))));
    if is("springLoaded") {
        attributes.push(("UISpringLoaded", Value::Empty));
    }
    attributes.extend(menu.map(|menu| ("UIBarButtonMenu", at(menu))));
    if is("changesSelectionAsPrimaryAction") {
        attributes.push(("UIBarButtonSelectionAsPrimary", Value::Empty));
    }
    name_class(graph, element, "UIBarButtonItem", &mut attributes);
    let object = graph.add(class_of(element, "UIBarButtonItem"), attributes);
    graph.ids.insert(id_of(element)?.to_string(), object);
    runtime_attributes(graph, element, object)?;
    graph
        .contents
        .insert(object, view.into_iter().chain(menu).collect());
    Ok(object)
}

/// Add the large image that a button or a tab has for people who use large text.
pub(super) fn large_image(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let image = image_of(graph, element, "largeContentSizeImage")?;
    attributes.extend(image.map(|image| ("_UIBarItemLargeContentSizeImageCodingKey", at(image))));
    let sides = sides(element, "largeContentSizeImageInsets")?;
    attributes.extend(sides.map(|sides| ("_UIBarItemLargeContentSizeImageInsetsCodingKey", sides)));
    Ok(())
}

/// Add the insets of the image that a button or a tab has, and its image for landscape.
pub(super) fn small_images(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    if sides(element, "imageInsets")?.is_some() {
        attributes.extend(inset(element, "imageInsets")?.map(|inset| ("UIImageInsets", inset)));
    }
    let image = image_of(graph, element, "landscapeImage")?;
    attributes.extend(image.map(|image| ("UILandscapeImagePhone", at(image))));
    let sides = sides(element, "landscapeImageInsets")?;
    attributes.extend(sides.map(|sides| ("UILandscapeImagePhoneInsets", sides)));
    Ok(())
}

/// How far a title is from its usual place, unless it is there.
pub(super) fn title_offset(graph: &mut Graph, element: &Element) -> Result<Option<usize>, String> {
    let Some(offset) = keyed(element, "offsetWrapper", "titlePositionAdjustment") else {
        return Ok(None);
    };
    let side = |name| number_attribute(offset, name).map(|side| side.unwrap_or(0.0));
    let offset = (side("horizontal")?, side("vertical")?);
    let is_moved = offset != (0.0, 0.0);
    Ok(is_moved.then(|| graph.string(&format!("{{{}, {}}}", offset.0, offset.1))))
}

/// The insets of an image, unless they are all zero. `ibtool` has the left side of these
/// where UIKit reads the top.
fn sides(element: &Element, key: &str) -> Result<Option<Value>, String> {
    let Some(inset) = keyed(element, "inset", key) else {
        return Ok(None);
    };
    let edge = |name| number_attribute(inset, name).map(|edge| edge.unwrap_or(0.0));
    let sides = (edge("minX")?, edge("minY")?, edge("maxX")?, edge("maxY")?);
    let (left, top, right, bottom) = sides;
    Ok((sides != (0.0, 0.0, 0.0, 0.0)).then(|| rect(left, top, right, bottom)))
}

/// A view in a bar, which keeps the frame it has in the document.
fn view(graph: &mut Graph, element: &Element) -> Result<usize, String> {
    let mut scope = Scope {
        is_in_bar: true,
        ..Scope::default()
    };
    build_tree(graph, element, &mut scope)
}

// ---- The bars ----

/// Make the object for a bar of a controller.
pub(super) fn reserve(graph: &mut Graph, controller: &Element, name: &str) -> Option<usize> {
    let bar = controller.child(name)?;
    let class = super::class_for_element(name).ok()?;
    Some(graph.reserve(class_of(bar, class)))
}

/// What a bar shows, and the controller that it is of.
#[derive(Default)]
pub(super) struct Shows {
    pub(super) items: Vec<usize>,
    pub(super) controller: Option<usize>,
}

/// Fill in a bar of a controller. The one of a navigation or a tab bar controller takes its
/// width from the screen, and all have their height from the system.
pub(super) fn fill_bar(
    graph: &mut Graph,
    controller: &Element,
    name: &str,
    bar: usize,
    shows: Shows,
) -> Result<(), String> {
    let element = controller.child(name).expect("the bar was reserved");
    for part in ["accessibility", "constraints", "variation"] {
        if element.child(part).is_some() {
            return Err(format!(
                "a <{part}> of the <{name}> of a controller is not supported yet"
            ));
        }
    }
    graph.ids.insert(id_of(element)?.to_string(), bar);
    runtime_attributes(graph, element, bar)?;
    if name == "toolbar" && !list(element, "items").is_empty() {
        return Err("the toolbar of a navigation controller has items".to_string());
    }
    let frame = frame_of(element);
    let frame = match name {
        "toolbar" if frame == (0.0, 0.0, 0.0, 0.0) => (0.0, 0.0, 1000.0, HEIGHT),
        "toolbar" => (frame.0, frame.1, frame.2, HEIGHT),
        _ => (0.0, frame.1, 0.0, HEIGHT),
    };
    let guide = super::safe_area(element);
    if let Some(guide) = guide {
        let object = graph.reserve("UILayoutGuide");
        graph.ids.insert(id_of(guide)?.to_string(), object);
    }
    let none = guides::Built::default();
    let (mut attributes, _) =
        view_attributes(graph, &Scope::default(), element, frame, bar, &[], &none)?;
    let mut contents = Vec::new();
    for guide in view_guides::of(element) {
        let unnamed = graph.string("");
        contents.push(view_guides::listed(graph, guide.kind, unnamed));
    }
    contents.extend(bar_attributes(graph, element, &shows, &mut attributes)?);
    graph.contents.insert(bar, contents);
    let stock = super::class_for_element(name)?;
    name_class(graph, element, stock, &mut attributes);
    graph.fill(bar, attributes);
    Ok(())
}

/// Add what a bar that is a view has after what every view has, and what is in it. Returns
/// what the nib lists for it before its constraints, and after them.
pub(super) fn bar(
    graph: &mut Graph,
    element: &Element,
    bar: usize,
    attributes: &mut Attributes,
) -> Result<(Vec<usize>, Vec<usize>), String> {
    let items = list(element, "items").iter();
    let items = items
        .map(|item| match element.name.as_str() {
            "navigationBar" => navigation_item(graph, item, Some(bar)),
            "tabBar" => tab_bar::declared_item(graph, item),
            _ => button(graph, item),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let shows = Shows {
        items,
        controller: None,
    };
    let appearances = bar_attributes(graph, element, &shows, attributes)?;
    let selected = element.attribute("selectedItem");
    let selected = selected.and_then(|id| graph.ids.get(id)).copied();
    let first = selected.into_iter().chain(appearances).collect();
    let mut others = shows.items;
    others.retain(|item| Some(*item) != selected);
    Ok((first, others))
}

/// Add what a bar has after what every view has. Returns what the nib lists for its
/// appearances.
fn bar_attributes(
    graph: &mut Graph,
    element: &Element,
    shows: &Shows,
    attributes: &mut Attributes,
) -> Result<Vec<usize>, String> {
    let appearance = format!("{}Appearance", element.name);
    let known = [
        &super::VIEW_PARTS[..],
        &["items", "textAttributes", "imageReference", &appearance],
    ];
    refuse_others(element, &known.concat(), &[])?;
    match element.name.as_str() {
        "navigationBar" => navigation_bar(graph, element, shows, attributes)?,
        "tabBar" => tab_bar::attributes(graph, element, shows, attributes)?,
        _ => toolbar(graph, element, shows, attributes)?,
    }
    appearances(graph, element, attributes)
}

pub(super) fn style(element: &Element) -> Result<Option<Value>, String> {
    choice(
        element,
        "barStyle",
        &["default", "black|blackOpaque", "blackTranslucent"],
    )
}

pub(super) fn translucence(element: &Element) -> Value {
    Value::Small(match element.attribute("translucent") {
        Some("NO") => 2,
        _ => 1,
    })
}

/// Add what a toolbar has after what every view has.
fn toolbar(
    graph: &mut Graph,
    element: &Element,
    shows: &Shows,
    attributes: &mut Attributes,
) -> Result<(), String> {
    attributes.extend(style(element)?.map(|style| ("UIBarStyle", style)));
    let tint = colour_of(graph, element, "barTintColor")?;
    attributes.extend(tint.map(|tint| ("UIBarTintColor", at(tint))));
    let items = graph.collection("NSArray", &shows.items);
    attributes.extend([
        ("UIItems", at(items)),
        ("UIBarPosition", Value::Small(1)),
        ("UIBarTranslucence", translucence(element)),
    ]);
    Ok(())
}

/// Add what a navigation bar has after what every view has.
fn navigation_bar(
    graph: &mut Graph,
    element: &Element,
    shows: &Shows,
    attributes: &mut Attributes,
) -> Result<(), String> {
    attributes.extend(style(element)?.map(|style| ("UIBarStyle", style)));
    if element.attribute("largeTitles") == Some("YES") {
        attributes.push(("UIBarPrefersLargeTitles", Value::Empty));
    }
    let large = text_attributes(graph, element, "largeTitleTextAttributes", false)?;
    attributes.extend(large.map(|large| ("UIBarLargeTitleTextAttributes", at(large))));
    if shows.controller.is_some() {
        attributes.push(("UIIsLocked", Value::Empty));
    }
    let tint = colour_of(graph, element, "barTintColor")?;
    attributes.extend(tint.map(|tint| ("UIBarTintColor", at(tint))));
    if !shows.items.is_empty() {
        let items = graph.collection("NSMutableArray", &shows.items);
        attributes.push(("UIItems", at(items)));
    }
    attributes.extend(shows.controller.map(|owner| ("UIDelegate", at(owner))));
    let shadow = image_of(graph, element, "shadowImage")?;
    attributes.extend(shadow.map(|shadow| ("UIShadowImage", at(shadow))));
    let title = text_attributes(graph, element, "titleTextAttributes", false)?;
    attributes.extend(title.map(|title| ("UITitleTextAttributes", at(title))));
    attributes.extend([
        ("UIBarPosition", Value::Small(2)),
        ("UIBarTranslucence", translucence(element)),
    ]);
    for (key, name) in [
        ("UIBackIndicatorImage", "backIndicatorImage"),
        (
            "UIBackIndicatorTransitionMask",
            "backIndicatorTransitionMaskImage",
        ),
    ] {
        let image = image_of(graph, element, name)?;
        attributes.extend(image.map(|image| (key, at(image))));
    }
    Ok(())
}

/// How a bar draws a title, as a dictionary. An appearance has no shadow.
fn text_attributes(
    graph: &mut Graph,
    element: &Element,
    key: &str,
    is_of_appearance: bool,
) -> Result<Option<usize>, String> {
    let Some(look) = keyed(element, "textAttributes", key) else {
        return Ok(None);
    };
    refuse_others(
        look,
        &["color", "fontDescription", "offsetWrapper", "nil"],
        &[],
    )?;
    let mut entries = Vec::new();
    if let Some(colour) = colour_of(graph, look, "textColor")? {
        entries.extend([graph.string("NSColor"), colour]);
    }
    if let Some(font) = look.child("fontDescription") {
        entries.extend([
            graph.string("NSFont"),
            font_object(graph, Some(font), 17.0)?,
        ]);
    }
    let offset = keyed(look, "offsetWrapper", "textShadowOffset");
    let colour = colour_of(graph, look, "textShadowColor")?;
    if !is_of_appearance && (offset.is_some() || colour.is_some()) {
        let side = |name: &str| -> Result<f64, String> {
            let side = offset.map(|offset| number_attribute(offset, name));
            Ok(side.transpose()?.flatten().unwrap_or(0.0))
        };
        // The shadow of an `NSShadow` goes up.
        let sides = [
            ("NSShadowHoriz", side("horizontal")?),
            ("NSShadowVert", -side("vertical")?),
        ];
        let sides = sides.into_iter().filter(|(_, side)| *side != 0.0);
        let mut shadow: Attributes = sides
            .map(|(name, side)| (name, Value::Double(side)))
            .collect();
        shadow.push(("NSShadowColor", colour.map_or(Value::Nil, at)));
        entries.extend([graph.string("NSShadow"), graph.add("NSShadow", shadow)]);
    }
    // Two bars, and the two titles of one, do not share theirs. Appearances do.
    let is_shared = is_of_appearance || entries.is_empty();
    Ok(Some(match is_shared {
        true => graph.collection("NSDictionary", &entries),
        false => graph.push("NSDictionary", inlined(&entries), false),
    }))
}

// ---- The appearances of iOS 13 ----

/// The appearances of the buttons and the items inside the one of a bar: the key in the nib,
/// the name in the document, and the style of the one that the document does not have.
type Inner = (&'static str, &'static str, u8);

/// Add the appearances a bar has in the document, and return what the nib lists for them,
/// which is a copy of each, in the order of their names.
///
/// `ibtool` leaves out most of what one says, such as the colour of the background.
/// [`left_out`] has a warning for that.
fn appearances(
    graph: &mut Graph,
    bar: &Element,
    attributes: &mut Attributes,
) -> Result<Vec<usize>, String> {
    let keys: &[(&'static str, &str)] = match bar.name.as_str() {
        "navigationBar" => &[
            ("UINavigationBarStandardAppearance", "standardAppearance"),
            ("UINavigationBarCompactAppearance", "compactAppearance"),
            (
                "UINavigationBarScrollEdgeAppearance",
                "scrollEdgeAppearance",
            ),
            (
                "UINavigationBarCompactScrollEdgeAppearance",
                "compactScrollEdgeAppearance",
            ),
        ],
        "tabBar" => &[
            ("UITabBarStandardAppearance", "standardAppearance"),
            ("UITabBarScrollEdgeAppearance", "scrollEdgeAppearance"),
        ],
        _ => &[
            ("UIToolbarStandardAppearance", "standardAppearance"),
            ("UIToolbarCompactAppearance", "compactAppearance"),
            ("UIToolbarScrollEdgeAppearance", "scrollEdgeAppearance"),
            (
                "UIToolbarCompactScrollEdgeAppearance",
                "compactScrollEdgeAppearance",
            ),
        ],
    };
    let kind = format!("{}Appearance", bar.name);
    let mut built = Vec::new();
    // Other bars than a navigation bar have a standard appearance if they have any other.
    let needs_stock = |name: &str| {
        let has = |(_, other): &(_, &str)| keyed(bar, &kind, other).is_some();
        name == "standardAppearance" && bar.name != "navigationBar" && keys[1..].iter().any(has)
    };
    for (key, name) in keys {
        let element = keyed(bar, &kind, name);
        if element.is_none() && needs_stock(name) {
            let stock = Element {
                name: kind.clone(),
                ..Element::default()
            };
            let (stock, _) = appearance(graph, &stock)?;
            attributes.push((key, at(stock)));
        }
        if let Some(element) = element {
            let (used, own) = appearance(graph, element)?;
            attributes.push((key, at(used)));
            let (listed, _) = appearance(graph, element)?;
            graph.contents.insert(listed, own);
            built.push((*name, listed));
        }
    }
    built.sort();
    Ok(built.into_iter().map(|(_, listed)| listed).collect())
}

/// Build an appearance. Also returns what the nib lists for the appearances that the
/// document has inside it.
fn appearance(graph: &mut Graph, element: &Element) -> Result<(usize, Vec<usize>), String> {
    let (class, button, inner): (_, _, &[Inner]) = match element.name.as_str() {
        "tabBarAppearance" => (
            "UITabBarAppearance",
            "tabBarItemAppearance",
            &[
                ("Stacked", "stackedLayoutAppearance", 0),
                ("Inline", "inlineLayoutAppearance", 1),
                ("CompactInline", "compactInlineLayoutAppearance", 2),
            ],
        ),
        "toolbarAppearance" => (
            "UIToolbarAppearance",
            "barButtonItemAppearance",
            &[
                ("PlainButtons", "buttonAppearance", 0),
                ("DoneButtons", "doneButtonAppearance", 2),
            ],
        ),
        _ => (
            "UINavigationBarAppearance",
            "barButtonItemAppearance",
            &[
                ("PlainButtons", "buttonAppearance", 0),
                ("DoneButtons", "doneButtonAppearance", 2),
            ],
        ),
    };
    let mut attributes = vec![
        ("Idiom", Value::Small(1)),
        ("Background.Style", Value::Small(1)),
    ];
    let title = |graph: &mut Graph, key, name| -> Result<_, String> {
        let Some(look) = text_attributes(graph, element, name, true)? else {
            return Ok(None);
        };
        let text = graph.string(" ");
        let look = vec![("NSString", at(text)), ("NSAttributes", at(look))];
        Ok(Some((key, at(graph.add("NSAttributedString", look)))))
    };
    attributes.extend(title(
        graph,
        "Title.InlineAttributes",
        "titleTextAttributes",
    )?);
    let offset = title_offset(graph, element)?;
    attributes.extend(offset.map(|offset| ("Title.InlineOffset", at(offset))));
    attributes.extend(title(
        graph,
        "Title.LargeAttributes",
        "largeTitleTextAttributes",
    )?);
    let class_of_inner = match button {
        "tabBarItemAppearance" => "UITabBarItemAppearance",
        _ => "UIBarButtonItemAppearance",
    };
    let mut own = Vec::new();
    for (key, name, stock) in inner {
        let is_own = keyed(element, button, name).is_some();
        let style = if is_own { 0 } else { *stock };
        let style = vec![("DefaultStyle", Value::Small(style))];
        let object = graph.add(class_of_inner, style.clone());
        attributes.push((key, at(object)));
        if is_own {
            own.push(match button {
                "tabBarItemAppearance" => object,
                _ => graph.add(class_of_inner, style),
            });
        }
    }
    if button == "tabBarItemAppearance" {
        own.reverse();
    }
    if element.name == "navigationBarAppearance" {
        let is_own = keyed(element, button, "backButtonAppearance").is_some();
        let back = match is_own {
            true => vec![("DefaultStyle", Value::Small(0))],
            false => vec![
                ("IsBackButton", Value::Empty),
                ("BackIndicator", Value::Nil),
                ("BackIndicatorTransitionMask", Value::Nil),
                ("CustomizedStyle", Value::Small(0)),
            ],
        };
        if is_own {
            own.push(graph.add(class_of_inner, back.clone()));
        }
        let back = graph.add(class_of_inner, back);
        attributes.push(("BackButtons", at(back)));
    }
    Ok((graph.add(class, attributes), own))
}

// ---- What is left out ----

/// Add a warning for each setting of a bar and its buttons that is not in the nib. `ibtool`
/// leaves out the same, and says nothing.
pub(super) fn left_out(element: &Element, warnings: &mut Vec<String>) {
    let lost: &[&str] = match element.name.as_str() {
        "barButtonItem" => &[
            "accessibilityConfiguration",
            "backgroundImage",
            "badgeValue",
            "restorationIdentifier",
            "selected",
            "subtitle",
            "titlePositionAdjustment",
            "titleTextAttributes",
        ],
        "navigationItem" => &[
            "backButtonDisplayMode",
            "backButtonTitle",
            "hidesBackButton",
            "hidesSearchBarWhenScrolling",
            "largeSubtitle",
            "largeTitle",
            "preferredSearchBarPlacement",
            "subtitle",
        ],
        // It only has an effect together with `hidesBarsOnSwipe`.
        "navigationController" if element.attribute("hidesBarsOnSwipe") != Some("YES") => {
            &["hidesBarsOnTap"]
        }
        "tabBar" => &["shadowImage", "unselectedItemTintColor"],
        _ => &[],
    };
    let mut names: Vec<&str> = lost
        .iter()
        .copied()
        .filter(|name| {
            let stock = match *name {
                "hidesSearchBarWhenScrolling" => "YES",
                _ => "NO",
            };
            let value = element.attribute(name).unwrap_or_default();
            let mut children = element.children.iter();
            !["", stock].contains(&value)
                || children.any(|child| child.attribute("key") == Some(*name))
        })
        .collect();
    if element.name.ends_with("Appearance") {
        lost_look(element, &mut names);
        names.sort();
        names.dedup();
    }
    if !names.is_empty() {
        let id = element.attribute("id").map(|id| format!(" {id}"));
        warnings.push(format!(
            "left out, because a nib has no place for it: {} of a <{}>{}",
            names.join(", "),
            element.name,
            id.unwrap_or_default()
        ));
    }
    if !element.name.ends_with("Appearance") {
        for child in &element.children {
            left_out(child, warnings);
        }
    }
}

/// What an appearance says that is not in the nib, with what is inside it.
fn lost_look<'a>(element: &'a Element, names: &mut Vec<&'a str>) {
    let is_bar = ["navigationBar", "tabBar", "toolbar"]
        .iter()
        .any(|bar| element.name == format!("{bar}Appearance"));
    let attributes = element.attributes.keys().map(String::as_str);
    names.extend(attributes.filter(|name| !["key", "id"].contains(name)));
    for child in &element.children {
        let key = child.attribute("key").unwrap_or(&child.name);
        let is_kept = is_bar
            && [
                "titleTextAttributes",
                "largeTitleTextAttributes",
                "titlePositionAdjustment",
            ]
            .contains(&key);
        if child.name.ends_with("Appearance") {
            lost_look(child, names);
        } else if !is_kept {
            names.push(key);
        } else {
            let shadow = child.children.iter().filter_map(|it| it.attribute("key"));
            names.extend(shadow.filter(|key| key.starts_with("textShadow")));
        }
    }
}

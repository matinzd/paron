//! Table views: their cells and sections, and the nibs of the cells a program asks for.

use std::collections::BTreeMap;

use super::{
    Attributes, Context, Frame, Graph, Scene, Scope, at, build_view, button_background, choice,
    colour_of, connections, connections_in, id_of, inlined, inset, keyed, named_colour,
    number_attribute, point, proxies, rect, refuse_others, text_of, upstream_name, view_of,
    view_tree,
};
use crate::formats::xml::Element;
use crate::ib::colour::{self, Components};
use crate::ib::nib::{Nib, Value};

/// A header or a footer of the whole table.
fn bar<'a>(table: &'a Element, key: &str) -> Option<&'a Element> {
    let is_bar = |child: &&Element| child.attribute("key") == Some(key);
    table.children.iter().find(is_bar)
}

/// The header of a table and then its footer.
pub(super) fn bars(table: &Element) -> impl DoubleEndedIterator<Item = &Element> {
    let keys = ["tableHeaderView", "tableFooterView"];
    keys.into_iter().filter_map(|key| bar(table, key))
}

/// The sections of a table whose cells the document has.
pub(super) fn sections(table: &Element) -> &[Element] {
    table
        .child("sections")
        .map_or(&[], |sections| &sections.children)
}

pub(super) fn cells(section: &Element) -> &[Element] {
    section.child("cells").map_or(&[], |cells| &cells.children)
}

/// The cells a program asks a table for, by reuse identifier.
pub(super) fn prototypes(table: &Element) -> &[Element] {
    table
        .child("prototypes")
        .map_or(&[], |prototypes| &prototypes.children)
}

/// The names of the labels of a cell that UIKit fills in.
pub(super) const LABELS: [&str; 2] = ["textLabel", "detailTextLabel"];

fn is_grouped(table: &Element) -> bool {
    matches!(table.attribute("style"), Some("grouped" | "insetGrouped"))
}

/// The background of a table that has none of its own.
pub(super) fn background(graph: &mut Graph, table: &Element) -> Option<usize> {
    let name = "systemGroupedBackgroundColor";
    let colour = colour::system(name).filter(|_| is_grouped(table))?;
    Some(named_colour(graph, name, colour.components, colour.alpha))
}

/// Where a header or a footer of the whole table is. The document's top is not used.
pub(super) fn bar_frame(
    context: Context,
    table: &Element,
    element: &Element,
) -> Result<Frame, String> {
    let (x, _, width, height) = context.frame_of(element);
    let header = bar(table, "tableHeaderView").map_or(0.0, |header| context.frame_of(header).3);
    // A grouped table starts with a gap if there is no header.
    let gap = if is_grouped(table) && header == 0.0 {
        35.0
    } else {
        0.0
    };
    if element.attribute("key") == Some("tableHeaderView") {
        let (.., table_width, _) = context.frame_of(table);
        return Ok((0.0, gap, table_width, height));
    }
    let section_footer = match number_attribute(table, "sectionFooterHeight")? {
        _ if !is_grouped(table) => 0.0,
        Some(-1.0) => 17.0,
        None => 22.0,
        Some(height) if context.is_xib() => height,
        // `ibtool` rounds this for a storyboard only.
        Some(height) => f64::from(height as f32),
    };
    Ok((x, header + gap + section_footer, width, height))
}

/// What a table view has after what every view has.
pub(super) fn attributes(
    graph: &mut Graph,
    scope: &Scope,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let known = [
        "rect",
        "autoresizingMask",
        "color",
        "connections",
        "constraints",
        "accessibility",
        "directionalEdgeInsets",
        "edgeInsets",
        "inset",
        "size",
        "point",
        "viewLayoutGuide",
        "userDefinedRuntimeAttributes",
        "sections",
        "prototypes",
    ];
    refuse_others(element, &known, &["tableHeaderView", "tableFooterView"])?;
    let is = |name: &str, value: &str| element.attribute(name) == Some(value);
    for (mode, is_empty) in [
        ("static", sections(element).is_empty()),
        ("prototypes", prototypes(element).is_empty()),
    ] {
        if !is_empty && !is("dataMode", mode) {
            return Err(format!(
                "a table view has content for dataMode=\"{mode}\", but another data mode"
            ));
        }
    }

    let has_table = |scene: &Scene| {
        scene.controller.name == "tableViewController"
            && view_of(scene.controller).is_some_and(|view| std::ptr::eq(view, element))
    };
    if !sections(element).is_empty() && !scope.scene.is_some_and(has_table) {
        return Err("<sections> outside the table of a table view controller".to_string());
    }

    // A plain table calls its background by a name of its own.
    if !is_grouped(element)
        && keyed(element, "color", "backgroundColor").is_some_and(|colour| {
            ["systemColor", "cocoaTouchSystemColor"]
                .iter()
                .any(|name| colour.attribute(name) == Some("systemBackgroundColor"))
        })
    {
        let colour = named_colour(graph, "tableBackgroundColor", Components::Grey(1.0), 1.0);
        for (key, value) in attributes.iter_mut() {
            if *key == "UIBackgroundColor" {
                *value = at(colour);
            }
        }
    }

    scroll_attributes(element, attributes)?;

    let style = match element.attribute("style") {
        None | Some("plain") => 0,
        Some("grouped") => 1,
        Some("insetGrouped") => 2,
        Some(other) => {
            return Err(format!(
                "a table view of the style '{other}' is not supported"
            ));
        }
    };
    attributes.push(("UITableViewStyle", Value::Small(style)));
    attributes.push(("UIStyle", Value::Small(style.min(1))));
    match element.attribute("separatorStyle") {
        // `ibtool` writes a single line for every table of the style "grouped".
        Some("none" | "singleLineEtched") if style == 1 => {
            attributes.push(("UISeparatorStyle", Value::Small(1)));
            attributes.push(("UISeparatorStyleIOS5AndLater", Value::Small(1)));
        }
        Some("none") => attributes.push(("UISeparatorStyleIOS9AndLater", Value::Small(0))),
        None | Some("default" | "singleLine") => {
            attributes.push(("UISeparatorStyle", Value::Small(1)));
            attributes.push(("UISeparatorStyleIOS5AndLater", Value::Small(1)));
        }
        Some("singleLineEtched") => {
            attributes.push(("UISeparatorStyle", Value::Small(2)));
            attributes.push(("UISeparatorStyleIOS5AndLater", Value::Small(2)));
            attributes.push(("UISeparatorStyleIOS9AndLater", Value::Small(2)));
        }
        Some(other) => return Err(format!("separatorStyle=\"{other}\" is not supported yet")),
    }
    attributes.push(("UIPrefetchingEnabled", Value::Empty));
    for (key, name, normal) in [
        ("UIRowHeight", "rowHeight", 44.0),
        ("UISectionHeaderHeight", "sectionHeaderHeight", 22.0),
        ("UISectionFooterHeight", "sectionFooterHeight", 22.0),
        ("UIEstimatedRowHeight", "estimatedRowHeight", 0.0),
        (
            "UIEstimatedSectionHeaderHeight",
            "estimatedSectionHeaderHeight",
            0.0,
        ),
        (
            "UIEstimatedSectionFooterHeight",
            "estimatedSectionFooterHeight",
            0.0,
        ),
    ] {
        let height = number_attribute(element, name)?.unwrap_or(normal);
        // UIKit takes no estimate of a point or less.
        let is_estimate = name.starts_with("estimated");
        let height = if is_estimate && height > 0.0 && height <= 1.0 {
            2.0
        } else {
            height
        };
        attributes.push((key, Value::Number(height as f32)));
    }
    attributes.push(("UIFillerRowHeight", Value::Double(0.0)));
    attributes.push(("UISectionHeaderTopPadding", Value::Double(-1.0)));
    if is("allowsSelection", "NO") {
        attributes.push(("UIAllowsSelection", Value::Flag));
    }
    for (key, name) in [
        (
            "UIAllowsSelectionDuringEditing",
            "allowsSelectionDuringEditing",
        ),
        ("UIAllowsMultipleSelection", "allowsMultipleSelection"),
        (
            "UIAllowsMultipleSelectionDuringEditing",
            "allowsMultipleSelectionDuringEditing",
        ),
    ] {
        if is(name, "YES") {
            attributes.push((key, Value::Empty));
        }
    }
    attributes.push((
        "UIInsetsContentViewsToSafeArea",
        match is("contentViewInsetsToSafeArea", "NO") {
            true => Value::Flag,
            false => Value::Empty,
        },
    ));
    for (key, name) in [
        ("UITableHeaderView", "tableHeaderView"),
        ("UITableFooterView", "tableFooterView"),
    ] {
        if let Some(bar) = bar(element, name) {
            attributes.push((key, at(graph.ids[id_of(bar)?])));
        }
    }
    let separator = colour_of(graph, element, "separatorColor")?;
    attributes.extend(separator.map(|colour| ("UISeparatorColor", at(colour))));
    prototype_nibs(graph, scope, element, attributes)?;
    for (key, name) in [
        ("UISectionIndexColor", "sectionIndexColor"),
        (
            "UISectionIndexBackgroundColor",
            "sectionIndexBackgroundColor",
        ),
        (
            "UISectionIndexTrackingBackgroundColor",
            "sectionIndexTrackingBackgroundColor",
        ),
    ] {
        let colour = colour_of(graph, element, name)?;
        attributes.extend(colour.map(|colour| (key, at(colour))));
    }
    let rows = number_attribute(element, "sectionIndexMinimumDisplayRowCount")?;
    if let Some(rows) = rows.filter(|rows| *rows != 0.0) {
        let rows = super::number(rows as i64);
        attributes.push(("UISectionIndexMinimumDisplayRowCount", rows));
    }
    attributes.extend(inset(element, "separatorInset")?.map(|inset| ("UISeparatorInset", inset)));
    attributes.push(("UISeparatorInsetReference", Value::Small(0)));
    if is("springLoaded", "YES") {
        attributes.push(("UISpringLoaded", Value::Empty));
    }
    Ok(())
}

/// What a table view has because it scrolls.
fn scroll_attributes(element: &Element, attributes: &mut Attributes) -> Result<(), String> {
    let insets = inset(element, "scrollIndicatorInsets")?;
    attributes.extend(insets.map(|insets| ("UIScrollIndicatorInsets", insets)));
    attributes.push((
        "UIScrollViewIndicatorInsetAdjustmentBehavior",
        Value::Small(1),
    ));
    let style = choice(element, "indicatorStyle", &["default", "black", "white"])?;
    attributes.extend(style.map(|style| ("UIIndicatorStyle", style)));
    for (name, value, key, written) in [
        ("bounces", "NO", "UIBounceEnabled", Value::Flag),
        (
            "showsHorizontalScrollIndicator",
            "NO",
            "UIShowsHorizontalScrollIndicator",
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
        let scale = number_attribute(element, name)?;
        attributes.extend(scale.map(|scale| (key, Value::Number(scale as f32))));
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

/// The cells a program asks for: a nib for each, and what it refers to outside itself.
fn prototype_nibs(
    graph: &mut Graph,
    scope: &Scope,
    table: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let mut nibs: BTreeMap<&str, (Nib, Vec<&str>)> = BTreeMap::new();
    for cell in prototypes(table) {
        let identifier = cell
            .attribute("reuseIdentifier")
            .filter(|identifier| !identifier.is_empty())
            .ok_or("a prototype cell has no reuse identifier")?;
        let scene = scope
            .scene
            .ok_or("a prototype cell outside a scene is not supported")?;
        let nib = cell_nib(scene, cell, graph.context)?;
        if nibs.insert(identifier, nib).is_some() {
            return Err(format!(
                "two prototype cells have the reuse identifier '{identifier}'"
            ));
        }
    }
    if nibs.is_empty() {
        return Ok(());
    }
    let mut entries = Vec::new();
    let mut external = Vec::new();
    for (identifier, (nib, upstream)) in nibs {
        let identifier = graph.string(identifier);
        let data = graph.push(
            "NSData",
            vec![("NS.bytes", Value::Bytes(nib.write()))],
            false,
        );
        let nib = graph.push(
            "UINib",
            vec![
                ("captureEnclosingNIBBundleOnDecode", Value::Empty),
                ("archiveData", at(data)),
            ],
            false,
        );
        entries.extend([identifier, nib]);
        let objects = inlined(&graph.upstream(&upstream));
        let objects = graph.push("NSMutableDictionary", objects, false);
        external.extend([identifier, objects]);
    }
    let entries = graph.collection("NSMutableDictionary", &entries);
    attributes.push(("UITableViewCellPrototypeNibs", at(entries)));
    let external = graph.collection("NSMutableDictionary", &external);
    attributes.push(("UITableViewCellPrototypeNibExternalObjects", at(external)));
    Ok(())
}

/// The nib of one cell, and the identifiers of what the scene passes in.
fn cell_nib<'a>(
    scene: &Scene<'a>,
    cell: &Element,
    context: Context,
) -> Result<(Nib, Vec<&'a str>), String> {
    let declared = connections_in(cell);
    if declared
        .iter()
        .any(|(view, _)| view.name == "containerView")
    {
        return Err("a <containerView> in a cell that repeats".to_string());
    }
    let used: Vec<Option<&str>> = declared
        .into_iter()
        .map(|(_, connection)| match connection.name.as_str() {
            "segue" => connection.attribute("id"),
            _ => connection.attribute("destination"),
        })
        .collect();
    let mut upstream = scene.upstream()?;
    upstream.retain(|id| used.contains(&Some(*id)));

    let mut graph = Graph::new(context);
    let names: Vec<String> = (0..upstream.len()).map(upstream_name).collect();
    let mut placeholders = vec![
        ("IBFilesOwner", None),
        ("IBFirstResponder", scene.first_responder),
    ];
    let passed = names.iter().zip(&upstream);
    placeholders.extend(passed.map(|(name, id)| (name.as_str(), Some(*id))));
    let mut top_level = proxies(&mut graph, &placeholders);
    top_level.extend(view_tree(&mut graph, cell, None)?);
    let connections = connections(&mut graph, cell, None)?;
    Ok((graph.finish(&top_level, &connections), upstream))
}

/// The outlet through which a cell performs its segue.
pub(super) fn segue_property(segue: &Element) -> Result<&'static str, String> {
    match segue.attribute("trigger") {
        None | Some("selection") => Ok("selectionSegueTemplate"),
        Some("accessoryAction") => Ok("accessoryActionSegueTemplate"),
        Some(other) => Err(format!(
            "a <segue> with trigger=\"{other}\" is not supported yet"
        )),
    }
}

/// The sections and cells of a table whose rows the document has.
pub(super) fn data_source(
    graph: &mut Graph,
    scope: &Scope,
    table: &Element,
) -> Result<usize, String> {
    let mut built = Vec::new();
    // Sections without cells share an empty list, but with no other object.
    let mut no_rows = None;
    for section in sections(table) {
        refuse_others(section, &["cells", "string"], &[])?;
        let mut attributes = Vec::new();
        for (key, name) in [
            ("UITableSectionHeaderTitle", "headerTitle"),
            ("UITableSectionFooterTitle", "footerTitle"),
        ] {
            if let Some(title) = text_of(section, name)? {
                attributes.push((key, at(graph.text(section, name, &title)?)));
            }
        }
        let mut rows = Vec::new();
        let mut contents = Vec::new();
        for element in cells(section) {
            build_view(
                graph,
                scope,
                element,
                graph.context.frame_of(element),
                false,
            )?;
            let cell = graph.ids[id_of(element)?];
            let height = number_attribute(element, "rowHeight")?.unwrap_or(-1.0);
            rows.push(graph.add(
                "UITableViewRow",
                vec![
                    ("UITableRowCell", at(cell)),
                    ("UITableRowHeight", Value::Number(height as f32)),
                ],
            ));
            contents.push(cell);
        }
        let rows = match no_rows {
            Some(no_rows) if rows.is_empty() => no_rows,
            _ => {
                let list = graph.push("NSArray", inlined(&rows), false);
                no_rows = rows.is_empty().then_some(list).or(no_rows);
                list
            }
        };
        if section.child("cells").is_some() {
            attributes.push(("UITableSectionRows", at(rows)));
        }
        let section = graph.push("UITableViewSection", attributes, false);
        graph.contents.insert(section, contents);
        built.push(section);
    }
    let sections = graph.collection("NSArray", &built);
    let source = graph.add(
        "UITableViewDataSource",
        vec![("UITableSections", at(sections))],
    );
    graph.contents.insert(source, built);
    Ok(source)
}

/// The line under a cell, which starts where its content does.
pub(super) fn separator(
    graph: &mut Graph,
    cell: &Element,
    (_, _, width, height): Frame,
) -> Result<usize, String> {
    let inset = match keyed(cell, "inset", "separatorInset") {
        Some(inset) => number_attribute(inset, "minX")?.unwrap_or(0.0),
        None => 0.0,
    };
    let start = 8.0 + inset;
    let width = width - start;
    let attributes = decoration((start, height - 1.0, width, 1.0));
    Ok(graph.push("_UITableViewCellSeparatorView", attributes, false))
}

/// The attributes of a view that UIKit adds.
fn decoration((x, y, width, height): Frame) -> Attributes {
    vec![
        ("UIBounds", rect(0.0, 0.0, width, height)),
        ("UICenter", point(x + width / 2.0, y + height / 2.0)),
        ("UIDeepDrawRect", Value::Empty),
        ("UIOpaque", Value::Empty),
        ("UIAutoresizeSubviews", Value::Empty),
        ("UIViewSemanticContentAttribute", Value::Small(0)),
        ("UIViewLargeContentStoredProperties", Value::Nil),
    ]
}

/// What a cell has after what every view has.
pub(super) fn cell_attributes(
    graph: &mut Graph,
    element: &Element,
    (_, _, width, height): Frame,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let known = [
        "rect",
        "autoresizingMask",
        "color",
        "connections",
        "accessibility",
        "directionalEdgeInsets",
        "edgeInsets",
        "inset",
        "tableViewCellContentView",
        "viewLayoutGuide",
        "userDefinedRuntimeAttributes",
    ];
    refuse_others(element, &known, &[])?;
    let is = |name: &str| element.attribute(name) == Some("YES");

    let selection = match element.attribute("selectionStyle") {
        Some("default") => None,
        Some("none") => Some(0),
        None | Some("blue") => Some(1),
        Some("gray") => Some(2),
        Some(other) => return Err(format!("selectionStyle=\"{other}\" is not supported yet")),
    };
    let has_colour = attributes
        .iter()
        .any(|(key, _)| *key == "UIBackgroundColor");
    let mut background = Value::Nil;
    if selection.is_some() && !has_colour {
        // UIKit gives such a cell its colour, and a view that draws it.
        let name = "tableCellPlainBackgroundColor";
        let colour = named_colour(graph, name, Components::Grey(1.0), 1.0);
        let position = attributes
            .iter()
            .position(|(key, _)| *key == "UIDeepDrawRect")
            .expect("every view has it");
        let added = [
            ("UIBackgroundColor", at(colour)),
            ("UIDidEncodeCompatibilityBackgroundColor", Value::Empty),
        ];
        attributes.splice(position..position, added);
        let configuration = button_background(graph, None, 0.0, colour)?;
        let (width, height) = (width.ceil(), height.ceil());
        let mut view = decoration((0.0, 0.0, width, height));
        view.push(("configurationAPI", at(configuration)));
        background = at(graph.push("_UISystemBackgroundView", view, false));
    }
    if let Some(identifier) = element.attribute("reuseIdentifier") {
        attributes.push(("UIReuseIdentifier", at(graph.string(identifier))));
    }
    if is("showsReorderControl") {
        attributes.push(("UIShowsReorderControl", Value::Empty));
    }
    let style = match element.attribute("style") {
        Some("IBUITableViewCellStyleValue1") => Some(1),
        Some("IBUITableViewCellStyleValue2") => Some(2),
        Some("IBUITableViewCellStyleSubtitle") => Some(3),
        _ => None,
    };
    attributes.extend(style.map(|style| ("UITableViewCellStyle", Value::Small(style))));
    if let Some(level) = number_attribute(element, "indentationLevel")? {
        attributes.push(("UIIndentationLevel", super::number(level as i64)));
    }
    attributes.extend(selection.map(|style| ("UISelectionStyle", Value::Small(style))));
    for (key, name) in [
        ("UIAccessoryType", "accessoryType"),
        ("UIEditingAccessoryType", "editingAccessoryType"),
    ] {
        let accessory = choice(
            element,
            name,
            &[
                "none",
                "disclosureIndicator",
                "detailDisclosureButton",
                "checkmark",
                "detailButton",
            ],
        )?;
        attributes.extend(accessory.map(|accessory| (key, accessory)));
    }
    let indentation = number_attribute(element, "indentationWidth")?.unwrap_or(10.0);
    attributes.push(("UIIndentationWidth", Value::Number(indentation as f32)));
    if has_colour {
        attributes.push(("UITableCellBackgroundColorSet", Value::Empty));
    }
    attributes.extend(inset(element, "separatorInset")?.map(|inset| ("UISeparatorInset", inset)));
    let focus = choice(element, "focusStyle", &["default", "custom"])?;
    attributes.extend(focus.map(|focus| ("UIFocusStyle", focus)));
    attributes.push(("UISystemBackgroundView", background));
    attributes.push(("UIContentConfigurationView", Value::Nil));
    let content = at(graph.ids[id_of(content_view(element)?)?]);
    attributes.push(("UIContentView", content));
    for (key, name) in [
        ("UITextLabel", "textLabel"),
        ("UIDetailTextLabel", "detailTextLabel"),
        ("UIImageView", "imageView"),
    ] {
        let view = named_view(graph, element, name)?;
        attributes.push((key, view.map_or(Value::Nil, at)));
    }
    Ok(())
}

/// The view a cell names for one of its places.
fn named_view(graph: &Graph, cell: &Element, name: &str) -> Result<Option<usize>, String> {
    let view = cell.attribute(name).map(|id| {
        let view = graph.ids.get(id).copied();
        view.ok_or_else(|| format!("a cell has {name}=\"{id}\", which is not in it"))
    });
    view.transpose()
}

pub(super) fn content_view(cell: &Element) -> Result<&Element, String> {
    cell.child("tableViewCellContentView")
        .ok_or_else(|| "a table view cell has no content view".to_string())
}

/// What a cell holds that the nib lists: its content view, and then the views in that,
/// with the ones the cell names first.
pub(super) fn cell_contents(graph: &Graph, cell: &Element) -> Result<Vec<usize>, String> {
    let content = content_view(cell)?;
    let mut contents = vec![graph.ids[id_of(content)?]];
    for name in ["detailTextLabel", "imageView", "textLabel"] {
        contents.extend(named_view(graph, cell, name)?);
    }
    for view in super::subviews(content) {
        let view = graph.ids[id_of(view)?];
        if !contents.contains(&view) {
            contents.push(view);
        }
    }
    Ok(contents)
}

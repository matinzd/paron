//! Table views: their cells and sections, and the nibs of the cells a program asks for.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Attributes, ColourName, Context, Frame, Graph, PlugIn, Scene, Scope, VIEW_PARTS, at,
    build_tree, build_view, button_background, choice, collection, colour_of, connections,
    connections_in, has_margins, id_of, ids, inlined, inset, keyed, list_content, named_colour,
    number_attribute, point, previewing, proxies, rect, refuse_others, scroll, settings,
    starts_cell, text_of, upstream_name, variation, view_of, walk,
};
use crate::formats::xml::Element;
use crate::ib::colour::{self, Colour, Components};
use crate::ib::nib::{Nib, Value};

/// A header or a footer of the whole table.
fn bar<'a>(table: &'a Element, key: &str) -> Option<&'a Element> {
    let is_bar = |child: &&Element| child.attribute("key") == Some(key);
    table.children.iter().find(is_bar)
}

/// The keys of the header and the footer of the whole table.
const BARS: [&str; 2] = ["tableHeaderView", "tableFooterView"];

/// The header of a table and then its footer.
pub(super) fn bars(table: &Element) -> impl DoubleEndedIterator<Item = &Element> {
    BARS.into_iter().filter_map(|key| bar(table, key))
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
pub(super) fn prototypes(table: &Element) -> impl Iterator<Item = &Element> {
    declared(table).filter(|cell| collection::identifier(cell).is_some())
}

/// The cells without an identifier. `ibtool` leaves them out, with their connections.
pub(super) fn left_out(table: &Element) -> impl Iterator<Item = &Element> {
    declared(table).filter(|cell| collection::identifier(cell).is_none())
}

/// The cells that are not in a section, with or without an identifier.
pub(super) fn declared(table: &Element) -> impl Iterator<Item = &Element> {
    let prototypes = table.child("prototypes").into_iter();
    prototypes.flat_map(|prototypes| &prototypes.children)
}

/// Make a cell that is the header or the footer of a table one of its prototypes, as `ibtool`
/// does in a storyboard. If the table has others, that depends on how many cells are around it:
/// `is_in_cell` is whether that number is odd. See [`starts_cell`]. The sizes in the layout of a
/// collection view depend on it too.
pub(super) fn settle(element: &mut Element, is_in_cell: bool) {
    let has_others = declared(element).next().is_some();
    if element.name == "tableView" && (is_in_cell || !has_others) {
        move_bars(element);
    }
    if element.name == "collectionView" {
        collection::settle(element, is_in_cell);
    }
    let holder = &element.name;
    for child in &mut element.children {
        let is_in_cell = is_in_cell != starts_cell(holder, child);
        settle(child, is_in_cell);
    }
}

/// Put the texts and the image of each cell with a style below its other views, as a cell does when
/// it adds them itself.
pub(super) fn put_own_views_first(element: &mut Element) {
    if element.name == "tableViewCell" {
        let own = ["textLabel", "detailTextLabel", "imageView"];
        let own = own.map(|name| element.attribute(name).map(str::to_string));
        let contents = element.children.iter_mut();
        let contents = contents.filter(|child| child.name == "tableViewCellContentView");
        let parts = contents.flat_map(|contents| &mut contents.children);
        for views in parts.filter(|part| part.name == "subviews") {
            views.children.sort_by_key(|view| {
                let id = view.attribute("id").map(str::to_string);
                id.is_none() || !own.contains(&id)
            });
        }
    }
    element.children.iter_mut().for_each(put_own_views_first);
}

/// Put the header and then the footer of a table, if they are cells, before its prototypes.
fn move_bars(table: &mut Element) {
    let mut cells = Vec::new();
    for key in BARS {
        let mut children = table.children.iter();
        let is_bar = |child: &Element| child.attribute("key") == Some(key);
        let found = children.position(|child| child.name == "tableViewCell" && is_bar(child));
        cells.extend(found.map(|index| table.children.remove(index)));
    }
    let mut children = table.children.iter_mut();
    match children.find(|child| child.name == "prototypes") {
        Some(prototypes) => prototypes.children.splice(..0, cells).for_each(drop),
        None => table.children.push(Element {
            name: "prototypes".to_string(),
            children: cells,
            ..Element::default()
        }),
    }
}

/// Add a warning for each prototype cell that no program can ask for.
pub(super) fn warn_of_left_out(element: &Element, warnings: &mut Vec<String>) {
    for cell in left_out(element) {
        let id = cell.attribute("id").unwrap_or_default();
        warnings.push(match cell.attribute("key") {
            Some(key) => format!(
                "the {key} {id} is left out: a <tableViewCell> there counts as a prototype cell, \
                 and it has no reuse identifier"
            ),
            None => format!("the <tableViewCell> {id} has no reuse identifier, so it is left out"),
        });
    }
    for child in &element.children {
        warn_of_left_out(child, warnings);
    }
}

/// The names of the labels of a cell that UIKit fills in.
pub(super) const LABELS: [&str; 2] = ["textLabel", "detailTextLabel"];

pub(super) fn is_grouped(table: &Element) -> bool {
    matches!(table.attribute("style"), Some("grouped" | "insetGrouped"))
}

pub(super) const GROUPED_BACKGROUND: &str = "systemGroupedBackgroundColor";

/// The background of a table that has none of its own.
pub(super) fn background(graph: &mut Graph, table: &Element) -> Option<usize> {
    let colour = colour::system(GROUPED_BACKGROUND).filter(|_| is_grouped(table))?;
    Some(named_colour(
        graph,
        GROUPED_BACKGROUND,
        colour.components,
        colour.alpha,
    ))
}

/// Whether a colour without a name is the one that a table with the style `grouped` has without it.
/// `ibtool` compares them as floats, and not for `insetGrouped`.
pub(super) fn says_its_own_background(table: &Element, colour: (ColourName, Colour)) -> bool {
    let parts = |colour: Colour| match colour.components {
        Components::Rgb(parts) => Some((parts.map(|part| part as f32), colour.alpha as f32)),
        Components::Grey(_) => None,
    };
    let (ColourName::None, colour) = colour else {
        return false;
    };
    let is_grouped = table.name == "tableView" && table.attribute("style") == Some("grouped");
    is_grouped && parts(colour) == colour::system(GROUPED_BACKGROUND).and_then(parts)
}

/// Where a header, a footer or the refresh control of the whole table is. The document's top is
/// not used for the first two.
pub(super) fn bar_frame(
    context: Context,
    table: &Element,
    element: &Element,
) -> Result<Frame, String> {
    let (x, y, width, height) = context.frame_of(element);
    if element.name == "refreshControl" {
        return Ok((x, y, width, height));
    }
    let header = bar(table, "tableHeaderView").map_or(0.0, |header| {
        match super::picker::has_wheels(header) {
            // Its own size comes after the footer has its place.
            true => context.frames.document_frame_of(header).3,
            false => context.frame_of(header).3,
        }
    });
    // A grouped table starts with a gap if there is no header.
    let gap = if is_grouped(table) && header == 0.0 {
        35.0
    } else {
        0.0
    };
    if element.attribute("key") == Some("tableHeaderView") {
        let (.., table_width, _) = context.frame_of(table);
        let width = match super::picker::has_wheels(element) {
            true => width,
            false => table_width,
        };
        return Ok((0.0, gap, width, height));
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
    let known = [&VIEW_PARTS[..], &["sections", "prototypes"]].concat();
    refuse_others(
        element,
        &known,
        &["tableHeaderView", "tableFooterView", "refreshControl"],
    )?;
    let is = |name: &str, value: &str| element.attribute(name) == Some(value);
    for (mode, is_empty) in [
        ("static", sections(element).is_empty()),
        // `settle` puts others there too, and those are for any data mode.
        (
            "prototypes",
            declared(element).all(|cell| cell.attribute("key").is_some()),
        ),
    ] {
        if !is_empty && !is("dataMode", mode) {
            return Err(format!(
                "a table view has content for dataMode=\"{mode}\", but another data mode"
            ));
        }
    }

    let has_table = |scene: &Scene| {
        scene.controller.name == "tableViewController"
            && !graph.context.is_xib()
            && view_of(scene.controller).is_some_and(|view| std::ptr::eq(view, element))
    };
    if is("dataMode", "static") && !scope.scene.is_some_and(has_table) {
        return Err("a table with static cells outside a table view controller".to_string());
    }
    if declared(element).next().is_some() {
        scene_of(graph.context, scope)?;
    }

    scroll::attributes(graph, element, attributes)?;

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
        Some("none" | "singleLineEtched")
            if style == 1 && graph.context.plug_in < PlugIn::GROUPED_SEPARATORS =>
        {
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
    if is("layoutMarginsFollowReadableWidth", "YES") {
        attributes.push(("UICellLayoutMarginsFollowReadableWidth", Value::Empty));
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
    if has_margins(element) {
        attributes.push(("UIUsingCustomLayoutMargins", Value::Empty));
    }
    Ok(())
}

/// The cells a program asks for: a nib for each, and what it refers to outside itself.
fn prototype_nibs(
    graph: &mut Graph,
    scope: &Scope,
    table: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let mut cells = Vec::new();
    for cell in prototypes(table) {
        let identifier = collection::identifier(cell).unwrap_or_default();
        cells.push((identifier.to_string(), cell));
    }
    if let Some(nibs) = nibs(graph, scope, cells)? {
        attributes.extend([
            ("UITableViewCellPrototypeNibs", at(nibs.entries)),
            (
                "UITableViewCellPrototypeNibExternalObjects",
                at(nibs.external),
            ),
        ]);
    }
    Ok(())
}

/// Two dictionaries by reuse identifier: the nibs of what a program asks for, and the
/// objects that each refers to outside itself.
pub(super) struct Nibs {
    pub(super) entries: usize,
    pub(super) external: usize,
}

/// The scene of a view whose cells have nibs of their own.
fn scene_of<'a>(context: Context<'a>, scope: &Scope<'a>) -> Result<&'a Scene<'a>, String> {
    let is_around = |scene: &&Scene| {
        let mut beside = scene.beside.iter();
        beside.any(|it| scope.is_root(it))
    };
    let scene = scope
        .scene
        .or(scope.around)
        .or_else(|| context.scenes.iter().find(is_around))
        .filter(|_| !context.is_xib());
    scene.ok_or_else(|| {
        let place = if context.is_xib() { "xib" } else { "bar" };
        format!("a prototype cell in a {place} is not supported")
    })
}

/// The nibs of the views a program asks for by these identifiers, if there are any.
pub(super) fn nibs<'e>(
    graph: &mut Graph,
    scope: &Scope,
    views: impl IntoIterator<Item = (String, &'e Element)>,
) -> Result<Option<Nibs>, String> {
    let mut nibs: BTreeMap<String, (Nib, Vec<&str>)> = BTreeMap::new();
    for (identifier, view) in views {
        let scene = scene_of(graph.context, scope)?;
        let is_beside = scope.scene.or(scope.around).is_none();
        if is_beside {
            refuse_first_responder(scene, view)?;
        }
        let holders = match is_beside {
            true => scene.parts(),
            false => scope.root.into_iter().collect(),
        };
        let nib = cell_nib(scene, view, &holders, graph.context)?;
        if nibs.contains_key(&identifier) {
            return Err(format!(
                "two prototype cells have the reuse identifier '{identifier}'"
            ));
        }
        nibs.insert(identifier, nib);
    }
    if nibs.is_empty() {
        return Ok(None);
    }
    let mut entries = Vec::new();
    let mut external = Vec::new();
    for (identifier, (nib, upstream)) in nibs {
        let name = graph.string(&identifier);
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
        entries.extend([name, nib]);
        let objects = graph.push("NSMutableDictionary", Vec::new(), false);
        let upstream = upstream.into_iter().map(String::from).collect();
        graph.passed_to_cells.push((identifier, objects, upstream));
        external.extend([name, objects]);
    }
    Ok(Some(Nibs {
        entries: graph.collection("NSMutableDictionary", &entries),
        external: graph.collection("NSMutableDictionary", &external),
    }))
}

/// Refuse a connection to the first responder in a cell beside a controller, which goes
/// straight into the nib of the controller.
fn refuse_first_responder(scene: &Scene, cell: &Element) -> Result<(), String> {
    let connections = connections_in(cell);
    let mut destinations = connections
        .iter()
        .filter_map(|(_, connection)| connection.attribute("destination"));
    match destinations.any(|id| scene.first_responder == Some(id)) {
        true => Err(
            "a connection to the first responder in a prototype cell beside a controller, which \
             ibtool leaves out"
                .to_string(),
        ),
        false => Ok(()),
    }
}

/// The nib of one cell that is inside `holders`, and the identifiers of what the scene passes
/// in.
fn cell_nib<'a>(
    scene: &Scene<'a>,
    cell: &'a Element,
    holders: &[&'a Element],
    context: Context,
) -> Result<(Nib, Vec<&'a str>), String> {
    let declared = connections_in(cell);
    if declared
        .iter()
        .any(|(view, _)| view.name == "containerView")
    {
        return Err("a <containerView> in a cell that repeats".to_string());
    }
    let inside: BTreeSet<&str> = ids(cell).collect();
    let used: BTreeSet<&str> = declared
        .into_iter()
        .flat_map(|(_, connection)| match connection.name.as_str() {
            "segue" => connection.attribute("id").into_iter().collect(),
            previewing::STORAGE | previewing::REGISTRANT => previewing::needed(connection),
            _ => {
                let destination = connection.attribute("destination").into_iter();
                destination.filter(|id| !inside.contains(id)).collect()
            }
        })
        .collect();
    let mut upstream = scene.connected_to_cell(cell, holders)?;
    upstream.retain(|id| used.contains(id) && scene.first_responder != Some(*id));

    let mut graph = Graph::new(context);
    let names: Vec<String> = (0..upstream.len()).map(upstream_name).collect();
    let mut placeholders = vec![
        ("IBFilesOwner", None),
        ("IBFirstResponder", scene.first_responder),
    ];
    let passed = names.iter().zip(&upstream);
    placeholders.extend(passed.map(|(name, id)| (name.as_str(), Some(*id))));
    let mut top_level = proxies(&mut graph, &placeholders);
    let mut scope = Scope {
        around: Some(scene),
        ..Scope::default()
    };
    top_level.push(build_tree(&mut graph, cell, &mut scope)?);
    let sources = walk(cell, scene.is_in_cell(cell), false);
    settings(&mut graph, &sources)?;
    let connections = connections(&mut graph, cell, sources, None)?;
    Ok((graph.finish(&top_level, &connections)?, upstream))
}

/// How many of the objects of a cell are before its guides: the content view and the second text.
/// The constraints of the second text are after the views.
pub(super) fn before_guides(graph: &Graph, cell: &Element) -> Result<usize, String> {
    let second_text = named_view(graph, cell, "detailTextLabel")?;
    Ok(1 + usize::from(second_text.is_some()))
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
    let start = match (
        keyed(cell, "inset", "separatorInset"),
        list_content::of(cell),
    ) {
        (Some(inset), _) => 8.0 + number_attribute(inset, "minX")?.unwrap_or(0.0),
        (None, Some(configuration)) => list_content::separator_start(cell, configuration)?,
        (None, None) => 8.0,
    };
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
    content: usize,
    (_, _, width, height): Frame,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let known = [&VIEW_PARTS[..], &["tableViewCellContentView"]].concat();
    refuse_others(element, &known, &[list_content::KEY])?;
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
    let has_configuration = list_content::of(element).is_some();
    if has_configuration {
        let identifier = at(graph.string("UIListContentConfiguration"));
        attributes.push(("UIContentConfigurationIdentifier", identifier));
    }
    let configured = has_configuration.then_some(content);
    let configured = configured.map_or(Value::Nil, at);
    attributes.push(("UIContentConfigurationView", configured));
    attributes.push(("UIContentView", at(content)));
    for (key, name) in [
        ("UITextLabel", "textLabel"),
        ("UIDetailTextLabel", "detailTextLabel"),
        ("UIImageView", "imageView"),
    ] {
        let view = named_view(graph, element, name)?;
        attributes.push((key, view.map_or(Value::Nil, at)));
    }
    attributes.extend(previewing::of_accessory(graph, element)?);
    Ok(())
}

/// The view a cell names for one of its places.
pub(super) fn named_view(
    graph: &Graph,
    cell: &Element,
    name: &str,
) -> Result<Option<usize>, String> {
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

/// What a cell holds that the nib lists: its content view, and then the views that are in that
/// when no size class says otherwise, with the ones the cell names first.
pub(super) fn cell_contents(graph: &Graph, cell: &Element) -> Result<Vec<usize>, String> {
    let content = content_view(cell)?;
    let mut contents = vec![graph.ids[id_of(content)?]];
    for name in ["detailTextLabel", "imageView", "textLabel"] {
        contents.extend(named_view(graph, cell, name)?);
    }
    let absent = variation::absent_views(graph.context.size_classes, content)?;
    for view in super::subviews(content) {
        let id = id_of(view)?;
        let view = graph.ids[id];
        if !contents.contains(&view) && !absent.contains(&id) {
            contents.push(view);
        }
    }
    Ok(contents)
}

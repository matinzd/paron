//! The views of a scene: their tree, and what every kind of view has.

use std::collections::{BTreeMap, BTreeSet};

use super::guides::Built;
use super::variation::SizeClasses;
use super::view_guides::{Kind, safe_area};
use super::{
    Attributes, Context, Frame, Graph, Margins, OUTSIDE, OWNER, Scene, accessibility,
    asks_for_a_symbol, at, background, bar_items, button_attributes, choice, class_rank,
    collection, colour_of, connections, constraint, content_mode, controls, effect, framework,
    from_the_last, guides, id_of, image_view_attributes, input, keyed, label_attributes, layout,
    list_content, margins, menu, named_colour, number, number_attribute, outlet, picker, point,
    previewing, proxies, rect, runtime_attributes, same, scroll, stack, table,
    text_field_attributes, text_of, upstream_name, variation, view_guides,
};
use crate::formats::xml::Element;
use crate::ib::colour::Components;
use crate::ib::nib::{Nib, Value};

/// A view's nib: the view tree, and the connections between it, its controller,
/// and the program.
pub(super) fn view_nib(scene: &Scene, view: &Element, context: Context) -> Result<Nib, String> {
    let mut graph = Graph::new(context);
    let upstream: Vec<(String, &str)> = scene
        .upstream()?
        .into_iter()
        .enumerate()
        .map(|(position, id)| (upstream_name(position), id))
        .collect();
    let mut placeholders = vec![
        ("IBFilesOwner", None),
        ("IBFirstResponder", scene.first_responder),
    ];
    placeholders.extend(upstream.iter().map(|(name, id)| (name.as_str(), Some(*id))));
    let mut top_level = proxies(&mut graph, &placeholders);
    let owner = top_level[0];
    graph.ids.insert(OWNER.to_string(), owner);

    let tree = view_tree(&mut graph, view, Some(scene))?;
    settings(&mut graph, &from_the_last(view))?;
    // The objects at the top are in the order of their classes.
    let place = if class_rank(view) < OUTSIDE {
        0
    } else {
        top_level.len()
    };
    top_level.splice(place..place, tree.iter().copied());
    let mut sources = from_the_last(scene.controller);
    sources.extend(bar_items::order(scene.controller));
    let mut connected = connections(&mut graph, scene.controller, sources, Some(scene))?;
    if let [_, source] = tree[..] {
        // The first of the outlets, which come after the collections.
        let mut listed = connected.iter();
        let is_collection =
            |it: &usize| graph.objects[*it].class == "UIRuntimeOutletCollectionConnection";
        let collections = listed.position(|it| !is_collection(it));
        let collections = collections.unwrap_or(connected.len());
        let outlet = outlet(&mut graph, "staticDataSource", owner, source);
        connected.insert(collections, outlet);
    }
    graph.finish(&top_level, &connected)
}

/// What a view tree shares while its views are being built.
#[derive(Default)]
pub(super) struct Scope<'a> {
    /// Every item a constraint relates. A view that none does keeps its frame.
    pub(super) constrained: BTreeSet<&'a str>,
    /// The size classes that have or do not have a view.
    pub(super) presence: variation::Presence<'a>,
    /// The labels that UIKit fills in, in a cell of one of its styles.
    pub(super) cell_labels: BTreeSet<&'a str>,
    /// The content views of the cells of a collection view.
    pub(super) collection_content: BTreeSet<&'a str>,
    /// The content view of each effect view, with that view.
    pub(super) effect_content: BTreeMap<&'a str, &'a Element>,
    /// What the constraints of ordinary views relate, with the constraint.
    pub(super) related_outside: BTreeMap<&'a str, &'a Element>,
    /// The view that each text view is in, which can have its tint. The bars of a table are
    /// not in here.
    pub(super) text_view_holders: BTreeMap<&'a str, &'a Element>,
    /// The empty identifier the placeholder guides share.
    pub(super) unnamed: usize,
    /// The scene whose controller loads the view.
    pub(super) scene: Option<&'a Scene<'a>>,
    /// The scene that has the cell whose nib this is.
    pub(super) around: Option<&'a Scene<'a>>,
    /// The view that all the others are in.
    pub(super) root: Option<&'a Element>,
    /// Whether that view is in a bar.
    pub(super) is_in_bar: bool,
}

impl Scope<'_> {
    pub(super) fn is_root(&self, view: &Element) -> bool {
        self.root.is_some_and(|root| std::ptr::eq(root, view))
    }
}

/// Build a view and what it holds, and return it.
pub(super) fn build_tree<'a>(
    graph: &mut Graph,
    root: &'a Element,
    scope: &mut Scope<'a>,
) -> Result<usize, String> {
    // Reserved before any is filled in, because a constraint can name a view that
    // comes after it.
    scope.unnamed = graph.string("");
    scope.root = Some(root);
    declare(graph, root, scope)?;
    for (content, constraint) in &scope.related_outside {
        if let Some(effect) = scope.effect_content.get(content) {
            return Err(format!(
                "the constraint {} relates a view to the content view of the <visualEffectView> \
                 {}. An app built with Xcode stops when it loads that. Relate the view to the \
                 effect view instead",
                id_of(constraint)?,
                id_of(effect)?
            ));
        }
    }
    if let Some(scene) = scope.scene.filter(|_| !graph.context.is_xib()) {
        guides::declare(graph, scene)?;
    }
    let is_scene_view = scope.scene.is_some();
    let frame = graph.context.frame_of(root);
    build_view(graph, scope, root, frame, is_scene_view)?;
    Ok(graph.ids[id_of(root)?])
}

/// Build a view and what it holds, for the controller of a scene if one loads it. The rows
/// of a table are a second object at the top of the nib.
pub(super) fn view_tree(
    graph: &mut Graph,
    root: &Element,
    scene: Option<&Scene>,
) -> Result<Vec<usize>, String> {
    let mut scope = Scope {
        scene,
        ..Scope::default()
    };
    let mut tree = vec![build_tree(graph, root, &mut scope)?];
    if !table::sections(root).is_empty() {
        if scene.is_none_or(|scene| scene.controller.name != "tableViewController") {
            return Err("a table view with static cells needs a table view controller".to_string());
        }
        tree.push(table::data_source(graph, &scope, root)?);
    }
    Ok(tree)
}

/// Add the accessibility settings of the views among some elements.
pub(super) fn settings(graph: &mut Graph, elements: &[&Element]) -> Result<(), String> {
    for element in elements {
        let is_view = element.name != "tableViewSection" && !bar_items::is_part(element);
        if let (true, Some(object)) = (is_view, graph.ids.get(id_of(element)?)) {
            accessibility(graph, element, *object)?;
        }
    }
    Ok(())
}

/// The views an element holds.
pub(super) fn subviews(element: &Element) -> &[Element] {
    element
        .child("subviews")
        .map_or(&[], |subviews| &subviews.children)
}

/// Every constraint an element holds in the document.
pub(super) fn declared_constraints(element: &Element) -> impl Iterator<Item = &Element> {
    element
        .children_named("constraints")
        .flat_map(|constraints| &constraints.children)
}

/// What the constraints an element holds relate, and what a stack view arranges, by
/// identifier.
pub(super) fn related_by_layout(
    classes: SizeClasses,
    element: &Element,
) -> impl Iterator<Item = &str> {
    let constrained = declared_constraints(element).flat_map(|constraint| {
        let first = constraint.attribute("firstItem");
        let first = first.or_else(|| element.attribute("id"));
        first.into_iter().chain(constraint.attribute("secondItem"))
    });
    constrained.chain(stack::arranged(classes, element))
}

/// Whether a view has a constraint for its own width or height, which is a number.
fn has_size(element: &Element) -> bool {
    constraints(element).any(|constraint| is_size_of(element, constraint))
}

/// Whether a constraint that a view holds is its own width or height.
fn is_size_of(view: &Element, constraint: &Element) -> bool {
    let first = constraint.attribute("firstItem");
    (first.is_none() || first == view.attribute("id"))
        && constraint.attribute("secondItem").is_none()
}

/// The constraints an element holds, without the ones Interface Builder keeps
/// only for itself and removes at build time.
pub(super) fn constraints(element: &Element) -> impl Iterator<Item = &Element> {
    declared_constraints(element).filter(|constraint| !constraint.flag("placeholder", false))
}

/// Reserve an object for every view, constraint and layout guide in a tree, by id.
fn declare<'a>(
    graph: &mut Graph,
    element: &'a Element,
    scope: &mut Scope<'a>,
) -> Result<(), String> {
    let id = id_of(element)?;
    let class = match element.attribute("customClass") {
        // The loader makes the class it names out of the stock one's attributes.
        Some(_) => "UIClassSwapper",
        None => class_of_view(scope, element)?,
    };
    let view = graph.reserve(class);
    graph.ids.insert(id.to_string(), view);
    if let Some(margins) = Margins::of(element)? {
        graph.margins.insert(view, margins);
    }
    view_guides::declare(graph, element, scope.unnamed)?;
    collection::declare(graph, element)?;
    for constraint in constraints(element) {
        let object = graph.reserve(class_of(constraint, "NSLayoutConstraint"));
        graph.ids.insert(id_of(constraint)?.to_string(), object);
    }
    // A constraint removed at build time still says its views do not use their
    // frames: the program replaces it with one of its own.
    scope.presence.read_views(element)?;
    scope
        .constrained
        .extend(related_by_layout(graph.context.size_classes, element));
    if element.name == "tableViewCell" {
        let labels = table::LABELS.iter();
        let labels = labels.filter_map(|name| element.attribute(name));
        scope.cell_labels.extend(labels);
    }
    let content = collection::content_view(element);
    let content = content.and_then(|content| content.attribute("id"));
    scope.collection_content.extend(content);
    let content = effect::content_view(element);
    let content = content.and_then(|content| content.attribute("id"));
    scope.effect_content.extend(content.map(|id| (id, element)));
    let is_ordinary = !["visualEffectView", "tableViewCellContentView"]
        .contains(&element.name.as_str())
        && !scope.effect_content.contains_key(id);
    for constraint in constraints(element).filter(|_| is_ordinary) {
        let items = ["firstItem", "secondItem"].map(|item| constraint.attribute(item));
        let items = items.into_iter().flatten();
        scope
            .related_outside
            .extend(items.map(|item| (item, constraint)));
    }
    let text_views = parts(element).into_iter();
    let text_views =
        text_views.filter(|part| part.name == "textView" && element.name != "tableView");
    let held = text_views.filter_map(|view| Some((view.attribute("id")?, element)));
    scope.text_view_holders.extend(held);
    let cells = table::sections(element).iter().flat_map(table::cells);
    let context = graph.context;
    let children = parts(element).into_iter().chain(cells);
    context.try_each(children, |child| declare(graph, child, scope))
}

/// The views the document has inside a view, in the order the view has them.
pub(super) fn parts(element: &Element) -> Vec<&Element> {
    match element.name.as_str() {
        "tableView" => {
            let bars = table::bars(element).rev();
            bars.chain(picker::refresh_control_of(element)).collect()
        }
        "tableViewCell" => element
            .child("tableViewCellContentView")
            .into_iter()
            .collect(),
        "collectionViewCell" => collection::content_view(element).into_iter().collect(),
        "visualEffectView" => effect::content_view(element).into_iter().collect(),
        "collectionView" => background::of(element).into_iter().collect(),
        _ => subviews(element).iter().collect(),
    }
}

/// The stock class of a view.
fn class_of_view(scope: &Scope, element: &Element) -> Result<&'static str, String> {
    let class = class_for_element(&element.name)?;
    let id = element.attribute("id");
    if id.is_some_and(|id| scope.effect_content.contains_key(id)) {
        return Ok("_UIVisualEffectContentView");
    }
    let is_in_cell = id.is_some_and(|id| scope.cell_labels.contains(id));
    Ok(if class == "UILabel" && is_in_cell {
        "UITableViewLabel"
    } else {
        class
    })
}

/// Fill in one view and everything inside it.
pub(super) fn build_view(
    graph: &mut Graph,
    scope: &Scope,
    element: &Element,
    frame: Frame,
    is_scene_view: bool,
) -> Result<(), String> {
    let object = graph.ids[id_of(element)?];
    let stock_class = class_of_view(scope, element)?;
    let parts = parts(element);
    let mut children = parts
        .iter()
        .map(|child| id_of(child).map(|id| graph.ids[id]))
        .collect::<Result<Vec<_>, _>>()?;
    if element.name == "tableViewCell" {
        if let Some(configuration) = list_content::of(element) {
            children.push(list_content::view(graph, element, configuration, frame)?);
        }
        children.push(table::separator(graph, element, frame)?);
    }
    let is_plain = ["view", "scrollView", "stackView", "glkView"].contains(&element.name.as_str());
    let has_guides = is_scene_view && is_plain;
    // `ibtool` has it for a header or a footer of a collection view too.
    let is_bar = element.name == "collectionReusableView" && scope.is_root(element);
    // And for a view beside the controller.
    let is_beside = is_beside(graph, scope, element);
    let can_have_safe_area = has_guides || is_bar || (is_beside && is_plain);
    let has_safe_area =
        safe_area(element).is_some() || (can_have_safe_area && graph.context.uses_safe_areas());
    let has_old_guides = has_guides && !graph.context.is_xib() && graph.context.uses_auto_layout;
    let guides = match scope.scene.filter(|_| has_old_guides) {
        Some(scene) => {
            let is_enough = has_safe_area && !graph.context.is_for_old_guides();
            guides::build(graph, scene, object, is_enough)?
        }
        None => collection::built(graph, element)?,
    };
    let absent = variation::absent_views(graph.context.size_classes, element)?;
    let absent: Vec<usize> = absent
        .iter()
        .filter_map(|id| graph.ids.get(*id).copied())
        .collect();
    let mut installed_views = children.clone();
    let refresh = picker::refresh_control_of(element).map(id_of).transpose()?;
    let refresh = refresh.map(|id| graph.ids[id]);
    installed_views.retain(|view| !absent.contains(view) && Some(*view) != refresh);
    let segments = picker::segments(graph, element)?;
    let drawn_segments = picker::drawn(element, &segments)?;
    let (mut attributes, held) = view_attributes(
        graph,
        scope,
        element,
        frame,
        object,
        match element.name.as_str() {
            // Its content view has a place of its own.
            "visualEffectView" => &[],
            "segmentedControl" => &drawn_segments,
            _ => &installed_views,
        },
        &guides,
    )?;
    runtime_attributes(graph, element, object)?;
    let mut first = Vec::from_iter(refresh);
    match element.name.as_str() {
        "label" => label_attributes(graph, element, &mut attributes)?,
        "button" => button_attributes(graph, element, &mut attributes)?,
        "textField" => text_field_attributes(graph, element, &mut attributes)?,
        "imageView" => image_view_attributes(graph, element, &mut attributes)?,
        "tableView" => table::attributes(graph, scope, element, &mut attributes)?,
        "tableViewCell" => {
            let content = children[0];
            table::cell_attributes(graph, element, content, frame, &mut attributes)?;
        }
        "collectionView" => collection::attributes(graph, scope, element, &mut attributes)?,
        "collectionViewCell" | "collectionReusableView" => {
            collection::reusable_attributes(graph, element, &mut attributes)?;
        }
        "scrollView" => scroll::attributes(graph, element, &mut attributes)?,
        "textView" => input::text_view(graph, scope, element, &mut attributes)?,
        "searchBar" => input::search_bar(graph, element, &mut attributes)?,
        "stackView" => stack::attributes(graph, element, &installed_views, &mut attributes)?,
        "navigationBar" | "tabBar" | "toolbar" => {
            (first, children) = bar_items::bar(graph, element, object, &mut attributes)?;
        }
        "visualEffectView" => effect::attributes(graph, element, &mut attributes)?,
        name if framework::class(name).is_some() => {
            framework::attributes(graph, element, &mut attributes)?;
        }
        _ => controls::attributes(graph, element, &segments, &mut attributes)?,
    }
    let own_constraints = variation::own_constraints(graph, element, &scope.presence)?;
    let in_bar = bar_items::views(bar_items::held(element));
    let in_bar = in_bar.into_iter().map(|view| Ok(graph.ids[id_of(view)?]));
    let in_bar = in_bar.collect::<Result<Vec<_>, String>>()?;
    let content = effect::content_view(element);
    let shown = content
        .map(|content| shown_in(graph, content))
        .transpose()?
        .unwrap_or_default();
    installed_views.extend(&in_bar);
    installed_views.extend(&shown);
    let kind = match element.name.as_str() {
        "visualEffectView" => variation::Kind::Effect,
        "tableViewCellContentView" => variation::Kind::CellContent,
        "view" if scope.collection_content.contains(id_of(element)?) => {
            variation::Kind::OldCellContent
        }
        _ if scope.effect_content.contains_key(id_of(element)?) => variation::Kind::EffectContent,
        _ => variation::Kind::Plain,
    };
    let can_hold = variation::Held {
        views: match in_bar.is_empty() {
            true => [&*children, &*shown].concat(),
            false => in_bar,
        },
        installed_views,
        constraints: held,
        installed: own_constraints.installed.clone(),
        kind,
    };
    variation::view(graph, scope, element, can_hold)?;
    name_class(graph, element, stock_class, &mut attributes);
    graph.fill(object, attributes);

    // `ibtool` lists an empty guide for the view of a scene that can use the safe area, and
    // for each guide that any view declares, whether or not a constraint uses it.
    let mut contents = Vec::new();
    for guide in view_guides::of(element) {
        let own = graph.ids.get(id_of(guide.element)?);
        let listed = own.map(|own| graph.listed_instead[own]);
        contents.push(match listed {
            Some(listed) => listed,
            None => view_guides::listed(graph, guide.kind, scope.unnamed),
        });
    }
    if has_safe_area && safe_area(element).is_none() {
        contents.push(view_guides::listed(graph, Kind::SafeArea, scope.unnamed));
    }
    if element.name == "visualEffectView" {
        // What the content view shows is beside it.
        contents.splice(..0, children.drain(..));
        contents.extend(shown);
    }
    contents.extend(first);
    let before = contents.len();
    contents.extend(&own_constraints.listed);
    graph.absent.extend(own_constraints.absent);
    graph.absent.extend(absent);
    let own_constraints = contents.len() - before;
    contents.extend(&guides.guides);
    match element.name.as_str() {
        "tableViewCell" if list_content::of(element).is_none() => {
            let mut cell = table::cell_contents(graph, element)?;
            let after_guides = cell.split_off(table::before_guides(graph, element)?);
            let views = contents.len() - own_constraints;
            contents.splice(views..views, after_guides);
            contents.splice(..0, cell);
        }
        "tableViewCell" => {}
        "collectionView" => {
            let layout = collection::layout_of(element).map(id_of).transpose()?;
            let layout = layout.map(|id| graph.ids[id]);
            contents.splice(..0, children.into_iter().chain(layout));
        }
        _ => contents.extend(children),
    }
    if let Some(menu) = menu::of(element) {
        contents.push(graph.ids[id_of(menu)?]);
    }
    if let Some((storage, is_of_accessory)) = previewing::storage_of(graph, element)? {
        // The objects of a cell go by the names of the properties.
        let is_cell = element.name == "tableViewCell" && list_content::of(element).is_none();
        let position = match (is_of_accessory, is_cell) {
            (true, _) => 0,
            (false, true) => table::before_guides(graph, element)?,
            (false, false) => contents.len(),
        };
        contents.insert(position, storage);
    }
    graph.contents.insert(object, contents);
    let context = graph.context;
    context.try_each(parts, |child| {
        let frame = match element.name.as_str() {
            "tableView" => table::bar_frame(graph.context, element, child)?,
            _ => graph.context.frame_of(child),
        };
        build_view(graph, scope, child, frame, false)
    })?;
    if element.name == "collectionViewCell" {
        collection::list_contents(graph, element)?;
    }
    Ok(())
}

/// The views in a view that are there where the lists of the size classes are not read.
fn shown_in(graph: &Graph, element: &Element) -> Result<Vec<usize>, String> {
    let absent = variation::absent_views(graph.context.size_classes, element)?;
    let views = parts(element).into_iter().map(id_of);
    let views = views.filter(|id| !id.as_ref().is_ok_and(|id| absent.contains(id)));
    views.map(|id| Ok(graph.ids[id?])).collect()
}

/// What every kind of view carries, and the constraints this one holds.
pub(super) fn view_attributes(
    graph: &mut Graph,
    scope: &Scope,
    element: &Element,
    (x, y, width, height): Frame,
    object: usize,
    children: &[usize],
    guides: &Built,
) -> Result<(Attributes, Vec<usize>), String> {
    let id = id_of(element)?;
    let is = |name: &str, value: &str| element.attribute(name) == Some(value);

    // A view's bounds are its size; where it sits is its centre.
    let mut attributes = Attributes::new();
    if (width, height) != (0.0, 0.0) {
        attributes.push(("UIBounds", rect(0.0, 0.0, width.abs(), height.abs())));
    }
    let centre = (x + width / 2.0, y + height / 2.0);
    if centre != (0.0, 0.0) {
        attributes.push(("UICenter", point(centre.0, centre.1)));
    }

    let subviews = [children, &guides.guides].concat();
    if !subviews.is_empty() {
        let array = graph.collection("NSMutableArray", &subviews);
        attributes.push(("UISubviews", at(array)));
    }
    let background = match colour_of(graph, element, "backgroundColor")? {
        None if element.name == "tableView" && !variation::changes(element, "backgroundColor") => {
            table::background(graph, element)
        }
        None if framework::is_scene_kit(element) => Some(white(graph)),
        background => background,
    };
    attributes.extend(background.map(|colour| ("UIBackgroundColor", at(colour))));
    attributes.push(("UIDeepDrawRect", Value::Empty));
    let is_symbol = element
        .child("preferredSymbolConfiguration")
        .is_some_and(asks_for_a_symbol)
        && ["image", "highlightedImage"].iter().any(|key| {
            element.attribute(key).is_some() || keyed(element, "imageReference", key).is_some()
        });
    // A search bar goes by what is behind it, whatever the document says.
    let is_opaque = match element.name.as_str() {
        "navigationBar" | "searchBar" => !element.flag("translucent", true),
        _ if framework::is_sprite_kit(element) => !element.flag("allowsTransparency", false),
        _ => element.flag("opaque", true) && !is_symbol,
    };
    if is_opaque {
        attributes.push(("UIOpaque", Value::Empty));
    }
    let is_hidden = match element.name.as_str() {
        // This one shows or hides itself when it stops, whatever the document says.
        "activityIndicatorView" if !element.flag("animating", false) => {
            element.flag("hidesWhenStopped", false)
        }
        _ => element.flag("hidden", false),
    };
    if is_hidden {
        attributes.push(("UIHidden", Value::Empty));
    }
    if let Some(tag) = number_attribute(element, "tag")?.filter(|tag| *tag != 0.0) {
        attributes.push(("UITag", number(tag as i64)));
    }
    if !element.flag("userInteractionEnabled", true) {
        attributes.push(("UIUserInteractionDisabled", Value::Empty));
    }
    if element.flag("multipleTouchEnabled", false) {
        attributes.push(("UIMultipleTouchEnabled", Value::Empty));
    }
    if element.flag("autoresizesSubviews", true) {
        attributes.push(("UIAutoresizeSubviews", Value::Empty));
    }
    // Auto Layout: whether the frame still counts. A view that constraints place has the
    // mask that changes nothing. The view of a controller has the frame that the controller
    // gives it, unless a constraint says how large it is. Nothing else in the nib places
    // the view of a xib.
    let is_root = scope.is_root(element);
    let is_placed = !element.flag("translatesAutoresizingMaskIntoConstraints", true)
        && (scope.constrained.contains(id)
            || (is_root && scope.scene.is_none() && !scope.is_in_bar));
    let is_without_frame = if is_root && scope.scene.is_some() {
        has_size(element)
    } else if is_root && scope.is_in_bar {
        false
    } else if is_root && graph.is_of_controllers {
        // Beside a controller, one that Interface Builder removes counts too.
        declared_constraints(element).any(|constraint| is_size_of(element, constraint))
    } else {
        is_placed
            || (scope.collection_content.contains(id)
                && collection::fills_cell(graph.context, element))
    };
    // The mask is a bit field carried in the value itself, not an object.
    let is_new = !is_root && !layout::is_old(graph.context.minimum_os);
    let keeps_mask = graph.context.is_xib() && (is_new || !graph.context.uses_auto_layout);
    let mask = if is_placed && !keeps_mask {
        FIXED
    } else {
        autoresizing(element)
    };
    if mask != 0 {
        attributes.push(("UIAutoresizingMask", Value::Small(mask)));
    }
    if element.name == "visualEffectView" || scope.effect_content.contains_key(id) {
        attributes.push(("UIShouldNotAdaptToMaterials", Value::Empty));
    }
    // A segmented control shows that it is off by its alpha.
    let is_dimmed = element.name == "segmentedControl" && !element.flag("enabled", true);
    let alpha = number_attribute(element, "alpha")?;
    if let Some(alpha) = is_dimmed.then_some(0.5).or(alpha) {
        attributes.push(("UIAlpha", Value::Number(alpha as f32)));
    }
    if let Some(stretch) = keyed(element, "rect", "contentStretch") {
        let part = |name| Ok::<_, String>(number_attribute(stretch, name)?.unwrap_or(0.0));
        let stretch = [part("x")?, part("y")?, part("width")?, part("height")?];
        // The whole view is what it has without the setting.
        let mut sides = stretch.into_iter().zip([0.0, 0.0, 1.0, 1.0]);
        if !sides.all(|(side, whole)| same(side, whole)) {
            let [x, y, width, height] = stretch;
            attributes.push(("UIContentStretch", rect(x, y, width, height)));
        }
    }
    if !element.flag("clearsContextBeforeDrawing", true) {
        attributes.push(("UIClearsContextBeforeDrawing", Value::Flag));
    }
    let content_mode = element.attribute("contentMode").and_then(content_mode);
    if let Some(content_mode @ 1..) = content_mode {
        attributes.push(("UIContentMode", Value::Small(content_mode)));
    }
    // A text view that does not scroll shows all of its text.
    let is_unclipped = element.name == "textView" && !element.flag("scrollEnabled", true);
    if element.flag("clipsSubviews", false) && !is_unclipped {
        attributes.push(("UIClipsToBounds", Value::Empty));
    }
    let tint_key = match element.name.as_str() {
        // These have it at another place.
        "tabBar" | "refreshControl" => None,
        "segmentedControl" => Some("UISegmentedControlTintColor"),
        _ => Some("UITintColor"),
    };
    if let Some(key) = tint_key {
        let tint = tint(graph, scope, element)?;
        attributes.extend(tint.map(|colour| (key, at(colour))));
    }

    // The constraints this view holds, and its safe area when one of those uses it.
    // `ibtool` does not say it for the background of a collection view.
    let is_background = is("key", "backgroundView");
    if is_without_frame && !is_background {
        attributes.push((
            "UIViewDoesNotTranslateAutoresizingMaskIntoConstraints",
            Value::Empty,
        ));
    }
    let held = constraints(element)
        .map(|element| constraint(graph, element, object))
        .collect::<Result<Vec<_>, _>>()?;
    let installed = variation::own_constraints(graph, element, &scope.presence)?.installed;
    let own = [(&*guides.constraints), &installed].concat();
    if !own.is_empty() {
        let array = graph.collection("NSMutableArray", &own);
        attributes.push(("UIViewAutolayoutConstraints", at(array)));
    }
    if let Some(guide) = safe_area(element) {
        let id = id_of(guide)?;
        let guide = graph.ids[id];
        // An old document has the guide of a content view in the cell, and `ibtool` moves it.
        let is_moved = element.name == "view"
            && scope.collection_content.contains(id_of(element)?)
            && !children.is_empty();
        // The view of a scene keeps the guide of a constraint that is not there now.
        let is_root = scope.is_root(element);
        let mut own = constraints(element).zip(&held);
        let is_used = own.any(|(constraint, object)| {
            let items = [
                constraint.attribute("firstItem"),
                constraint.attribute("secondItem"),
            ];
            items.contains(&Some(id)) && (is_root || installed.contains(object))
        });
        if is_used || is_moved {
            let array = graph.collection("NSMutableArray", &[guide]);
            attributes.push(("UIViewLayoutGuides", at(array)));
        }
    }
    for guide in view_guides::of(element) {
        view_guides::fill(graph, &guide, object)?;
    }
    for (key, kind, unset, stock) in [
        (
            "UIViewContentHuggingPriority",
            "HuggingPriority",
            250.0,
            stock_hugging(element),
        ),
        (
            "UIViewContentCompressionResistancePriority",
            "CompressionResistancePriority",
            750.0,
            (750.0, 750.0),
        ),
    ] {
        let horizontal = number_attribute(element, &format!("horizontal{kind}"))?.unwrap_or(unset);
        let vertical = number_attribute(element, &format!("vertical{kind}"))?.unwrap_or(unset);
        if (horizontal, vertical) != stock {
            let pair = format!("{{{horizontal}, {vertical}}}");
            attributes.push((key, at(graph.string(&pair))));
        }
    }

    margins(element, &mut attributes)?;
    if let Some(identifier) = text_of(element, "restorationIdentifier")? {
        attributes.push(("UIRestorationIdentifier", at(graph.string(&identifier))));
    }
    let semantic = choice(
        element,
        "semanticContentAttribute",
        &[
            "unspecified",
            "playback",
            "spatial",
            "forceLeftToRight",
            "forceRightToLeft",
        ],
    )?;
    attributes.push((
        "UIViewSemanticContentAttribute",
        semantic.unwrap_or(Value::Small(0)),
    ));
    let storage = previewing::storage(graph, element)?;
    attributes.extend(storage);
    attributes.push(("UIViewLargeContentStoredProperties", Value::Nil));
    Ok((attributes, held))
}

/// Whether a view is one of those beside a controller, and not inside one of them.
fn is_beside(graph: &Graph, scope: &Scope, view: &Element) -> bool {
    graph.is_of_controllers && !scope.is_in_bar && scope.is_root(view)
}

/// The tint a view has itself. The view of a controller, a view beside it, and its bars and the
/// views in its items, have the one of the storyboard, unless the document gives them one.
pub(super) fn tint(
    graph: &mut Graph,
    scope: &Scope,
    element: &Element,
) -> Result<Option<usize>, String> {
    let is_scene_view = scope.scene.is_some() && scope.is_root(element);
    let is_of_bars = graph.is_of_controllers
        && matches!(
            element.attribute("key"),
            Some("navigationBar" | "toolbar" | "titleView" | "customView")
        );
    let is_own = keyed(element, "color", "tintColor").is_some();
    let id = element.attribute("id");
    let effect = id.and_then(|id| scope.effect_content.get(id));
    if let Some(vibrancy) = effect.and_then(|view| view.child("vibrancyEffect")) {
        return effect::tint(graph, vibrancy).map(Some);
    }
    match graph.context.document {
        Some(document)
            if (is_scene_view || is_of_bars || is_beside(graph, scope, element)) && !is_own =>
        {
            colour_of(graph, document, "tintColor")
        }
        _ => colour_of(graph, element, "tintColor"),
    }
}

/// The white that some views have where the document has no colour.
pub(super) fn white(graph: &mut Graph) -> usize {
    named_colour(graph, "whiteColor", Components::Grey(1.0), 1.0)
}

/// How firmly a new object of the class keeps to the size of its content, across and
/// down. `ibtool` writes only what differs from that.
fn stock_hugging(element: &Element) -> (f64, f64) {
    match element.name.as_str() {
        "activityIndicatorView"
        | "navigationBar"
        | "pageControl"
        | "pickerView"
        | "searchBar"
        | "stepper"
        | "switch"
        | "tabBar"
        | "toolbar" => (750.0, 750.0),
        "progressView" | "segmentedControl" | "slider" => (250.0, 750.0),
        _ if picker::has_wheels(element) && picker::is_timer(element) => (750.0, 750.0),
        "button"
            if ["detailDisclosure", "infoLight", "infoDark", "contactAdd"]
                .iter()
                .any(|kind| element.attribute("buttonType") == Some(*kind)) =>
        {
            (750.0, 750.0)
        }
        _ => (250.0, 250.0),
    }
}

/// The class an element's `customClass` names, as the runtime knows it: a Swift
/// class is found by its mangled name, which carries its module. A class of the
/// target takes `target_module`, whatever the document last called it.
pub(super) fn custom_class(element: &Element, target_module: Option<&str>) -> Option<String> {
    let class = element.attribute("customClass")?;
    let named = element.attribute("customModule");
    let module = match element.attribute("customModuleProvider") {
        None | Some("") => named,
        Some(_) => target_module.or(named),
    };
    Some(match module {
        Some(module) => format!("_TtC{}{module}{}{class}", module.len(), class.len()),
        None => class.to_string(),
    })
}

/// The class to list for an object: its own, or the one that the loader swaps for the
/// document's `customClass`.
pub(super) fn class_of<'a>(element: &Element, stock: &'a str) -> &'a str {
    match element.attribute("customClass") {
        Some(_) => "UIClassSwapper",
        None => stock,
    }
}

/// Name the class the loader makes, when it is not the stock one.
pub(super) fn name_class(
    graph: &mut Graph,
    element: &Element,
    stock: &str,
    attributes: &mut Attributes,
) {
    if let Some(class) = custom_class(element, graph.context.module) {
        attributes.push(("UIClassName", at(graph.string(&class))));
        attributes.push(("UIOriginalClassName", at(graph.string(stock))));
    }
}

/// The element name that stands for a stock class.
pub(super) fn class_for_element(name: &str) -> Result<&'static str, String> {
    Ok(match name {
        "view" | "containerView" => "UIView",
        "label" => "UILabel",
        "button" => "UIButton",
        "textField" => "UITextField",
        "imageView" => "UIImageView",
        "tableView" => "UITableView",
        "collectionView" => "UICollectionView",
        "collectionReusableView" => "UICollectionReusableView",
        "collectionViewCell" => "UICollectionViewCell",
        "collectionViewCellContentView" => "UIView",
        "tableViewCell" => "UITableViewCell",
        "tableViewCellContentView" => "UITableViewCellContentView",
        "scrollView" => "UIScrollView",
        "textView" => "UITextView",
        "searchBar" => "UISearchBar",
        "navigationBar" => "UINavigationBar",
        "tabBar" => "UITabBar",
        "toolbar" => "UIToolbar",
        "stackView" => "UIStackView",
        "control" => "UIControl",
        "switch" => "UISwitch",
        "slider" => "UISlider",
        "stepper" => "UIStepper",
        "progressView" => "UIProgressView",
        "pageControl" => "UIPageControl",
        "segmentedControl" => "UISegmentedControl",
        "datePicker" => "UIDatePicker",
        "pickerView" => "UIPickerView",
        "colorWell" => "UIColorWell",
        "pasteControl" => "UIPasteControl",
        "refreshControl" => "UIRefreshControl",
        "activityIndicatorView" => "UIActivityIndicatorView",
        "visualEffectView" => "UIVisualEffectView",
        other => match framework::class(other) {
            Some(class) => class,
            None => return Err(format!("<{other}> is not supported yet")),
        },
    })
}

/// The mask of a view that keeps its size and its distance to the top and the left.
const FIXED: u8 = 4 | 32;

/// A view's autoresizing mask. One that says nothing keeps its place from the top
/// left, which is what Interface Builder draws.
pub(super) fn autoresizing(element: &Element) -> u8 {
    match (element.name.as_str(), element.attribute("key")) {
        ("tabBar", Some("tabBar")) => return 2 | 8,
        ("navigationBar", Some("navigationBar")) => return 2,
        _ => {}
    }
    let Some(mask) = element.child("autoresizingMask") else {
        return FIXED;
    };
    // The bits of `UIView.AutoresizingMask`.
    let mask = [
        ("flexibleMinX", 1),
        ("widthSizable", 2),
        ("flexibleMaxX", 4),
        ("flexibleMinY", 8),
        ("heightSizable", 16),
        ("flexibleMaxY", 32),
    ]
    .into_iter()
    .filter(|(name, _)| mask.flag(name, false))
    .map(|(_, bit)| bit)
    .sum();
    match (element.name.as_str(), mask) {
        ("toolbar", 0) => 2 | 8,
        (_, mask) => mask,
    }
}

//! The nib of a view controller, and the ones of the controllers in it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::controller::stock_class;
use super::previewing::Previews;
use super::{
    Attributes, Context, Graph, OWNER, Scene, Wires, Written, at, bar_items, beside, class_ranks,
    controller, custom_class, declared_by, declared_connections, id_of, inlined, is_for_canvas,
    outlet, previewing, proxies, runtime_attributes, segue, settings, tab_bar, text_of, variation,
    view_tree,
};
use crate::formats::xml::Element;
use crate::ib::nib::{Nib, Value};

/// A controller's nib: the controller and the ones it holds, the loader proxies, and
/// the connections every scene needs.
pub(super) fn controller_nib<'a>(
    scene: &'a Scene<'a>,
    context: Context<'a>,
) -> Result<Nib, String> {
    let mut graph = Graph::new(context);
    graph.is_of_controllers = true;
    let mut added = Added::default();
    let controller = add_controller(&mut graph, scene, None, &mut added)?;

    // Each controller has a proxy of its own for the storyboard: this one the last, and
    // the ones it holds the ones before the others, from the last to the first.
    let held = added.controllers.len() - 1;
    let mut placeholders = vec![("UIStoryboardPlaceholder", None); held];
    placeholders.extend([
        ("IBFilesOwner", None),
        ("IBFirstResponder", scene.first_responder),
        ("UIStoryboardPlaceholder", None),
    ]);
    let mut top_level = proxies(&mut graph, &placeholders);
    let owner = top_level[held];
    let mut storyboards = top_level.clone();
    storyboards.drain(held..held + 2);
    for controller in &added.controllers {
        let id = controller.scene.first_responder;
        graph
            .ids
            .extend(id.map(|id| (id.to_string(), top_level[held + 1])));
    }

    graph.ids.insert(OWNER.to_string(), owner);
    let written = controller_connections(&mut graph, &added)?;
    let mut connections = written.collections;
    for position in added.storyboard_order() {
        if added.controllers[position].scene.controller.name == controller::PLACEHOLDER {
            continue;
        }
        // The proxies are in reverse.
        let storyboard = storyboards[held - position];
        let object = added.controllers[position].object;
        connections.push(outlet(&mut graph, "storyboard", object, storyboard));
    }
    connections.extend(written.outlets);
    connections.extend(written.actions);
    // The others are before and after the controller, by the names of the stock classes.
    let mut objects = std::mem::take(&mut added.beside);
    let class = controller::sorting_class(scene.controller);
    objects.push((&class, controller));
    objects.sort_by_key(|(class, _)| *class);
    // Those of most other frameworks are before the placeholders.
    let first = objects
        .iter()
        .take_while(|(class, _)| *class < "NS")
        .count();
    let objects: Vec<usize> = objects.into_iter().map(|(_, object)| object).collect();
    top_level.extend(&objects[first..]);
    top_level.splice(..0, objects[..first].iter().copied());
    graph.finish(&top_level, &connections)
}

/// The connections of controllers that are in their own nib: the ones of what their bars
/// show, of the segues they perform, and the controller the scene's view belongs to, set on
/// the file's owner. Also adds the accessibility settings of the views in their bars.
fn controller_connections(graph: &mut Graph, added: &Added) -> Result<Written, String> {
    let mut wires = Wires::default();
    for (position, AddedController { scene, .. }) in added.controllers.iter().enumerate() {
        let bars = bar_items::order(scene.controller);
        let shown = [scene.beside_sources(position == 0)?, bars].concat();
        settings(graph, &shown)?;
        let own_bars = bar_items::bars(scene.controller).collect();
        let own = scene.in_controller_nib();
        let order = [vec![scene.controller], own_bars, shown];
        let order = order.concat();
        let mut sources = order.clone();
        sources.retain(|view| own.contains(id_of(view).unwrap_or_default()));
        let previews = previewing::listed_of_controller(scene.element, &sources)?;
        wires.outlets.extend(previews);
        let declared = declared_by(order);
        let declared = declared.filter(|it| scene.is_in_controller_nib(&own, *it));
        wires.extend(Wires::of(declared)?);
        wires.outlets.extend(scene.anchors(&own, true));
    }
    let first = added.controllers.first().map(|first| first.scene.id);
    let owner = first.map(|first| ("sceneViewController", OWNER, first));
    wires.outlets.extend(owner);
    let mut ranks = BTreeMap::new();
    for AddedController { scene, .. } in &added.controllers {
        for part in scene.parts() {
            class_ranks(part, &mut ranks);
        }
    }
    // The templates of segues go by the names of their classes.
    let mut templates = Vec::new();
    for position in added.segue_order() {
        let performer = added.controllers[position].scene;
        let segues = performer.segues();
        let segues = segues
            .into_iter()
            .map(id_of)
            .collect::<Result<Vec<_>, _>>()?;
        let previews = Previews::of(performer);
        for template in previews.with(segues).into_iter().rev() {
            let class = &*graph.objects[graph.ids[template]].class;
            templates.push((class, template));
            let controller = ("viewController", template, performer.id);
            wires.outlets.push(controller);
        }
    }
    let classes: BTreeSet<&str> = templates.iter().map(|(class, _)| *class).collect();
    for (class, template) in templates {
        ranks.insert(template, classes.range(..class).count());
    }
    wires.sort(&ranks);
    let outlets = std::mem::take(&mut wires.outlets);
    wires.outlets = added.outlet_order(outlets);
    wires.write(graph)
}

/// The controllers of one nib, each before the ones it holds.
#[derive(Default)]
pub(super) struct Added<'a> {
    controllers: Vec<AddedController<'a>>,
    /// The class of each object beside a controller, and the object, those of one scene from the
    /// last to the first.
    beside: Vec<(&'static str, usize)>,
    /// What a controller whose view refers to nothing in the nib has for that.
    no_externals: Option<usize>,
}

struct AddedController<'a> {
    scene: &'a Scene<'a>,
    object: usize,
    /// The name that decides its place.
    class: String,
    /// The positions of the ones it holds.
    held: Vec<usize>,
    /// How many controllers it is in.
    depth: usize,
    /// What the bars of the ones it is in show for it.
    navigation_item: Option<usize>,
    tab_bar_item: Option<usize>,
}

/// The orders `ibtool` lists the connections of the controllers in, as positions.
///
/// With controllers three deep, its order of the `storyboard` connections of those that
/// hold others changes from run to run. This has one of the orders it can give. The place of
/// one that a split view controller has for a small screen can be another one too.
impl Added<'_> {
    /// The outlets of the controllers are before all others, by name, but those of a controller
    /// wait for the ones of the controllers around it. When the two contradict each other, `ibtool`
    /// does not always give the same order. `outlets` are in the order of their names.
    fn outlet_order<'a>(
        &self,
        outlets: Vec<(&'a str, &'a str, &'a str)>,
    ) -> Vec<(&'a str, &'a str, &'a str)> {
        let controllers = self.controllers.iter().map(|added| added.scene.id);
        let positions: BTreeMap<&str, usize> = controllers.zip(0..).collect();
        let mut own = vec![VecDeque::new(); positions.len()];
        let mut others = Vec::new();
        for outlet in outlets {
            match positions.get(outlet.1) {
                Some(position) => own[*position].push_back(outlet),
                None => others.push(outlet),
            }
        }
        let mut order = Vec::new();
        let mut next = BTreeSet::new();
        let mut reached = vec![0];
        loop {
            while let Some(position) = reached.pop() {
                if let Some((name, ..)) = own[position].front() {
                    next.insert((*name, position));
                } else {
                    reached.extend(&self.controllers[position].held);
                }
            }
            let Some((_, position)) = next.pop_first() else {
                break;
            };
            order.extend(own[position].pop_front());
            reached.push(position);
        }
        order.extend(others);
        order
    }

    fn storyboard_order(&self) -> Vec<usize> {
        fn below(added: &Added, position: usize, order: &mut Vec<usize>) {
            let held = &added.controllers[position].held;
            order.extend(held);
            for position in held.iter().rev() {
                below(added, *position, order);
            }
        }
        let mut order = vec![0];
        for position in &self.controllers[0].held {
            order.push(*position);
            below(self, *position, &mut order);
        }
        order.sort_by_key(|position| {
            let controller = &self.controllers[*position];
            let holds_others = controller.class != "UIViewController";
            let group = holds_others.then_some((controller.depth, &controller.class));
            (!holds_others, group)
        });
        order
    }

    fn segue_order(&self) -> Vec<usize> {
        fn below(added: &Added, position: usize, order: &mut Vec<usize>) {
            order.push(position);
            for position in added.controllers[position].held.iter().rev() {
                below(added, *position, order);
            }
        }
        let mut order = vec![0];
        for position in &self.controllers[0].held {
            below(self, *position, &mut order);
        }
        order.sort_by_key(|position| &self.controllers[*position].class);
        order
    }
}

/// The controller that holds another one.
#[derive(Clone, Copy)]
pub(super) struct Parent {
    controller: usize,
    depth: usize,
    /// Whether the program sees the other one as its child.
    is_listed: bool,
    navigation_bar: Option<usize>,
    tab_bar: Option<usize>,
}

/// Add a scene's controller, and the ones it holds.
pub(super) fn add_controller<'a>(
    graph: &mut Graph<'a>,
    scene: &'a Scene<'a>,
    parent: Option<Parent>,
    added: &mut Added<'a>,
) -> Result<usize, String> {
    let element = scene.controller;
    refuse_controller_contents(element)?;
    let is_placeholder = element.name == controller::PLACEHOLDER;
    if graph.ids.contains_key(scene.id) {
        return Err(format!("the controller {} is held twice", scene.id));
    }

    // The loader makes a stock controller directly. A swapper is what gives it
    // another class, or an identity that something outside the storyboard uses, or
    // lets the program make it.
    let custom_class = custom_class(element, graph.context.module);
    let made_by_program = graph.context.scenes.iter().any(|other| {
        let relationships = declared_connections(other.controller);
        let mut all = other.segues().into_iter().chain(relationships);
        all.any(|segue| {
            segue.attribute("destination") == Some(scene.id)
                && segue.attribute("destinationCreationSelector").is_some()
        })
    });
    let has_identity = scene.is_entry_point() || made_by_program;
    let is_swapped = custom_class.is_some() || (has_identity && !is_placeholder);
    let stock_class = match is_placeholder {
        true => "UIStoryboardViewControllerPlaceholder".to_string(),
        false => stock_class(element),
    };
    let controller = graph.reserve(match is_swapped {
        true => "UIClassSwapper",
        false => &stock_class,
    });
    graph.ids.insert(scene.id.to_string(), controller);
    runtime_attributes(graph, element, controller)?;

    let is_navigation = scene.is_navigation_controller();
    let mut reserve = |name, has: bool| {
        let bar = has.then(|| bar_items::reserve(graph, element, name));
        bar.flatten()
    };
    let has_bar = is_navigation || element.name == "imagePickerController";
    let navigation_bar = reserve("navigationBar", has_bar);
    if is_navigation && navigation_bar.is_none() {
        return Err("a navigation controller has no navigation bar".to_string());
    }
    let toolbar = reserve("toolbar", has_bar);
    let tab_bar = reserve("tabBar", element.name == "tabBarController");
    let toolbar_items = bar_items::buttons(graph, element, "toolbarItems")?;
    let bar_above = parent.and_then(|parent| parent.navigation_bar);
    let navigation_item = navigation_item(graph, element, bar_above)?;
    let is_tab = parent.is_some_and(|parent| parent.tab_bar.is_some());
    let tab_bar_item = tab_bar::item(graph, element, is_tab)?;
    let templates = segue::templates(graph, &scene.segues())?;
    let (previews, lists_of_previews) = Previews::of(scene).add(graph)?;
    let own_view = scene.view().filter(|_| graph.context.is_xib());
    let view = own_view
        .map(|view| view_of_xib(graph, scene, view))
        .transpose()?;
    let mut beside = Vec::new();
    for element in &scene.beside {
        let (class, objects) = beside::add(graph, element)?;
        beside.extend(objects.into_iter().map(|object| (class, object)));
    }
    added.beside.extend(beside.iter().rev());
    let position = added.controllers.len();
    added.controllers.push(AddedController {
        scene,
        object: controller,
        class: controller::sorting_class(element),
        held: Vec::new(),
        depth: parent.map_or(0, |parent| parent.depth + 1),
        navigation_item,
        tab_bar_item,
    });

    let declared = |name, item: Option<usize>| item.filter(|_| element.child(name).is_some());
    // These go by the names of the properties. The columns of a split view controller come
    // before what the controller shows, and its supplementary one is in between.
    let mut contents: Vec<usize> = navigation_bar.into_iter().collect();
    contents.extend(declared("navigationItem", navigation_item));
    let supplementary = contents.len();
    contents.extend(tab_bar);
    contents.extend(declared("tabBarItem", tab_bar_item));
    contents.extend(toolbar);
    contents.extend(view);
    contents.extend(previews);
    contents.extend(&templates);
    contents.extend(&toolbar_items);
    let views = bar_items::views_of_controller(element);
    let views = views.into_iter().map(|view| Ok(graph.ids[id_of(view)?]));
    let views = views.collect::<Result<Vec<_>, String>>()?;
    let mut attributes = Vec::new();
    attributes.extend(view.map(|view| ("UIView", at(view))));
    if let Some(title) = text_of(element, "title")? {
        attributes.push(("UITitle", at(graph.text(element, "title", &title)?)));
    }
    attributes.extend(tab_bar_item.map(|item| ("UITabBarItem", at(item))));
    attributes.extend(navigation_item.map(|item| ("UINavigationItem", at(item))));
    let is_apart = !graph.context.is_xib();
    let upstream = is_apart
        .then(|| scene.upstream())
        .transpose()?
        .unwrap_or_default();
    let other_nib = element.attribute("nibName");
    let has_own_nib = is_apart && scene.view().is_some();
    if let Some(name) = other_nib.filter(|_| !has_own_nib) {
        attributes.push(("UINibName", at(graph.string(name))));
    }
    if let Some(name) = scene.view_nib_name()?.filter(|_| is_apart) {
        let external = graph.upstream(&upstream)?;
        // An empty one is shared with the other controllers, but with no other object.
        let table = match (external.is_empty(), added.no_externals) {
            (true, Some(table)) => table,
            _ => graph.push("NSDictionary", inlined(&external), false),
        };
        if external.is_empty() {
            added.no_externals = Some(table);
        }
        attributes.push(("UIExternalObjectsTableForViewLoading", at(table)));
        attributes.push(("UINibName", at(graph.string(&name))));
    } else if !upstream.is_empty() {
        return Err(format!(
            "the connections of {} are not supported yet, because it has no view",
            scene.id
        ));
    }
    if is_placeholder {
        attributes = vec![("UIStoryboardIdentifier", at(graph.string(&scene.name)))];
    } else {
        controller::identifiers(graph, element, &mut attributes);
    }
    let listed_by = parent.filter(|parent| parent.is_listed);
    attributes.extend(listed_by.map(|parent| ("UIParentViewController", at(parent.controller))));

    let mut inside = Vec::new();
    for held in scene.held(graph.context)? {
        let parent = Parent {
            controller,
            depth: added.controllers[position].depth,
            is_listed: held.relationship != controller::COMPACT,
            navigation_bar,
            tab_bar,
        };
        let next = added.controllers.len();
        added.controllers[position].held.push(next);
        let object = add_controller(graph, held.scene, Some(parent), added)?;
        inside.push((held, object));
    }
    // These are in the order of the document, and the children are not.
    let makers = inside.iter().filter_map(|(held, _)| held.maker);
    let makers: Vec<usize> = makers.map(|maker| graph.string(maker)).collect();
    let column = |name| {
        let found = inside.iter().find(|(held, _)| held.relationship == name);
        found.map(|(_, object)| *object)
    };
    let compact = column(controller::COMPACT);
    let has_columns = element.name == "splitViewController";
    let mut views = views;
    views.extend(view);
    views.extend(beside.iter().map(|(_, object)| *object));
    views.extend(inside.iter().map(|(_, object)| *object));
    if has_columns {
        contents.splice(
            supplementary..supplementary,
            column("supplementaryViewController"),
        );
        let first = [
            compact,
            column("detailViewController"),
            column("masterViewController"),
        ];
        contents.splice(0..0, first.into_iter().flatten());
    } else {
        contents.extend(inside.iter().map(|(_, object)| *object));
    }
    graph.contents.insert(controller, contents);
    inside.retain(|(held, _)| held.relationship != controller::COMPACT);
    inside.sort_by_key(|(held, _)| controller::column(held.relationship));
    let held: Vec<usize> = inside.iter().map(|(_, object)| *object).collect();
    let views = variation::Held::with_views(views, variation::Kind::Plain);
    graph.held.insert(controller, views);
    if !element.flag("autoresizesArchivedViewToFullSize", true) && !is_placeholder {
        attributes.push(("UIAutoresizesArchivedViewToFullSize", Value::Flag));
    }
    if !toolbar_items.is_empty() && !is_placeholder {
        let items = graph.collection("NSArray", &toolbar_items);
        attributes.push(("UIToolbarItems", at(items)));
    }
    if !makers.is_empty() {
        let makers = graph.collection("NSArray", &makers);
        attributes.push(("UIChildViewControllerSelectors", at(makers)));
    }
    if !held.is_empty() {
        let children = graph.collection("NSMutableArray", &held);
        attributes.push(("UIChildViewControllers", at(children)));
    }
    if !templates.is_empty() {
        let templates = graph.collection("NSArray", &templates);
        attributes.push(("UIStoryboardSegueTemplates", at(templates)));
    }
    attributes.extend(lists_of_previews);
    if !beside.is_empty() {
        let beside: Vec<usize> = beside.iter().map(|(_, object)| *object).collect();
        let beside = graph.collection("NSArray", &beside);
        let key = "UITopLevelObjectsToKeepAliveFromStoryboard";
        attributes.push((key, at(beside)));
    }
    if !is_placeholder {
        controller::presentation(graph, element, &mut attributes)?;
    }
    if !element.flag("clearsSelectionOnViewWillAppear", true) {
        attributes.push(("UIClearsSelectionOnViewWillAppear", Value::Flag));
    }
    // What a bar shows for the controllers that this one holds.
    let shown = |item: fn(&AddedController) -> Option<usize>| bar_items::Shows {
        items: added.controllers[position]
            .held
            .iter()
            .filter_map(|held| item(&added.controllers[*held]))
            .collect(),
        controller: Some(controller),
    };
    controller::attributes(graph, element, &mut attributes)?;
    if has_columns {
        let has_supplementary = inside
            .iter()
            .any(|(held, _)| held.relationship == "supplementaryViewController");
        controller::split_view(element, has_supplementary, compact, &mut attributes)?;
    }
    if let Some(bar) = navigation_bar {
        if is_navigation && !held.is_empty() {
            let controllers = graph.collection("NSMutableArray", &held);
            attributes.push(("UIViewControllers", at(controllers)));
        }
        attributes.push(("UINavigationBar", at(bar)));
        let shows = shown(|held| held.navigation_item);
        bar_items::fill_bar(graph, element, "navigationBar", bar, shows)?;
        if let Some(bar) = toolbar {
            let shows = bar_items::Shows::default();
            bar_items::fill_bar(graph, element, "toolbar", bar, shows)?;
            attributes.push(("UIToolbar", at(bar)));
        }
        for (key, is_set) in [
            (
                "UINavigationBarHidden",
                element.flag("navigationBarHidden", false),
            ),
            ("UIToolbarShown", !element.flag("toolbarHidden", true)),
            (
                "UINavigationControllerCondensesBarsWhenKeyboardAppears",
                element.flag("hidesBarsWhenKeyboardAppears", false),
            ),
            (
                "UINavigationControllerCondensesBarsOnSwipe",
                element.flag("hidesBarsOnSwipe", false),
            ),
            (
                "UINavigationControllerHidesBarsWhenVerticallyCompact",
                element.flag("hidesBarsWhenVerticallyCompact", false),
            ),
            (
                "UINavigationControllerHidesBarsOnTap",
                element.flag("hidesBarsOnSwipe", false),
            ),
        ] {
            attributes.extend(is_set.then_some((key, Value::Empty)));
        }
        if element.flag("allowsImageEditing", false) {
            attributes.push(("UIAllowsImageEditing", Value::Empty));
        }
    }
    if element.name == "tabBarController" {
        if let Some(bar) = tab_bar {
            let shows = shown(|held| held.tab_bar_item);
            bar_items::fill_bar(graph, element, "tabBar", bar, shows)?;
            attributes.push(("UITabBar", at(bar)));
        }
        for key in ["UICustomizableViewControllers", "UIViewControllers"] {
            let controllers = graph.collection("NSMutableArray", &held);
            attributes.push((key, at(controllers)));
        }
    }
    if is_swapped {
        let class = custom_class.as_ref().unwrap_or(&stock_class);
        attributes.push(("UIClassName", at(graph.string(class))));
        attributes.push(("UIOriginalClassName", at(graph.string(&stock_class))));
    }
    graph.fill(controller, attributes);
    Ok(controller)
}

/// The view of a controller at the top of a xib.
fn view_of_xib(graph: &mut Graph, scene: &Scene, view: &Element) -> Result<usize, String> {
    match view_tree(graph, view, Some(scene))?[..] {
        [view] => Ok(view),
        _ => Err(format!("{} has more than one object", id_of(view)?)),
    }
}

/// Refuse what a controller's element holds and this does not compile. What only
/// the canvas uses is left out: a simulated bar, or a size to draw at.
fn refuse_controller_contents(controller: &Element) -> Result<(), String> {
    const KNOWN: [&str; 12] = [
        "extendedEdge",
        "layoutGuides",
        "userDefinedRuntimeAttributes",
        "navigationItem",
        "navigationBar",
        "tabBar",
        "tabBarItem",
        "toolbar",
        "toolbarItems",
        "connections",
        "nil",
        "size",
    ];
    let is_compiled = |child: &Element| {
        KNOWN.contains(&child.name.as_str())
            || ["title", "view", "contentSizeForViewInPopover"]
                .contains(&child.attribute("key").unwrap_or_default())
            || is_for_canvas(child)
    };
    let refused = controller.children.iter().find(|child| !is_compiled(child));
    match refused {
        Some(refused) => Err(format!("<{}> is not supported yet", refused.name)),
        None => Ok(()),
    }
}

/// What a navigation bar shows for a controller, if its element says or if it is
/// in one already.
fn navigation_item(
    graph: &mut Graph,
    controller: &Element,
    bar: Option<usize>,
) -> Result<Option<usize>, String> {
    let Some(element) = controller.child("navigationItem") else {
        let Some(bar) = bar else {
            return Ok(None);
        };
        let mut attributes = navigation_title(graph, controller)?;
        attributes.extend([
            ("UILargeTitleDisplayMode", Value::Small(0)),
            ("UINavigationBar", at(bar)),
        ]);
        return Ok(Some(graph.add("UINavigationItem", attributes)));
    };
    bar_items::navigation_item(graph, element, bar).map(Some)
}

/// The title in a navigation bar: the one of the item, or of a controller without one.
pub(super) fn navigation_title(graph: &mut Graph, element: &Element) -> Result<Attributes, String> {
    let title = text_of(element, "title")?.unwrap_or_default();
    if title.is_empty() {
        return Ok(Vec::new());
    }
    // `ibtool` takes the spaces off, and puts a title of only spaces in quotes.
    let is_space = |letter: char| letter.is_whitespace() || letter == '\u{200b}';
    // Then it is no longer a text for translation.
    let title = match title.trim_matches(is_space) {
        "" => graph.string(&format!("“{title}”")),
        shown if shown != title => graph.string(shown),
        _ => graph.text(element, "title", &title)?,
    };
    let no_attributes = graph.collection("NSDictionary", &[]);
    let styled = graph.add(
        "NSAttributedString",
        vec![("NSString", at(title)), ("NSAttributes", at(no_attributes))],
    );
    Ok(vec![
        ("UITitle", at(title)),
        ("UIAttributedTitle", at(styled)),
    ])
}

//! The outlets, actions and segues of a document, and the objects that a nib has for them.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Graph, OUTSIDE, Scene, at, bar_items, boolean, class_ranks, controller, from_the_last, gesture,
    id_of, left_out, menu, number, outlet, previewing, prototypes, segue, table,
};
use crate::formats::xml::Element;

/// The connections that start at an element.
pub(super) fn declared_connections(element: &Element) -> impl Iterator<Item = &Element> {
    element
        .children_named("connections")
        .flat_map(|connections| &connections.children)
}

/// Every connection an element and what it holds declare, each with the element
/// that declares it. The bars of a table and a background view come first, and what is in the
/// bars after the view.
pub(super) fn connections_in(element: &Element) -> Vec<(&Element, &Element)> {
    let mut found: Vec<(&Element, &Element)> = declared_connections(element)
        .map(|connection| (element, connection))
        .collect();
    // A command of a menu has its action itself.
    let children = element.children.iter();
    let mut children: Vec<&Element> = children.filter(|child| child.name != "menu").collect();
    children.sort_by_key(|child| bar_items::segue_rank(child));
    for child in children {
        found.extend(connections_in(child));
    }
    found
}

/// What stands for the file's owner of a scene, which has no identifier in the document.
pub(super) const OWNER: &str = "IBFilesOwner";

/// One object in an outlet collection.
pub(super) struct Collected<'a> {
    pub(super) source: &'a str,
    pub(super) property: &'a str,
    pub(super) destination: &'a str,
    pub(super) class: &'a str,
    pub(super) appends: bool,
}

/// What a nib connects, each end by its identifier in the document.
#[derive(Default)]
pub(super) struct Wires<'a> {
    pub(super) collected: Vec<Collected<'a>>,
    /// The property, the source and the destination of each.
    pub(super) outlets: Vec<(&'a str, &'a str, &'a str)>,
    /// The event, the selector, the source and the destination of each.
    pub(super) actions: Vec<(i64, &'a str, &'a str, &'a str)>,
}

/// The connections of a nib as objects in it, in the order `ibtool` lists them.
pub(super) struct Written {
    pub(super) collections: Vec<usize>,
    pub(super) outlets: Vec<usize>,
    pub(super) actions: Vec<usize>,
}

/// The connections that each of these elements declares, with the element.
pub(super) fn declared_by(sources: Vec<&Element>) -> impl Iterator<Item = (&Element, &Element)> {
    sources
        .into_iter()
        .flat_map(|source| declared_connections(source).map(move |connection| (source, connection)))
}

impl<'a> Wires<'a> {
    pub(super) fn of(
        declared: impl Iterator<Item = (&'a Element, &'a Element)>,
    ) -> Result<Wires<'a>, String> {
        let mut wires = Wires::default();
        for (source, connection) in declared {
            // The outlets of previews have an order of their own.
            if [previewing::STORAGE, previewing::REGISTRANT].contains(&connection.name.as_str()) {
                continue;
            }
            // The controller performs its own segues.
            if connection.name != "segue" {
                wires.add(source, connection)?;
            } else if !controller::is_controller(source) {
                wires.add_segue(source, connection)?;
            }
        }
        Ok(wires)
    }

    /// Add the segue that a view triggers: a connection to its template.
    fn add_segue(&mut self, source: &'a Element, segue: &'a Element) -> Result<(), String> {
        let (from, template) = (id_of(source)?, id_of(segue)?);
        match source.name.as_str() {
            "containerView" => self.outlets.push(("containerView", template, from)),
            "tableViewCell" | "collectionViewCell" => {
                let property = table::segue_property(segue)?;
                let mut outlets = self.outlets.iter();
                if outlets.any(|(name, source, _)| (*name, *source) == (property, from)) {
                    return Err("a second <segue> from one cell is not supported".to_string());
                }
                self.outlets.push((property, from, template));
            }
            _ => {
                let mut actions = self.actions.iter();
                if actions
                    .any(|(_, selector, source, _)| (*selector, *source) == ("perform:", from))
                {
                    return Err("a second <segue> from one control is not supported".to_string());
                }
                self.actions
                    .push((segue::trigger(source)?, "perform:", from, template));
            }
        }
        Ok(())
    }

    fn add(&mut self, source: &'a Element, connection: &'a Element) -> Result<(), String> {
        let kind = connection.name.as_str();
        let from = id_of(source)?;
        let required = |name: &str| {
            connection
                .attribute(name)
                .ok_or_else(|| format!("an <{kind}> of {from} has no {name}"))
        };
        match kind {
            "outlet" => {
                let to = required("destination")?;
                self.outlets.push((required("property")?, from, to));
            }
            "outletCollection" => {
                let property = required("property")?;
                let to = required("destination")?;
                let is_of_a_view = property == "gestureRecognizers"
                    && !controller::is_controller(source)
                    && !gesture::is_recognizer(source);
                self.collected.push(Collected {
                    source: from,
                    property,
                    destination: to,
                    class: connection.attribute("collectionClass").unwrap_or("NSArray"),
                    appends: is_of_a_view || connection.attribute("appends") == Some("YES"),
                });
            }
            "action" => {
                let event = match source.name.as_str() {
                    "barButtonItem" => 0,
                    _ if gesture::is_recognizer(source) => 0,
                    _ => control_event(required("eventType")?)?,
                };
                let to = required("destination")?;
                self.actions.push((event, required("selector")?, from, to));
            }
            _ => return Err(format!("<{kind}> is not supported yet")),
        }
        Ok(())
    }

    pub(super) fn extend(&mut self, other: Wires<'a>) {
        self.collected.extend(other.collected);
        self.outlets.extend(other.outlets);
        self.actions.extend(other.actions);
    }

    /// Bring them in the order `ibtool` lists them: collections, then outlets, each by name,
    /// then the actions by event and name. Those that are the same go by the class of the
    /// source and then of the destination. The collections of one object stay in the order of
    /// the document.
    pub(super) fn sort(&mut self, ranks: &BTreeMap<&str, usize>) {
        self.sort_from(&[], ranks);
    }

    /// The same, but the outlets of the controllers `first` are before all others, and their other
    /// connections before those that have the same name.
    fn sort_from(&mut self, first: &[&str], ranks: &BTreeMap<&str, usize>) {
        let rank = |id: &str| ranks.get(id).copied().unwrap_or(OUTSIDE);
        let source = |id: &str| (!first.contains(&id), rank(id));
        self.merge_collected(source, rank);
        self.outlets.sort_by_key(|(property, from, to)| {
            (!first.contains(from), *property, rank(from), rank(to))
        });
        self.actions
            .sort_by_key(|(event, selector, from, to)| (*event, *selector, source(from), rank(to)));
    }

    /// Merge the collections of all objects by name, but keep what is in those of one object in the
    /// order of the document. When the two contradict each other, `ibtool` does not always give the
    /// same order.
    fn merge_collected(
        &mut self,
        source_rank: impl Fn(&str) -> (bool, usize),
        rank: impl Fn(&str) -> usize,
    ) {
        // Each waits for those of the same object before it, so it goes by the last of their names.
        let mut last: BTreeMap<&str, (&str, usize)> = BTreeMap::new();
        let mut sources = BTreeMap::new();
        let collected = std::mem::take(&mut self.collected).into_iter();
        let mut keyed: Vec<_> = collected
            .map(|it| {
                let own = (it.property, rank(it.destination));
                let name = last.entry(it.source).or_insert(own);
                if it.property > name.0 {
                    *name = own;
                }
                let next = sources.len();
                let position = *sources.entry(it.source).or_insert(next);
                ((name.0, source_rank(it.source), name.1, position), it)
            })
            .collect();
        keyed.sort_by_key(|(key, _)| *key);
        self.collected = keyed.into_iter().map(|(_, it)| it).collect();
    }

    /// Bring them in the order in which a scene numbers what the nib of its view refers to.
    /// With a view that has recognizers of several classes, the order of `ibtool` follows from
    /// the identifiers of the connections too. It only decides how the nib numbers them.
    pub(super) fn sorted_from(mut self, first: &str, elements: &[&Element]) -> Wires<'a> {
        let mut ranks = BTreeMap::new();
        for element in elements {
            class_ranks(element, &mut ranks);
        }
        self.sort_from(&[first], &ranks);
        self
    }

    /// Bring them in that order for a nib that has what is in `elements`, but only refers to
    /// what is `outside`. In a xib, the elements hold controllers.
    fn sorted(mut self, elements: &[&Element], outside: &BTreeSet<&str>) -> Wires<'a> {
        let mut ranks = BTreeMap::new();
        let held = elements.iter().filter(|element| element.name == "objects");
        let held = held.flat_map(|objects| &objects.children);
        let controllers = held.filter(|object| controller::is_controller(object));
        let controllers: Vec<&str> = controllers.filter_map(|it| it.attribute("id")).collect();
        for element in elements {
            class_ranks(element, &mut ranks);
        }
        ranks.retain(|id, _| !outside.contains(id));
        self.sort_from(&controllers, &ranks);
        self
    }

    /// The source and the destination of each one.
    pub(super) fn ends(&self) -> Vec<&'a str> {
        let collected = self.collected.iter();
        let collected = collected.flat_map(|it| [it.source, it.destination]);
        let outlets = self.outlets.iter().flat_map(|(_, from, to)| [*from, *to]);
        let actions = self
            .actions
            .iter()
            .flat_map(|(_, _, from, to)| [*from, *to]);
        collected.chain(outlets).chain(actions).collect()
    }

    /// Make the objects for them.
    pub(super) fn write(self, graph: &mut Graph) -> Result<Written, String> {
        let ends = |graph: &Graph, from: &str, to: &str| -> Result<_, String> {
            let object = |id: &str| {
                graph.ids.get(id).copied().ok_or_else(|| {
                    format!("{from} is connected to {to}, and this cannot find {id}")
                })
            };
            let (source, destination) = (object(from)?, object(to)?);
            if graph.objects[destination].class == "_UILayoutGuide" {
                return Err(format!(
                    "a connection of {from} goes to a layout guide of a controller"
                ));
            }
            Ok((source, destination))
        };
        let mut written = Written {
            collections: Vec::new(),
            outlets: Vec::new(),
            actions: Vec::new(),
        };
        // A collection has the place of the first object in it.
        let mut positions = BTreeMap::new();
        let mut collections: Vec<(&Collected, Vec<&str>)> = Vec::new();
        for it in &self.collected {
            let next = collections.len();
            let position = *positions.entry((it.source, it.property)).or_insert(next);
            if position == next {
                collections.push((it, Vec::new()));
            }
            collections[position].1.push(it.destination);
        }
        for (collection, destinations) in collections {
            let from = collection.source;
            let mut destinations = destinations
                .into_iter()
                .map(|to| Ok(ends(graph, from, to)?.1))
                .collect::<Result<Vec<_>, String>>()?;
            // What is outside the nib is the last, in the order the nib refers to it.
            destinations.sort_by_key(|object| {
                let is_outside = graph.objects[*object].class == "UIProxyObject";
                is_outside.then_some(*object)
            });
            let source = graph.ids[from];
            let name = graph.string(collection.property);
            let destinations = graph.collection("NSMutableArray", &destinations);
            let class = graph.string(collection.class);
            written.collections.push(graph.add(
                "UIRuntimeOutletCollectionConnection",
                vec![
                    ("UILabel", at(name)),
                    ("UISource", at(source)),
                    ("UIDestination", at(destinations)),
                    ("runtimeCollectionClassName", at(class)),
                    (
                        "addsContentToExistingCollection",
                        boolean(collection.appends),
                    ),
                ],
            ));
        }
        for (property, from, to) in self.outlets {
            let (source, destination) = ends(graph, from, to)?;
            let outlet = outlet(graph, property, source, destination);
            written.outlets.push(outlet);
        }
        for (event, selector, from, to) in self.actions {
            let (source, destination) = ends(graph, from, to)?;
            let selector = graph.string(selector);
            let mut attributes = vec![
                ("UILabel", at(selector)),
                ("UISource", at(source)),
                ("UIDestination", at(destination)),
            ];
            // The action of a command, a button in a bar or a recognizer has none.
            if event != 0 {
                attributes.push(("UIEventMask", number(event)));
            }
            let action = graph.add("UIRuntimeEventConnection", attributes);
            written.actions.push(action);
        }
        Ok(written)
    }
}

/// Refuse the connections of anything that cannot have them here.
pub(super) fn refuse_other_sources(element: &Element) -> Result<(), String> {
    let mut known = from_the_last(element);
    for controller in std::iter::once(element).chain(&element.children) {
        if controller::is_controller(controller) {
            known.extend(bar_items::order(controller));
        }
    }
    // The nib of the controller has the connections of its bars, and the nib of a cell that a
    // program asks for has the cell's own.
    let views = known.iter();
    let apart = views.flat_map(|view| prototypes(view).chain(left_out(view)));
    let apart: Vec<&Element> = apart
        .flat_map(connections_in)
        .map(|(source, _)| source)
        .collect();
    known.extend(apart);
    known.extend(bar_items::bars(element));
    // `segue::template` has checked the ones of segues.
    let missed = connections_in(element).into_iter().find(|(source, _)| {
        source.name != "segue" && !known.iter().any(|known| std::ptr::eq(*known, *source))
    });
    match missed {
        Some((source, _)) => Err(format!(
            "the connections of a <{}> are not supported yet",
            source.name
        )),
        None => Ok(()),
    }
}

/// The connections declared inside an element, without the ones that are in the nib of the
/// controller of `scene`. That is for the nib of its view, which the controller loads.
/// `sources` are what can have some, in the order that counts for those that are otherwise
/// equal.
pub(super) fn connections<'a>(
    graph: &mut Graph,
    element: &Element,
    mut sources: Vec<&'a Element>,
    scene: Option<&Scene<'a>>,
) -> Result<Vec<usize>, String> {
    refuse_other_sources(element)?;
    let mut parts = vec![element];
    if let Some(scene) = scene {
        parts = scene.parts();
        sources.extend(scene.beside_sources(true)?);
        // What is outside the nib has the order in which the nib refers to it.
        let upstream = scene.upstream()?;
        sources.sort_by_key(|source| {
            let mut outside = upstream.iter();
            let position = outside.position(|id| source.attribute("id") == Some(id));
            position.unwrap_or(usize::MAX)
        });
    }
    let mut wires = Wires::default();
    if let Some(view) = scene.and_then(Scene::view) {
        wires.outlets.push(("view", OWNER, id_of(view)?));
    }
    if graph.context.is_xib() {
        for (command, action) in sources.iter().flat_map(|source| menu::sent(source)) {
            let selector = action.attribute("selector").unwrap_or_default();
            let destination = action.attribute("destination").unwrap_or_default();
            let action = (0, selector, id_of(command)?, destination);
            wires.actions.push(action);
        }
    }
    let own = scene.map(Scene::in_controller_nib).unwrap_or_default();
    let root = scene.map_or(element, |scene| scene.element);
    let mut views = sources.clone();
    views.retain(|view| !own.contains(id_of(view).unwrap_or_default()));
    let is_cell = element.name != "objects" && scene.is_none();
    wires
        .outlets
        .extend(previewing::listed(root, &views, is_cell)?);
    let declared = declared_by(sources)
        .filter(|declared| !scene.is_some_and(|scene| scene.is_in_controller_nib(&own, *declared)));
    wires.extend(Wires::of(declared)?);
    wires.outlets.extend(
        scene
            .into_iter()
            .flat_map(|scene| scene.anchors(&own, false)),
    );
    let written = wires.sorted(&parts, &own).write(graph)?;
    Ok([written.collections, written.outlets, written.actions].concat())
}

/// The `UIControl.Event` bit an action's event has.
pub(super) fn control_event(name: &str) -> Result<i64, String> {
    let bit = match name {
        "touchDown" => 0,
        "touchDownRepeat" => 1,
        "touchDragInside" => 2,
        "touchDragOutside" => 3,
        "touchDragEnter" => 4,
        "touchDragExit" => 5,
        "touchUpInside" => 6,
        "touchUpOutside" => 7,
        "touchCancel" => 8,
        "valueChanged" => 12,
        "primaryActionTriggered" => 13,
        "editingDidBegin" => 16,
        "editingChanged" => 17,
        "editingDidEnd" => 18,
        "editingDidEndOnExit" => 19,
        other => return Err(format!("the control event '{other}' is not supported yet")),
    };
    Ok(1 << bit)
}

//! Compiling a `.storyboard` into a `.storyboardc`.
//!
//! A storyboard is XML; a compiled one is an `Info.plist` naming its entry point
//! and one nib per scene. A xib is XML too, and compiles to one nib. `xcp::ib::nib`
//! writes the nibs — this builds the object graphs they hold, mirroring what
//! `ibtool` produces for the same file (see `docs/STORYBOARDS.md` for the
//! encoding each attribute uses).
//!
//! The subset is what a simple screen needs: a view controller with a view, and
//! views inside it — labels, buttons, text fields, image views — laid out with
//! frames or Auto Layout constraints, the outlets and actions that connect them,
//! and the segues between scenes, inside a navigation controller or not. Anything
//! else is refused rather than compiled wrong.

use std::collections::{BTreeMap, BTreeSet};

use crate::formats::xml::{Element, escape};
use crate::ib::nib::{Attribute, ClassEntry, Nib, Object, Value};

/// One compiled file: a name inside the `.storyboardc` and its bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// What a compiled storyboard holds.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledStoryboard {
    pub files: Vec<CompiledFile>,
}

/// What every nib of a document depends on.
#[derive(Debug, Clone, Copy)]
struct Context<'a> {
    /// The document's `<resources>`, which say what a system colour looks like.
    resources: Option<&'a Element>,
    /// The Swift module being built, which a class of the target belongs to.
    module: Option<&'a str>,
    /// The scenes a segue can lead to.
    scenes: &'a [Scene<'a>],
}

impl<'a> Context<'a> {
    /// The scene a segue leads to.
    fn destination(&self, segue: &Element) -> Result<&'a Scene<'a>, String> {
        let id = segue.attribute("destination").unwrap_or_default();
        self.scenes
            .iter()
            .find(|scene| scene.id == id)
            .ok_or_else(|| format!("a segue leads to {id}, which is not a scene"))
    }
}

/// Compile a document: a storyboard has scenes, a xib has its objects at the top.
///
/// `module` is the Swift module of the target the document belongs to. A custom
/// class that inherits its module from the target is looked up there; without one,
/// it is looked up in the module the document names.
pub fn compile(
    document: &Element,
    name: &str,
    module: Option<&str>,
) -> Result<CompiledStoryboard, String> {
    let context = Context {
        resources: document.child("resources"),
        module,
        scenes: &[],
    };
    if document.child("scenes").is_none() {
        let nib = compile_xib(document, context)?;
        return Ok(CompiledStoryboard {
            files: vec![CompiledFile {
                name: format!("{name}.nib"),
                bytes: nib.write(),
            }],
        });
    }
    compile_storyboard(document, context)
}

/// Compile a xib into one nib.
///
/// A xib is a view and the placeholders that load it. Its nib holds no layout guide
/// that no constraint uses: the loader takes the first view in the
/// top-level list as the owner's view, which is what `initWithNibName:` expects.
fn compile_xib(document: &Element, context: Context) -> Result<Nib, String> {
    let objects = document.child("objects").ok_or("a xib has no <objects>")?;

    // The placeholders name what the loader passes in; `IBFilesOwner` first, as
    // the file declares them.
    let placeholders: Vec<(&str, Option<&str>)> = objects
        .children_named("placeholder")
        .filter_map(|placeholder| {
            placeholder
                .attribute("placeholderIdentifier")
                .map(|identifier| (identifier, placeholder.attribute("id")))
        })
        .collect();
    if placeholders.is_empty() {
        return Err("a xib declares no placeholders".to_string());
    }

    let root = objects
        .children
        .iter()
        .find(|child| child.name != "placeholder")
        .ok_or("a xib declares no view")?;
    refuse_uncompiled(root)?;

    let mut graph = Graph::new(context);
    let proxies = proxies(&mut graph, &placeholders);
    let tree = view_tree(&mut graph, root, false)?;

    let connections = connections(&mut graph, objects, None)?;

    let mut top_level = proxies;
    top_level.push(tree.root);
    let mut contents = top_level.clone();
    contents.extend(tree.contents);
    Ok(graph.finish(&top_level, &contents, &connections))
}

/// A scene of a storyboard: a view controller, and how the others find it.
#[derive(Debug)]
struct Scene<'a> {
    /// Everything the scene holds, of which the controller is one object.
    element: &'a Element,
    controller: &'a Element,
    id: &'a str,
    /// The name of its nib, which is also what a segue calls it.
    name: String,
    is_initial: bool,
    /// The identifier its first responder goes by in connections.
    first_responder: Option<&'a str>,
}

impl<'a> Scene<'a> {
    fn new(scene: &'a Element, initial: Option<&str>) -> Result<Scene<'a>, String> {
        let objects = scene.child("objects").ok_or("a scene has no <objects>")?;
        let controller = objects
            .children
            .iter()
            .find(|child| child.name.ends_with("Controller"))
            .ok_or("a scene has no view controller")?;
        let id = id_of(controller)?;
        let name = match controller.attribute("storyboardIdentifier") {
            Some(identifier) => identifier.to_string(),
            None => format!("{}-{id}", stock_class(controller)),
        };
        let first_responder = objects
            .children_named("placeholder")
            .find(|child| child.attribute("placeholderIdentifier") == Some("IBFirstResponder"))
            .and_then(|child| child.attribute("id"));
        Ok(Scene {
            element: scene,
            controller,
            id,
            name,
            is_initial: initial == Some(id),
            first_responder,
        })
    }

    /// Whether a program can ask for it, which keeps it in the build.
    fn is_entry_point(&self) -> bool {
        self.is_initial || self.controller.attribute("storyboardIdentifier").is_some()
    }

    fn view(&self) -> Option<&'a Element> {
        self.controller.child("view")
    }

    fn view_nib_name(&self) -> Result<Option<String>, String> {
        self.view()
            .map(|view| Ok(format!("{}-view-{}", self.id, id_of(view)?)))
            .transpose()
    }

    fn is_navigation_controller(&self) -> bool {
        self.controller.name == "navigationController"
    }

    /// Every segue that starts here, first the ones the controller performs itself.
    /// A relationship is not one: its destination is part of this scene's nib.
    fn segues(&self) -> Vec<&'a Element> {
        let segues = connections_in(self.controller)
            .into_iter()
            .filter(|(_, segue)| {
                segue.name == "segue" && segue.attribute("kind") != Some("relationship")
            });
        let (own, triggered): (Vec<_>, Vec<_>) =
            segues.partition(|(source, _)| std::ptr::eq(*source, self.controller));
        own.into_iter()
            .chain(triggered)
            .map(|(_, segue)| segue)
            .collect()
    }

    /// The scene a navigation controller starts with, which its nib holds.
    fn root(&self, context: Context<'a>) -> Result<Option<&'a Scene<'a>>, String> {
        if !self.is_navigation_controller() {
            return Ok(None);
        }
        let relationship = connections_in(self.controller)
            .into_iter()
            .map(|(_, connection)| connection)
            .find(|segue| segue.attribute("relationship") == Some("rootViewController"))
            .ok_or("a navigation controller has no root view controller")?;
        let root = context.destination(relationship)?;
        if root.is_navigation_controller() {
            return Err("a navigation controller holds another one".to_string());
        }
        Ok(Some(root))
    }

    /// What the view's nib refers to and the controller's nib holds, by
    /// identifier: the controller, and the segues that its views trigger. The
    /// loader passes each to the view's nib under a name that says its position
    /// here.
    fn upstream(&self) -> Result<Vec<&'a str>, String> {
        let connections = connections_in(self.controller);
        let uses_controller = connections.iter().any(|(source, connection)| {
            connection.name != "segue"
                && (std::ptr::eq(*source, self.controller)
                    || connection.attribute("destination") == Some(self.id))
        });
        let triggered = connections.iter().filter(|(source, connection)| {
            connection.name == "segue" && !std::ptr::eq(*source, self.controller)
        });
        uses_controller
            .then_some(Ok(self.id))
            .into_iter()
            .chain(triggered.map(|(_, segue)| id_of(segue)))
            .collect()
    }
}

fn upstream_name(position: usize) -> String {
    format!("UpstreamPlaceholder-{}", position + 1)
}

/// The class Interface Builder starts from for a controller element, whatever
/// `customClass` says.
fn stock_class(controller: &Element) -> String {
    let mut name = controller.name.clone();
    name[..1].make_ascii_uppercase();
    format!("UI{name}")
}

/// Compile a storyboard document.
fn compile_storyboard(document: &Element, context: Context) -> Result<CompiledStoryboard, String> {
    if document.name != "document" {
        return Err(format!("expected a <document>, found <{}>", document.name));
    }

    let initial = document.attribute("initialViewController");
    let scenes = document
        .children_named("scenes")
        .flat_map(|scenes| scenes.children_named("scene"))
        .map(|scene| Scene::new(scene, initial))
        .collect::<Result<Vec<_>, _>>()?;
    if scenes.is_empty() {
        return Err("the storyboard has no scenes".to_string());
    }
    if initial.is_some() && !scenes.iter().any(|scene| scene.is_initial) {
        return Err("the entry point names no scene".to_string());
    }
    let context = Context {
        scenes: &scenes,
        ..context
    };
    let Reachable { listed, loaded } = reachable(context)?;

    let mut files = Vec::new();
    for scene in &scenes {
        if loaded.contains(scene.id) {
            refuse_uncompiled(scene.element)?;
        }
        if listed.contains(scene.id) {
            files.push(CompiledFile {
                name: format!("{}.nib", scene.name),
                bytes: controller_nib(scene, context)?.write(),
            });
        }
        if let (true, Some(view), Some(name)) = (
            loaded.contains(scene.id),
            scene.view(),
            scene.view_nib_name()?,
        ) {
            files.push(CompiledFile {
                name: format!("{name}.nib"),
                bytes: view_nib(scene, view, context)?.write(),
            });
        }
    }

    let listed: Vec<&Scene> = scenes
        .iter()
        .filter(|scene| listed.contains(scene.id))
        .collect();
    files.push(CompiledFile {
        name: "Info.plist".to_string(),
        bytes: catalogue_plist(&listed).into_bytes(),
    });
    Ok(CompiledStoryboard { files })
}

/// The scenes something leads to, by identifier. `ibtool` leaves the others out.
struct Reachable<'a> {
    /// The ones a program or a segue asks for, which have a nib of their own.
    listed: BTreeSet<&'a str>,
    /// Those, and the ones another scene's nib holds.
    loaded: BTreeSet<&'a str>,
}

fn reachable(context: Context<'_>) -> Result<Reachable<'_>, String> {
    let entry_points = context.scenes.iter().filter(|scene| scene.is_entry_point());
    let mut listed: BTreeSet<&str> = entry_points.map(|scene| scene.id).collect();
    let mut loaded = BTreeSet::new();
    let mut pending: Vec<&Scene> = context
        .scenes
        .iter()
        .filter(|scene| scene.is_entry_point())
        .collect();
    while let Some(scene) = pending.pop() {
        if !loaded.insert(scene.id) {
            continue;
        }
        pending.extend(scene.root(context)?);
        for segue in scene.segues() {
            if segue.attribute("kind") != Some("unwind") {
                let destination = context.destination(segue)?;
                listed.insert(destination.id);
                pending.push(destination);
            }
        }
    }
    Ok(Reachable { listed, loaded })
}

/// Refuse a scene that uses something this does not compile.
///
/// A size-class variation or a layout guide left out gives a screen that lays out
/// wrong, and a gesture recogniser left out one that does not respond, so the build
/// stops instead.
fn refuse_uncompiled(element: &Element) -> Result<(), String> {
    let refused = match element.name.as_str() {
        "variation" | "layoutGuides" => Some(element),
        "objects" => element.children.iter().find(|object| {
            ![
                "placeholder",
                "exit",
                "viewController",
                "navigationController",
            ]
            .contains(&object.name.as_str())
        }),
        _ => None,
    };
    match refused {
        Some(refused) => Err(format!("<{}> is not supported yet", refused.name)),
        None => element.children.iter().try_for_each(refuse_uncompiled),
    }
}

/// The `Info.plist` that names the storyboard's entry point, and the nib of every
/// scene a program or a segue can ask for.
fn catalogue_plist(scenes: &[&Scene]) -> String {
    let entry_point = scenes
        .iter()
        .find(|scene| scene.is_initial)
        .map(|scene| {
            format!(
                "\t<key>UIStoryboardDesignatedEntryPointIdentifier</key>\n\
                 \t<string>{}</string>\n",
                escape(&scene.name)
            )
        })
        .unwrap_or_default();
    let names: String = scenes
        .iter()
        .map(|scene| {
            let name = escape(&scene.name);
            format!("\t\t<key>{name}</key>\n\t\t<string>{name}</string>\n")
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n{entry_point}\
         \t<key>UIStoryboardVersion</key>\n\t<integer>1</integer>\n\
         \t<key>UIViewControllerIdentifiersToNibNames</key>\n\t<dict>\n{names}\
         \t</dict>\n</dict>\n</plist>\n"
    )
}

// ---- Building object graphs ----

/// An object being built: its class and its attributes, by name.
struct Node {
    class: String,
    attributes: Vec<(&'static str, Value)>,
}

/// Collects the objects of one nib.
///
/// A [`Value::Integer`] refers to an object by the order it was reserved in.
/// [`Graph::nib`] renumbers them, so the order things are built in is free.
struct Graph<'a> {
    context: Context<'a>,
    objects: Vec<Node>,
    /// The object each storyboard identifier became, for connections and
    /// constraints to resolve.
    ids: BTreeMap<String, usize>,
}

impl<'a> Graph<'a> {
    /// A graph holding the root, which is always object zero.
    fn new(context: Context<'a>) -> Graph<'a> {
        let mut graph = Graph {
            context,
            objects: Vec::new(),
            ids: BTreeMap::new(),
        };
        graph.reserve("NSObject");
        graph
    }

    /// Reserve an object, returning its index. Attributes are added afterwards,
    /// because they may refer to objects that come later.
    fn reserve(&mut self, class: &str) -> usize {
        self.add(class, Vec::new())
    }

    /// Fill in an object's attributes.
    fn fill(&mut self, object: usize, attributes: Vec<(&'static str, Value)>) {
        self.objects[object].attributes = attributes;
    }

    /// Add an object whose attributes are already known.
    ///
    /// Strings, fonts and colours are values: two that are equal are one object,
    /// which every place that uses it refers to. So is an array with nothing in it.
    fn add(&mut self, class: &str, attributes: Vec<(&'static str, Value)>) -> usize {
        const SHARED: [&str; 6] = [
            "NSString",
            "NSNumber",
            "NSDictionary",
            "UIColor",
            "UIFont",
            "UIFontDescriptor",
        ];
        if SHARED.contains(&class) || (class == "NSArray" && attributes.len() == 1) {
            let equal = |node: &Node| node.class == class && node.attributes == attributes;
            if let Some(index) = self.objects.iter().position(equal) {
                return index;
            }
        }
        self.objects.push(Node {
            class: class.to_string(),
            attributes,
        });
        self.objects.len() - 1
    }

    fn string(&mut self, text: &str) -> usize {
        self.add(
            "NSString",
            vec![("NS.bytes", Value::Bytes(text.as_bytes().to_vec()))],
        )
    }

    /// A collection, as the nib expresses one: its entries one after another. A
    /// dictionary is the same, with each key before its value.
    fn collection(&mut self, class: &str, entries: &[usize]) -> usize {
        self.add(class, inlined(entries))
    }

    /// Fill in the root with the lists it points at, and build the nib.
    fn finish(mut self, top_level: &[usize], objects: &[usize], connections: &[usize]) -> Nib {
        let top_level = self.collection("NSArray", top_level);
        let objects = self.collection("NSArray", objects);
        let connections = self.collection("NSArray", connections);
        let empty = self.collection("NSArray", &[]);
        self.fill(
            0,
            vec![
                ("UINibTopLevelObjectsKey", at(top_level)),
                ("UINibObjectsKey", at(objects)),
                ("UINibConnectionsKey", at(connections)),
                ("UINibVisibleWindowsKey", at(empty)),
                ("UINibAccessibilityConfigurationsKey", at(empty)),
                ("UINibTraitStorageListsKey", at(empty)),
                ("UINibKeyValuePairsKey", at(empty)),
                ("IBUINibLNEVersionKey", Value::Small(1)),
            ],
        );
        self.nib()
    }

    /// The objects in the order `ibtool` numbers them: each one where it is first
    /// referred to, following every attribute to its end before the next.
    fn order(&self) -> Vec<usize> {
        let mut seen = vec![false; self.objects.len()];
        let mut order = Vec::with_capacity(self.objects.len());
        let mut pending = vec![0];
        while let Some(object) = pending.pop() {
            if std::mem::replace(&mut seen[object], true) {
                continue;
            }
            order.push(object);
            let references = self.objects[object].attributes.iter().rev();
            pending.extend(references.filter_map(|(_, value)| match value {
                Value::Integer(index) => Some(*index as usize),
                _ => None,
            }));
        }
        order
    }

    /// Number the objects and lay their values out in that order.
    fn nib(self) -> Nib {
        let order = self.order();
        let mut numbers = vec![0; self.objects.len()];
        for (number, object) in order.iter().enumerate() {
            numbers[*object] = number;
        }

        let mut keys: Vec<String> = Vec::new();
        let mut classes: Vec<String> = Vec::new();
        let mut values = Vec::new();
        let mut objects = Vec::with_capacity(order.len());
        for node in order.iter().map(|object| &self.objects[*object]) {
            objects.push(Object {
                class: intern(&mut classes, &node.class),
                first_value: values.len() as u32,
                value_count: node.attributes.len() as u32,
            });
            for (key, value) in &node.attributes {
                values.push(Attribute {
                    key: intern(&mut keys, key),
                    value: match value {
                        Value::Integer(index) => at(numbers[*index as usize]),
                        other => other.clone(),
                    },
                });
            }
        }

        // A colour and a font name the class to use where theirs is missing.
        let mut entries: Vec<ClassEntry> = Vec::new();
        for class in classes.clone() {
            let fallback = match class.as_str() {
                "UIColor" => Some("NSColor"),
                "UIFont" => Some("NSFont"),
                _ => None,
            };
            entries.push(ClassEntry {
                extra: fallback.map(|name| intern(&mut classes, name).to_le_bytes()),
                name: class,
            });
        }
        let fallbacks = classes.split_off(entries.len());
        entries.extend(
            fallbacks
                .into_iter()
                .map(|name| ClassEntry { name, extra: None }),
        );

        Nib {
            objects,
            keys,
            values,
            classes: entries,
            header_constant: 10,
            trailer: b"LNE\0".to_vec(),
        }
    }
}

fn inlined(entries: &[usize]) -> Vec<(&'static str, Value)> {
    let entries = entries
        .iter()
        .map(|entry| ("UINibEncoderEmptyKey", at(*entry)));
    std::iter::once(("NSInlinedValue", Value::Empty))
        .chain(entries)
        .collect()
}

/// The index of a name in a table, adding it when it is new.
fn intern(table: &mut Vec<String>, name: &str) -> u32 {
    let index = table.iter().position(|entry| entry == name);
    index.unwrap_or_else(|| {
        table.push(name.to_string());
        table.len() - 1
    }) as u32
}

/// A rectangle as the nib holds it: a `07` marker and four doubles.
fn rect(x: f64, y: f64, width: f64, height: f64) -> Value {
    let mut bytes = vec![0x07];
    for value in [x, y, width, height] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Value::Bytes(bytes)
}

/// A point, the same way.
fn point(x: f64, y: f64) -> Value {
    let mut bytes = vec![0x07];
    for value in [x, y] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Value::Bytes(bytes)
}

/// A number, in the narrowest form that holds it, as `ibtool` writes one.
fn number(value: i64) -> Value {
    match value {
        0..=0x7f => Value::Small(value as u8),
        0x80..=0x7fff => Value::Short(value as i16),
        0x8000..=0x7fff_ffff => Value::Long(value as i32),
        _ => Value::Eight(value.to_le_bytes()),
    }
}

/// A referenced object, which most attributes express as an integer index.
fn at(index: usize) -> Value {
    Value::Integer(index as i32)
}

/// The frame an element carries, with IB's defaults when it has none.
fn frame_of(element: &Element) -> (f64, f64, f64, f64) {
    let rect = element.child("rect");
    let read = |key: &str| -> f64 {
        rect.and_then(|rect| rect.attribute(key))
            .and_then(|value| value.parse().ok())
            .unwrap_or(0.0)
    };
    (read("x"), read("y"), read("width"), read("height"))
}

/// The objects the loader passes in, each a proxy naming what it stands for.
fn proxies(graph: &mut Graph, placeholders: &[(&str, Option<&str>)]) -> Vec<usize> {
    let mut proxies = Vec::new();
    for (name, id) in placeholders {
        let string = graph.string(name);
        let proxy = graph.add(
            "UIProxyObject",
            vec![("UIProxiedObjectIdentifier", at(string))],
        );
        if let Some(id) = id {
            graph.ids.insert(id.to_string(), proxy);
        }
        proxies.push(proxy);
    }
    proxies
}

/// A connection that sets a property of one object to another.
fn outlet(graph: &mut Graph, property: &str, source: usize, destination: usize) -> usize {
    let name = graph.string(property);
    graph.add(
        "UIRuntimeOutletConnection",
        vec![
            ("UILabel", at(name)),
            ("UISource", at(source)),
            ("UIDestination", at(destination)),
        ],
    )
}

/// Every connection an element and what it holds declare, each with the element
/// that declares it.
fn connections_in(element: &Element) -> Vec<(&Element, &Element)> {
    let mut found: Vec<(&Element, &Element)> = element
        .children_named("connections")
        .flat_map(|connections| &connections.children)
        .map(|connection| (element, connection))
        .collect();
    for child in &element.children {
        found.extend(connections_in(child));
    }
    found
}

/// An outlet collection being gathered: one element of the document for each
/// object in it.
struct Collection<'a> {
    source: usize,
    property: &'a str,
    destinations: Vec<usize>,
    class: &'a str,
    appends: bool,
}

/// The connections declared inside an element, in the order `ibtool` lists them:
/// collections, then outlets, each by name, then the actions by event and name.
/// `view` is the owner a scene's view is given to, and the view.
fn connections(
    graph: &mut Graph,
    element: &Element,
    view: Option<(usize, usize)>,
) -> Result<Vec<usize>, String> {
    let mut collections: Vec<Collection> = Vec::new();
    let mut outlets: Vec<(&str, usize, usize)> = Vec::new();
    outlets.extend(view.map(|(owner, view)| ("view", owner, view)));
    let mut actions: Vec<(i64, &str, usize, usize)> = Vec::new();

    for (source, connection) in connections_in(element) {
        let kind = connection.name.as_str();
        if kind == "segue" {
            // The controller performs its own. What a view triggers is the
            // template, which the controller's nib holds.
            if std::ptr::eq(source, element) {
                continue;
            }
            let (Some(&view), Some(&template)) = (
                graph.ids.get(id_of(source)?),
                graph.ids.get(id_of(connection)?),
            ) else {
                return Err("a <segue> outside a scene is not supported yet".to_string());
            };
            if source.name == "containerView" {
                outlets.push(("containerView", template, view));
            } else if actions
                .iter()
                .any(|(_, selector, from, _)| *selector == "perform:" && *from == view)
            {
                return Err("a second <segue> from one control is not supported".to_string());
            } else {
                actions.push((segue_trigger(source)?, "perform:", view, template));
            }
            continue;
        }
        let source = id_of(source)?;
        let required = |name: &str| {
            connection
                .attribute(name)
                .ok_or_else(|| format!("an <{kind}> of {source} has no {name}"))
        };
        if !["outlet", "outletCollection", "action"].contains(&kind) {
            return Err(format!("<{kind}> is not supported yet"));
        }
        let destination = required("destination")?;
        let object = |id: &str| {
            graph.ids.get(id).copied().ok_or_else(|| {
                format!(
                    "an <{kind}> connects {source} to {destination}, and this cannot \
                     find {id}"
                )
            })
        };
        let (from, to) = (object(source)?, object(destination)?);
        match kind {
            "outlet" => outlets.push((required("property")?, from, to)),
            "outletCollection" => {
                let property = required("property")?;
                let known = collections
                    .iter_mut()
                    .find(|known| known.source == from && known.property == property);
                match known {
                    Some(known) => known.destinations.push(to),
                    None => collections.push(Collection {
                        source: from,
                        property,
                        destinations: vec![to],
                        class: connection.attribute("collectionClass").unwrap_or("NSArray"),
                        appends: connection.attribute("appends") == Some("YES"),
                    }),
                }
            }
            _ => {
                let event = control_event(required("eventType")?)?;
                actions.push((event, required("selector")?, from, to));
            }
        }
    }

    collections.sort_by_key(|collection| collection.property);
    outlets.sort_by_key(|(property, ..)| *property);
    actions.sort_by_key(|(event, selector, ..)| (*event, *selector));

    let mut connections = Vec::new();
    for collection in collections {
        let name = graph.string(collection.property);
        let destinations = graph.collection("NSMutableArray", &collection.destinations);
        let class = graph.string(collection.class);
        connections.push(graph.add(
            "UIRuntimeOutletCollectionConnection",
            vec![
                ("UILabel", at(name)),
                ("UISource", at(collection.source)),
                ("UIDestination", at(destinations)),
                ("runtimeCollectionClassName", at(class)),
                (
                    "addsContentToExistingCollection",
                    boolean(collection.appends),
                ),
            ],
        ));
    }
    for (property, source, destination) in outlets {
        connections.push(outlet(graph, property, source, destination));
    }
    for (event, selector, source, destination) in actions {
        let selector = graph.string(selector);
        connections.push(graph.add(
            "UIRuntimeEventConnection",
            vec![
                ("UILabel", at(selector)),
                ("UISource", at(source)),
                ("UIDestination", at(destination)),
                ("UIEventMask", number(event)),
            ],
        ));
    }
    Ok(connections)
}

/// The event of a control that performs its segue.
fn segue_trigger(control: &Element) -> Result<i64, String> {
    match control.name.as_str() {
        "button" => control_event("touchUpInside"),
        "textField" => control_event("editingDidEnd"),
        other => Err(format!("a <segue> from a <{other}> is not supported yet")),
    }
}

/// The `UIControl.Event` bit an action's event has.
fn control_event(name: &str) -> Result<i64, String> {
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

fn boolean(value: bool) -> Value {
    if value { Value::Empty } else { Value::Flag }
}

/// A controller's nib: the controller, the loader proxies, and the connections
/// every scene needs.
fn controller_nib<'a>(scene: &Scene<'a>, context: Context<'a>) -> Result<Nib, String> {
    let mut graph = Graph::new(context);
    let root = scene.root(context)?;
    let mut placeholders = vec![
        ("IBFilesOwner", None),
        ("IBFirstResponder", scene.first_responder),
        ("UIStoryboardPlaceholder", None),
    ];
    if root.is_some() {
        // Each controller has a proxy of its own for the storyboard.
        placeholders.insert(0, ("UIStoryboardPlaceholder", None));
    }
    let mut top_level = proxies(&mut graph, &placeholders);
    let storyboard = top_level[top_level.len() - 1];
    let owner = top_level[top_level.len() - 3];

    let mut parts = ControllerParts::default();
    let controller = add_controller(&mut graph, scene, None, &mut parts)?;
    top_level.push(controller);
    let mut objects = top_level.clone();
    objects.extend(parts.objects);

    // The storyboard itself, reachable from the controller, and the controller
    // the scene's view belongs to, set on the file's owner.
    let mut connections = vec![outlet(&mut graph, "storyboard", controller, storyboard)];
    if let Some(root) = root {
        let root = graph.ids[root.id];
        connections.push(outlet(&mut graph, "storyboard", root, top_level[0]));
    }
    connections.push(outlet(&mut graph, "sceneViewController", owner, controller));
    for (template, controller) in parts.segues {
        connections.push(outlet(&mut graph, "viewController", template, controller));
    }
    Ok(graph.finish(&top_level, &objects, &connections))
}

/// What a controller's nib lists besides the controller it is named after.
#[derive(Default)]
struct ControllerParts {
    objects: Vec<usize>,
    /// Each segue template, and the controller that performs it.
    segues: Vec<(usize, usize)>,
}

/// The navigation controller that holds another controller, and its bar.
#[derive(Clone, Copy)]
struct Parent {
    controller: usize,
    bar: usize,
}

/// Add a scene's controller, and the one it holds if it is a navigation controller.
fn add_controller<'a>(
    graph: &mut Graph<'a>,
    scene: &Scene<'a>,
    parent: Option<Parent>,
    parts: &mut ControllerParts,
) -> Result<usize, String> {
    let element = scene.controller;
    refuse_controller_contents(element)?;

    // The loader makes a stock controller directly. A swapper is what gives it
    // another class, or an identity that something outside the storyboard uses, or
    // lets the program make it.
    let stock_class = stock_class(element);
    let custom_class = custom_class(element, graph.context.module);
    let made_by_program = graph.context.scenes.iter().any(|other| {
        other.segues().iter().any(|segue| {
            segue.attribute("destination") == Some(scene.id)
                && segue.attribute("destinationCreationSelector").is_some()
        })
    });
    let is_swapped = scene.is_entry_point() || custom_class.is_some() || made_by_program;
    let controller = graph.reserve(if is_swapped {
        "UIClassSwapper"
    } else {
        &stock_class
    });
    graph.ids.insert(scene.id.to_string(), controller);

    let root = scene.root(graph.context)?;
    let bar = root.map(|_| graph.reserve("UINavigationBar"));
    parts.objects.extend(bar);
    let item = navigation_item(graph, element, parent.map(|parent| parent.bar))?;
    if element.child("navigationItem").is_some() {
        parts.objects.extend(item);
    }
    let mut templates = Vec::new();
    for segue in scene.segues() {
        let template = segue_template(graph, segue)?;
        graph.ids.insert(id_of(segue)?.to_string(), template);
        parts.segues.push((template, controller));
        templates.push(template);
    }
    parts.objects.extend(&templates);

    let mut attributes = Vec::new();
    if let Some(title) = element.attribute("title") {
        attributes.push(("UITitle", at(graph.string(title))));
    }
    attributes.extend(item.map(|item| ("UINavigationItem", at(item))));
    let upstream = scene.upstream()?;
    if let Some(name) = scene.view_nib_name()? {
        let mut external = Vec::new();
        for (position, id) in upstream.into_iter().enumerate() {
            external.push(graph.string(&upstream_name(position)));
            external.push(graph.ids[id]);
        }
        // The loader keeps this one, so it is not shared with an equal one.
        let table = graph.reserve("NSDictionary");
        graph.fill(table, inlined(&external));
        attributes.push(("UIExternalObjectsTableForViewLoading", at(table)));
        attributes.push(("UINibName", at(graph.string(&name))));
    } else if !upstream.is_empty() {
        return Err(format!(
            "the connections of {} are not supported yet, because it has no view",
            scene.id
        ));
    }
    identifiers(graph, element, &mut attributes);
    attributes.extend(parent.map(|parent| ("UIParentViewController", at(parent.controller))));

    let mut held = None;
    if let (Some(root), Some(bar)) = (root, bar) {
        let root = add_root(graph, root, Parent { controller, bar }, parts)?;
        let children = graph.collection("NSMutableArray", &[root]);
        attributes.push(("UIChildViewControllers", at(children)));
        held = Some((root, bar));
    }
    if !templates.is_empty() {
        let templates = graph.collection("NSArray", &templates);
        attributes.push(("UIStoryboardSegueTemplates", at(templates)));
    }
    presentation(element, &mut attributes)?;
    if let Some((root, bar)) = held {
        let controllers = graph.collection("NSMutableArray", &[root]);
        attributes.push(("UIViewControllers", at(controllers)));
        attributes.push(("UINavigationBar", at(bar)));
        fill_navigation_bar(graph, element, Parent { controller, bar }, root)?;
        if element.attribute("navigationBarHidden") == Some("YES") {
            attributes.push(("UINavigationBarHidden", Value::Empty));
        }
        if element.attribute("toolbarHidden") == Some("NO") {
            attributes.push(("UIToolbarShown", Value::Empty));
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

/// Add the controller a navigation controller starts with.
fn add_root<'a>(
    graph: &mut Graph<'a>,
    root: &Scene<'a>,
    parent: Parent,
    parts: &mut ControllerParts,
) -> Result<usize, String> {
    let mut held = ControllerParts::default();
    let controller = add_controller(graph, root, Some(parent), &mut held)?;
    parts.objects.push(controller);
    parts.objects.extend(held.objects);
    parts.segues.extend(held.segues);
    Ok(controller)
}

/// Fill in a navigation controller's bar, which shows the item of `root`.
///
/// The bar takes its width from the screen and its height from the system, so only
/// where it starts comes from the document.
fn fill_navigation_bar(
    graph: &mut Graph,
    controller: &Element,
    parent: Parent,
    root: usize,
) -> Result<(), String> {
    const HEIGHT: f64 = 54.0;
    let element = controller
        .child("navigationBar")
        .ok_or("a navigation controller has no navigation bar")?;
    let refused = element
        .children
        .iter()
        .find(|child| child.name != "rect" && child.name != "autoresizingMask");
    if let Some(refused) = refused {
        return Err(format!(
            "a <{}> of a navigation bar is not supported yet",
            refused.name
        ));
    }
    let hiding = [
        "hidesBarsOnSwipe",
        "hidesBarsOnTap",
        "hidesBarsWhenKeyboardAppears",
        "hidesBarsWhenVerticallyCompact",
    ];
    if let Some(name) = hiding
        .into_iter()
        .find(|name| controller.attribute(name) == Some("YES"))
    {
        return Err(format!("{name} is not supported yet"));
    }
    if element.attribute("barStyle").is_some() {
        return Err("the style of a navigation bar is not supported yet".to_string());
    }

    let is_opaque = element.attribute("translucent") == Some("NO");
    let (_, y, _, _) = frame_of(element);
    let mut attributes = vec![
        ("UIBounds", rect(0.0, 0.0, 0.0, HEIGHT)),
        ("UICenter", point(0.0, y + HEIGHT / 2.0)),
        ("UIDeepDrawRect", Value::Empty),
    ];
    if is_opaque {
        attributes.push(("UIOpaque", Value::Empty));
    }
    let hugging = graph.string("{250, 250}");
    attributes.extend([
        ("UIAutoresizeSubviews", Value::Empty),
        ("UIAutoresizingMask", Value::Small(2)),
        ("UIViewContentHuggingPriority", at(hugging)),
        ("UIViewLayoutMargins", rect(0.0, 0.0, 0.0, 0.0)),
        ("UIViewLayoutMarginsAreDirectional", Value::Empty),
        ("UIViewSemanticContentAttribute", Value::Small(0)),
        ("UIViewLargeContentStoredProperties", Value::Nil),
    ]);
    if element.attribute("largeTitles") == Some("YES") {
        attributes.push(("UIBarPrefersLargeTitles", Value::Empty));
    }
    let item = graph.objects[root]
        .attributes
        .iter()
        .find_map(|(key, value)| match value {
            Value::Integer(item) if *key == "UINavigationItem" => Some(*item as usize),
            _ => None,
        });
    let items: Vec<usize> = item.into_iter().collect();
    let items = graph.collection("NSMutableArray", &items);
    attributes.extend([
        ("UIIsLocked", Value::Empty),
        ("UIItems", at(items)),
        ("UIDelegate", at(parent.controller)),
        ("UIBarPosition", Value::Small(2)),
        (
            "UIBarTranslucence",
            Value::Small(if is_opaque { 2 } else { 1 }),
        ),
    ]);
    graph.fill(parent.bar, attributes);
    Ok(())
}

/// The template a segue is made from each time it is performed.
fn segue_template(graph: &mut Graph, segue: &Element) -> Result<usize, String> {
    let name = |key| segue.attribute(key);
    let kind = name("kind").unwrap_or_default();
    let class = match kind {
        "show" | "showDetail" => "UIStoryboardShowSegueTemplate",
        "presentation" => "UIStoryboardPresentationSegueTemplate",
        "custom" => "UIStoryboardSegueTemplate",
        "embed" => "UIStoryboardEmbedSegueTemplate",
        "push" => "UIStoryboardPushSegueTemplate",
        "modal" => "UIStoryboardModalSegueTemplate",
        "unwind" => "UIStoryboardUnwindSegueTemplate",
        other => return Err(format!("a <segue> of kind '{other}' is not supported yet")),
    };

    let mut attributes = Vec::new();
    if let Some(identifier) = name("identifier") {
        attributes.push(("UIIdentifier", at(graph.string(identifier))));
    }
    match (kind, custom_class(segue, graph.context.module)) {
        ("custom", Some(class)) => {
            attributes.push(("UISegueClassName", at(graph.string(&class))));
        }
        ("custom", None) => return Err("a custom <segue> has no class".to_string()),
        (_, Some(class)) => {
            return Err(format!(
                "a <segue> of kind '{kind}' with the class {class} is not supported yet"
            ));
        }
        (_, None) => {}
    }
    let destination = match kind {
        "unwind" => Value::Nil,
        _ => at(graph.string(&graph.context.destination(segue)?.name)),
    };
    attributes.push(("UIDestinationViewControllerIdentifier", destination));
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
        "embed" => {
            attributes.push(("UIPerformOnViewLoad", Value::Empty));
            attributes.push(("UIContainerView", Value::Nil));
        }
        "push" => {
            attributes.push(("UIDestinationContainmentContext", Value::Small(0)));
            attributes.push(("UISplitViewControllerIndex", Value::Small(0)));
        }
        "unwind" => {
            let action = name("unwindAction").ok_or("an unwind <segue> has no action")?;
            attributes.push(("UIAction", at(graph.string(action))));
        }
        _ => {}
    }
    if name("animates") == Some("NO") {
        attributes.push(("UIAnimates", Value::Flag));
    }
    if let Some(style) = name("modalPresentationStyle") {
        attributes.push(("UIModalPresentationStyle", presentation_style(style)?));
    }
    if let Some(style) = name("modalTransitionStyle") {
        attributes.push(("UIModalTransitionStyle", transition_style(style)?));
    }
    Ok(graph.add(class, attributes))
}

/// Refuse what a controller's element holds and this does not compile. What only
/// the canvas uses is left out: a simulated bar, or a size to draw at.
fn refuse_controller_contents(controller: &Element) -> Result<(), String> {
    const KNOWN: [&str; 6] = [
        "view",
        "navigationItem",
        "navigationBar",
        "connections",
        "nil",
        "size",
    ];
    let is_compiled = |child: &Element| {
        KNOWN.contains(&child.name.as_str())
            || child.name.starts_with("simulated")
            || (child.name == "toolbarItems" && child.children.is_empty())
    };
    let refused = controller.children.iter().find(|child| !is_compiled(child));
    match refused {
        Some(refused) => Err(format!("<{}> is not supported yet", refused.name)),
        None => Ok(()),
    }
}

/// The identifiers a controller goes by.
fn identifiers(graph: &mut Graph, element: &Element, attributes: &mut Vec<(&'static str, Value)>) {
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
fn presentation(
    element: &Element,
    attributes: &mut Vec<(&'static str, Value)>,
) -> Result<(), String> {
    let is = |name: &str| element.attribute(name) == Some("YES");
    if is("definesPresentationContext") {
        attributes.push(("UIDefinesPresentationContext", Value::Empty));
    }
    if is("providesPresentationContextTransitionStyle") {
        attributes.push(("UIProvidesPresentationContextTransitionStyle", Value::Empty));
    }
    match element.attribute("modalTransitionStyle") {
        None | Some("coverVertical") => {}
        Some(name) => attributes.push(("UIModalTransitionStyle", transition_style(name)?)),
    }
    match element.attribute("modalPresentationStyle") {
        None | Some("automatic" | "none") => {}
        Some(name) => attributes.push(("UIModalPresentationStyle", presentation_style(name)?)),
    }
    if is("hidesBottomBarWhenPushed") {
        attributes.push(("UIHidesBottomBarWhenPushed", Value::Empty));
    }
    if is("extendedLayoutIncludesOpaqueBars") {
        attributes.push(("UIKeyExtendedLayoutIncludesOpaqueBars", Value::Small(1)));
    }
    if element.attribute("automaticallyAdjustsScrollViewInsets") == Some("NO") {
        attributes.push(("UIKeyAutomaticallyAdjustsScrollViewInsets", Value::Small(0)));
    }
    Ok(())
}

/// The `UIModalTransitionStyle` a name stands for.
fn transition_style(name: &str) -> Result<Value, String> {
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
fn presentation_style(name: &str) -> Result<Value, String> {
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

/// What a navigation bar shows for a controller, if its element says or if it is
/// in one already.
fn navigation_item(
    graph: &mut Graph,
    controller: &Element,
    bar: Option<usize>,
) -> Result<Option<usize>, String> {
    let bar = bar.map(|bar| ("UINavigationBar", at(bar)));
    let Some(element) = controller.child("navigationItem") else {
        return Ok(bar.map(|bar| {
            let attributes = vec![("UILargeTitleDisplayMode", Value::Small(0)), bar];
            graph.add("UINavigationItem", attributes)
        }));
    };
    if let Some(refused) = element.children.first() {
        return Err(format!("<{}> is not supported yet", refused.name));
    }
    let mut attributes = Vec::new();
    if let Some(title) = element.attribute("title") {
        let title = graph.string(title);
        let no_attributes = graph.collection("NSDictionary", &[]);
        let styled = graph.add(
            "NSAttributedString",
            vec![("NSString", at(title)), ("NSAttributes", at(no_attributes))],
        );
        attributes.push(("UITitle", at(title)));
        attributes.push(("UIAttributedTitle", at(styled)));
    }
    if let Some(prompt) = element.attribute("prompt") {
        attributes.push(("UIPrompt", at(graph.string(prompt))));
    }
    let groups = graph.collection("NSArray", &[]);
    attributes.push(("UICenterItemGroups", at(groups)));
    let large_title = match element.attribute("largeTitleDisplayMode") {
        None | Some("automatic") => 0,
        Some("always") => 1,
        Some("never") => 2,
        Some(other) => {
            return Err(format!(
                "the large title mode '{other}' is not supported yet"
            ));
        }
    };
    attributes.push(("UILargeTitleDisplayMode", Value::Small(large_title)));
    attributes.extend(bar);
    Ok(Some(graph.add("UINavigationItem", attributes)))
}

/// A view's nib: the view tree, and the connections between it, its controller,
/// and the program.
fn view_nib(scene: &Scene, view: &Element, context: Context) -> Result<Nib, String> {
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

    let tree = view_tree(&mut graph, view, true)?;
    top_level.push(tree.root);
    let mut objects = top_level.clone();
    objects.extend(tree.contents);
    let connections = connections(&mut graph, scene.controller, Some((owner, tree.root)))?;
    Ok(graph.finish(&top_level, &objects, &connections))
}

// ---- Views ----

/// A view and everything inside it.
struct ViewTree {
    root: usize,
    /// What the nib's objects array lists after the root: for each view, its
    /// constraints and its subviews, and then the same for each subview.
    contents: Vec<usize>,
}

/// What a view tree shares while its views are being built.
struct Scope<'a> {
    /// Every item a constraint relates. A view that none does keeps its frame.
    constrained: BTreeSet<&'a str>,
    /// The empty identifier the placeholder guides share.
    unnamed: usize,
    contents: Vec<usize>,
}

/// Build a view and what it holds; `in_scene` when a controller loads it.
fn view_tree(graph: &mut Graph, root: &Element, in_scene: bool) -> Result<ViewTree, String> {
    // Reserved before any is filled in, because a constraint can name a view that
    // comes after it.
    let mut constrained = BTreeSet::new();
    declare(graph, root, &mut constrained)?;
    let mut scope = Scope {
        constrained,
        unnamed: graph.string(""),
        contents: Vec::new(),
    };
    build_view(graph, &mut scope, root, in_scene)?;
    Ok(ViewTree {
        root: graph.ids[id_of(root)?],
        contents: scope.contents,
    })
}

fn id_of(element: &Element) -> Result<&str, String> {
    element
        .attribute("id")
        .ok_or_else(|| format!("a <{}> has no id", element.name))
}

/// The views an element holds.
fn subviews(element: &Element) -> &[Element] {
    element
        .child("subviews")
        .map_or(&[], |subviews| &subviews.children)
}

/// Every constraint an element holds in the document.
fn declared_constraints(element: &Element) -> impl Iterator<Item = &Element> {
    element
        .children_named("constraints")
        .flat_map(|constraints| &constraints.children)
}

/// The constraints an element holds, without the ones Interface Builder keeps
/// only for itself and removes at build time.
fn constraints(element: &Element) -> impl Iterator<Item = &Element> {
    declared_constraints(element)
        .filter(|constraint| constraint.attribute("placeholder") != Some("YES"))
}

fn safe_area(element: &Element) -> Option<&Element> {
    element
        .children_named("viewLayoutGuide")
        .find(|guide| guide.attribute("key") == Some("safeArea"))
}

/// Reserve an object for every view, constraint and safe area in a tree, by id.
fn declare<'a>(
    graph: &mut Graph,
    element: &'a Element,
    constrained: &mut BTreeSet<&'a str>,
) -> Result<(), String> {
    let class = match element.attribute("customClass") {
        // The loader makes the class it names out of the stock one's attributes.
        Some(_) => "UIClassSwapper",
        None => class_for_element(&element.name)?,
    };
    let view = graph.reserve(class);
    let id = id_of(element)?;
    graph.ids.insert(id.to_string(), view);
    if let Some(guide) = safe_area(element) {
        let object = graph.reserve("UILayoutGuide");
        graph.ids.insert(id_of(guide)?.to_string(), object);
    }
    for constraint in constraints(element) {
        let object = graph.reserve("NSLayoutConstraint");
        graph.ids.insert(id_of(constraint)?.to_string(), object);
    }
    // A constraint removed at build time still says its views do not use their
    // frames: the program replaces it with one of its own.
    for constraint in declared_constraints(element) {
        constrained.insert(constraint.attribute("firstItem").unwrap_or(id));
        constrained.extend(constraint.attribute("secondItem"));
    }
    subviews(element)
        .iter()
        .try_for_each(|child| declare(graph, child, constrained))
}

/// Fill in one view and everything inside it.
fn build_view(
    graph: &mut Graph,
    scope: &mut Scope,
    element: &Element,
    is_scene_view: bool,
) -> Result<(), String> {
    let id = id_of(element)?;
    let object = graph.ids[id];
    let stock_class = class_for_element(&element.name)?;
    let is = |name: &str, value: &str| element.attribute(name) == Some(value);

    let (x, y, width, height) = frame_of(element);
    // A view's bounds are its size; where it sits is its centre.
    let mut attributes: Vec<(&'static str, Value)> = vec![
        ("UIBounds", rect(0.0, 0.0, width, height)),
        ("UICenter", point(x + width / 2.0, y + height / 2.0)),
    ];

    let children = subviews(element)
        .iter()
        .map(|child| id_of(child).map(|id| graph.ids[id]))
        .collect::<Result<Vec<_>, _>>()?;
    if !children.is_empty() {
        let array = graph.collection("NSMutableArray", &children);
        attributes.push(("UISubviews", at(array)));
    }
    if let Some(colour) = colour_of(graph, element, "backgroundColor")? {
        attributes.push(("UIBackgroundColor", at(colour)));
    }
    attributes.push(("UIDeepDrawRect", Value::Empty));
    if !is("opaque", "NO") {
        attributes.push(("UIOpaque", Value::Empty));
    }
    if is("hidden", "YES") {
        attributes.push(("UIHidden", Value::Empty));
    }
    if let Some(tag) = number_attribute(element, "tag")? {
        attributes.push(("UITag", number(tag as i64)));
    }
    if is("userInteractionEnabled", "NO") {
        attributes.push(("UIUserInteractionDisabled", Value::Empty));
    }
    attributes.push(("UIAutoresizeSubviews", Value::Empty));
    // The mask is a bit field carried in the value itself, not an object.
    attributes.push(("UIAutoresizingMask", Value::Small(autoresizing(element))));
    if let Some(alpha) = number_attribute(element, "alpha")? {
        attributes.push(("UIAlpha", Value::Number(alpha as f32)));
    }
    let content_mode = content_mode(element);
    if content_mode != 0 {
        attributes.push(("UIContentMode", Value::Small(content_mode)));
    }
    if is("clipsSubviews", "YES") {
        attributes.push(("UIClipsToBounds", Value::Empty));
    }

    // Auto Layout: whether the frame still counts, the constraints this view
    // holds, and its safe area when one of those uses it.
    let sizes_itself = constraints(element).any(|constraint| {
        constraint
            .attribute("firstItem")
            .is_none_or(|item| item == id)
            && constraint
                .attribute("secondItem")
                .is_none_or(|item| item == id)
    });
    let is_placed =
        is("translatesAutoresizingMaskIntoConstraints", "NO") && scope.constrained.contains(id);
    if is_placed || sizes_itself {
        attributes.push((
            "UIViewDoesNotTranslateAutoresizingMaskIntoConstraints",
            Value::Empty,
        ));
    }
    let held = constraints(element)
        .map(|element| constraint(graph, element, object))
        .collect::<Result<Vec<_>, _>>()?;
    if !held.is_empty() {
        let array = graph.collection("NSMutableArray", &held);
        attributes.push(("UIViewAutolayoutConstraints", at(array)));
    }
    let guide = safe_area(element);
    if let Some(guide) = guide {
        let id = id_of(guide)?;
        let guide = graph.ids[id];
        fill_safe_area(graph, guide, object);
        if constraints(element).any(|constraint| {
            constraint.attribute("firstItem") == Some(id)
                || constraint.attribute("secondItem") == Some(id)
        }) {
            let array = graph.collection("NSMutableArray", &[guide]);
            attributes.push(("UIViewLayoutGuides", at(array)));
        }
    }
    for (key, kind, normal) in [
        ("UIViewContentHuggingPriority", "HuggingPriority", 250.0),
        (
            "UIViewContentCompressionResistancePriority",
            "CompressionResistancePriority",
            750.0,
        ),
    ] {
        let horizontal = number_attribute(element, &format!("horizontal{kind}"))?;
        let vertical = number_attribute(element, &format!("vertical{kind}"))?;
        if horizontal.is_some() || vertical.is_some() {
            let pair = format!(
                "{{{}, {}}}",
                horizontal.unwrap_or(normal),
                vertical.unwrap_or(normal)
            );
            attributes.push((key, at(graph.string(&pair))));
        }
    }

    attributes.push(("UIViewSemanticContentAttribute", Value::Small(0)));
    attributes.push(("UIViewLargeContentStoredProperties", Value::Nil));
    match stock_class {
        "UILabel" => label_attributes(graph, element, &mut attributes)?,
        "UIButton" => button_attributes(graph, element, &mut attributes)?,
        "UITextField" => text_field_attributes(graph, element, &mut attributes)?,
        "UIImageView" => image_view_attributes(graph, element, &mut attributes),
        _ => {}
    }
    if let Some(class) = custom_class(element, graph.context.module) {
        attributes.push(("UIClassName", at(graph.string(&class))));
        attributes.push(("UIOriginalClassName", at(graph.string(stock_class))));
    }
    graph.fill(object, attributes);

    // `ibtool` lists an empty guide for a scene's view, and for every other view
    // that declares a safe area, whether or not a constraint uses it.
    if is_scene_view || guide.is_some() {
        let placeholder = graph.add(
            "UILayoutGuide",
            vec![
                ("UILayoutGuideOwningView", Value::Nil),
                ("UILayoutGuideIdentifier", at(scope.unnamed)),
                ("UILayoutGuideOwningViewIsLocked", Value::Flag),
                ("UILayoutGuideShouldBeArchived", Value::Flag),
                ("UILayoutGuideAllowsNegativeDimensions", Value::Flag),
            ],
        );
        scope.contents.push(placeholder);
    }
    scope.contents.extend(held);
    scope.contents.extend(children);
    subviews(element)
        .iter()
        .try_for_each(|child| build_view(graph, scope, child, false))
}

/// The class an element's `customClass` names, as the runtime knows it: a Swift
/// class is found by its mangled name, which carries its module. A class of the
/// target takes `target_module`, whatever the document last called it.
fn custom_class(element: &Element, target_module: Option<&str>) -> Option<String> {
    let class = element.attribute("customClass")?;
    let named = element.attribute("customModule");
    let module = match element.attribute("customModuleProvider") {
        Some("target") => target_module.or(named),
        _ => named,
    };
    Some(match module {
        Some(module) => format!("_TtC{}{module}{}{class}", module.len(), class.len()),
        None => class.to_string(),
    })
}

/// A numeric attribute, if the element has it.
fn number_attribute(element: &Element, name: &str) -> Result<Option<f64>, String> {
    element
        .attribute(name)
        .map(|text| {
            text.parse()
                .map_err(|error| format!("<{}> has {name}=\"{text}\": {error}", element.name))
        })
        .transpose()
}

// ---- Auto Layout ----

/// An attribute a constraint relates: its `NSLayoutAttribute` number, the plain
/// attribute behind a margin one, and which way that margin lies.
fn layout_attribute(name: &str) -> Result<(u8, u8, f64), String> {
    let plain = |number| (number, number, 0.0);
    Ok(match name {
        "left" => plain(1),
        "right" => plain(2),
        "top" => plain(3),
        "bottom" => plain(4),
        "leading" => plain(5),
        "trailing" => plain(6),
        "width" => plain(7),
        "height" => plain(8),
        "centerX" => plain(9),
        "centerY" => plain(10),
        "baseline" => plain(11),
        "firstBaseline" => plain(12),
        "leftMargin" => (13, 1, 1.0),
        "rightMargin" => (14, 2, -1.0),
        "topMargin" => (15, 3, 1.0),
        "bottomMargin" => (16, 4, -1.0),
        "leadingMargin" => (17, 5, 1.0),
        "trailingMargin" => (18, 6, -1.0),
        "centerXWithinMargins" => (19, 9, 0.0),
        "centerYWithinMargins" => (20, 10, 0.0),
        other => {
            return Err(format!(
                "the layout attribute '{other}' is not supported yet"
            ));
        }
    })
}

/// The margin the plain form of a margin constraint assumes.
const STANDARD_MARGIN: f64 = 8.0;

/// Fill in one constraint; `owner` is the view that holds it, which is what a
/// constraint relates when it names no first item.
///
/// Every attribute is written twice. The `V2` keys carry what the storyboard
/// says; the plain ones say the same without margins, for a system that has none.
fn constraint(graph: &mut Graph, element: &Element, owner: usize) -> Result<usize, String> {
    let id = id_of(element)?;
    let name = |key| element.attribute(key);
    let item = |graph: &Graph, item: &str| {
        graph.ids.get(item).copied().ok_or_else(|| {
            format!("the constraint {id} refers to {item}, which is not supported yet")
        })
    };

    let first = match name("firstItem") {
        Some(first) => item(graph, first)?,
        None => owner,
    };
    let attribute = name("firstAttribute")
        .ok_or_else(|| format!("the constraint {id} has no firstAttribute"))?;
    let (attribute, plain, margin) = layout_attribute(attribute)?;
    let mut plain_offset = -margin * STANDARD_MARGIN;
    let mut attributes = vec![
        ("NSFirstItem", at(first)),
        ("NSFirstAttributeV2", Value::Small(attribute)),
        ("NSFirstAttribute", Value::Small(plain)),
    ];
    match name("relation") {
        None | Some("equal") => {}
        Some("lessThanOrEqual") => attributes.push(("NSRelation", number(-1))),
        Some("greaterThanOrEqual") => attributes.push(("NSRelation", number(1))),
        Some(other) => return Err(format!("the constraint {id} has the relation '{other}'")),
    }
    if let Some(text) = name("multiplier") {
        let multiplier =
            ratio(text).ok_or_else(|| format!("the constraint {id} multiplies by '{text}'"))?;
        if !same(multiplier.into(), 1.0) {
            attributes.push(("NSMultiplier", Value::Double(multiplier.into())));
        }
    }
    if let Some(second) = name("secondItem") {
        let attribute = name("secondAttribute")
            .ok_or_else(|| format!("the constraint {id} has no secondAttribute"))?;
        let (attribute, plain, margin) = layout_attribute(attribute)?;
        plain_offset += margin * STANDARD_MARGIN;
        attributes.push(("NSSecondItem", at(item(graph, second)?)));
        attributes.push(("NSSecondAttributeV2", Value::Small(attribute)));
        attributes.push(("NSSecondAttribute", Value::Small(plain)));
    }

    // Standard spacing is a name the system resolves; the number beside it is
    // only what the canvas shows.
    let symbolic = match (name("symbolic"), name("symbolType")) {
        (None, None) => false,
        (Some("YES"), None) | (_, Some("standard")) => true,
        _ => {
            return Err(format!(
                "the constraint {id} uses spacing that is not supported yet"
            ));
        }
    };
    let constant = if symbolic {
        attributes.push(("NSSymbolicConstant", at(graph.string("NSSpace"))));
        0.0
    } else {
        number_attribute(element, "constant")?.unwrap_or(0.0)
    };
    if constant != 0.0 {
        attributes.push(("NSConstantV2", Value::Double(constant)));
    }
    attributes.push(("NSShouldBeArchived", Value::Empty));
    match number_attribute(element, "priority")? {
        None | Some(1000.0) => {}
        Some(priority) => attributes.push(("NSPriority", number(priority as i64))),
    }
    if let Some(identifier) = name("identifier") {
        attributes.push(("NSLayoutIdentifier", at(graph.string(identifier))));
    }
    if constant + plain_offset != 0.0 {
        attributes.push(("NSConstant", Value::Double(constant + plain_offset)));
    }

    let object = graph.ids[id];
    graph.fill(object, attributes);
    Ok(object)
}

/// A multiplier: a number, or a ratio such as `16:9`. `ibtool` keeps it to single
/// precision.
fn ratio(text: &str) -> Option<f32> {
    match text.split_once(':') {
        Some((width, height)) => {
            let (width, height): (f32, f32) = (width.parse().ok()?, height.parse().ok()?);
            Some(width / height)
        }
        None => text.parse().ok(),
    }
}

/// Fill in a view's safe area guide, with the constraints that pin it to the view
/// until the system moves it.
fn fill_safe_area(graph: &mut Graph, guide: usize, view: usize) {
    const IDENTIFIER: &str = "UIViewSafeAreaLayoutGuide";
    let sides = [
        ("top", 3, guide, view),
        ("left", 1, guide, view),
        ("bottom", 4, view, guide),
        ("right", 2, view, guide),
    ]
    .map(|(side, attribute, first, second)| {
        let identifier = graph.string(&format!("{IDENTIFIER}-{side}"));
        graph.add(
            "NSLayoutConstraint",
            vec![
                ("NSFirstItem", at(first)),
                ("NSFirstAttributeV2", Value::Small(attribute)),
                ("NSFirstAttribute", Value::Small(attribute)),
                ("NSSecondItem", at(second)),
                ("NSSecondAttributeV2", Value::Small(attribute)),
                ("NSSecondAttribute", Value::Small(attribute)),
                ("NSShouldBeArchived", Value::Flag),
                ("NSLayoutIdentifier", at(identifier)),
            ],
        )
    });
    let system_constraints = graph.collection("NSArray", &sides);
    let identifier = graph.string(IDENTIFIER);
    graph.fill(
        guide,
        vec![
            ("UILayoutGuideOwningView", at(view)),
            ("UILayoutGuideIdentifier", at(identifier)),
            ("UILayoutGuideOwningViewIsLocked", Value::Empty),
            ("UILayoutGuideShouldBeArchived", Value::Empty),
            ("UILayoutGuideAllowsNegativeDimensions", Value::Empty),
            ("UILayoutGuideSystemConstraints", at(system_constraints)),
        ],
    );
}

// ---- What each kind of view carries ----

/// The element name that stands for a stock class.
fn class_for_element(name: &str) -> Result<&'static str, String> {
    Ok(match name {
        "view" | "containerView" => "UIView",
        "label" => "UILabel",
        "button" => "UIButton",
        "textField" => "UITextField",
        "imageView" => "UIImageView",
        "tableView" => "UITableView",
        "scrollView" => "UIScrollView",
        "stackView" => "UIStackView",
        "switch" => "UISwitch",
        "slider" => "UISlider",
        "activityIndicatorView" => "UIActivityIndicatorView",
        other => return Err(format!("<{other}> is not supported yet")),
    })
}

/// A view's autoresizing mask. One that says nothing keeps its place from the top
/// left, which is what Interface Builder draws.
fn autoresizing(element: &Element) -> u8 {
    let Some(mask) = element.child("autoresizingMask") else {
        return 4 | 32;
    };
    // The bits of `UIView.AutoresizingMask`.
    [
        ("flexibleMinX", 1),
        ("widthSizable", 2),
        ("flexibleMaxX", 4),
        ("flexibleMinY", 8),
        ("heightSizable", 16),
        ("flexibleMaxY", 32),
    ]
    .into_iter()
    .filter(|(name, _)| mask.attribute(name) == Some("YES"))
    .map(|(_, bit)| bit)
    .sum()
}

fn label_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Vec<(&'static str, Value)>,
) -> Result<(), String> {
    if let Some(text) = element.attribute("text") {
        attributes.push(("UIText", at(graph.string(text))));
    }
    let font = font_object(graph, element);
    attributes.push(("UIFont", at(font)));
    let colour = match colour_of(graph, element, "textColor")? {
        Some(colour) => colour,
        None => system_colour(graph, "labelColor")?,
    };
    attributes.push(("UITextColor", at(colour)));
    if !is_nil(element, "highlightedColor") {
        let highlighted = match colour_of(graph, element, "highlightedColor")? {
            Some(colour) => colour,
            None => grey(graph, Some("blackColor"), 0.0, 1.0),
        };
        attributes.push(("UIHighlightedColor", at(highlighted)));
    }
    attributes.push(("UIShadowOffset", point(0.0, -1.0)));
    if let Some(lines) = number_attribute(element, "numberOfLines")? {
        attributes.push(("UINumberOfLines", number(lines as i64)));
    }
    match element.attribute("baselineAdjustment") {
        Some("alignBaselines") => {}
        Some("none") => attributes.push(("UIBaselineAdjustment", Value::Small(2))),
        _ => attributes.push(("UIBaselineAdjustment", Value::Small(1))),
    }
    if element.attribute("adjustsFontSizeToFit") != Some("NO") {
        attributes.push(("UIAdjustsFontSizeToFit", Value::Empty));
    }
    let line_break = match element.attribute("lineBreakMode") {
        Some("wordWrap") => 0,
        Some("characterWrap") => 1,
        Some("clip") => 2,
        Some("headTruncation") => 3,
        Some("middleTruncation") => 5,
        _ => 4,
    };
    if line_break != 4 {
        attributes.push(("UILineBreakMode", Value::Small(line_break)));
    }
    attributes.push(("UITextAlignment", Value::Small(text_alignment(element))));
    attributes.push((
        "UIDisableUpdateTextColorOnTraitCollectionChange",
        if is_nil(element, "textColor") {
            Value::Flag
        } else {
            Value::Empty
        },
    ));
    Ok(())
}

/// `textAlignment`, as `NSTextAlignment`'s numbers.
fn text_alignment(element: &Element) -> u8 {
    match element.attribute("textAlignment") {
        Some("center") => 1,
        Some("right") => 2,
        Some("justified") => 3,
        Some("natural") => 4,
        _ => 0,
    }
}

fn button_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Vec<(&'static str, Value)>,
) -> Result<(), String> {
    // What the button shows in each state: one entry, for the normal one.
    let state = graph.add("NSNumber", vec![("NS.intval", Value::Small(0))]);
    let title = element
        .child("state")
        .and_then(|state| state.attribute("title"))
        .or_else(|| element.attribute("title"))
        .unwrap_or("Button");
    let title = graph.string(title);
    let colour = grey(graph, Some("blackColor"), 0.0, 1.0);
    let content = graph.add(
        "UIButtonContent",
        vec![
            ("UITitle", at(title)),
            ("UITitleColor", at(colour)),
            ("UIShadowColor", at(colour)),
        ],
    );
    let dictionary = graph.collection("NSMutableDictionary", &[state, content]);
    attributes.push(("UIButtonStatefulContent", at(dictionary)));
    attributes.push(("UIAdjustsImageWhenHighlighted", Value::Empty));
    attributes.push(("UIAdjustsImageWhenDisabled", Value::Empty));
    attributes.push(("UIButtonType", Value::Small(1)));
    let font = font_object(graph, element);
    attributes.push(("UIFont", at(font)));
    attributes.push(("UIButtonConfiguration", Value::Nil));
    Ok(())
}

fn text_field_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Vec<(&'static str, Value)>,
) -> Result<(), String> {
    let is = |name: &str| element.attribute(name) == Some("YES");
    if element.attribute("enabled") == Some("NO") {
        attributes.push(("UIDisabled", Value::Empty));
    }
    let vertical = choice(
        element,
        "contentVerticalAlignment",
        &["center", "top", "bottom", "fill"],
    )?;
    if let Some(alignment) = vertical {
        attributes.push(("UIContentVerticalAlignment", alignment.clone()));
        attributes.push(("UIContentVerticalAlignment2", alignment));
    }
    let horizontal = choice(
        element,
        "contentHorizontalAlignment",
        &["center", "left", "right", "fill", "leading", "trailing"],
    )?;
    attributes.extend(horizontal.map(|alignment| ("UIContentHorizontalAlignment", alignment)));

    let font = font_object(graph, element);
    attributes.push(("UIFont", at(font)));
    if let Some(placeholder) = element.attribute("placeholder") {
        attributes.push(("UIPlaceholder", at(graph.string(placeholder))));
    }
    attributes.push(("UITextAlignment", Value::Small(text_alignment(element))));
    if let Some(text) = element.attribute("text") {
        attributes.push(("UIText", at(graph.string(text))));
    }
    let colour = match colour_of(graph, element, "textColor")? {
        Some(colour) => colour,
        None => system_colour(graph, "labelColor")?,
    };
    attributes.push(("UITextColor", at(colour)));
    let border = choice(
        element,
        "borderStyle",
        &["none", "line", "bezel", "roundedRect"],
    )?;
    attributes.extend(border.map(|border| ("UIBorderStyle", border)));
    if is("clearsOnBeginEditing") {
        attributes.push(("UIClearsOnBeginEditing", Value::Empty));
    }
    if element.attribute("adjustsFontSizeToFit") != Some("NO") {
        attributes.push(("UIAdjustsFontSizeToFit", Value::Empty));
    }
    let minimum = element
        .attribute("minimumFontSize")
        .and_then(|size| size.parse::<f32>().ok())
        .filter(|size| *size > 0.0);
    attributes.extend(minimum.map(|size| ("UIMinimumFontSize", Value::Number(size))));
    let clear_button = choice(
        element,
        "clearButtonMode",
        &["never", "whileEditing", "unlessEditing", "always"],
    )?;
    attributes.extend(clear_button.map(|mode| ("UIClearButtonMode", mode)));
    attributes.push(("UIClearButtonOffset", point(3.0, 1.0)));
    if let Some(traits) = element.child("textInputTraits") {
        text_input_traits(graph, traits, attributes)?;
    }
    attributes.push((
        "UIDisableTextColorUpdateOnTraitCollectionChange",
        Value::Empty,
    ));
    if element.attribute("borderStyle") == Some("roundedRect") {
        attributes.push(("UIRoundedRectBackgroundCornerRadius", Value::Double(0.0)));
    }
    Ok(())
}

/// Which keyboard a text field gets, and what it does to what is typed.
fn text_input_traits(
    graph: &mut Graph,
    traits: &Element,
    attributes: &mut Vec<(&'static str, Value)>,
) -> Result<(), String> {
    const THREE_WAY: &[&str] = &["default", "no", "yes"];
    let is_secure = traits.attribute("secureTextEntry") == Some("YES");
    let add = |attributes: &mut Vec<_>, name, key, choices: &[&str]| {
        choice(traits, name, choices)
            .map(|value| attributes.extend(value.map(|value| (key, value))))
    };
    for (name, key, choices) in [
        (
            "autocapitalizationType",
            "UIAutocapitalizationType",
            ["none", "words", "sentences", "allCharacters"].as_slice(),
        ),
        ("autocorrectionType", "UIAutocorrectionType", THREE_WAY),
        ("spellCheckingType", "UISpellCheckingType", THREE_WAY),
        (
            "keyboardAppearance",
            "UIKeyboardAppearance",
            &["default", "alert|dark", "light"],
        ),
        (
            "keyboardType",
            "UIKeyboardType",
            &[
                "default",
                "alphabet",
                "numbersAndPunctuation",
                "URL",
                "numberPad",
                "phonePad",
                "namePhonePad",
                "emailAddress",
                "decimalPad",
                "twitter",
                "webSearch",
                "ASCIICapableNumberPad",
            ],
        ),
        (
            "returnKeyType",
            "UIReturnKeyType",
            &[
                "default",
                "go",
                "google",
                "join",
                "next",
                "route",
                "search",
                "send",
                "yahoo",
                "done",
                "emergencyCall",
                "continue",
            ],
        ),
    ] {
        if name == "autocorrectionType" && is_secure {
            // A password is not corrected, whatever the document says.
            attributes.push((key, Value::Small(1)));
            continue;
        }
        add(attributes, name, key, choices)?;
    }
    if traits.attribute("enablesReturnKeyAutomatically") == Some("YES") {
        attributes.push(("UIEnablesReturnKeyAutomatically", Value::Empty));
    }
    if is_secure {
        attributes.push(("UISecureTextEntry", Value::Empty));
    }
    if let Some(content) = traits.attribute("textContentType") {
        attributes.push(("UITextContentType", at(graph.string(content))));
    }
    for (name, key) in [
        ("smartInsertDeleteType", "UITextSmartInsertDeleteType"),
        ("smartQuotesType", "UITextSmartQuotesType"),
        ("smartDashesType", "UITextSmartDashesType"),
    ] {
        add(attributes, name, key, THREE_WAY)?;
    }
    if is_secure {
        attributes.push(("UITextInlinePredictionType", Value::Small(1)));
    }
    Ok(())
}

/// The position of an attribute's value among its choices, where `|` separates two
/// names of one, unless it is the first,
/// which is what an object has already.
fn choice(element: &Element, name: &str, choices: &[&str]) -> Result<Option<Value>, String> {
    let Some(value) = element.attribute(name) else {
        return Ok(None);
    };
    match choices
        .iter()
        .position(|choice| choice.split('|').any(|name| name == value))
    {
        Some(0) => Ok(None),
        Some(position) => Ok(Some(Value::Small(position as u8))),
        None => Err(format!("{name}=\"{value}\" is not supported yet")),
    }
}

fn image_view_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Vec<(&'static str, Value)>,
) {
    if let Some(image) = element.attribute("image") {
        let name = graph.string(image);
        let placeholder = graph.add("UIImageNibPlaceholder", vec![("NS.bytes", at(name))]);
        attributes.push(("UIImage", at(placeholder)));
    }
}

/// `contentMode="left"` and friends, as UIRuntime's numbers.
fn content_mode(element: &Element) -> u8 {
    match element.attribute("contentMode") {
        Some("scaleAspectFit") => 1,
        Some("scaleAspectFill") => 2,
        Some("redraw") => 3,
        Some("center") => 4,
        Some("top") => 5,
        Some("bottom") => 6,
        Some("left") => 7,
        Some("right") => 8,
        Some("topLeft") => 9,
        Some("topRight") => 10,
        Some("bottomLeft") => 11,
        Some("bottomRight") => 12,
        _ => 0,
    }
}

/// The font an element asks for, defaulting to the system font at 17.
fn font_object(graph: &mut Graph, element: &Element) -> usize {
    let description = element.child("fontDescription");
    let point_size = description
        .and_then(|d| d.attribute("pointSize"))
        .and_then(|size| size.parse::<f64>().ok())
        .unwrap_or(17.0);
    let name = description
        .and_then(|d| d.attribute("name"))
        .unwrap_or(".SFUI-Regular");
    let name = graph.string(name);

    // The descriptor's attributes: which usage the font is for, and its size.
    let entries = [
        graph.string("NSCTFontUIUsageAttribute"),
        graph.string("CTFontRegularUsage"),
        graph.string("NSFontSizeAttribute"),
        graph.add("NSNumber", vec![("NS.dblval", Value::Double(point_size))]),
    ];
    let descriptor_attributes = graph.collection("NSDictionary", &entries);
    let descriptor = graph.add(
        "UIFontDescriptor",
        vec![
            ("UIFontDescriptorAttributes", at(descriptor_attributes)),
            ("UIFontDescriptorOptions", number(0x8000_8404)),
        ],
    );
    graph.add(
        "UIFont",
        vec![
            ("UIFontName", at(name)),
            ("UIFontDescriptor", at(descriptor)),
            ("UIFontPointSize", Value::Double(point_size)),
            ("UIFontTextStyleForScaling", Value::Nil),
            ("UIFontPointSizeForScaling", Value::Double(0.0)),
            ("UIFontMaximumPointSizeAfterScaling", Value::Double(0.0)),
            ("UIFontTraits", Value::Small(0)),
            ("UISystemFont", Value::Empty),
            ("NSName", at(name)),
            ("NSSize", Value::Double(point_size)),
        ],
    )
}

// ---- Colours ----

/// Whether an element says a property is nil, rather than saying nothing.
fn is_nil(element: &Element, key: &str) -> bool {
    element
        .children_named("nil")
        .any(|nil| nil.attribute("key") == Some(key))
}

/// The colour an element gives a property, if it gives one.
fn colour_of(graph: &mut Graph, element: &Element, key: &str) -> Result<Option<usize>, String> {
    let Some(colour) = element
        .children_named("color")
        .find(|colour| colour.attribute("key") == Some(key))
    else {
        return Ok(None);
    };
    if let Some(name) = colour.attribute("systemColor") {
        return Ok(Some(system_colour(graph, name)?));
    }
    colour_object(graph, colour, None).map(Some)
}

/// A colour given by its components, and the name the system resolves it by.
fn colour_object(graph: &mut Graph, colour: &Element, name: Option<&str>) -> Result<usize, String> {
    let alpha = number_attribute(colour, "alpha")?.unwrap_or(1.0);
    if let Some(white) = number_attribute(colour, "white")? {
        let name = name.or(match (white, alpha) {
            (1.0, 1.0) => Some("whiteColor"),
            (0.0, 1.0) => Some("blackColor"),
            (0.0, 0.0) => Some("clearColor"),
            _ => None,
        });
        return Ok(grey(graph, name, white, alpha));
    }
    let (Some(red), Some(green), Some(blue)) = (
        number_attribute(colour, "red")?,
        number_attribute(colour, "green")?,
        number_attribute(colour, "blue")?,
    ) else {
        let key = colour.attribute("key").unwrap_or("colour");
        return Err(format!("the {key} is of a kind that is not supported yet"));
    };
    let mut attributes = colour_name(graph, name);
    attributes.push(("UIColorComponentCount", Value::Small(4)));
    component(&mut attributes, "UIRed", "UIRed-Double", red);
    component(&mut attributes, "UIGreen", "UIGreen-Double", green);
    component(&mut attributes, "UIBlue", "UIBlue-Double", blue);
    component(&mut attributes, "UIAlpha", "UIAlpha-Double", alpha);
    attributes.push(("NSRGB", components(&[red, green, blue], alpha)));
    attributes.push(("NSColorSpace", Value::Small(2)));
    Ok(graph.add("UIColor", attributes))
}

fn colour_name(graph: &mut Graph, name: Option<&str>) -> Vec<(&'static str, Value)> {
    name.map(|name| ("UISystemColorName", at(graph.string(name))))
        .into_iter()
        .collect()
}

/// A colour the system knows by name, with the components the document's
/// resources give it. The name is what the system resolves; a colour the document
/// does not describe is black to anything that only reads components.
fn system_colour(graph: &mut Graph, name: &str) -> Result<usize, String> {
    let described = graph.context.resources.and_then(|resources| {
        resources
            .children_named("systemColor")
            .find(|colour| colour.attribute("name") == Some(name))
            .and_then(|colour| colour.child("color"))
    });
    match described {
        Some(colour) => colour_object(graph, colour, Some(name)),
        None => Ok(grey(graph, Some(name), 0.0, 1.0)),
    }
}

fn grey(graph: &mut Graph, name: Option<&str>, white: f64, alpha: f64) -> usize {
    let mut attributes = colour_name(graph, name);
    attributes.push(("UIColorComponentCount", Value::Small(2)));
    component(&mut attributes, "UIWhite", "UIWhite-Double", white);
    component(&mut attributes, "UIAlpha", "UIAlpha-Double", alpha);
    attributes.push(("NSWhite", components(&[white], alpha)));
    attributes.push(("NSColorSpace", Value::Small(4)));
    graph.add("UIColor", attributes)
}

/// Whether two numbers are the same one. A margin of error would be wrong here:
/// `ibtool` leaves a value out only when nothing is lost by it.
#[expect(clippy::float_cmp, reason = "the values must be exactly equal")]
fn same(a: f64, b: f64) -> bool {
    a == b
}

/// One colour component: in single precision, and to ten decimals when that loses
/// some.
fn component(
    attributes: &mut Vec<(&'static str, Value)>,
    key: &'static str,
    exact_key: &'static str,
    value: f64,
) {
    attributes.push((key, Value::Number(value as f32)));
    if !same(f64::from(value as f32), value) {
        attributes.push((exact_key, Value::Double((value * 1e10).round() / 1e10)));
    }
}

/// Colour components as text, to three significant digits, with the alpha only
/// when the colour is not solid.
fn components(values: &[f64], alpha: f64) -> Value {
    let mut parts: Vec<String> = values.iter().copied().map(three_digits).collect();
    if !same(alpha, 1.0) {
        parts.push(three_digits(alpha));
    }
    Value::Bytes(parts.join(" ").into_bytes())
}

fn three_digits(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let decimals = (2.0 - value.abs().log10().floor()).max(0.0);
    let scale = 10f64.powf(decimals);
    format!("{}", (value * scale).round() / scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::xml;

    fn source(name: &str) -> Element {
        let path = crate::test_fixtures::fixture("StoryboardSample").join(name);
        let text = std::fs::read_to_string(path).expect("read the sample");
        xml::parse(&text).expect("parses")
    }

    fn sample() -> Element {
        source("Main.storyboard")
    }

    #[test]
    fn a_storyboard_compiles_to_a_catalogue_and_two_nibs() {
        let compiled = compile(&sample(), "Main", None).expect("compiles");
        let names: Vec<&str> = compiled.files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "UIViewController-VC-1.nib",
                "VC-1-view-V-1.nib",
                "Info.plist"
            ]
        );

        // The nibs parse back, and the view nib holds the label's text.
        let view = compiled
            .files
            .iter()
            .find(|f| f.name.contains("view"))
            .unwrap();
        let nib = Nib::parse(&view.bytes).expect("the view nib parses");
        assert!(nib.values.iter().any(|attribute| {
            matches!(&attribute.value, Value::Bytes(bytes) if bytes == b"From a storyboard")
        }));
        assert!(nib.classes.iter().any(|entry| entry.name == "UILabel"));

        let controller = &compiled.files[0];
        let nib = Nib::parse(&controller.bytes).expect("the controller nib parses");
        assert!(
            nib.classes
                .iter()
                .any(|entry| entry.name == "UIClassSwapper")
        );
    }

    #[test]
    fn the_catalogue_plist_names_the_entry_point() {
        let compiled = compile(&sample(), "Main", None).expect("compiles");
        let plist = compiled
            .files
            .iter()
            .find(|file| file.name == "Info.plist")
            .unwrap();
        let text = String::from_utf8(plist.bytes.clone()).unwrap();
        assert!(text.contains("UIStoryboardDesignatedEntryPointIdentifier"));
        assert!(text.contains("UIViewController-VC-1"));
    }

    #[test]
    fn a_view_carries_its_frame_and_centre() {
        let compiled = compile(&sample(), "Main", None).expect("compiles");
        let view = compiled
            .files
            .iter()
            .find(|f| f.name.contains("view"))
            .unwrap();
        let nib = Nib::parse(&view.bytes).expect("parses");
        let rects: Vec<(f64, f64)> = nib
            .values
            .iter()
            .filter_map(|attribute| match &attribute.value {
                // 0x07 then four little-endian doubles.
                Value::Bytes(bytes) if bytes.first() == Some(&0x07) && bytes.len() == 33 => {
                    let width = f64::from_le_bytes(bytes[17..25].try_into().unwrap());
                    let height = f64::from_le_bytes(bytes[25..33].try_into().unwrap());
                    Some((width, height))
                }
                _ => None,
            })
            .collect();
        // The view fills the screen; the label inside it is its own rectangle.
        assert!(
            rects.contains(&(393.0, 852.0)),
            "no full-screen view: {rects:?}"
        );
        assert!(
            rects.contains(&(353.0, 40.0)),
            "no label rectangle: {rects:?}"
        );
    }

    /// Everything a nib holds, one line for each object, in an order that does not
    /// depend on how the constraints and the segues were listed.
    ///
    /// `ibtool` sorts a view's constraints by a rule of its own, which says nothing
    /// about the layout they describe, and the connections of a controller's segues
    /// by another. So they are sorted here by what they say,
    /// and the objects numbered again from the root.
    fn contents(nib: &Nib) -> Vec<String> {
        let text = |index: i32| {
            let object = &nib.objects[index as usize];
            match (nib.class_of(object), nib.attributes_of(object).first()) {
                (Some("NSString"), Some(attribute)) => format!("{:?}", attribute.value),
                (Some("UILayoutGuide"), Some(owner)) => format!("guide of {:?}", owner.value),
                _ => format!("{index}"),
            }
        };
        let describe = |index: i32| -> String {
            let object = &nib.objects[index as usize];
            let attributes = nib.attributes_of(object).iter();
            attributes
                .map(|attribute| {
                    let key = &nib.keys[attribute.key as usize];
                    match attribute.value {
                        Value::Integer(index) => format!("{key} {} ", text(index)),
                        ref value => format!("{key} {value:?} "),
                    }
                })
                .collect()
        };
        // A constraint, or the connection that gives a segue its controller.
        let is_unordered = |value: &Value| {
            let Value::Integer(index) = value else {
                return false;
            };
            match nib.class_of(&nib.objects[*index as usize]) {
                Some("NSLayoutConstraint") => true,
                Some("UIRuntimeOutletConnection") => {
                    describe(*index).contains(&format!("{:?}", b"viewController"))
                }
                _ => false,
            }
        };

        let mut graph = Graph {
            context: Context {
                resources: None,
                module: None,
                scenes: &[],
            },
            objects: Vec::new(),
            ids: BTreeMap::new(),
        };
        for object in &nib.objects {
            let class = nib.class_of(object).expect("a class");
            let mut attributes: Vec<(&'static str, Value)> = nib
                .attributes_of(object)
                .iter()
                .map(|attribute| {
                    let key = nib.keys[attribute.key as usize].clone();
                    (&*key.leak(), attribute.value.clone())
                })
                .collect();
            if class.ends_with("Array") {
                let mut sorted: Vec<Value> = attributes
                    .iter()
                    .map(|(_, value)| value.clone())
                    .filter(|value| is_unordered(value))
                    .collect();
                sorted.sort_by_key(|value| match value {
                    Value::Integer(index) => describe(*index),
                    _ => unreachable!("only objects are sorted"),
                });
                let mut sorted = sorted.into_iter();
                for (_, value) in &mut attributes {
                    if is_unordered(value) {
                        *value = sorted.next().expect("as many as were taken out");
                    }
                }
            }
            graph.objects.push(Node {
                class: class.to_string(),
                attributes,
            });
        }

        let nib = graph.nib();
        nib.objects
            .iter()
            .enumerate()
            .map(|(index, object)| {
                let mut line = format!("{index} {}", nib.class_of(object).expect("a class"));
                for attribute in nib.attributes_of(object) {
                    let key = &nib.keys[attribute.key as usize];
                    line += &match &attribute.value {
                        Value::Bytes(bytes) => format!("  {key}={}", bytes.escape_ascii()),
                        value => format!("  {key}={value:?}"),
                    };
                }
                line
            })
            .collect()
    }

    /// Check one compiled file against what `ibtool` wrote for the same source.
    fn assert_same_as_ibtool(compiled: &CompiledStoryboard, name: &str, oracle: &str) {
        let file = compiled
            .files
            .iter()
            .find(|file| file.name == name)
            .unwrap_or_else(|| panic!("{name} was not compiled"));
        let ours = contents(&Nib::parse(&file.bytes).expect("our nib parses"));
        let theirs = contents(&compiled_by_ibtool(oracle));
        for (mine, expected) in ours.iter().zip(&theirs) {
            assert_eq!(mine, expected, "{oracle}: ours is first, ibtool's second");
        }
        assert_eq!(ours.len(), theirs.len(), "{oracle}: object count differs");
    }

    /// The oracle: what `ibtool` compiles this storyboard into, kept as a fixture.
    fn compiled_by_ibtool(name: &str) -> Nib {
        let bytes =
            std::fs::read(crate::test_fixtures::fixture("StoryboardSample/compiled").join(name))
                .unwrap_or_else(|error| panic!("read {name}: {error}"));
        Nib::parse(&bytes).expect("ibtool's nib parses")
    }

    #[test]
    fn a_compiled_storyboard_has_the_shape_ibtool_gives_it() {
        // Comparing against the compiler's own output is the only oracle worth
        // trusting here: the format is what it is because UIKit reads it.
        let compiled = compile(&sample(), "Main", None).expect("compiles");
        for name in ["UIViewController-VC-1.nib", "VC-1-view-V-1.nib"] {
            assert_same_as_ibtool(&compiled, name, name);
        }
        let labels = compile(&source("Labels.storyboard"), "Labels", None).expect("compiles");
        let view = &labels.files[1].name;
        assert_same_as_ibtool(&labels, view, "Labels-view.nib");
    }

    #[test]
    fn compiled_constraints_are_the_ones_ibtool_writes() {
        // A constraint of every kind: each relation, priorities, ratios, margins,
        // standard spacing, nested views, safe areas used and unused, and one that
        // Interface Builder keeps out of the build.
        let compiled = compile(&source("Constraints.storyboard"), "Main", None).expect("compiles");
        assert_same_as_ibtool(&compiled, "VC-1-view-V-1.nib", "Constraints-view.nib");
        let xib = compile(&source("Constraints.xib"), "Constraints", None).expect("compiles");
        assert_same_as_ibtool(&xib, "Constraints.nib", "Constraints.nib");
    }

    fn xib() -> Element {
        source("View.xib")
    }

    #[test]
    fn a_xib_compiles_to_one_nib() {
        let compiled = compile(&xib(), "View", None).expect("compiles");
        assert_eq!(compiled.files.len(), 1, "a xib is one nib");
        assert_eq!(compiled.files[0].name, "View.nib");

        let nib = Nib::parse(&compiled.files[0].bytes).expect("parses back");
        let classes: Vec<&str> = nib
            .classes
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert!(classes.contains(&"UIView"), "{classes:?}");
        assert!(classes.contains(&"UILabel"));
        // The two placeholders a xib always declares.
        let identifiers: Vec<&str> = nib
            .values
            .iter()
            .filter_map(|attribute| match &attribute.value {
                Value::Bytes(bytes) => std::str::from_utf8(bytes).ok(),
                _ => None,
            })
            .collect();
        assert!(identifiers.contains(&"IBFilesOwner"), "{identifiers:?}");
        assert!(identifiers.contains(&"IBFirstResponder"));
    }

    #[test]
    fn a_compiled_xib_has_the_shape_ibtool_gives_it() {
        // The oracle again: what ibtool wrote for the same xib.
        let compiled = compile(&xib(), "View", None).expect("compiles");
        assert_same_as_ibtool(&compiled, "View.nib", "View.nib");
    }

    #[test]
    fn a_storyboard_using_something_unsupported_is_refused() {
        let text = "<document initialViewController=\"V-1\"><scenes><scene><objects>\
                    <viewController id=\"V-1\"><view id=\"WV-1\"><subviews>\
                    <datePicker id=\"D-1\"/></subviews></view></viewController>\
                    </objects></scene></scenes></document>";
        let document = xml::parse(text).expect("parses");
        let error = compile(&document, "Main", None).expect_err("a date picker is not supported");
        assert!(error.contains("datePicker"), "unhelpful error: {error}");
    }

    /// Why a storyboard is refused: one scene, with these in its view and in its
    /// controller, and these scenes after it.
    fn refusal(in_view: &str, in_controller: &str, scenes: &str) -> String {
        let text = format!(
            "<document initialViewController=\"V-1\"><scenes><scene><objects>\
             <viewController id=\"V-1\"><view key=\"view\" id=\"WV-1\">{in_view}</view>\
             {in_controller}</viewController></objects></scene>{scenes}</scenes></document>"
        );
        let document = xml::parse(&text).expect("parses");
        compile(&document, "Main", None).expect_err("is refused")
    }

    #[test]
    fn what_is_not_compiled_is_refused_by_name() {
        let segue = |attributes: &str| {
            let segue = format!("<segue id=\"S-1\" destination=\"V-1\" {attributes}/>");
            refusal("", &format!("<connections>{segue}</connections>"), "")
        };
        let from = |view: &str| {
            let segue = "<segue id=\"S-1\" destination=\"V-1\" kind=\"show\"/>";
            let view = format!("<{view} id=\"T-1\"><connections>{segue}</connections></{view}>");
            refusal(&format!("<subviews>{view}</subviews>"), "", "")
        };
        for (error, name) in [
            (
                refusal("<variation key=\"default\"/>", "", ""),
                "<variation>",
            ),
            (
                refusal("", "<tabBarItem key=\"tabBarItem\"/>", ""),
                "<tabBarItem>",
            ),
            (segue("kind=\"popoverPresentation\""), "popoverPresentation"),
            (segue("kind=\"custom\""), "class"),
            (segue("kind=\"unwind\""), "action"),
            (from("label"), "<label>"),
            (
                refusal(
                    "<subviews><textField id=\"T-1\" borderStyle=\"odd\"/></subviews>",
                    "",
                    "",
                ),
                "borderStyle=\"odd\"",
            ),
        ] {
            assert!(error.contains(name), "unhelpful error: {error}");
        }
    }

    #[test]
    fn a_segue_that_leads_nowhere_is_refused() {
        let error = refusal(
            "",
            "<connections><segue id=\"S-1\" kind=\"show\" destination=\"GONE\"/></connections>",
            "",
        );
        assert!(error.contains("GONE"), "unhelpful error: {error}");
    }

    #[test]
    fn a_navigation_controller_without_a_root_is_refused() {
        let lead =
            "<connections><segue id=\"S-1\" kind=\"show\" destination=\"N-1\"/></connections>";
        let bar = "<navigationBar key=\"navigationBar\" id=\"B-1\"/>";
        let navigation = |relationship: &str| {
            format!(
                "<scene><objects><navigationController id=\"N-1\">{bar}{relationship}\
                 </navigationController></objects></scene>"
            )
        };
        let error = refusal("", lead, &navigation(""));
        assert!(error.contains("root view controller"), "{error}");
        // One that holds itself would otherwise be compiled for ever.
        let itself = "<connections><segue id=\"S-2\" kind=\"relationship\" \
                      relationship=\"rootViewController\" destination=\"N-1\"/></connections>";
        let error = refusal("", lead, &navigation(itself));
        assert!(error.contains("holds another one"), "{error}");
    }

    #[test]
    fn text_fields_are_the_ones_ibtool_writes() {
        // Four fields, which between them set every attribute that is compiled.
        let compiled = compile(&source("Fields.storyboard"), "Fields", None).expect("compiles");
        assert_same_catalogue(&compiled, "Fields.storyboardc");
    }

    #[test]
    fn segues_are_the_ones_ibtool_writes() {
        // A navigation controller, and a segue of each kind: performed by a button,
        // by the program, by a container view, and back through an exit.
        let compiled =
            compile(&source("Segues.storyboard"), "Segues", Some("SceneApp")).expect("compiles");
        assert_same_catalogue(&compiled, "Segues.storyboardc");
    }

    /// Check every file of a storyboard against what `ibtool` wrote, and that there
    /// are no others.
    fn assert_same_catalogue(compiled: &CompiledStoryboard, oracle: &str) {
        let directory = crate::test_fixtures::fixture("StoryboardSample/compiled").join(oracle);
        let mut theirs: Vec<String> = std::fs::read_dir(&directory)
            .expect("the oracle")
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        let mut ours: Vec<String> = compiled
            .files
            .iter()
            .map(|file| file.name.clone())
            .collect();
        theirs.sort();
        ours.sort();
        assert_eq!(ours, theirs);
        for file in &compiled.files {
            if file.name.ends_with(".nib") {
                assert_same_as_ibtool(compiled, &file.name, &format!("{oracle}/{}", file.name));
                continue;
            }
            let ours = std::str::from_utf8(&file.bytes).expect("our plist is text");
            let ours = crate::formats::xmlplist::parse(ours).expect("our plist parses");
            let theirs = std::fs::read(directory.join(&file.name)).expect("the oracle");
            let theirs = crate::formats::bplist::parse(&theirs).expect("ibtool's plist parses");
            assert_eq!(sorted(&ours), sorted(&theirs), "{oracle}/{}", file.name);
        }
    }

    /// A plist with every dictionary in the order of its keys.
    fn sorted(plist: &crate::formats::plist::Plist) -> crate::formats::plist::Plist {
        use crate::formats::plist::{Plist, PlistDict};
        let Plist::Dict(dict) = plist else {
            return plist.clone();
        };
        let mut entries: Vec<(String, Plist)> = dict
            .entries()
            .iter()
            .map(|(key, value)| (key.clone(), sorted(value)))
            .collect();
        entries.sort_by(|(a, _), (b, _)| a.cmp(b));
        Plist::Dict(PlistDict::from_entries(entries))
    }

    #[test]
    fn every_scene_is_compiled_as_ibtool_does() {
        // A scene with outlets and actions, one with an identifier, one with no
        // view, and one that nothing leads to, which is left out. The first belongs
        // to the module being built, not to the one the document names.
        let compiled =
            compile(&source("Scenes.storyboard"), "Scenes", Some("SceneApp")).expect("compiles");
        assert_same_catalogue(&compiled, "Scenes.storyboardc");
    }
}

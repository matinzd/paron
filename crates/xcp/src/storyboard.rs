//! Compiling a `.storyboard` into a `.storyboardc`.
//!
//! A storyboard is XML; a compiled one is an `Info.plist` naming its entry point
//! and one nib per scene. A xib is XML too, and compiles to one nib. `xcp::nib`
//! writes the nibs — this builds the object graphs they hold, mirroring what
//! `ibtool` produces for the same file (see `docs/STORYBOARDS.md` for the
//! encoding each attribute uses).
//!
//! The subset is what a simple screen needs: a view controller with a view, and
//! views inside it — labels, buttons, text fields, image views — laid out with
//! frames or Auto Layout constraints, and the outlets that connect them. Segues
//! are not compiled yet, and a storyboard that uses them is refused rather than
//! compiled wrong.

use std::collections::{BTreeMap, BTreeSet};

use crate::nib::{Attribute, ClassEntry, Nib, Object, Value};
use crate::xml::Element;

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
    /// The entry point's nib name, which the catalogue's plist records.
    pub entry_point: String,
}

/// Compile a document: a storyboard has scenes, a xib has its objects at the top.
pub fn compile(document: &Element, name: &str) -> Result<CompiledStoryboard, String> {
    if document.child("scenes").is_none() {
        let nib = compile_xib(document)?;
        return Ok(CompiledStoryboard {
            files: vec![CompiledFile {
                name: format!("{name}.nib"),
                bytes: nib.write(),
            }],
            entry_point: String::new(),
        });
    }
    compile_storyboard(document)
}

/// Compile a xib into one nib.
///
/// A xib is a view and the placeholders that load it. Its nib holds no
/// connections and no layout guide: the loader takes the first view in the
/// top-level list as the owner's view, which is what `initWithNibName:` expects.
fn compile_xib(document: &Element) -> Result<Nib, String> {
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

    let mut graph = Graph::new(document.child("resources"));
    let proxies = proxies(&mut graph, &placeholders);
    let tree = view_tree(&mut graph, root, false)?;

    let mut outlets = Vec::new();
    collect_outlets(document, &mut outlets);
    outlets.sort_by_key(|(_, property, _)| *property);
    let mut connections = Vec::new();
    for (source, property, destination) in outlets {
        let (Some(&source), Some(&destination)) =
            (graph.ids.get(source), graph.ids.get(destination))
        else {
            return Err(format!(
                "the outlet '{property}' connects {source} to {destination}, which this \
                 cannot find"
            ));
        };
        connections.push(outlet(&mut graph, property, source, destination));
    }

    let mut top_level = proxies;
    top_level.push(tree.root);
    let mut objects = top_level.clone();
    objects.extend(tree.contents);
    Ok(graph.finish(&top_level, &objects, &connections))
}

/// Every `<outlet>` in a document, as (source id, property, destination id).
fn collect_outlets<'a>(element: &'a Element, out: &mut Vec<(&'a str, &'a str, &'a str)>) {
    if let Some(connections) = element.child("connections") {
        for outlet in connections.children_named("outlet") {
            if let (Some(property), Some(destination)) = (
                outlet.attribute("property"),
                outlet.attribute("destination"),
            ) {
                if let Some(source) = element.attribute("id") {
                    out.push((source, property, destination));
                }
            }
        }
    }
    for child in &element.children {
        collect_outlets(child, out);
    }
}

/// Compile a storyboard document.
fn compile_storyboard(document: &Element) -> Result<CompiledStoryboard, String> {
    if document.name != "document" {
        return Err(format!("expected a <document>, found <{}>", document.name));
    }

    let mut scenes = Vec::new();
    for scenes_element in document.children_named("scenes") {
        for scene in scenes_element.children_named("scene") {
            let objects = scene.child("objects").ok_or("a scene has no <objects>")?;
            let controller = objects
                .children
                .iter()
                .find(|child| child.name.ends_with("Controller"))
                .ok_or("a scene has no view controller")?;
            refuse_uncompiled(controller)?;
            scenes.push(controller);
        }
    }
    if scenes.is_empty() {
        return Err("the storyboard has no scenes".to_string());
    }

    let initial = document
        .attribute("initialViewController")
        .map(|id| id.to_string())
        .or_else(|| scenes[0].attribute("id").map(|id| id.to_string()))
        .ok_or("the entry point has no id")?;

    let mut files = Vec::new();
    let mut entry_point = None;
    for controller in &scenes {
        let id = controller.attribute("id").ok_or("a controller has no id")?;
        let class = controller_class(controller);
        let nib_name = format!("{class}-{id}");
        if id == initial {
            entry_point = Some(nib_name.clone());
        }
        let view_name = format!("{id}-view-{}", view_id(controller)?);
        files.push(CompiledFile {
            name: format!("{nib_name}.nib"),
            bytes: controller_nib(&class, &view_name).write(),
        });
        files.push(CompiledFile {
            name: format!("{view_name}.nib"),
            bytes: view_nib(controller, document.child("resources"))?.write(),
        });
    }
    let entry_point = entry_point.ok_or("the entry point names no scene")?;

    files.push(CompiledFile {
        name: "Info.plist".to_string(),
        bytes: catalogue_plist(&entry_point).into_bytes(),
    });
    Ok(CompiledStoryboard { files, entry_point })
}

/// Refuse a scene that uses something this does not compile.
///
/// Leaving a segue out gives a screen that cannot be reached, and a size-class
/// variation or a layout guide left out gives one that lays out wrong, so the
/// build stops instead. An outlet *is* compiled — it becomes a connection.
fn refuse_uncompiled(element: &Element) -> Result<(), String> {
    let refused = match element.name.as_str() {
        "connections" => element.children.iter().find(|child| child.name != "outlet"),
        "variation" | "layoutGuides" => Some(element),
        _ => None,
    };
    match refused {
        Some(refused) => Err(format!("<{}> is not supported yet", refused.name)),
        None => element.children.iter().try_for_each(refuse_uncompiled),
    }
}

/// The class a view controller element asks for: the stock one, or its
/// `customClass`.
fn controller_class(controller: &Element) -> String {
    match controller.attribute("customClass") {
        Some(class) => class.to_string(),
        None => match controller.name.as_str() {
            "viewController" => "UIViewController".to_string(),
            "tableViewController" => "UITableViewController".to_string(),
            "navigationController" => "UINavigationController".to_string(),
            "tabBarController" => "UITabBarController".to_string(),
            other => format!("UI{other}"),
        },
    }
}

fn view_id(controller: &Element) -> Result<&str, String> {
    controller
        .child("view")
        .and_then(|view| view.attribute("id"))
        .ok_or_else(|| "a view controller has no view".to_string())
}

/// The `Info.plist` that names the storyboard's entry point.
fn catalogue_plist(entry_point: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\
         \t<key>UIStoryboardDesignatedEntryPointIdentifier</key>\n\t<string>{entry_point}</string>\n\
         \t<key>UIStoryboardVersion</key>\n\t<integer>1</integer>\n\
         \t<key>UIViewControllerIdentifiersToNibNames</key>\n\t<dict>\n\
         \t\t<key>{entry_point}</key>\n\t\t<string>{entry_point}</string>\n\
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
    /// The document's `<resources>`, which say what a system colour looks like.
    resources: Option<&'a Element>,
    objects: Vec<Node>,
    /// The object each storyboard identifier became, for connections and
    /// constraints to resolve.
    ids: BTreeMap<String, usize>,
}

impl<'a> Graph<'a> {
    /// A graph holding the root, which is always object zero.
    fn new(resources: Option<&'a Element>) -> Graph<'a> {
        let mut graph = Graph {
            resources,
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
    /// which every place that uses it refers to.
    fn add(&mut self, class: &str, attributes: Vec<(&'static str, Value)>) -> usize {
        const SHARED: [&str; 6] = [
            "NSString",
            "NSNumber",
            "NSDictionary",
            "UIColor",
            "UIFont",
            "UIFontDescriptor",
        ];
        if SHARED.contains(&class) {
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
        let mut attributes = vec![("NSInlinedValue", Value::Empty)];
        attributes.extend(
            entries
                .iter()
                .map(|entry| ("UINibEncoderEmptyKey", at(*entry))),
        );
        self.add(class, attributes)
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

/// The controller's nib: a class swapper naming the view nib, the loader proxies,
/// and the two connections a scene needs.
fn controller_nib(class: &str, view_nib: &str) -> Nib {
    let mut graph = Graph::new(None);
    let mut top_level = proxies(
        &mut graph,
        &[
            ("IBFilesOwner", None),
            ("IBFirstResponder", None),
            ("UIStoryboardPlaceholder", None),
        ],
    );
    let (owner, storyboard) = (top_level[0], top_level[2]);

    let external = graph.collection("NSDictionary", &[]);
    let nib_name = graph.string(view_nib);
    let class_name = graph.string(class);
    let swapper = graph.add(
        "UIClassSwapper",
        vec![
            ("UIExternalObjectsTableForViewLoading", at(external)),
            ("UINibName", at(nib_name)),
            ("UIClassName", at(class_name)),
            ("UIOriginalClassName", at(class_name)),
        ],
    );
    top_level.push(swapper);

    // The storyboard itself, reachable from the controller, and the controller
    // the scene's view belongs to, set on the file's owner.
    let connections = [
        outlet(&mut graph, "storyboard", swapper, storyboard),
        outlet(&mut graph, "sceneViewController", owner, swapper),
    ];
    graph.finish(&top_level, &top_level, &connections)
}

/// The view's nib: the view tree, and the connection that gives the file's owner
/// its view.
fn view_nib(controller: &Element, resources: Option<&Element>) -> Result<Nib, String> {
    let mut graph = Graph::new(resources);
    let mut top_level = proxies(
        &mut graph,
        &[("IBFilesOwner", None), ("IBFirstResponder", None)],
    );
    let owner = top_level[0];

    let tree = view_tree(&mut graph, controller.child("view").ok_or("no view")?, true)?;
    top_level.push(tree.root);
    let mut objects = top_level.clone();
    objects.extend(tree.contents);
    let connections = [outlet(&mut graph, "view", owner, tree.root)];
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
    if let Some(class) = custom_class(element) {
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
/// class is found by its mangled name, which carries its module.
fn custom_class(element: &Element) -> Option<String> {
    let class = element.attribute("customClass")?;
    Some(match element.attribute("customModule") {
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
        "view" => "UIView",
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
    let font = font_object(graph, element);
    attributes.push(("UIFont", at(font)));
    let colour = match colour_of(graph, element, "textColor")? {
        Some(colour) => colour,
        None => system_colour(graph, "labelColor")?,
    };
    attributes.push(("UITextColor", at(colour)));
    if let Some(placeholder) = element.attribute("placeholder") {
        attributes.push(("UIPlaceholder", at(graph.string(placeholder))));
    }
    attributes.push(("UIBorderStyle", Value::Small(1)));
    attributes.push(("UITextAlignment", Value::Small(text_alignment(element))));
    attributes.push(("UIContentHorizontalAlignment", Value::Small(0)));
    attributes.push(("UIMinimumFontSize", Value::Double(17.0)));
    attributes.push(("UIAdjustsFontSizeToFit", Value::Empty));
    attributes.push((
        "UIDisableTextColorUpdateOnTraitCollectionChange",
        Value::Empty,
    ));
    Ok(())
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
    let described = graph.resources.and_then(|resources| {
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
    use crate::xml;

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
        let compiled = compile(&sample(), "Main").expect("compiles");
        let names: Vec<&str> = compiled.files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "UIViewController-VC-1.nib",
                "VC-1-view-V-1.nib",
                "Info.plist"
            ]
        );
        assert_eq!(compiled.entry_point, "UIViewController-VC-1");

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
        let compiled = compile(&sample(), "Main").expect("compiles");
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
        let compiled = compile(&sample(), "Main").expect("compiles");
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
    /// depend on how the constraints were listed.
    ///
    /// `ibtool` sorts a view's constraints by a rule of its own, which says nothing
    /// about the layout they describe. So they are sorted here by what they say,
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
        let is_constraint = |value: &Value| match value {
            Value::Integer(index) => {
                nib.class_of(&nib.objects[*index as usize]) == Some("NSLayoutConstraint")
            }
            _ => false,
        };

        let mut graph = Graph {
            resources: None,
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
                    .filter(|value| is_constraint(value))
                    .collect();
                sorted.sort_by_key(|value| match value {
                    Value::Integer(index) => describe(*index),
                    _ => unreachable!("only constraints are sorted"),
                });
                let mut sorted = sorted.into_iter();
                for (_, value) in &mut attributes {
                    if is_constraint(value) {
                        *value = sorted.next().expect("as many as were taken out");
                    }
                }
            }
            graph.add(class, attributes);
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
        let compiled = compile(&sample(), "Main").expect("compiles");
        for name in ["UIViewController-VC-1.nib", "VC-1-view-V-1.nib"] {
            assert_same_as_ibtool(&compiled, name, name);
        }
        let labels = compile(&source("Labels.storyboard"), "Labels").expect("compiles");
        let view = &labels.files[1].name;
        assert_same_as_ibtool(&labels, view, "Labels-view.nib");
    }

    #[test]
    fn compiled_constraints_are_the_ones_ibtool_writes() {
        // A constraint of every kind: each relation, priorities, ratios, margins,
        // standard spacing, nested views, safe areas used and unused, and one that
        // Interface Builder keeps out of the build.
        let compiled = compile(&source("Constraints.storyboard"), "Main").expect("compiles");
        assert_same_as_ibtool(&compiled, "VC-1-view-V-1.nib", "Constraints-view.nib");
        let xib = compile(&source("Constraints.xib"), "Constraints").expect("compiles");
        assert_same_as_ibtool(&xib, "Constraints.nib", "Constraints.nib");
    }

    fn xib() -> Element {
        source("View.xib")
    }

    #[test]
    fn a_xib_compiles_to_one_nib() {
        let compiled = compile(&xib(), "View").expect("compiles");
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
        let compiled = compile(&xib(), "View").expect("compiles");
        assert_same_as_ibtool(&compiled, "View.nib", "View.nib");
    }

    #[test]
    fn a_storyboard_using_something_unsupported_is_refused() {
        let text = "<document initialViewController=\"V-1\"><scenes><scene><objects>\
                    <viewController id=\"V-1\"><view id=\"WV-1\"><subviews>\
                    <datePicker id=\"D-1\"/></subviews></view></viewController>\
                    </objects></scene></scenes></document>";
        let document = xml::parse(text).expect("parses");
        let error = compile(&document, "Main").expect_err("a date picker is not supported");
        assert!(error.contains("datePicker"), "unhelpful error: {error}");
    }

    #[test]
    fn variations_and_segues_are_refused_by_name() {
        for (in_view, in_controller, name) in [
            ("<variation key=\"default\"/>", "", "variation"),
            (
                "",
                "<connections><segue id=\"S-1\"/></connections>",
                "segue",
            ),
            (
                "",
                "<connections><segue id=\"S-2\" kind=\"show\"/></connections>",
                "segue",
            ),
        ] {
            let text = format!(
                "<document initialViewController=\"V-1\"><scenes><scene><objects>\
                 <viewController id=\"V-1\"><view id=\"WV-1\">{in_view}</view>{in_controller}\
                 </viewController></objects></scene></scenes></document>"
            );
            let document = xml::parse(&text).expect("parses");
            let error = compile(&document, "Main").expect_err(name);
            assert!(
                error.contains(&format!("<{name}>")),
                "unhelpful error: {error}"
            );
        }
    }
}

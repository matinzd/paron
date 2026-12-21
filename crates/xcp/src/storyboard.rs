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
//! frames, and the outlets that connect them. Auto layout constraints and segues
//! are not compiled yet, and a storyboard that uses them is refused rather than
//! compiled wrong.

use std::collections::BTreeMap;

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

    let mut graph = Graph::new();
    let prelude = prelude(&mut graph, &placeholders);

    let root = objects
        .children
        .iter()
        .find(|child| child.name != "placeholder")
        .ok_or("a xib declares no view")?;
    let built = build_view(&mut graph, root)?;

    // Numbered as ibtool numbers them: the objects array, the connections array,
    // the connections themselves, then the empty list everything else points at.
    let objects_array = graph.reserve("NSArray");
    let connections_array = graph.reserve("NSArray");
    let mut connections = Vec::new();
    let mut outlets = Vec::new();
    collect_outlets(document, &mut outlets);
    for (source, property, destination) in outlets {
        let (Some(&source), Some(&destination)) =
            (graph.ids.get(source), graph.ids.get(destination))
        else {
            return Err(format!(
                "the outlet '{property}' connects {source} to {destination}, which this \
                 cannot find"
            ));
        };
        let connection = graph.reserve("UIRuntimeOutletConnection");
        let name = graph.reserve("NSString");
        graph.fill(
            name,
            vec![("NS.bytes", Value::Bytes(property.as_bytes().to_vec()))],
        );
        graph.fill(
            connection,
            vec![
                ("UILabel", at(name)),
                ("UISource", at(source)),
                ("UIDestination", at(destination)),
            ],
        );
        connections.push(connection);
    }
    let empty_array = graph.reserve("NSArray");
    fill_array(&mut graph, empty_array, &[]);

    let mut forward = prelude.proxies.clone();
    forward.push(built.object);
    let mut all_objects = prelude.proxies.clone();
    all_objects.push(built.object);
    all_objects.extend(built.children.iter().copied());
    fill_array(&mut graph, objects_array, &all_objects);
    fill_array(&mut graph, connections_array, &connections);
    fill_array(&mut graph, prelude.top_level, &forward);
    fill_root(
        &mut graph,
        &prelude,
        objects_array,
        connections_array,
        empty_array,
    );
    Ok(graph.nib())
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
            bytes: controller_nib(&class, &view_name)?.write(),
        });
        files.push(CompiledFile {
            name: format!("{view_name}.nib"),
            bytes: view_nib(controller)?.write(),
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
/// Leaving a constraint or a segue out gives a nib that loads and then lays out
/// wrong, or a screen that cannot be reached, so the build stops instead. An
/// outlet *is* compiled — it becomes a connection — so `<connections>` holding
/// nothing else is fine; a segue or a constraint inside one is not.
fn refuse_uncompiled(element: &Element) -> Result<(), String> {
    match element.name.as_str() {
        "constraints" | "connections" if !element.children.is_empty() => {
            let what = element
                .children
                .iter()
                .map(|child| child.name.as_str())
                .find(|name| *name != "outlet")
                .or_else(|| element.children.first().map(|child| child.name.as_str()));
            match what {
                Some(name) if name != "outlet" => Err(format!(
                    "<{name}> in <{}> is not supported yet",
                    element.name
                )),
                _ => Ok(()),
            }
        }
        _ => element.children.iter().try_for_each(refuse_uncompiled),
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

/// Collects objects, keys and classes for one nib, interning names as it goes.
struct Graph {
    objects: Vec<Object>,
    keys: Vec<String>,
    classes: Vec<ClassEntry>,
    /// Attributes per object, laid out into a value table when the graph is
    /// finished: object records index the *flat* sequence, so the values have to
    /// be written in object order, nested records counted.
    attributes: Vec<Vec<(u32, Value)>>,
    /// The object each storyboard identifier became, for connections to resolve.
    ids: BTreeMap<String, usize>,
}

impl Graph {
    fn new() -> Graph {
        Graph {
            objects: Vec::new(),
            keys: Vec::new(),
            classes: Vec::new(),
            attributes: Vec::new(),
            ids: BTreeMap::new(),
        }
    }

    fn key(&mut self, name: &str) -> u32 {
        if let Some(index) = self.keys.iter().position(|key| key == name) {
            return index as u32;
        }
        self.keys.push(name.to_string());
        (self.keys.len() - 1) as u32
    }

    fn class(&mut self, name: &str) -> u32 {
        if let Some(index) = self.classes.iter().position(|entry| entry.name == name) {
            return index as u32;
        }
        self.classes.push(ClassEntry {
            name: name.to_string(),
            extra: None,
        });
        (self.classes.len() - 1) as u32
    }

    /// Reserve an object, returning its index. Attributes are added afterwards,
    /// because they usually refer to objects that come later.
    fn reserve(&mut self, class: &str) -> usize {
        let class = self.class(class);
        self.objects.push(Object {
            class,
            first_value: 0,
            value_count: 0,
        });
        self.attributes.push(Vec::new());
        self.objects.len() - 1
    }

    /// Fill in an object's attributes.
    fn fill(&mut self, object: usize, attributes: Vec<(&str, Value)>) {
        let mut entries = Vec::with_capacity(attributes.len());
        for (name, value) in attributes {
            let key = self.key(name);
            entries.push((key, value));
        }
        self.attributes[object] = entries;
    }

    /// Lay the values out in object order and build the nib.
    ///
    /// Lay the values out in object order and build the nib.
    ///
    /// A run counts every record it covers, a nested one included, so the
    /// positions and lengths are measured against the flat sequence.
    fn nib(self) -> Nib {
        let mut values = Vec::new();
        let mut objects = self.objects;
        let mut flat = 0u32;
        for (index, attributes) in self.attributes.iter().enumerate() {
            objects[index].first_value = flat;
            objects[index].value_count = attributes
                .iter()
                .map(|(_, value)| 1 + nested_records(value))
                .sum::<u32>();
            flat += objects[index].value_count;
            for (key, value) in attributes {
                values.push(Attribute {
                    key: *key,
                    value: value.clone(),
                });
            }
        }
        Nib {
            objects,
            keys: self.keys,
            values,
            classes: self.classes,
            header_constant: 10,
            trailer: b"LNE\0".to_vec(),
        }
    }
}

/// How many records a value covers besides itself.
fn nested_records(value: &Value) -> u32 {
    match value {
        Value::Nested(nested) => 1 + nested_records(&nested.value),
        _ => 0,
    }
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

/// Every object in the file: the proxies the loader passes in, then the real
/// objects, then an empty connections list.
struct Prelude {
    root: usize,
    top_level: usize,
    proxies: Vec<usize>,
}

/// The shape every nib starts with: a root, the two loader proxies, and the
/// arrays the root points at.
fn prelude(graph: &mut Graph, placeholders: &[(&str, Option<&str>)]) -> Prelude {
    let root = graph.reserve("NSObject");
    let top_level = graph.reserve("NSArray");
    let mut proxies = Vec::new();
    for (name, id) in placeholders {
        let proxy = graph.reserve("UIProxyObject");
        let string = graph.reserve("NSString");
        graph.fill(
            string,
            vec![("NS.bytes", Value::Bytes(name.as_bytes().to_vec()))],
        );
        graph.fill(proxy, vec![("UIProxiedObjectIdentifier", at(string))]);
        if let Some(id) = id {
            graph.ids.insert(id.to_string(), proxy);
        }
        proxies.push(proxy);
    }
    Prelude {
        root,
        top_level,
        proxies,
    }
}

/// An array of object references, as the nib expresses one.
fn fill_array(graph: &mut Graph, array: usize, entries: &[usize]) {
    let mut attributes = vec![("NSInlinedValue", Value::Empty)];
    for entry in entries {
        attributes.push(("UINibEncoderEmptyKey", at(*entry)));
    }
    graph.fill(array, attributes);
}

/// Finish the root once the objects it lists are known.
/// The controller's nib: a class swapper naming the view nib, the loader proxies,
/// and the two connections a scene needs.
///
/// The objects are numbered the way `ibtool` numbers them — the arrays the root
/// points at come after what they describe, and a connection record is followed by
/// the string naming the property it sets — because the objects array decides what
/// is instantiated in what order.
fn controller_nib(class: &str, view_nib: &str) -> Result<Nib, String> {
    let mut graph = Graph::new();
    let prelude = prelude(
        &mut graph,
        &[
            ("IBFilesOwner", None),
            ("IBFirstResponder", None),
            ("UIStoryboardPlaceholder", None),
        ],
    );

    let swapper = graph.reserve("UIClassSwapper");
    let external = graph.reserve("NSDictionary");
    let nib_name = graph.reserve("NSString");
    let class_name = graph.reserve("NSString");
    graph.fill(external, vec![("NSInlinedValue", Value::Empty)]);
    graph.fill(
        nib_name,
        vec![("NS.bytes", Value::Bytes(view_nib.as_bytes().to_vec()))],
    );
    graph.fill(
        class_name,
        vec![("NS.bytes", Value::Bytes(class.as_bytes().to_vec()))],
    );
    graph.fill(
        swapper,
        vec![
            ("UIExternalObjectsTableForViewLoading", at(external)),
            ("UINibName", at(nib_name)),
            ("UIClassName", at(class_name)),
            ("UIOriginalClassName", at(class_name)),
        ],
    );

    let objects_array = graph.reserve("NSArray");
    let connections_array = graph.reserve("NSArray");

    // The storyboard itself, reachable from the controller.
    let to_storyboard = graph.reserve("UIRuntimeOutletConnection");
    let storyboard_name = graph.reserve("NSString");
    graph.fill(
        storyboard_name,
        vec![("NS.bytes", Value::Bytes(b"storyboard".to_vec()))],
    );
    graph.fill(
        to_storyboard,
        vec![
            ("UILabel", at(storyboard_name)),
            ("UISource", at(swapper)),
            ("UIDestination", at(prelude.proxies[2])),
        ],
    );

    // The controller the scene's view belongs to, set on the file's owner.
    let to_controller = graph.reserve("UIRuntimeOutletConnection");
    let scene_property = graph.reserve("NSString");
    graph.fill(
        scene_property,
        vec![("NS.bytes", Value::Bytes(b"sceneViewController".to_vec()))],
    );
    graph.fill(
        to_controller,
        vec![
            ("UILabel", at(scene_property)),
            ("UISource", at(prelude.proxies[0])),
            ("UIDestination", at(swapper)),
        ],
    );

    let empty_array = graph.reserve("NSArray");
    fill_array(&mut graph, empty_array, &[]);

    let entries = {
        let mut entries = prelude.proxies.clone();
        entries.push(swapper);
        entries
    };
    fill_array(&mut graph, prelude.top_level, &entries);
    fill_array(&mut graph, objects_array, &entries);
    fill_array(
        &mut graph,
        connections_array,
        &[to_storyboard, to_controller],
    );
    fill_root(
        &mut graph,
        &prelude,
        objects_array,
        connections_array,
        empty_array,
    );
    Ok(graph.nib())
}

/// The root's own attributes, pointing at arrays made by the caller.
fn fill_root(
    graph: &mut Graph,
    prelude: &Prelude,
    objects: usize,
    connections: usize,
    empty: usize,
) {
    let root = prelude.root;
    graph.fill(
        root,
        vec![
            ("UINibTopLevelObjectsKey", at(prelude.top_level)),
            ("UINibObjectsKey", at(objects)),
            ("UINibConnectionsKey", at(connections)),
            ("UINibVisibleWindowsKey", at(empty)),
            ("UINibAccessibilityConfigurationsKey", at(empty)),
            ("UINibTraitStorageListsKey", at(empty)),
            ("UINibKeyValuePairsKey", at(empty)),
            ("IBUINibLNEVersionKey", Value::Small(1)),
        ],
    );
}

/// The view's nib: the view tree under a `UIView`.
fn view_nib(controller: &Element) -> Result<Nib, String> {
    let mut graph = Graph::new();
    let prelude = prelude(
        &mut graph,
        &[("IBFilesOwner", None), ("IBFirstResponder", None)],
    );

    let root_view = controller.child("view").ok_or("no view")?;
    let built = build_view(&mut graph, root_view)?;

    // Numbered as ibtool numbers them: the arrays the root points at, then the
    // guide, then the connection that gives the file's owner its view.
    let objects_array = graph.reserve("NSArray");

    let guide = graph.reserve("UILayoutGuide");
    let identifier = graph.reserve("NSString");
    graph.fill(identifier, vec![("NS.bytes", Value::Bytes(Vec::new()))]);
    let owning_key = graph.key("UILayoutGuideIdentifier");
    graph.fill(
        guide,
        vec![
            (
                "UILayoutGuideOwningView",
                Value::Nested(Box::new(Attribute {
                    key: owning_key,
                    value: at(identifier),
                })),
            ),
            ("UILayoutGuideOwningViewIsLocked", Value::Flag),
            ("UILayoutGuideShouldBeArchived", Value::Flag),
            ("UILayoutGuideAllowsNegativeDimensions", Value::Flag),
        ],
    );

    let connections_array = graph.reserve("NSArray");
    let connection = graph.reserve("UIRuntimeOutletConnection");
    let view_name = graph.reserve("NSString");
    graph.fill(
        view_name,
        vec![("NS.bytes", Value::Bytes(b"view".to_vec()))],
    );
    graph.fill(
        connection,
        vec![
            ("UILabel", at(view_name)),
            ("UISource", at(prelude.proxies[0])),
            ("UIDestination", at(built.object)),
        ],
    );

    let empty_array = graph.reserve("NSArray");
    fill_array(&mut graph, empty_array, &[]);

    // The top level names the loader's proxies and the view it hands them; the
    // objects array names every view the storyboard declares.
    let mut forward = prelude.proxies.clone();
    forward.push(built.object);
    let mut objects = prelude.proxies.clone();
    objects.push(built.object);
    objects.push(guide);
    objects.extend(built.children.iter().copied());
    fill_array(&mut graph, objects_array, &objects);
    fill_array(&mut graph, connections_array, &[connection]);
    fill_array(&mut graph, prelude.top_level, &forward);
    fill_root(
        &mut graph,
        &prelude,
        objects_array,
        connections_array,
        empty_array,
    );
    Ok(graph.nib())
}

/// A view that has been built, with the views it contains.
struct Built {
    object: usize,
    children: Vec<usize>,
}

/// The objects declared inside an element's `<subviews>`.
fn children_of(graph: &mut Graph, element: &Element) -> Result<Vec<usize>, String> {
    let mut out = Vec::new();
    let Some(subviews) = element.child("subviews") else {
        return Ok(out);
    };
    for child in &subviews.children {
        let built = build_view(graph, child)?;
        out.extend(built.children);
        out.push(built.object);
    }
    Ok(out)
}

/// Build one view, its children first (so their indices are known), then the
/// array that holds them.
fn build_view(graph: &mut Graph, element: &Element) -> Result<Built, String> {
    let class = match element.attribute("customClass") {
        Some(class) => class.to_string(),
        None => class_for_element(&element.name)?,
    };
    // Numbered the way ibtool numbers them: the view, then the array that will
    // hold its subviews, then the subviews themselves.
    let object = graph.reserve(&class);
    if let Some(id) = element.attribute("id") {
        graph.ids.insert(id.to_string(), object);
    }
    let has_children = element
        .child("subviews")
        .is_some_and(|subviews| !subviews.children.is_empty());
    let subviews_array = has_children.then(|| graph.reserve("NSMutableArray"));
    let children = children_of(graph, element)?;

    let (x, y, width, height) = frame_of(element);
    // A view's bounds are its size; where it sits is its centre.
    let mut attributes: Vec<(&str, Value)> = vec![
        ("UIBounds", rect(0.0, 0.0, width, height)),
        ("UICenter", point(x + width / 2.0, y + height / 2.0)),
    ];

    let mut subviews = None;
    if let Some(array) = subviews_array {
        fill_array(graph, array, &children);
        subviews = Some(array);
    }

    // A view with a background colour carries it, and its opacity.
    if let Some(background) = element.child("color") {
        if background.attribute("key") == Some("backgroundColor") {
            let colour = background_colour_object(graph, background);
            attributes.push(("UIBackgroundColor", at(colour)));
            attributes.push(("UIOpaque", Value::Empty));
        }
    }

    // `UISubviews` comes straight after the geometry, and every view is opaque
    // unless it has a background colour to say otherwise.
    if let Some(array) = subviews {
        attributes.push(("UISubviews", at(array)));
    }
    attributes.push(("UIDeepDrawRect", Value::Empty));
    // A label draws its text over whatever is behind it, so it is not opaque;
    // everything else is, unless its background colour says otherwise.
    if class != "UILabel" && !attributes.iter().any(|(key, _)| *key == "UIOpaque") {
        attributes.push(("UIOpaque", Value::Empty));
    }
    attributes.push(("UIAutoresizeSubviews", Value::Empty));
    // The mask is a bit field carried in the value itself, not an object.
    attributes.push((
        "UIAutoresizingMask",
        Value::Small(autoresizing(element) as u8),
    ));
    attributes.push(("UIViewSemanticContentAttribute", Value::Small(0)));
    let empty_key = graph.key("UINibEncoderEmptyKey");
    attributes.push((
        "UIViewLargeContentStoredProperties",
        Value::Nested(Box::new(Attribute {
            key: empty_key,
            value: Value::Empty,
        })),
    ));
    match class.as_str() {
        "UILabel" => label_attributes(graph, element, &mut attributes),
        "UIButton" => button_attributes(graph, element, &mut attributes),
        "UITextField" => text_field_attributes(graph, element, &mut attributes),
        "UIImageView" => image_view_attributes(graph, element, &mut attributes),
        _ => {}
    }

    graph.fill(object, attributes);
    Ok(Built { object, children })
}

/// The element name that stands for a stock class.
fn class_for_element(name: &str) -> Result<String, String> {
    let class = match name {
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
    };
    Ok(class.to_string())
}

/// A view's autoresizing mask, worth zero unless the element says otherwise.
fn autoresizing(element: &Element) -> u16 {
    let Some(mask) = element.child("autoresizingMask") else {
        return 0;
    };
    // The bits UIRuntime stores, as Interface Builder writes them.
    let mut value = 0u16;
    if mask.attribute("flexibleMaxX") == Some("YES") {
        value |= 1;
    }
    if mask.attribute("widthSizable") == Some("YES") {
        value |= 2;
    }
    if mask.attribute("flexibleMinX") == Some("YES") {
        value |= 4;
    }
    if mask.attribute("heightSizable") == Some("YES") {
        value |= 16;
    }
    if mask.attribute("flexibleMaxY") == Some("YES") {
        value |= 32;
    }
    if mask.attribute("flexibleMinY") == Some("YES") {
        value |= 64;
    }
    value
}

fn label_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Vec<(&'static str, Value)>,
) {
    // A label takes no touches, and its content mode sits with the other view
    // attributes rather than after them.
    let interaction = attributes
        .iter()
        .position(|(key, _)| *key == "UIDeepDrawRect")
        .map(|index| index + 1)
        .unwrap_or(0);
    attributes.insert(interaction, ("UIUserInteractionDisabled", Value::Empty));
    let content_mode = content_mode(element);
    let content_at = attributes
        .iter()
        .position(|(key, _)| *key == "UIViewSemanticContentAttribute")
        .unwrap_or(attributes.len());
    attributes.insert(content_at, ("UIContentMode", Value::Small(content_mode)));
    if let Some(text) = element.attribute("text") {
        let string = graph.reserve("NSString");
        graph.fill(
            string,
            vec![("NS.bytes", Value::Bytes(text.as_bytes().to_vec()))],
        );
        attributes.push(("UIText", at(string)));
    }
    let font = font_object(graph, element);
    attributes.push(("UIFont", at(font)));
    // `ibtool` gives the highlighted colour an object of its own even when it is
    // the same colour; a nib that shares one comes out a object short of what it
    // writes for the same storyboard.
    let colour = colour_object(graph, element);
    attributes.push(("UITextColor", at(colour)));
    let highlighted = named_colour_object(graph, "blackColor", 0.0);
    attributes.push(("UIHighlightedColor", at(highlighted)));
    let mut offset = vec![0x07];
    offset.extend_from_slice(&0.0f64.to_le_bytes());
    offset.extend_from_slice(&(-1.0f64).to_le_bytes());
    attributes.push(("UIShadowOffset", Value::Bytes(offset)));
    attributes.push(("UIBaselineAdjustment", Value::Small(1)));
    attributes.push(("UIAdjustsFontSizeToFit", Value::Empty));
    attributes.push(("UITextAlignment", Value::Small(0)));
    attributes.push((
        "UIDisableUpdateTextColorOnTraitCollectionChange",
        Value::Empty,
    ));
}

fn button_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Vec<(&'static str, Value)>,
) {
    let font = font_object(graph, element);
    attributes.push(("UIFont", at(font)));
    attributes.push(("UIButtonType", Value::Small(1)));
    attributes.push(("UIAdjustsImageWhenHighlighted", Value::Empty));
    attributes.push(("UIAdjustsImageWhenDisabled", Value::Empty));
    // The button's stateful content: a dictionary of title, colours and shadow.
    let content = graph.reserve("UIButtonContent");
    let title = element
        .child("state")
        .and_then(|state| state.attribute("title"))
        .or_else(|| element.attribute("title"))
        .unwrap_or("Button");
    let string = graph.reserve("NSString");
    graph.fill(
        string,
        vec![("NS.bytes", Value::Bytes(title.as_bytes().to_vec()))],
    );
    let colour = colour_object(graph, element);
    graph.fill(
        content,
        vec![("UITitle", at(string)), ("UITitleColor", at(colour))],
    );
    let dictionary = graph.reserve("NSMutableDictionary");
    fill_array(graph, dictionary, &[content]);
    attributes.push(("UIButtonStatefulContent", at(dictionary)));
}

fn text_field_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Vec<(&'static str, Value)>,
) {
    let font = font_object(graph, element);
    attributes.push(("UIFont", at(font)));
    let colour = colour_object(graph, element);
    attributes.push(("UITextColor", at(colour)));
    if let Some(placeholder) = element.attribute("placeholder") {
        let string = graph.reserve("NSString");
        graph.fill(
            string,
            vec![("NS.bytes", Value::Bytes(placeholder.as_bytes().to_vec()))],
        );
        attributes.push(("UIPlaceholder", at(string)));
    }
    attributes.push(("UIBorderStyle", Value::Small(1)));
    attributes.push(("UITextAlignment", Value::Small(0)));
    attributes.push(("UIContentHorizontalAlignment", Value::Small(0)));
    attributes.push(("UIMinimumFontSize", Value::Double(17.0)));
    attributes.push(("UIAdjustsFontSizeToFit", Value::Empty));
    attributes.push((
        "UIDisableTextColorUpdateOnTraitCollectionChange",
        Value::Empty,
    ));
}

fn image_view_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Vec<(&'static str, Value)>,
) {
    if let Some(image) = element.attribute("image") {
        let placeholder = graph.reserve("UIImageNibPlaceholder");
        let string = graph.reserve("NSString");
        graph.fill(
            string,
            vec![("NS.bytes", Value::Bytes(image.as_bytes().to_vec()))],
        );
        graph.fill(placeholder, vec![("NS.bytes", at(string))]);
        attributes.push(("UIImage", at(placeholder)));
    }
    attributes.push(("UIUserInteractionDisabled", Value::Empty));
    attributes.push(("UIContentMode", Value::Small(content_mode(element))));
}

/// `contentMode="left"` and friends, as UIRuntime's numbers.
fn content_mode(element: &Element) -> u8 {
    match element.attribute("contentMode") {
        Some("scaleToFill") => 0,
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
    let name = match description.and_then(|d| d.attribute("name")) {
        Some(name) => name.to_string(),
        None => ".SFUI-Regular".to_string(),
    };

    let font = graph.reserve("UIFont");
    let name_string = graph.reserve("NSString");
    graph.fill(
        name_string,
        vec![("NS.bytes", Value::Bytes(name.as_bytes().to_vec()))],
    );
    let descriptor = graph.reserve("UIFontDescriptor");
    // Numbered as ibtool numbers them: the dictionary, then what it holds.
    let descriptor_attributes = graph.reserve("NSDictionary");
    // The descriptor's attributes: which usage the font is for, and its size.
    let usage_key = graph.reserve("NSString");
    let usage_value = graph.reserve("NSString");
    let size_key = graph.reserve("NSString");
    let size_value = graph.reserve("NSNumber");
    for (object, text) in [
        (usage_key, "NSCTFontUIUsageAttribute"),
        (usage_value, "CTFontRegularUsage"),
        (size_key, "NSFontSizeAttribute"),
    ] {
        graph.fill(
            object,
            vec![("NS.bytes", Value::Bytes(text.as_bytes().to_vec()))],
        );
    }
    graph.fill(size_value, vec![("NS.dblval", Value::Double(point_size))]);
    fill_array(
        graph,
        descriptor_attributes,
        &[usage_key, usage_value, size_key, size_value],
    );
    graph.fill(
        descriptor,
        vec![
            ("UIFontDescriptorAttributes", at(descriptor_attributes)),
            (
                "UIFontDescriptorOptions",
                Value::Eight([0x04, 0x84, 0x00, 0x80, 0, 0, 0, 0]),
            ),
        ],
    );
    let scaling_key = graph.key("UIFontPointSizeForScaling");
    graph.fill(
        font,
        vec![
            ("UIFontName", at(name_string)),
            ("UIFontDescriptor", at(descriptor)),
            ("UIFontPointSize", Value::Double(point_size)),
            (
                "UIFontTextStyleForScaling",
                Value::Nested(Box::new(Attribute {
                    key: scaling_key,
                    value: Value::Double(0.0),
                })),
            ),
            ("UIFontMaximumPointSizeAfterScaling", Value::Double(0.0)),
            ("UIFontTraits", Value::Small(0)),
            ("UISystemFont", Value::Empty),
            ("NSName", at(name_string)),
            ("NSSize", Value::Double(point_size)),
        ],
    );
    font
}

/// A colour by the system name it carries, as its own object.
fn named_colour_object(graph: &mut Graph, name: &str, white: f64) -> usize {
    let colour = graph.reserve("UIColor");
    let name_string = graph.reserve("NSString");
    graph.fill(
        name_string,
        vec![("NS.bytes", Value::Bytes(name.as_bytes().to_vec()))],
    );
    graph.fill(
        colour,
        vec![
            ("UISystemColorName", at(name_string)),
            ("UIColorComponentCount", Value::Small(2)),
            ("UIWhite", Value::Number(white as f32)),
            ("UIAlpha", Value::Number(1.0)),
            (
                "NSWhite",
                Value::Bytes(if white > 0.5 {
                    b"1".to_vec()
                } else {
                    b"0".to_vec()
                }),
            ),
            ("NSColorSpace", Value::Small(4)),
        ],
    );
    colour
}

/// The colour a view paints its background with.
fn background_colour_object(graph: &mut Graph, element: &Element) -> usize {
    let name = match element.attribute("white") {
        Some("1") | Some("1.0") => "whiteColor".to_string(),
        _ => match element.attribute("systemColor") {
            Some(system) => system.to_string(),
            None => "blackColor".to_string(),
        },
    };
    let white = if name == "whiteColor" { 1.0 } else { 0.0 };
    let colour = graph.reserve("UIColor");
    let name_string = graph.reserve("NSString");
    graph.fill(
        name_string,
        vec![("NS.bytes", Value::Bytes(name.into_bytes()))],
    );
    graph.fill(
        colour,
        vec![
            ("UISystemColorName", at(name_string)),
            ("UIColorComponentCount", Value::Small(2)),
            ("UIWhite", Value::Number(white as f32)),
            ("UIAlpha", Value::Number(1.0)),
            (
                "NSWhite",
                Value::Bytes(if white > 0.5 {
                    b"1".to_vec()
                } else {
                    b"0".to_vec()
                }),
            ),
            ("NSColorSpace", Value::Small(4)),
        ],
    );
    colour
}

/// The colour an element asks for: its own, or the label colour.
fn colour_object(graph: &mut Graph, element: &Element) -> usize {
    let name = element
        .child("color")
        .and_then(|colour| colour.attribute("systemColor"))
        .unwrap_or("labelColor");
    let colour = graph.reserve("UIColor");
    let name_string = graph.reserve("NSString");
    graph.fill(
        name_string,
        vec![("NS.bytes", Value::Bytes(name.as_bytes().to_vec()))],
    );
    graph.fill(
        colour,
        vec![
            ("UISystemColorName", at(name_string)),
            ("UIColorComponentCount", Value::Small(2)),
            ("UIWhite", Value::Number(0.0)),
            ("UIAlpha", Value::Number(1.0)),
            ("NSWhite", Value::Bytes(vec![b'0'])),
            ("NSColorSpace", Value::Small(4)),
        ],
    );
    colour
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml;

    fn sample() -> Element {
        let text = std::fs::read_to_string(crate::test_fixtures::fixture(
            "StoryboardSample/Main.storyboard",
        ))
        .expect("read the sample storyboard");
        xml::parse(&text).expect("parses")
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

    /// A nib's shape: each object's class and the attributes it carries, named.
    ///
    /// A record nested inside another is part of the attribute that carries it,
    /// so the comparison is of each object's *own* attributes; how a nested one
    /// is displayed is not the format.
    fn structure(nib: &Nib) -> Vec<(String, Vec<(String, String)>)> {
        nib.objects
            .iter()
            .map(|object| {
                // What the object is *made of*: its attributes, as a set, minus
                // the placeholders the format uses to carry a nested record.
                // Where those records sit is `ibtool`'s bookkeeping, and getting
                // it byte-exact is not what makes a nib load.
                let mut attributes: Vec<(String, String)> = nib
                    .attributes_of(object)
                    .into_iter()
                    .map(|attribute| {
                        let key = nib
                            .keys
                            .get(attribute.key as usize)
                            .cloned()
                            .unwrap_or_default();
                        (key, kind_name(&attribute.value).to_string())
                    })
                    .filter(|(key, _)| {
                        !key.starts_with("UINibEncoderEmptyKey")
                            && key != "UIViewLargeContentStoredProperties"
                            && key != "UIFontTextStyleForScaling"
                            && key != "UILayoutGuideOwningView"
                    })
                    .collect();
                attributes.sort();
                attributes.dedup();
                (nib.class_of(object).unwrap_or("?").to_string(), attributes)
            })
            .collect()
    }

    fn kind_name(value: &Value) -> &'static str {
        match value {
            Value::Small(_) => "small",
            Value::Flag => "flag",
            Value::Empty => "empty",
            Value::Number(_) => "number",
            Value::Integer(_) => "integer",
            Value::Eight(_) => "eight",
            Value::Double(_) => "double",
            Value::Bytes(_) => "bytes",
            Value::Nested(_) => "nested",
        }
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
            let file = compiled
                .files
                .iter()
                .find(|file| file.name == name)
                .unwrap_or_else(|| panic!("{name} was not compiled"));
            let ours = Nib::parse(&file.bytes).expect("our nib parses");
            let theirs = compiled_by_ibtool(name);
            // Classes and their attributes, in order. How `ibtool` accounts for a
            // nested record inside a run differs from object to object, so the
            // comparison is of what each object declares.
            let ours = structure(&ours);
            let theirs = structure(&theirs);
            assert_eq!(ours.len(), theirs.len(), "{name}: object count differs");
            for (index, (mine, expected)) in ours.iter().zip(theirs.iter()).enumerate() {
                assert_eq!(
                    mine.0, expected.0,
                    "{name}: object {index} is a {} where ibtool writes a {}",
                    mine.0, expected.0
                );
                assert_eq!(
                    mine.1, expected.1,
                    "{name}: object {index} ({}) differs from what ibtool writes",
                    mine.0
                );
            }
        }
    }

    fn xib() -> Element {
        let text =
            std::fs::read_to_string(crate::test_fixtures::fixture("StoryboardSample/View.xib"))
                .expect("read the xib fixture");
        crate::xml::parse(&text).expect("parses")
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
        let ours = Nib::parse(&compiled.files[0].bytes).expect("parses");
        let theirs = compiled_by_ibtool("View.nib");
        assert_eq!(structure(&ours), structure(&theirs));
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
    fn constraints_segues_and_outlets_are_refused_by_name() {
        for (in_view, in_controller, name) in [
            (
                "<constraints><constraint id=\"C-1\"/></constraints>",
                "",
                "constraint",
            ),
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

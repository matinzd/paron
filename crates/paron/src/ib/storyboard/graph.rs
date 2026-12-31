//! The objects of one nib while they are built, and the values they have.

use std::collections::{BTreeMap, BTreeSet};

use super::{Attributes, Context, Margins, id_of, keyed, upstream_name, variation};
use crate::formats::xml::Element;
use crate::ib::nib::{Attribute, ClassEntry, Nib, Object, Value};

/// An object being built: its class and its attributes, by name.
pub(super) struct Node {
    pub(super) class: String,
    pub(super) attributes: Attributes,
    /// Whether a value that is equal is this object. One that UIKit works out is not.
    is_shared: bool,
}

/// What an image is and how it is drawn.
#[derive(PartialEq)]
pub(super) struct Look {
    pub(super) attributes: Attributes,
    /// The scale and the colours of a symbol.
    pub(super) scale: Option<Value>,
    pub(super) colours: Vec<usize>,
}

/// Collects the objects of one nib.
///
/// A [`Value::Integer`] refers to an object by the order it was reserved in.
/// [`Graph::nib`] renumbers them, so the order things are built in is free.
pub(super) struct Graph<'a> {
    pub(super) context: Context<'a>,
    pub(super) objects: Vec<Node>,
    /// The object each storyboard identifier became, for connections and
    /// constraints to resolve.
    pub(super) ids: BTreeMap<String, usize>,
    /// What each object holds that the nib lists as objects of their own.
    pub(super) contents: BTreeMap<usize, Vec<usize>>,
    /// The views and constraints that are not there where the lists of the size classes are not
    /// read.
    pub(super) absent: BTreeSet<usize>,
    /// The margins of the views that have some of their own.
    pub(super) margins: BTreeMap<usize, Margins>,
    /// The properties the document sets by name once the objects exist, each with its
    /// object.
    pub(super) runtime_attributes: Vec<(usize, usize)>,
    /// The accessibility settings of each object that has them.
    pub(super) accessibility: Vec<usize>,
    /// The font of every attributed text that gives none.
    pub(super) plain_font: Option<usize>,
    /// The shadow that every text field gives its text.
    pub(super) field_shadow: Option<usize>,
    /// The paragraph styles of attributed texts, each with what else its text looks like.
    pub(super) paragraphs: Vec<(Vec<(&'static str, usize)>, usize)>,
    /// The images, each with what makes it equal to another one.
    pub(super) images: Vec<(Look, usize)>,
    /// The short texts of the text views, which are one object for each text.
    pub(super) short_texts: BTreeMap<String, usize>,
    /// What changes with the size class, by the view or the constraint.
    pub(super) changes: BTreeMap<usize, Vec<variation::Change>>,
    /// What each view holds, which decides the order of the changes.
    pub(super) held: BTreeMap<usize, variation::Held>,
    /// What the nib lists for some objects: an empty guide for each guide of a view, and the cell for
    /// an old content view.
    pub(super) listed_instead: BTreeMap<usize, usize>,
    /// The empty list that the tab bars of controllers without tabs share.
    pub(super) no_tabs: Option<usize>,
    /// Whether the nib is the one of controllers, so that its bars are theirs.
    pub(super) is_of_controllers: bool,
    /// For the nib of each cell: its reuse identifier, the dictionary of what it refers to
    /// outside itself, and the identifiers. Some of those objects come after the table.
    pub(super) passed_to_cells: Vec<(String, usize, Vec<String>)>,
}

impl<'a> Graph<'a> {
    /// A graph holding the root, which is always object zero.
    pub(super) fn new(context: Context<'a>) -> Graph<'a> {
        let mut graph = Graph {
            context,
            objects: Vec::new(),
            ids: BTreeMap::new(),
            contents: BTreeMap::new(),
            absent: BTreeSet::new(),
            margins: BTreeMap::new(),
            runtime_attributes: Vec::new(),
            accessibility: Vec::new(),
            plain_font: None,
            field_shadow: None,
            paragraphs: Vec::new(),
            images: Vec::new(),
            short_texts: BTreeMap::new(),
            changes: BTreeMap::new(),
            held: BTreeMap::new(),
            listed_instead: BTreeMap::new(),
            no_tabs: None,
            is_of_controllers: false,
            passed_to_cells: Vec::new(),
        };
        graph.reserve("NSObject");
        graph
    }

    /// Reserve an object, returning its index. Attributes are added afterwards,
    /// because they may refer to objects that come later.
    pub(super) fn reserve(&mut self, class: &str) -> usize {
        self.add(class, Vec::new())
    }

    /// Fill in an object's attributes.
    pub(super) fn fill(&mut self, object: usize, attributes: Attributes) {
        self.objects[object].attributes = attributes;
    }

    /// Add an object whose attributes are already known.
    ///
    /// Strings, fonts, colours and images are values: two that are equal are one object,
    /// which every place that uses it refers to. So is an array with nothing in it.
    pub(super) fn add(&mut self, class: &str, attributes: Attributes) -> usize {
        const SHARED: [&str; 11] = [
            "UIImageNibPlaceholder",
            "NSString",
            "NSLocalizableString",
            "NSNumber",
            "NSDate",
            "NSLocale",
            "NSDictionary",
            // The attributes of a bold font.
            "NSMutableDictionary",
            "UIColor",
            "UIFont",
            "UIFontDescriptor",
        ];
        if SHARED.contains(&class) || (class == "NSArray" && attributes.len() == 1) {
            let equal = |node: &Node| {
                node.is_shared && node.class == class && node.attributes == attributes
            };
            if let Some(index) = self.objects.iter().position(equal) {
                return index;
            }
        }
        self.push(class, attributes, true)
    }

    pub(super) fn push(&mut self, class: &str, attributes: Attributes, is_shared: bool) -> usize {
        self.objects.push(Node {
            class: class.to_string(),
            attributes,
            is_shared,
        });
        self.objects.len() - 1
    }

    pub(super) fn string(&mut self, text: &str) -> usize {
        self.add(
            "NSString",
            vec![("NS.bytes", Value::Bytes(text.as_bytes().to_vec()))],
        )
    }

    /// A text that the user reads: the `property` of the element that `owner` is.
    ///
    /// In a document in `Base.lproj`, it also says which entry of the `.strings` file has
    /// its translation, and the text for a language without one. `ibtool` never lets an
    /// empty text be translated.
    pub(super) fn text(
        &mut self,
        owner: &Element,
        property: &str,
        text: &str,
    ) -> Result<usize, String> {
        if !self.context.is_base || text.is_empty() {
            return Ok(self.string(text));
        }
        let key = self.string(&format!("{}.{property}", id_of(owner)?));
        let base = self.string(text);
        Ok(self.add(
            "NSLocalizableString",
            vec![
                ("NS.bytes", Value::Bytes(text.as_bytes().to_vec())),
                ("NSKey", at(key)),
                ("NSDev", at(base)),
            ],
        ))
    }

    /// A collection, as the nib expresses one: its entries one after another. A
    /// dictionary is the same, with each key before its value.
    pub(super) fn collection(&mut self, class: &str, entries: &[usize]) -> usize {
        self.add(class, inlined(entries))
    }

    /// What a nib refers to outside itself, as a dictionary has it: each name, and the
    /// object. As text, `UpstreamPlaceholder-10` comes before `UpstreamPlaceholder-2`.
    pub(super) fn upstream(&mut self, ids: &[impl AsRef<str>]) -> Result<Vec<usize>, String> {
        let names = (0..ids.len()).map(upstream_name);
        let mut named: Vec<(String, &str)> = names.zip(ids.iter().map(AsRef::as_ref)).collect();
        named.sort();
        let mut entries = Vec::new();
        for (name, id) in named {
            entries.push(self.string(&name));
            let object = self.ids.get(id);
            let object =
                object.ok_or_else(|| format!("a connection to {id}, and this cannot find {id}"))?;
            if self.objects[*object].class == "_UILayoutGuide" {
                return Err(format!(
                    "a connection to the layout guide {id} of a controller"
                ));
            }
            entries.push(*object);
        }
        Ok(entries)
    }

    /// How far a margin of a view is from the edge, or the center, with this
    /// `NSLayoutAttribute`.
    pub(super) fn margin(&self, view: usize, edge: u8) -> f64 {
        let margins = self.margins.get(&view).unwrap_or(&Margins::STANDARD);
        match edge {
            3 => margins.top,
            4 => margins.bottom,
            1 | 5 => margins.left,
            // `ibtool` rounds these to whole points.
            9 => ((margins.left - margins.right) / 2.0).round(),
            10 => ((margins.top - margins.bottom) / 2.0).round(),
            _ => margins.right,
        }
    }

    /// Have the loader set a property of an object by its name.
    pub(super) fn runtime_attribute(&mut self, object: usize, path: &str, value: Value) {
        let path = self.string(path);
        let pair = self.add(
            "UINibKeyValuePair",
            vec![
                ("UIObject", at(object)),
                ("UIValue", value),
                ("UIKeyPath", at(path)),
            ],
        );
        self.runtime_attributes.push((object, pair));
    }

    /// The objects the nib lists: the ones at the top, what each of those holds, and
    /// so on down.
    fn listed(&self, top_level: &[usize]) -> Vec<usize> {
        self.by_level(top_level, |_| {})
    }

    /// The same objects as `ibtool` numbers them: at each level, the ones that are not there come
    /// after the others. For a view in a view that is not there, `ibtool` can have another number.
    fn numbered(&self, top_level: &[usize]) -> Vec<usize> {
        self.by_level(top_level, |level| {
            level.sort_by_key(|object| self.absent.contains(object));
        })
    }

    fn by_level(&self, top_level: &[usize], arrange: impl Fn(&mut Vec<usize>)) -> Vec<usize> {
        let mut objects = Vec::new();
        let mut seen: BTreeSet<usize> = top_level.iter().copied().collect();
        let mut level = top_level.to_vec();
        while !level.is_empty() {
            let contents = level.iter().filter_map(|object| self.contents.get(object));
            let contents = contents.flatten().copied();
            let mut next = contents.filter(|object| seen.insert(*object)).collect();
            arrange(&mut next);
            objects.append(&mut level);
            level = next;
        }
        objects
    }

    /// Fill in the root with the lists it points at, and build the nib.
    pub(super) fn finish(
        mut self,
        top_level: &[usize],
        connections: &[usize],
    ) -> Result<Nib, String> {
        for (cell, dictionary, ids) in std::mem::take(&mut self.passed_to_cells) {
            let objects = self.upstream(&ids);
            let objects = objects.map_err(|error| format!("the cell '{cell}' has {error}"))?;
            self.fill(dictionary, inlined(&objects));
        }
        let objects = self.listed(top_level);
        let accessibility = std::mem::take(&mut self.accessibility);
        let accessibility = self.collection("NSArray", &accessibility);
        // `ibtool` counts the objects from one, and sorts the numbers as text: 10 comes
        // before 2.
        let numbered = self.numbered(top_level);
        let number = |object: &usize| {
            let position = numbered.iter().position(|other| other == object);
            position.map(|position| (position + 1).to_string())
        };
        let mut runtime_attributes = std::mem::take(&mut self.runtime_attributes);
        runtime_attributes.sort_by_key(|(object, _)| number(object));
        let runtime_attributes: Vec<usize> =
            runtime_attributes.iter().map(|(_, pair)| *pair).collect();
        let runtime_attributes = self.collection("NSArray", &runtime_attributes);

        let roots = top_level;
        let top_level = self.collection("NSArray", top_level);
        let objects = self.collection("NSArray", &objects);
        let connections = self.collection("NSArray", connections);
        let empty = self.collection("NSArray", &[]);
        let lists = [
            ("UINibTopLevelObjectsKey", at(top_level)),
            ("UINibObjectsKey", at(objects)),
        ];
        self.fill(0, lists.to_vec());
        let changes = variation::lists(&mut self, roots);
        let changes = self.collection("NSArray", &changes);
        self.fill(
            0,
            vec![
                ("UINibTopLevelObjectsKey", at(top_level)),
                ("UINibObjectsKey", at(objects)),
                ("UINibConnectionsKey", at(connections)),
                ("UINibVisibleWindowsKey", at(empty)),
                ("UINibAccessibilityConfigurationsKey", at(accessibility)),
                ("UINibTraitStorageListsKey", at(changes)),
                ("UINibKeyValuePairsKey", at(runtime_attributes)),
                ("IBUINibLNEVersionKey", Value::Small(1)),
            ],
        );
        Ok(self.nib())
    }

    /// The objects in the order `ibtool` numbers them: each one where it is first
    /// referred to, following every attribute to its end before the next. An item only
    /// points back at its navigation bar, which is numbered where its controller has it.
    pub(super) fn order(&self) -> Vec<usize> {
        let mut seen = vec![false; self.objects.len()];
        let mut order = Vec::with_capacity(self.objects.len());
        let mut pending = vec![0];
        while let Some(object) = pending.pop() {
            let object = self.first_equal(object, &order);
            if std::mem::replace(&mut seen[object], true) {
                continue;
            }
            order.push(object);
            let node = &self.objects[object];
            let mut keys = node.attributes.iter().map(|(key, _)| *key);
            let is_item = keys.any(|key| key == "UILargeTitleDisplayMode");
            pending.extend(
                node.attributes
                    .iter()
                    .rev()
                    .filter_map(|(key, value)| match value {
                        Value::Integer(_) if is_item && *key == "UINavigationBar" => None,
                        Value::Integer(index) => Some(*index as usize),
                        _ => None,
                    }),
            );
        }
        order
    }

    /// The object that stands for this one. 2 and 2.0 are equal, and so are dictionaries
    /// that hold equal things: the nib has only the one it comes to first.
    fn first_equal(&self, object: usize, order: &[usize]) -> usize {
        let node = &self.objects[object];
        if !node.is_shared || !["NSNumber", "NSDictionary"].contains(&node.class.as_str()) {
            return object;
        }
        let equal = order
            .iter()
            .find(|other| self.objects[**other].is_shared && self.are_equal(object, **other));
        equal.copied().unwrap_or(object)
    }

    /// Whether two objects say the same, with everything they refer to.
    fn are_equal(&self, one: usize, other: usize) -> bool {
        if one == other {
            return true;
        }
        let (one, other) = (&self.objects[one], &self.objects[other]);
        if one.class != other.class || one.attributes.len() != other.attributes.len() {
            return false;
        }
        let mut pairs = one.attributes.iter().zip(&other.attributes);
        if one.class == "NSNumber" {
            return pairs.all(|((_, one), (_, other))| as_double(one) == as_double(other));
        }
        pairs.all(|((key, one), (other_key, other))| {
            key == other_key
                && match (one, other) {
                    (Value::Integer(one), Value::Integer(other)) => {
                        self.are_equal(*one as usize, *other as usize)
                    }
                    _ => one == other,
                }
        })
    }

    /// Number the objects and lay their values out in that order.
    pub(super) fn nib(self) -> Nib {
        let order = self.order();
        let mut numbers = vec![0; self.objects.len()];
        for (number, object) in order.iter().enumerate() {
            numbers[*object] = number;
        }
        for object in 0..self.objects.len() {
            numbers[object] = numbers[self.first_equal(object, &order)];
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
            for (index, (key, value)) in node.attributes.iter().enumerate() {
                let key = match *key {
                    "NS.object" => intern(&mut keys, &format!("{key}.{index}")),
                    key => intern(&mut keys, key),
                };
                values.push(Attribute {
                    key,
                    value: match value {
                        Value::Integer(index) => at(numbers[*index as usize]),
                        other => other.clone(),
                    },
                });
            }
        }

        // A colour, a font and a cell's content name the class to use where theirs is
        // missing.
        let mut fallbacks: BTreeMap<&str, [u8; 4]> = BTreeMap::new();
        for (class, fallback) in [
            ("UIColor", "NSColor"),
            ("UIFont", "NSFont"),
            ("UITableViewCellContentView", "UIView"),
        ] {
            if classes.iter().any(|name| name == class) {
                fallbacks.insert(class, intern(&mut classes, fallback).to_le_bytes());
            }
        }
        let entries = classes
            .into_iter()
            .map(|name| ClassEntry {
                extra: fallbacks.get(name.as_str()).copied(),
                name,
            })
            .collect();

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

pub(super) fn inlined(entries: &[usize]) -> Attributes {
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
pub(super) fn rect(x: f64, y: f64, width: f64, height: f64) -> Value {
    let mut bytes = vec![0x07];
    for value in [x, y, width, height] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Value::Bytes(bytes)
}

/// A point, the same way.
pub(super) fn point(x: f64, y: f64) -> Value {
    let mut bytes = vec![0x07];
    for value in [x, y] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Value::Bytes(bytes)
}

/// A number, in the narrowest form that holds it, as `ibtool` writes one.
pub(super) fn number(value: i64) -> Value {
    match value {
        0..=0x7f => Value::Small(value as u8),
        0x80..=0x7fff => Value::Short(value as i16),
        0x8000..=0x7fff_ffff => Value::Long(value as i32),
        _ => Value::Eight(value.to_le_bytes()),
    }
}

/// What a number object holds, however it is written.
fn as_double(value: &Value) -> Option<f64> {
    match value {
        Value::Small(value) => Some((*value).into()),
        Value::Short(value) => Some((*value).into()),
        Value::Long(value) => Some((*value).into()),
        Value::Eight(bytes) => i32::try_from(i64::from_le_bytes(*bytes))
            .ok()
            .map(Into::into),
        Value::Double(value) => Some(*value),
        _ => None,
    }
}

/// A referenced object, which most attributes express as an integer index.
pub(super) fn at(index: usize) -> Value {
    Value::Integer(index as i32)
}

/// Where a view is and how large: x, y, width and height.
pub(super) type Frame = (f64, f64, f64, f64);

/// The frame an element carries, with IB's defaults when it has none.
pub(super) fn frame_of(element: &Element) -> Frame {
    let rect = keyed(element, "rect", "frame");
    let read = |key: &str| -> f64 {
        rect.and_then(|rect| rect.attribute(key))
            .and_then(|value| value.parse().ok())
            .unwrap_or(0.0)
    };
    (read("x"), read("y"), read("width"), read("height"))
}

/// The objects the loader passes in, each a proxy naming what it stands for.
pub(super) fn proxies(graph: &mut Graph, placeholders: &[(&str, Option<&str>)]) -> Vec<usize> {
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
pub(super) fn outlet(
    graph: &mut Graph,
    property: &str,
    source: usize,
    destination: usize,
) -> usize {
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

pub(super) fn boolean(value: bool) -> Value {
    if value { Value::Empty } else { Value::Flag }
}

pub(super) fn truth(value: bool) -> Value {
    if value { Value::Empty } else { Value::Flag }
}

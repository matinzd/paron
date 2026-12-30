//! What changes with the size class: settings, and the views and the constraints a view has.
//!
//! The nib has the values for any size class where they always are. A list at its end has the
//! ones for each size class, and UIKit goes through it when the size class changes.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::{
    Attributes, Graph, Margins, Scope, at, choice, class_for_element, constraints, describe_colour,
    described_colour, font_object, id_of, image_of, is_nil, keyed, label_colour, number_attribute,
    parts, stack, table, text, title_size,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// The size classes that a value is for: down and across, 1 for compact and 2 for regular. A
/// value can also be for the range of colours of the screen, for light or dark, and for the Mac.
/// They are in the opposite order of the nib.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct SizeClasses {
    /// How many of them are given, and then which ones.
    rank: (u8, u8),
    /// 1 for light and 2 for dark.
    style: Option<Reverse<u8>>,
    /// 0 for sRGB and 1 for P3.
    gamut: Option<Reverse<u8>>,
    vertical: Option<u8>,
    horizontal: Option<u8>,
    /// 5 for the Mac.
    idiom: Option<u8>,
}

impl SizeClasses {
    /// The ones of a screen: whether it has much space across, and down.
    pub(super) fn of(is_wide: bool, is_high: bool) -> SizeClasses {
        let class = |is_large| Some(if is_large { 2 } else { 1 });
        let classes = SizeClasses {
            vertical: class(is_high),
            horizontal: class(is_wide),
            ..SizeClasses::default()
        };
        classes.ranked()
    }

    fn traits(self) -> [Option<u8>; 5] {
        [
            self.horizontal,
            self.vertical,
            self.gamut.map(|Reverse(gamut)| gamut),
            self.style.map(|Reverse(style)| style),
            self.idiom,
        ]
    }

    /// The same, with its place in the order: what says more comes later, and the width counts
    /// more than the height, the height more than the range of colours, and so on.
    fn ranked(self) -> SizeClasses {
        let is_given = self.traits().map(|class| u8::from(class.is_some()));
        let which = is_given.iter().rev().fold(0, |bits, bit| bits * 2 + bit);
        SizeClasses {
            rank: (is_given.iter().sum(), u8::MAX - which),
            ..self
        }
    }

    fn is_any(self) -> bool {
        self.traits() == [None; 5]
    }

    /// Whether these are the others, or say less than them.
    fn include(self, others: SizeClasses) -> bool {
        let mut pairs = self.traits().into_iter().zip(others.traits());
        pairs.all(|(own, other)| own.is_none() || own == other)
    }
}

/// One thing that changes, and what it is for each of the size classes.
pub(super) enum Change {
    /// A property. The value for any size class comes last.
    Property(&'static str, Vec<(SizeClasses, Value)>),
    /// The constant of a constraint, and whether it is the space of the system.
    Constant(Vec<(SizeClasses, bool, f64)>),
    /// The views or the constraints a view has: all of them, then the ones that each of the
    /// size classes adds and removes.
    Contents(
        &'static str,
        Vec<usize>,
        Vec<(SizeClasses, Vec<usize>, Vec<usize>)>,
    ),
}

/// What a view holds, for the order of the list.
pub(super) struct Held {
    pub(super) views: Vec<usize>,
    /// The views it has where the list is not read.
    pub(super) installed_views: Vec<usize>,
    pub(super) constraints: Vec<usize>,
    /// The constraints it has where the list is not read.
    pub(super) installed: Vec<usize>,
    pub(super) kind: Kind,
}

/// How a view and its content view share the views inside.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Plain,
    CellContent,
    /// The `<view>` that is the content view of a collection cell. The cell has its constraints.
    OldCellContent,
    EffectContent,
    /// An effect view. What its content view has where the list is not read belongs to both.
    Effect,
    /// A button or an item of a bar, which is no view. Each of its views is like one at the top
    /// of the nib.
    BarItem,
}

impl Held {
    /// What something that is no view, such as a controller, has in its bars.
    pub(super) fn with_views(views: Vec<usize>, kind: Kind) -> Held {
        Held {
            installed_views: views.clone(),
            views,
            constraints: Vec::new(),
            installed: Vec::new(),
            kind,
        }
    }
}

/// Refuse a variation of something that has none here.
pub(super) fn refused(element: &Element) -> Option<&Element> {
    let can_vary = ["constraint", "tableViewCell"].contains(&element.name.as_str())
        || class_for_element(&element.name).is_ok();
    element.child("variation").filter(|_| !can_vary)
}

/// The key of the variation that has what [`settle`] took out of a view. No document has it.
const TAKEN: &str = "\0taken";

/// The attribute that has the catalogue of one image after [`settle`]. In a document, two images
/// have one attribute for both.
fn catalogue_key(image: &str) -> String {
    format!("\0catalogue of {image}")
}

/// The catalogue of the image that an element names under a key.
pub(super) fn catalogue<'a>(element: &'a Element, key: &str) -> Option<&'a str> {
    let settled = element.attribute(&catalogue_key(key));
    settled.or_else(|| element.attribute("catalog"))
}

/// Give each view of a document the settings that it has for these size classes. What it had
/// for any size class goes into a variation of its own.
pub(super) fn settle(element: &mut Element, classes: SizeClasses) {
    // Where a variation is not understood, building the view says so.
    if let Ok(variations) = variations(element) {
        let mut settled = element.clone();
        let mut is_changed = false;
        for Property { says, .. } in properties(element) {
            let mut own = variations.iter().rev().filter(|(general, variation)| {
                general.include(classes) && says.iter().any(|name| is_said(variation, name))
            });
            if let Some((_, variation)) = own.next() {
                is_changed = true;
                for name in *says {
                    copy(variation, name, &mut settled);
                    if variation.attribute(name).is_some() {
                        let catalogue = variation.attribute("catalog").unwrap_or_default();
                        let catalogue = catalogue.to_string();
                        settled.attributes.insert(catalogue_key(name), catalogue);
                    }
                }
            }
        }
        if is_changed {
            let mut taken = element.clone();
            taken.name = "variation".to_string();
            taken
                .attributes
                .insert("key".to_string(), TAKEN.to_string());
            taken.children.retain(|child| {
                let mut names = properties(element).flat_map(|property| property.says);
                names.any(|name| child.is_for(name))
            });
            settled.children.push(taken);
            *element = settled;
        }
    }
    for child in &mut element.children {
        settle(child, classes);
    }
}

/// Give an element a setting of another one.
fn copy(from: &Element, name: &str, to: &mut Element) {
    let is_it = |child: &&Element| child.is_for(name);
    to.children.retain(|child| !is_it(&child));
    to.children
        .extend(from.children.iter().filter(is_it).cloned());
    to.attributes.remove(name);
    let value = from
        .attribute(name)
        .map(|value| (name.to_string(), value.to_string()));
    to.attributes.extend(value);
}

/// The variations of an element, from any size class to the most exact one.
fn variations(element: &Element) -> Result<Vec<(SizeClasses, &Element)>, String> {
    let mut variations = Vec::new();
    for variation in element.children_named("variation") {
        let key = variation.attribute("key").unwrap_or_default();
        if key == TAKEN {
            continue;
        }
        variations.push((size_classes(key)?, variation));
    }
    variations.sort_by_key(|(classes, _)| *classes);
    Ok(variations)
}

fn size_classes(key: &str) -> Result<SizeClasses, String> {
    let mut classes = SizeClasses::default();
    if key == "default" {
        return Ok(classes);
    }
    for part in key.split('-') {
        match part {
            "widthClass=compact" => classes.horizontal = Some(1),
            "widthClass=regular" => classes.horizontal = Some(2),
            "heightClass=compact" => classes.vertical = Some(1),
            "heightClass=regular" => classes.vertical = Some(2),
            "displayGamut=sRGB" => classes.gamut = Some(Reverse(0)),
            "displayGamut=P3" => classes.gamut = Some(Reverse(1)),
            "userInterfaceStyle=light" => classes.style = Some(Reverse(1)),
            "userInterfaceStyle=dark" => classes.style = Some(Reverse(2)),
            "userInterfaceIdiom=mac" => classes.idiom = Some(5),
            _ => return Err(format!("the variation '{key}' is not supported yet")),
        }
    }
    Ok(classes.ranked())
}

/// What a variation includes and excludes of the `subviews` or the `constraints` of a view.
fn mask<'a>(variation: &'a Element, kind: &str) -> Option<&'a Element> {
    keyed(variation, "mask", kind).filter(|mask| !mask.children.is_empty())
}

/// Whether each view or constraint is there, for the size classes that say so.
#[derive(Default)]
pub(super) struct Presence<'a> {
    said: BTreeMap<&'a str, BTreeMap<SizeClasses, bool>>,
    /// The view that each view is in.
    holders: BTreeMap<&'a str, &'a str>,
}

impl<'a> Presence<'a> {
    /// Read which views an element holds, and when it does.
    pub(super) fn read_views(&mut self, element: &'a Element) -> Result<(), String> {
        let holder = id_of(element)?;
        let held = parts(element).into_iter();
        let held = held.filter_map(|view| Some((view.attribute("id")?, holder)));
        self.holders.extend(held);
        self.read(element, "subviews")
    }

    /// Read what the masks of an element say of its `subviews` or its `constraints`.
    fn read(&mut self, element: &'a Element, kind: &str) -> Result<(), String> {
        for (classes, variation) in variations(element)? {
            for reference in mask(variation, kind)
                .into_iter()
                .flat_map(|mask| &mask.children)
            {
                let id = reference.attribute("reference").unwrap_or_default();
                let is_there = reference.name == "include";
                self.said.entry(id).or_default().insert(classes, is_there);
            }
        }
        Ok(())
    }

    /// What is said for exactly these size classes.
    fn said(&self, id: &str, classes: SizeClasses) -> Option<bool> {
        self.said.get(id)?.get(&classes).copied()
    }

    /// Whether it is there for these size classes. The most exact ones that say it count, and
    /// the width counts before the height.
    fn is_there(&self, id: &str, classes: SizeClasses) -> bool {
        let said = self.said.get(id).into_iter().flatten().rev();
        let mut said = said.filter(|(general, _)| general.include(classes));
        said.next().is_none_or(|(_, is_there)| *is_there)
    }

    /// Whether a view and all the views around it are there for these size classes.
    fn is_shown(&self, view: &str, classes: SizeClasses) -> bool {
        let holder = |view: &&str| self.holders.get(*view).copied();
        std::iter::successors(Some(view), holder).all(|view| self.is_there(view, classes))
    }
}

/// What a view gets and loses for some size classes, by identifier.
struct Record<'a> {
    classes: SizeClasses,
    added: Vec<&'a str>,
    removed: Vec<&'a str>,
}

/// How the views in a view change.
fn view_records(element: &Element) -> Result<Vec<Record<'_>>, String> {
    let mut records = Vec::new();
    for (classes, variation) in variations(element)? {
        if let Some(mask) = mask(variation, "subviews") {
            let (added, removed): (Vec<_>, Vec<_>) = mask
                .children
                .iter()
                .partition(|reference| reference.name == "include");
            let [added, removed] = [added, removed].map(|references| {
                let ids = references.into_iter();
                ids.filter_map(|reference| reference.attribute("reference"))
                    .collect()
            });
            records.push(Record {
                classes,
                added,
                removed,
            });
        }
    }
    Ok(records)
}

/// The views and the guides that a constraint of a view relates.
fn related<'a>(view: &'a Element, constraint: &'a Element) -> impl Iterator<Item = &'a str> {
    let first = constraint.attribute("firstItem");
    let first = first.or_else(|| view.attribute("id"));
    first.into_iter().chain(constraint.attribute("secondItem"))
}

/// How the constraints a view holds change. `views` says which views there are. A constraint
/// goes with each view that it relates, and comes with one if the others are on the screen.
fn constraint_records<'a>(
    element: &'a Element,
    views: &Presence,
) -> Result<Vec<Record<'a>>, String> {
    let mut own = Presence::default();
    own.read(element, "constraints")?;

    let mut keys = BTreeSet::new();
    for (classes, variation) in variations(element)? {
        keys.extend(mask(variation, "constraints").map(|_| classes));
    }
    for view in constraints(element).flat_map(|constraint| related(element, constraint)) {
        keys.extend(views.said.get(view).into_iter().flat_map(BTreeMap::keys));
    }
    let record = |classes| {
        let mut record = Record {
            classes,
            added: Vec::new(),
            removed: Vec::new(),
        };
        for constraint in constraints(element) {
            let id = constraint.attribute("id").unwrap_or_default();
            let related: Vec<&str> = related(element, constraint).collect();
            let says = |is_there| {
                let said = related.iter().map(|view| views.said(view, classes));
                said.enumerate()
                    .filter(move |(_, said)| *said == Some(is_there))
            };
            let comes_with = |place: usize| {
                let others = related.iter().enumerate();
                let mut others = others.filter(|(other, _)| *other != place);
                others.all(|(_, view)| views.is_shown(view, classes))
            };
            let is_held = || {
                let holder = element.attribute("id");
                own.is_there(id, classes)
                    && holder.is_none_or(|holder| views.is_shown(holder, classes))
            };
            let own_said = own.said(id, classes);
            if own_said == Some(false) || says(false).next().is_some() {
                record.removed.push(id);
            } else if own_said == Some(true)
                || (says(true).any(|(place, _)| comes_with(place)) && is_held())
            {
                record.added.push(id);
            }
        }
        record
    };
    Ok(keys.into_iter().map(record).collect())
}

fn objects(graph: &Graph, ids: &[&str]) -> Vec<usize> {
    ids.iter()
        .filter_map(|id| graph.ids.get(*id).copied())
        .collect()
}

/// The views that an element does not have where the lists are not read, by identifier.
pub(super) fn absent_views(classes: SizeClasses, element: &Element) -> Result<Vec<&str>, String> {
    let mut views = Presence::default();
    views.read(element, "subviews")?;
    let mut absent: Vec<&str> = views.said.keys().copied().collect();
    absent.retain(|id| !views.is_there(id, classes));
    Ok(absent)
}

/// The views in an element that are not there for any size class, by identifier. `ibtool`
/// does not resize these, not even if one of the size classes has them.
pub(super) fn left_out(element: &Element) -> Vec<&str> {
    let variations = element.children_named("variation");
    let default = variations.filter(|variation| variation.is_for("default"));
    default
        .filter_map(|variation| mask(variation, "subviews"))
        .flat_map(|mask| mask.children_named("exclude"))
        .filter_map(|reference| reference.attribute("reference"))
        .collect()
}

/// Take what a variation says of the views and the constraints that an element has, as a variation
/// of its own.
pub(super) fn take_masks(variation: &mut Element) -> Option<Element> {
    let key = ("key".to_string(), variation.attribute("key")?.to_string());
    let (masks, others) = std::mem::take(&mut variation.children)
        .into_iter()
        .partition(|it: &Element| it.name == "mask");
    variation.children = others;
    let taken = Element {
        name: variation.name.clone(),
        attributes: [key].into(),
        children: masks,
        ..Element::default()
    };
    Some(taken).filter(|it| !it.children.is_empty())
}

/// The constraints that an element holds.
pub(super) struct OwnConstraints {
    pub(super) listed: Vec<usize>,
    /// The ones that are there where the lists of the size classes are not read.
    pub(super) installed: Vec<usize>,
    /// The others.
    pub(super) absent: Vec<usize>,
}

/// The constraints of an element. `views` says which views there are.
pub(super) fn own_constraints(
    graph: &Graph,
    element: &Element,
    views: &Presence,
) -> Result<OwnConstraints, String> {
    let classes = graph.context.size_classes;
    let mut own = Presence::default();
    own.read(element, "constraints")?;
    let (mut listed, mut installed, mut absent) = (Vec::new(), Vec::new(), Vec::new());
    for constraint in constraints(element) {
        let id = id_of(constraint)?;
        let object = graph.ids[id];
        listed.push(object);
        let is_there = own.is_there(id, classes)
            && related(element, constraint).all(|view| views.is_there(view, classes));
        let list = if is_there {
            &mut installed
        } else {
            &mut absent
        };
        list.push(object);
    }
    Ok(OwnConstraints {
        listed,
        installed,
        absent,
    })
}

/// Note what changes in a view, which can hold `held`.
pub(super) fn view(
    graph: &mut Graph,
    scope: &Scope,
    element: &Element,
    held: Held,
) -> Result<(), String> {
    let object = graph.ids[id_of(element)?];
    let variations = variations(element)?;
    refuse_others(element, &variations)?;
    let mut changes = Vec::new();
    for Property { path, says, .. } in properties(element) {
        let mut values = Vec::new();
        for (classes, variation) in variations.iter().rev() {
            if says.iter().any(|name| is_said(variation, name)) {
                values.push((*classes, value(graph, element, variation, path)?));
            }
        }
        if values.is_empty() {
            continue;
        }
        let mut others = element.children_named("variation");
        let taken = others.find(|variation| variation.is_for(TAKEN));
        let base = value(graph, element, taken.unwrap_or(element), path)?;
        values.push((SizeClasses::default(), base));
        changes.push(Change::Property(path, values));
    }
    for (path, all, records) in [
        ("traitStorageSubviews", &held.views, view_records(element)?),
        (
            "traitStorageConstraints",
            &held.constraints,
            constraint_records(element, &scope.presence)?,
        ),
    ] {
        let records: Vec<_> = records
            .iter()
            .map(|record| {
                let added = objects(graph, &record.added);
                (record.classes, added, objects(graph, &record.removed))
            })
            .collect();
        // A mask that only has a placeholder, which is not in the nib, says nothing.
        let is_empty = |(classes, added, removed): &(SizeClasses, Vec<_>, Vec<_>)| {
            classes.is_any() && added.is_empty() && removed.is_empty()
        };
        if !records.iter().all(is_empty) {
            changes.push(Change::Contents(path, all.to_vec(), records));
        }
    }
    if !changes.is_empty() {
        graph.changes.insert(object, changes);
    }
    graph.held.insert(object, held);
    Ok(())
}

/// A property that can change.
struct Property {
    path: &'static str,
    /// What the document calls it.
    says: &'static [&'static str],
    /// The views that have it. None is every view.
    of: &'static [&'static str],
}

/// The properties, in the order of the nib. `ibtool` writes the `highlightedColor` of a label
/// too, but UIKit stops the app because it has no property with that name.
const PROPERTIES: [Property; 31] = {
    const fn on(
        path: &'static str,
        says: &'static [&'static str],
        of: &'static [&'static str],
    ) -> Property {
        Property { path, says, of }
    }
    const TEXTS: &[&str] = &["label", "textField", "textView"];
    [
        on("alignment", &["alignment"], &["stackView"]),
        on("axis", &["axis"], &["stackView"]),
        on("backgroundColor", &["backgroundColor"], &[]),
        on(
            "baselineRelativeArrangement",
            &["baselineRelativeArrangement"],
            &["stackView"],
        ),
        on("color", &["color"], &["activityIndicatorView"]),
        on(
            "currentPageIndicatorTintColor",
            &["currentPageIndicatorTintColor"],
            &["pageControl"],
        ),
        on("distribution", &["distribution"], &["stackView"]),
        on(
            "directionalLayoutMargins",
            &["directionalLayoutMargins"],
            &[],
        ),
        on("layoutMargins", &["layoutMargins"], &[]),
        on("tintColor", &["tintColor"], &[]),
        on(
            "font",
            &["fontDescription"],
            &["button", "label", "textField", "textView"],
        ),
        on("hidden", &["hidden"], &[]),
        on("highlightedImage", &["highlightedImage"], &["imageView"]),
        on("image", &["image"], &["imageView"]),
        on(
            "insetsLayoutMarginsFromSafeArea",
            &["insetsLayoutMarginsFromSafeArea"],
            &[],
        ),
        on(
            "layoutMarginsFollowReadableWidth",
            &["layoutMarginsFollowReadableWidth"],
            &[],
        ),
        on(
            "maximumTrackTintColor",
            &["maximumTrackTintColor"],
            &["slider"],
        ),
        on(
            "minimumTrackTintColor",
            &["minimumTrackTintColor"],
            &["slider"],
        ),
        on("onTintColor", &["onTintColor"], &["switch"]),
        on(
            "pageIndicatorTintColor",
            &["pageIndicatorTintColor"],
            &["pageControl"],
        ),
        on(
            "preservesSuperviewLayoutMargins",
            &["preservesSuperviewLayoutMargins"],
            &[],
        ),
        on(
            "progressTintColor",
            &["progressTintColor"],
            &["progressView"],
        ),
        on("sectionIndexColor", &["sectionIndexColor"], &["tableView"]),
        on("selectedColor", &["selectedColor"], &["colorWell"]),
        on(
            "selectedSegmentTintColor",
            &["selectedSegmentTintColor"],
            &["segmentedControl"],
        ),
        on("separatorColor", &["separatorColor"], &["tableView"]),
        on("shadowColor", &["shadowColor"], &["label"]),
        on("spacing", &["spacing", "spacingType"], &["stackView"]),
        on("textColor", &["textColor"], TEXTS),
        on("thumbTintColor", &["thumbTintColor"], &["slider", "switch"]),
        on("trackTintColor", &["trackTintColor"], &["progressView"]),
    ]
};

/// The properties that an element has.
fn properties(element: &Element) -> impl Iterator<Item = &'static Property> {
    let name = element.name.as_str();
    let has = move |property: &&Property| property.of.is_empty() || property.of.contains(&name);
    PROPERTIES.iter().filter(has)
}

fn is_said(variation: &Element, name: &str) -> bool {
    let mut children = variation.children.iter();
    variation.attribute(name).is_some() || children.any(|child| child.is_for(name))
}

/// Whether a size class changes a property.
pub(super) fn changes(element: &Element, name: &str) -> bool {
    let mut variations = element.children_named("variation");
    variations.any(|variation| is_said(variation, name))
}

/// Refuse what a variation has beside the properties above.
fn refuse_others(element: &Element, variations: &[(SizeClasses, &Element)]) -> Result<(), String> {
    let known = properties(element).flat_map(|property| property.says);
    let mut known: BTreeSet<&str> = known.copied().collect();
    if element.name == "imageView" {
        // Where the images are.
        known.insert("catalog");
    }
    for (classes, variation) in variations {
        for mask in variation.children_named("mask") {
            let kind = mask.attribute("key").unwrap_or_default();
            if !["subviews", "constraints"].contains(&kind) {
                return Err(format!(
                    "a <mask> of the '{kind}' of a view is not supported"
                ));
            }
            let mut references = mask.children.iter();
            let is_known = |name: &str| ["include", "exclude"].contains(&name);
            if let Some(other) = references.find(|child| !is_known(&child.name)) {
                return Err(format!("a <{}> of a <mask> is not supported", other.name));
            }
        }
        // `ibtool` writes no image for it.
        if variation.child("imageReference").is_some() {
            return Err("an <imageReference> of a <variation> is not supported yet".to_string());
        }
        let attributes = variation.attributes.keys().map(String::as_str);
        let attributes = attributes.filter(|name| *name != "key");
        let children = variation.children.iter();
        let children = children.filter(|child| child.name != "mask");
        let children = children.map(|child| child.attribute("key").unwrap_or(&child.name));
        let is_default = classes.is_any();
        let mut names = attributes.chain(children);
        if let Some(name) = names.find(|name| is_default || !known.contains(name)) {
            return Err(format!(
                "a <variation> of the {name} of a <{}> is not supported yet",
                element.name
            ));
        }
    }
    Ok(())
}

/// The value of a property of a view, which `element` says.
fn value(
    graph: &mut Graph,
    view: &Element,
    element: &Element,
    path: &str,
) -> Result<Value, String> {
    let is = |name: &str| element.attribute(name) == Some("YES");
    // An attributed text has its own font and colour, but only for any size class.
    let is_own = element.name == view.name || element.is_for(TAKEN);
    let is_attributed = is_own && text::has_attributed(view, graph.context.text_source());
    let object = match path {
        "alignment" | "axis" | "distribution" => {
            let value = choice(element, path, stack::choices(path))?;
            Some(integer(graph, value.unwrap_or(Value::Small(0))))
        }
        "spacing" => match stack::spacing(element)? {
            Some(spacing) => {
                let value = vec![("NS.dblval", Value::Double(spacing))];
                Some(graph.add("NSNumber", value))
            }
            None => Some(integer(graph, Value::Small(0))),
        },
        "insetsLayoutMarginsFromSafeArea" => {
            let is_inset = element.attribute(path) != Some("NO");
            Some(integer(graph, Value::Small(is_inset.into())))
        }
        "hidden"
        | "baselineRelativeArrangement"
        | "layoutMarginsFollowReadableWidth"
        | "preservesSuperviewLayoutMargins" => Some(integer(graph, Value::Small(is(path).into()))),
        "layoutMargins" | "directionalLayoutMargins" => Some(margins(graph, element, path)?),
        "image" | "highlightedImage" => image_of(graph, element, path)?,
        "font" => {
            let own = element.child("fontDescription");
            let own = own.filter(|_| !is_attributed);
            let size = match view.name.as_str() {
                "button" => title_size(graph.context, view),
                "textField" => 12.0,
                _ => 17.0,
            };
            // The other buttons have no text.
            let texts = [None, Some("custom"), Some("system"), Some("roundedRect")];
            let has_text = view.name != "button" || texts.contains(&view.attribute("buttonType"));
            match has_text || own.is_some() {
                true => Some(font_object(graph, own, size)?),
                false => None,
            }
        }
        "textColor" if is_attributed => None,
        _ => match (keyed(element, "color", path), view.name.as_str(), path) {
            (Some(colour), ..) => {
                let place = graph.context.colour_place();
                let (name, colour) = describe_colour(graph, colour, None, place)?;
                let is_background = path == "backgroundColor" && is_own;
                match is_background && table::says_its_own_background(view, (name, colour)) {
                    true => None,
                    false => Some(described_colour(graph, name, &colour)),
                }
            }
            (None, "label", _) if is_nil(element, path) => None,
            (None, "label" | "textField", "textColor") => Some(label_colour(graph)),
            _ => None,
        },
    };
    Ok(object.map_or(Value::Nil, at))
}

fn integer(graph: &mut Graph, value: Value) -> usize {
    graph.add("NSNumber", vec![("NS.intval", value)])
}

fn margins(graph: &mut Graph, element: &Element, path: &str) -> Result<usize, String> {
    let is_directional = path == "directionalLayoutMargins";
    let own = match is_directional {
        true => keyed(element, "directionalEdgeInsets", path),
        false => keyed(element, "edgeInsets", path),
    };
    let margins = own.map(|own| Margins::read(own, is_directional));
    let margins = margins.transpose()?.unwrap_or(Margins::equal(0.0));
    let (kind, names) = match is_directional {
        true => (
            14,
            [
                "NS.dirEdgeVal.top",
                "NS.dirEdgeVal.leading",
                "NS.dirEdgeVal.bottom",
                "NS.dirEdgeVal.trailing",
            ],
        ),
        false => (
            11,
            [
                "NS.edgeval.top",
                "NS.edgeval.left",
                "NS.edgeval.bottom",
                "NS.edgeval.right",
            ],
        ),
    };
    let sides = [margins.top, margins.left, margins.bottom, margins.right];
    let mut attributes = vec![("NS.special", Value::Small(kind))];
    attributes.extend(names.into_iter().zip(sides.map(Value::Double)));
    Ok(graph.add("NSValue", attributes))
}

/// Note what changes in a constraint, which is only its constant.
pub(super) fn constraint(
    graph: &mut Graph,
    element: &Element,
    object: usize,
) -> Result<(), String> {
    let variations = variations(element)?;
    let mut values = Vec::new();
    for (classes, variation) in variations.into_iter().rev() {
        let known = ["key", "constant", "symbolic", "symbolType"];
        let mut names = variation.attributes.keys();
        let other = names.find(|name| !known.contains(&name.as_str()));
        if classes.is_any() || other.is_some() {
            return Err(format!(
                "a <variation> of the {} of a constraint is not supported yet",
                other.map_or("default", String::as_str)
            ));
        }
        if let Some(child) = variation.children.first() {
            return Err(format!(
                "a <{}> of a <variation> of a constraint is not supported",
                child.name
            ));
        }
        if variation.attribute("constant").is_some() {
            let (is_standard, constant) = constant(variation)?;
            values.push((classes, is_standard, constant));
        }
    }
    if !values.is_empty() {
        let (is_standard, constant) = constant(element)?;
        values.push((SizeClasses::default(), is_standard, constant));
        graph.changes.insert(object, vec![Change::Constant(values)]);
    }
    Ok(())
}

/// What says the constant of a constraint where the lists are not read: the constraint or one
/// of its variations.
pub(super) fn with_constant(screen: SizeClasses, element: &Element) -> Result<&Element, String> {
    let mut variations = variations(element)?.into_iter().rev();
    let own = variations.find(|(classes, variation)| {
        classes.include(screen) && variation.attribute("constant").is_some()
    });
    Ok(own.map_or(element, |(_, variation)| variation))
}

fn constant(element: &Element) -> Result<(bool, f64), String> {
    let is_standard = element.attribute("symbolic") == Some("YES")
        || element.attribute("symbolType") == Some("standard");
    let constant = number_attribute(element, "constant")?.unwrap_or(0.0);
    Ok((is_standard, constant))
}

/// The lists of what changes, one for each object at the top of the nib that has any.
pub(super) fn lists(graph: &mut Graph, top_level: &[usize]) -> Vec<usize> {
    let changes = std::mem::take(&mut graph.changes);
    let mut lists = Vec::new();
    if changes.is_empty() {
        return lists;
    }
    let any = graph.add("UITraitCollection", Attributes::new());
    let mut places = vec![usize::MAX; graph.objects.len()];
    for (place, object) in graph.order().into_iter().enumerate() {
        places[object] = place;
    }
    // The cells of a table with its own rows are not in the views of the table.
    let mut rows = graph
        .objects
        .iter()
        .filter(|object| object.class == "UITableViewRow");
    let cells = rows.by_ref().flat_map(|row| &row.attributes);
    let cells = cells.filter_map(|(key, value)| match value {
        Value::Integer(cell) if *key == "UITableRowCell" => Some(*cell as usize),
        _ => None,
    });
    let mut roots = Vec::new();
    for top in top_level {
        match graph.held.get(top) {
            Some(held) if held.kind == Kind::BarItem => roots.extend(&held.views),
            _ => roots.push(*top),
        }
    }
    let top_level = [roots, cells.collect()].concat();
    for top in &top_level {
        let (mut on_screen, mut order) = (BTreeSet::new(), Vec::new());
        attached(graph, *top, &mut on_screen);
        visit(graph, *top, &on_screen, &mut BTreeMap::new(), &mut order);
        order.retain(|object| changes.contains_key(object));
        if order.is_empty() {
            continue;
        }
        let mut storages = Vec::new();
        let mut inside = Vec::new();
        for object in order {
            for change in &changes[&object] {
                if let Change::Contents("traitStorageConstraints", all, _) = change {
                    let items = all.iter().flat_map(|constraint| items(graph, *constraint));
                    let listed = |item| graph.listed_instead.get(&item).copied().unwrap_or(item);
                    inside.extend(items.map(listed));
                }
                inside.push(object);
                storages.push(storage(graph, object, change, any, &places));
            }
        }
        let mut seen = BTreeSet::from([*top]);
        inside.retain(|object| seen.insert(*object));
        let storages = graph.collection("NSArray", &storages);
        let inside = set(graph, "NSSet", &inside);
        lists.push(graph.add(
            "_UITraitStorageList",
            vec![
                ("UITopLevelObject", at(*top)),
                ("UITraitStorages", at(storages)),
                ("UIDescendants", at(inside)),
            ],
        ));
    }
    lists
}

/// The views that are on the screen where the lists are not read.
fn attached(graph: &Graph, view: usize, views: &mut BTreeSet<usize>) {
    views.insert(view);
    let held = graph.held.get(&view);
    for inside in held.into_iter().flat_map(|held| &held.installed_views) {
        attached(graph, *inside, views);
    }
}

/// What a constraint relates.
fn items(graph: &Graph, constraint: usize) -> impl Iterator<Item = usize> {
    let attributes = graph.objects[constraint].attributes.iter();
    attributes.filter_map(|(key, value)| match value {
        Value::Integer(item) if ["NSFirstItem", "NSSecondItem"].contains(key) => {
            Some(*item as usize)
        }
        _ => None,
    })
}

/// The objects whose changes the nib has, in its order: a view, what its constraints relate
/// further in, and the views in it. So an object can come more than once.
fn visit(
    graph: &Graph,
    object: usize,
    attached: &BTreeSet<usize>,
    belongs: &mut BTreeMap<usize, usize>,
    order: &mut Vec<usize>,
) {
    order.push(object);
    let Some(held) = graph.held.get(&object) else {
        return;
    };
    // The cell has the views in its content view too, so those come twice.
    let twice = match held.kind {
        Kind::CellContent => &*held.installed_views,
        _ => &[],
    };
    let mut near: BTreeSet<usize> = held.views.iter().copied().collect();
    if held.kind != Kind::Plain {
        let inside = held.installed_views.iter();
        let inside = inside.filter_map(|view| graph.held.get(view));
        near.extend(inside.flat_map(|held| &held.views));
    }
    // A view belongs to the first constraint that relates it, which can be one further in.
    for constraint in &held.constraints {
        for item in items(graph, *constraint) {
            belongs.entry(item).or_insert(*constraint);
        }
    }
    let views_first = [Kind::Effect, Kind::OldCellContent].contains(&held.kind);
    if views_first {
        for view in &held.views {
            visit(graph, *view, attached, belongs, order);
        }
    }

    let is_attached = |constraint: &&usize| {
        let mut views = items(graph, **constraint).filter(|item| graph.held.contains_key(item));
        views.all(|view| attached.contains(&view))
    };
    let on_screen = held.installed.iter().filter(is_attached);
    for constraint in held.constraints.iter().chain(on_screen) {
        order.push(*constraint);
        for item in items(graph, *constraint) {
            let is_further_in = !near.contains(&item) && is_inside(graph, object, item);
            if is_further_in && belongs.get(&item) == Some(constraint) {
                visit(graph, item, attached, belongs, order);
            }
        }
    }
    if !views_first {
        for view in held.views.iter().chain(twice) {
            visit(graph, *view, attached, belongs, order);
        }
    }
}

fn is_inside(graph: &Graph, outer: usize, object: usize) -> bool {
    let views = graph.held.get(&outer).map_or(&[][..], |held| &held.views);
    views
        .iter()
        .any(|view| *view == object || is_inside(graph, *view, object))
}

/// The object for one thing that changes. `any` stands for any size class, and `places` is
/// the order of the objects in the nib.
fn storage(
    graph: &mut Graph,
    object: usize,
    change: &Change,
    any: usize,
    places: &[usize],
) -> usize {
    let (class, path) = match change {
        Change::Property(path, _) => ("_UIAttributeTraitStorage", *path),
        Change::Constant(_) => ("_UIAttributeTraitStorage", "encodedConstant"),
        Change::Contents(path, ..) => ("_UIRelationshipTraitStorage", *path),
    };
    let path = graph.string(path);
    let mut attributes = vec![("UIObject", at(object)), ("UIKeyPath", at(path))];
    let mut records = Vec::new();
    let mut record = |graph: &mut Graph, classes, says| {
        let class = format!("{class}Record");
        let classes = traits(graph, classes, any);
        let attributes = [vec![("UITraitCollection", at(classes))], says].concat();
        records.push(graph.add(&class, attributes));
    };
    match change {
        Change::Property(_, values) => {
            for (classes, value) in values {
                record(graph, *classes, vec![("UIValue", value.clone())]);
            }
        }
        Change::Constant(values) => {
            for (classes, is_standard, constant) in values {
                let symbol = match is_standard {
                    true => at(graph.string("NSSpace")),
                    false => Value::Nil,
                };
                let constant = vec![
                    ("UISymbolicConstant", symbol),
                    ("UINumericConstant", Value::Double(*constant)),
                ];
                let constant = graph.add("_NSLayoutConstraintConstant", constant);
                record(graph, *classes, vec![("UIValue", at(constant))]);
            }
        }
        Change::Contents(_, _, contents) => {
            for (classes, added, removed) in contents {
                let [added, removed] = [added, removed].map(|objects| {
                    let mut objects = objects.clone();
                    objects.sort_by_key(|object| places[*object]);
                    at(set(graph, "NSSet", &objects))
                });
                let says = vec![("UIAddedObjects", added), ("UIRemovedObjects", removed)];
                record(graph, *classes, says);
            }
        }
    }
    let records = graph.collection("NSMutableArray", &records);
    attributes.push(("UIRecords", at(records)));
    if let Change::Contents(_, all, _) = change {
        let all = set(graph, "NSOrderedSet", all);
        attributes.push(("UIRelationshipCandidates", at(all)));
    }
    graph.add(class, attributes)
}

fn traits(graph: &mut Graph, classes: SizeClasses, any: usize) -> usize {
    if classes.is_any() {
        return any;
    }
    let [horizontal, vertical, gamut, style, idiom] = classes.traits();
    let mut attributes = Attributes::new();
    for (key, class) in [
        (
            "UITraitCollectionBuiltinTrait-_UITraitNameUserInterfaceIdiom",
            idiom,
        ),
        (
            "UITraitCollectionBuiltinTrait-_UITraitNameDisplayGamut",
            gamut,
        ),
        (
            "UITraitCollectionBuiltinTrait-_UITraitNameHorizontalSizeClass",
            horizontal,
        ),
        (
            "UITraitCollectionBuiltinTrait-_UITraitNameVerticalSizeClass",
            vertical,
        ),
        (
            "UITraitCollectionBuiltinTrait-_UITraitNameUserInterfaceStyle",
            style,
        ),
    ] {
        attributes.extend(class.map(|class| (key, Value::Small(class))));
    }
    graph.add("UITraitCollection", attributes)
}

/// A set. [`Graph::nib`] gives each entry its number.
fn set(graph: &mut Graph, class: &str, objects: &[usize]) -> usize {
    let entries = objects.iter().map(|object| ("NS.object", at(*object)));
    graph.add(class, entries.collect())
}

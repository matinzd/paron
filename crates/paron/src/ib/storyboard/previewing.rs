//! Peek and pop: what a segue shows while a finger presses its view, and what it does when the
//! finger presses harder.
//!
//! In the document, the segue has two others inside: `preview` and `commit`. In the nibs, each of
//! them has a template of its own beside the one of the segue. The view keeps both in a storage
//! object, and a registrant tells the controller where a finger can press: on the view itself, or
//! on the table or the collection view around it.

use super::{
    Attributes, Graph, Scene, at, connections_in, declared_connections, id_of, segue, starts_cell,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The connection of a view to its storage, with both segues inside. [`settle`] adds it.
pub(super) const STORAGE: &str = "previewingStorage";

/// The connection of a view to the registrant for it. [`settle`] adds it.
pub(super) const REGISTRANT: &str = "previewingRegistrant";

/// The kind that [`settle`] gives to the segue that shows the preview.
pub(super) const KIND: &str = "previewing";

/// Take both segues out of each segue that has them, and add what a nib has for them.
pub(super) fn settle(document: &mut Element) -> Result<(), String> {
    settle_inside(document, false, false).map(|_| ())
}

/// Returns whether the table or the collection view around the element needs a registrant.
/// `is_reused` is whether the element is in a cell that has a nib of its own.
fn settle_inside(element: &mut Element, is_in_list: bool, is_reused: bool) -> Result<bool, String> {
    let is_list = matches!(element.name.as_str(), "tableView" | "collectionView");
    let mut is_needed = false;
    for child in &mut element.children {
        let holds_cells = matches!(
            (element.name.as_str(), child.name.as_str()),
            ("tableView", "prototypes") | ("collectionView", "cells" | "collectionReusableView")
        );
        is_needed |= settle_inside(child, is_in_list || is_list, is_reused || holds_cells)?;
    }
    let has_preview = take_previews(element)?;
    if (is_list && is_needed) || (has_preview && !is_in_list) {
        let id = id_of(element)?;
        if is_reused {
            return Err(format!(
                "a <segue> with a preview is in the <{}> {id}, which is in a cell that is reused. \
                 This stops ibtool too",
                element.name
            ));
        }
        let registrant = named(REGISTRANT, format!("{id}-registrant"));
        connections_of(element).push(registrant);
    }
    Ok(!is_list && (is_needed || (has_preview && is_in_list)))
}

/// Move the segues inside the ones of a view to its storage. Returns whether there are any.
fn take_previews(source: &mut Element) -> Result<bool, String> {
    let has_preview = |segue: &Element| segue.child("segue").is_some();
    if !declared_connections(source).any(has_preview) {
        return Ok(false);
    }
    let id = id_of(source)?.to_string();
    // `ibtool` stops for a bar button, a gesture recognizer and a controller.
    let is_view = matches!(
        source.name.as_str(),
        "button" | "tableViewCell" | "collectionViewCell"
    ) || segue::trigger(source).is_ok_and(|event| event != 0);
    if !is_view {
        return Err(format!(
            "the <segue> of the <{}> {id} has a preview, which stops ibtool too",
            source.name
        ));
    }
    let connections = connections_of(source);
    let mut segues = connections.iter_mut().filter(|it| it.name == "segue");
    let Some(segue) = segues.find(|segue| has_preview(segue)) else {
        return Ok(false);
    };
    let mut inside = std::mem::take(&mut segue.children);
    let mut take = |key: &str| {
        let position = inside
            .iter()
            .position(|it| it.name == "segue" && it.attribute("key") == Some(key))?;
        Some(inside.remove(position))
    };
    let (Some(commit), Some(preview)) = (take("commit"), take("preview")) else {
        return Err(format!(
            "the <segue> of {id} needs both a commit and a preview, or ibtool stops too"
        ));
    };
    let commit = inherited(commit, segue, "parent")?;
    let mut preview = inherited(preview, &commit, "commit")?;
    if let Some(kind) = preview.attribute("kind").filter(|_| !inherits(&preview)) {
        return Err(format!(
            "a preview of kind '{kind}' for the <segue> of {id} stops ibtool too"
        ));
    }
    let attributes = &mut preview.attributes;
    attributes.insert("kind".to_string(), KIND.to_string());
    // The template of a preview has a class and a style of its own.
    attributes
        .retain(|name, _| ["kind", "id", "identifier", "destination"].contains(&name.as_str()));
    segue.children = inside;
    if segues.any(|segue| has_preview(segue)) {
        return Err(format!(
            "more than one <segue> of {id} has a preview, and ibtool keeps only one of them"
        ));
    }
    let mut storage = named(STORAGE, format!("{}-storage", id_of(segue)?));
    let trigger = segue.attributes.get_key_value("trigger");
    let trigger = trigger.map(|(name, value)| (name.clone(), value.clone()));
    storage.attributes.extend(trigger);
    let segue = id_of(segue)?.to_string();
    storage.attributes.insert("segue".to_string(), segue);
    storage.children = vec![commit, preview];
    connections.push(storage);
    Ok(true)
}

fn inherits(segue: &Element) -> bool {
    segue.attribute("inheritsFrom").is_some()
}

/// A segue inside another one with what it takes from that one, which is everything or nothing.
fn inherited(mut segue: Element, from: &Element, name: &str) -> Result<Element, String> {
    match segue.attribute("inheritsFrom") {
        None => {}
        Some(other) if other == name => {
            let own = ["id", "key", "inheritsFrom"].map(|name| segue.attributes.remove_entry(name));
            segue.attributes.clone_from(&from.attributes);
            segue.attributes.extend(own.into_iter().flatten());
            segue.attributes.remove("animates");
        }
        Some(other) => {
            return Err(format!(
                "the <segue> {} inherits from '{other}', which is not supported yet",
                id_of(&segue)?
            ));
        }
    }
    Ok(segue)
}

fn named(name: &str, id: String) -> Element {
    Element {
        name: name.to_string(),
        attributes: [("id".to_string(), id)].into(),
        ..Element::default()
    }
}

fn connections_of(element: &mut Element) -> &mut Vec<Element> {
    let children = &mut element.children;
    let position = children.iter().position(|it| it.name == "connections");
    let position = position.unwrap_or_else(|| {
        children.push(Element {
            name: "connections".to_string(),
            ..Element::default()
        });
        children.len() - 1
    });
    &mut children[position].children
}

/// Make the storage of a view, and return the attribute of the view for it.
pub(super) fn storage(
    graph: &mut Graph,
    view: &Element,
) -> Result<Option<(&'static str, Value)>, String> {
    let Some(storage) = connections_named(view, STORAGE).next() else {
        return Ok(None);
    };
    let object = graph.push("UIStoryboardPreviewingSegueTemplateStorage", vec![], false);
    graph.ids.insert(id_of(storage)?.to_string(), object);
    // For an accessory, the cell has it after all that is of a cell.
    let attribute = ("UIViewPreviewingSegueTemplateStorage", at(object));
    Ok((!is_of_accessory(storage)).then_some(attribute))
}

/// The attribute of a cell for the storage of its accessory, which the cell has already.
pub(super) fn of_accessory(
    graph: &Graph,
    cell: &Element,
) -> Result<Option<(&'static str, Value)>, String> {
    let storage = storage_of(graph, cell)?.filter(|(_, is_of_accessory)| *is_of_accessory);
    Ok(storage.map(|(it, _)| ("UIAccessoryActionPreviewingSegueTemplateStorage", at(it))))
}

/// The storage that a view has already, and whether it is for the accessory of a cell.
pub(super) fn storage_of(graph: &Graph, view: &Element) -> Result<Option<(usize, bool)>, String> {
    let storage = connections_named(view, STORAGE).next();
    let storage = storage.map(|it| Ok((graph.ids[id_of(it)?], is_of_accessory(it))));
    storage.transpose()
}

/// Whether a segue starts at the accessory of a cell. A storage says it as the segue does.
fn is_of_accessory(element: &Element) -> bool {
    element.attribute("trigger") == Some("accessoryAction")
}

/// The segue that commits a preview and the one that shows it, in a storage.
fn segues(storage: &Element) -> &[Element] {
    &storage.children
}

/// The outlet of a storage to the segue that commits.
const COMMIT: &str = "commitTemplate";

/// An outlet: its name, the source and the destination.
type Outlet<'a> = (&'static str, &'a str, &'a str);

/// The outlets for what [`settle`] adds to `views`, which are somewhere in `root`, in the order in
/// which `ibtool` numbers what is outside the nib. That is the order of the document, and the
/// opposite for registrants. The segues that commit go by the names of their classes first. In the
/// nib of a cell they do not, and the cell is before the other views, which are in the opposite
/// order.
pub(super) fn numbered<'a>(
    root: &'a Element,
    views: &[&'a Element],
    is_of_cell: bool,
) -> Result<Vec<Outlet<'a>>, String> {
    let views = in_order(root, views, false);
    let mut order = views.clone();
    if let (true, [_, inside @ ..]) = (is_of_cell, order.as_mut_slice()) {
        inside.reverse();
    }
    let mut outlets = Vec::new();
    for (view, _) in &order {
        for storage in connections_named(view, STORAGE) {
            let commit = segues(storage).first().map(segue::class).transpose()?;
            let own = outlets_of(view, storage)?.into_iter();
            let counts = |outlet: &Outlet| outlet.0 == COMMIT && !is_of_cell;
            outlets.extend(own.map(|it| (commit.filter(|_| counts(&it)), it)));
        }
    }
    outlets.sort_by_key(|(class, _)| *class);
    let mut outlets: Vec<Outlet> = outlets.into_iter().map(|(_, outlet)| outlet).collect();
    outlets.extend(of_registrants(&views)?);
    Ok(outlets)
}

/// The same outlets in the order in which `ibtool` lists them: from the last view to the first,
/// but those in the cells of a section from the first to the last. `is_in_cell` is whether `root`
/// is such a cell, as each cell with a nib of its own is.
pub(super) fn listed<'a>(
    root: &'a Element,
    views: &[&'a Element],
    is_in_cell: bool,
) -> Result<Vec<Outlet<'a>>, String> {
    let views = in_order(root, views, is_in_cell);
    let outside = views.iter().rev().filter(|(_, is_in_cell)| !is_in_cell);
    let inside = views.iter().filter(|(_, is_in_cell)| *is_in_cell);
    let mut outlets = of_storages(outside.chain(inside))?;
    outlets.extend(of_registrants(&views)?);
    Ok(outlets)
}

/// The same for the nib of a controller. There, the objects of the scene are from the last to the
/// first, and what each of them holds is in the order of the document.
pub(super) fn listed_of_controller<'a>(
    scene: &'a Element,
    views: &[&'a Element],
) -> Result<Vec<Outlet<'a>>, String> {
    let objects = scene.child("objects").into_iter();
    let objects = objects.flat_map(|objects| objects.children.iter().rev());
    let order: Vec<_> = objects
        .flat_map(|object| in_order(object, views, true))
        .collect();
    let mut outlets = of_storages(order.iter())?;
    outlets.extend(of_registrants(&in_order(scene, views, false))?);
    Ok(outlets)
}

fn connections_named<'a>(view: &'a Element, name: &str) -> impl Iterator<Item = &'a Element> {
    declared_connections(view).filter(move |it| it.name == name)
}

/// A view, and whether it is in a cell of a section.
type Place<'a> = (&'a Element, bool);

fn of_storages<'a: 'b, 'b>(
    views: impl Iterator<Item = &'b Place<'a>>,
) -> Result<Vec<Outlet<'a>>, String> {
    let mut outlets = Vec::new();
    for (view, _) in views {
        for storage in connections_named(view, STORAGE) {
            outlets.extend(outlets_of(view, storage)?);
        }
    }
    Ok(outlets)
}

fn of_registrants<'a>(views: &[Place<'a>]) -> Result<Vec<Outlet<'a>>, String> {
    let mut outlets = Vec::new();
    for (view, _) in views.iter().rev() {
        for registrant in connections_named(view, REGISTRANT) {
            outlets.push(("sourceView", id_of(registrant)?, id_of(view)?));
        }
    }
    Ok(outlets)
}

fn outlets_of<'a>(view: &'a Element, storage: &'a Element) -> Result<Vec<Outlet<'a>>, String> {
    let own = id_of(storage)?;
    let mut outlets = vec![("sender", own, id_of(view)?)];
    for (name, segue) in [COMMIT, "previewTemplate"].into_iter().zip(segues(storage)) {
        outlets.push((name, own, id_of(segue)?));
    }
    Ok(outlets)
}

/// Those of `views` that are in `root`, in the order of the document.
fn in_order<'a>(root: &'a Element, views: &[&'a Element], is_in_cell: bool) -> Vec<Place<'a>> {
    let is_one = views.iter().any(|view| std::ptr::eq(*view, root));
    let mut found: Vec<_> = is_one.then_some((root, is_in_cell)).into_iter().collect();
    for child in &root.children {
        let is_in_cell = is_in_cell != starts_cell(&root.name, child);
        found.extend(in_order(child, views, is_in_cell));
    }
    found
}

/// What the nib of a view or a cell needs from the controller for such a connection.
pub(super) fn needed(connection: &Element) -> Vec<&str> {
    let needed: Vec<&Element> = match connection.name.as_str() {
        REGISTRANT => vec![connection],
        STORAGE => segues(connection).iter().collect(),
        _ => Vec::new(),
    };
    needed
        .into_iter()
        .filter_map(|it| it.attribute("id"))
        .collect()
}

/// What the controller of a scene has for the previews.
#[derive(Default)]
pub(super) struct Previews<'a> {
    /// The segues that commit.
    pub commits: Vec<&'a Element>,
    /// The segues that show the preview.
    pub shown: Vec<&'a Element>,
    pub registrants: Vec<&'a Element>,
    /// The one that commits for a segue of the document, by the identifier of the segue.
    commit_of: BTreeMap<&'a str, &'a str>,
}

impl<'a> Previews<'a> {
    pub(super) fn of(scene: &Scene<'a>) -> Previews<'a> {
        let mut found = Previews::default();
        let parts = scene.parts().into_iter();
        for (_, connection) in parts.flat_map(connections_in) {
            if connection.name == REGISTRANT {
                found.registrants.push(connection);
            } else if let (STORAGE, [commit, preview]) =
                (connection.name.as_str(), segues(connection))
            {
                let ids = connection.attribute("segue").zip(commit.attribute("id"));
                found.commit_of.extend(ids);
                found.commits.push(commit);
                found.shown.push(preview);
            }
        }
        found
    }

    /// Add the objects. Returns them, and the lists of the controller.
    pub(super) fn add(&self, graph: &mut Graph) -> Result<(Vec<usize>, Attributes), String> {
        let commits = segue::templates(graph, &self.commits)?;
        let previews = segue::templates(graph, &self.shown)?;
        let mut registrants = Vec::new();
        for registrant in &self.registrants {
            let object = graph.push("UIStoryboardPreviewingRegistrant", vec![], false);
            graph.ids.insert(id_of(registrant)?.to_string(), object);
            registrants.push(object);
        }
        let mut lists = Attributes::new();
        for (key, objects) in [
            ("UIStoryboardPreviewSegueTemplates", &previews),
            ("UIStoryboardCommitSegueTemplates", &commits),
            ("UIStoryboardPreviewingRegistrants", &registrants),
        ] {
            if !objects.is_empty() {
                lists.push((key, at(graph.collection("NSArray", objects))));
            }
        }
        Ok(([commits, previews, registrants].concat(), lists))
    }

    /// Everything that is not a segue of the document, by identifier.
    pub(super) fn ids(&self) -> Vec<&'a str> {
        let all = self.commits.iter().chain(&self.shown);
        let all = all.chain(&self.registrants);
        all.filter_map(|it| it.attribute("id")).collect()
    }

    /// The same with the segues, each after the one that commits for it.
    pub(super) fn with(&self, segues: Vec<&'a str>) -> Vec<&'a str> {
        let commits: BTreeSet<&str> = self.commit_of.values().copied().collect();
        let mut all = self.ids();
        all.retain(|id| !commits.contains(id));
        for segue in segues {
            all.extend(self.commit_of.get(segue));
            all.push(segue);
        }
        all
    }
}

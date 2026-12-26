//! The connections that lead out of their scene. Copying a view to another scene leaves them
//! behind, and `ibtool` leaves them out without a word.

use super::menu::descendants;
use crate::formats::xml::Element;
use std::collections::BTreeSet;

/// Whether an element is a connection to something that is not among these objects.
fn is_lost(element: &Element, ids: &BTreeSet<String>) -> bool {
    let is_connection = matches!(
        element.name.as_str(),
        "action" | "outlet" | "outletCollection"
    );
    let destination = element.attribute("destination");
    is_connection && destination.is_some_and(|id| !ids.contains(id))
}

/// The identifiers of a scene, or of the objects of a xib.
fn ids(part: &Element) -> BTreeSet<String> {
    let elements = descendants(part).into_iter();
    let ids = elements.filter_map(|element| element.attribute("id"));
    ids.map(str::to_string).collect()
}

/// Remove them.
pub(super) fn remove_lost(document: &mut Element) {
    let scenes = document.children.iter_mut();
    let mut scenes = scenes.filter(|child| child.name == "scenes").peekable();
    if scenes.peek().is_none() {
        let ids = ids(document);
        return remove(document, &ids);
    }
    for scene in scenes.flat_map(|scenes| &mut scenes.children) {
        let ids = ids(scene);
        remove(scene, &ids);
    }
}

fn remove(element: &mut Element, ids: &BTreeSet<String>) {
    // `ibtool` keeps the action of a command, but not where it leads.
    if element.name == "command" {
        return;
    }
    element.children.retain(|child| !is_lost(child, ids));
    let children = element.children.iter_mut();
    children.for_each(|child| remove(child, ids));
}

/// Name them.
pub(super) fn warn_of_lost(document: &Element, warnings: &mut Vec<String>) {
    let scenes = document.children_named("scenes");
    let mut parts: Vec<_> = scenes.flat_map(|scenes| &scenes.children).collect();
    let mut place = "the same scene";
    if parts.is_empty() {
        parts.push(document);
        place = "the document";
    }
    for part in parts {
        let ids = ids(part);
        let sources = descendants(part).into_iter();
        for source in sources.filter(|source| source.name != "command") {
            let connections = source.children_named("connections");
            let connections = connections.flat_map(|connections| &connections.children);
            for connection in connections.filter(|connection| is_lost(connection, &ids)) {
                let text = |name: &str| connection.attribute(name).unwrap_or_default();
                let name = match connection.name.as_str() {
                    "action" => text("selector"),
                    _ => text("property"),
                };
                warnings.push(format!(
                    "the <{}> {name} of {} is left out, because {} is not in {place}",
                    connection.name,
                    source.attribute("id").unwrap_or_default(),
                    text("destination")
                ));
            }
        }
    }
}

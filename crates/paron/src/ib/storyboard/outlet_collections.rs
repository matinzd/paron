//! The order of the objects in outlet collections, and of the collections of one object.

use super::controller;
use crate::formats::xml::Element;
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// Put the connections of outlet collections in the order in which `ibtool` takes them. That is the
/// order of the document, but each time `ibtool` takes a nib out of the scene, those that lead out
/// of the nib go behind the others.
pub(super) fn settle(document: &mut Element) {
    let mut depths = BTreeMap::new();
    count(document, 0, &mut depths);
    sort(document, &depths);
}

/// How many nibs each object is in, by identifier.
fn count(element: &Element, depth: usize, depths: &mut BTreeMap<String, usize>) {
    let id = element.attribute("id");
    depths.extend(id.map(|id| (id.to_string(), depth)));
    for child in &element.children {
        let depth = depth + usize::from(starts_nib(element, child));
        count(child, depth, depths);
    }
}

/// Whether an element has a nib inside the one of what holds it.
fn starts_nib(holder: &Element, element: &Element) -> bool {
    match element.name.as_str() {
        "tableViewCell" => holder.name == "prototypes",
        "collectionViewCell" => holder.name == "cells",
        "collectionReusableView" => holder.name == "collectionView",
        _ => controller::is_controller(holder) && element.attribute("key") == Some("view"),
    }
}

fn sort(element: &mut Element, depths: &BTreeMap<String, usize>) {
    if element.name == "connections" {
        element.children.sort_by_key(|connection| {
            let destination = connection.attribute("destination");
            let depth = destination.and_then(|id| depths.get(id));
            (connection.name == "outletCollection").then_some(Reverse(depth.copied()))
        });
    }
    for child in &mut element.children {
        sort(child, depths);
    }
}

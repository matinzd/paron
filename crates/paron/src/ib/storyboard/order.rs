//! The order in which a nib has the views of a document and what they are connected to.

use std::collections::BTreeMap;

use super::{
    background, bar_items, collection, controller, effect, picker, subviews, table, view_of,
};
use crate::formats::xml::Element;

/// The views an element holds, the sections of a table, and the objects at the top of a
/// xib. `ibtool` has the cells of a section from the last to the first.
pub(super) fn held_views(element: &Element) -> Vec<&Element> {
    match element.name.as_str() {
        "objects" => element.children.iter().collect(),
        "tableView" => {
            let refresh = picker::refresh_control_of(element).into_iter();
            let views = refresh.chain(table::bars(element));
            views.chain(table::sections(element)).collect()
        }
        "tableViewSection" => table::cells(element).iter().rev().collect(),
        "tableViewCell" => element
            .child("tableViewCellContentView")
            .into_iter()
            .collect(),
        "collectionViewCell" => collection::content_view(element).into_iter().collect(),
        "visualEffectView" => effect::content_view(element).into_iter().collect(),
        "collectionView" => background::of(element).into_iter().collect(),
        _ if controller::is_controller(element) => view_of(element).into_iter().collect(),
        _ => {
            let mut held = bar_items::held(element);
            held.extend(subviews(element));
            held
        }
    }
}

/// An element and the views inside it, each after every view that is less deep. The cells
/// that programs ask for come after all the others, and the cells inside them later still.
/// `is_in_cell` is the one of [`walk`].
pub(super) fn by_depth(root: &Element, is_in_cell: bool) -> Vec<&Element> {
    let mut order = Vec::new();
    let mut roots = vec![(root, is_in_cell)];
    while !roots.is_empty() {
        let mut cells = Vec::new();
        for root in roots {
            let mut views = vec![root];
            let mut next = 0;
            while let Some((element, is_in_cell)) = views.get(next).copied() {
                let mut held = held_views(element);
                let mut own: Vec<&Element> = prototypes(element).collect();
                if is_in_cell {
                    held.reverse();
                    own.reverse();
                }
                cells.extend(own.into_iter().map(|cell| (cell, !is_in_cell)));
                let is_in_cell = is_in_cell != (element.name == "tableViewSection");
                views.extend(held.into_iter().map(|view| (view, is_in_cell)));
                next += 1;
            }
            order.extend(views.into_iter().map(|(element, _)| element));
        }
        roots = cells;
    }
    order
}

/// The views a program asks a table or a collection view for, each of which has its own nib.
pub(super) fn prototypes(view: &Element) -> impl Iterator<Item = &Element> {
    table::prototypes(view).chain(collection::prototypes(view))
}

/// Everything inside an element, also in the cells that have a nib of their own or would have
/// one. This is the order in which `ibtool` counts what is outside a nib: what one view holds,
/// and then what each of those holds, the last of them first.
pub(super) fn with_cells(root: &Element, is_reversed: bool) -> Vec<&Element> {
    let mut order = vec![root];
    let mut pending = vec![root];
    while let Some(element) = pending.pop() {
        let mut held = held_views(element);
        held.extend(table::declared(element).chain(collection::parts(element)));
        if is_reversed && element.name != "tableViewSection" {
            held.reverse();
        }
        order.extend(&held);
        pending.extend(held);
    }
    order
}

/// The views that a program cannot ask for, because they have no reuse identifier.
pub(super) fn left_out(view: &Element) -> impl Iterator<Item = &Element> {
    table::left_out(view).chain(collection::left_out(view))
}

/// An element and the views inside it, each before what it holds.
pub(super) fn in_document(root: &Element) -> Vec<&Element> {
    let mut order = vec![root];
    order.extend(held_views(root).into_iter().flat_map(in_document));
    order
}

/// An element and the views inside it: what one holds together, and then what each of
/// those holds, the last of them first. `ibtool` takes connections that are otherwise equal in
/// this order, and accessibility settings. In a xib it takes them [`in_document`].
pub(super) fn from_the_last(root: &Element) -> Vec<&Element> {
    walk(root, false, false)
}

/// Whether one more cell is around a view than around what holds it, by the name of the holder.
/// In a cell, `ibtool` has the views the other way round, and in a cell inside that one the
/// first way again. A cell that is an ordinary header or subview does not count, and a view
/// beside a controller counts as a cell.
pub(super) fn starts_cell(holder: &str, view: &Element) -> bool {
    match holder {
        "prototypes" | "cells" => true,
        "collectionView" => view.name == "collectionReusableView",
        "objects" => !controller::is_controller(view),
        _ => false,
    }
}

/// `is_in_cell` is whether an odd number of cells is around what the root holds.
pub(super) fn walk(root: &Element, is_in_cell: bool, is_mirrored: bool) -> Vec<&Element> {
    let mut order = vec![root];
    let mut pending = vec![(root, is_in_cell)];
    while let Some((element, is_in_cell)) = pending.pop() {
        let mut held = if element.name == "tableView" {
            let sections = table::sections(element).iter().rev();
            pending.extend(sections.map(|section| (section, is_in_cell)));
            let refresh = picker::refresh_control_of(element).into_iter();
            refresh.chain(table::bars(element)).collect()
        } else {
            held_views(element)
        };
        // The cells of a section are never the other way round.
        if (is_in_cell || is_mirrored) && element.name != "tableViewSection" {
            held.reverse();
        }
        order.extend(&held);
        let is_in_cell = is_in_cell != (element.name == "tableViewSection");
        pending.extend(held.into_iter().map(|view| (view, is_in_cell)));
    }
    order
}

/// The rank of what a nib only refers to.
pub(super) const OUTSIDE: usize = 9;

/// Where the class of an object comes among the ones a nib connects. `ibtool` sorts by the
/// names of its own classes, which an object with a class of the app keeps.
pub(super) fn class_rank(element: &Element) -> usize {
    [
        "arscnView",
        "arskView",
        "avPlayerViewController",
        "glkView",
        "glkViewController",
        "constraint",
        "lookAroundViewController",
        "mapView",
        "mtkView",
        "", // This is `OUTSIDE`.
        "sceneKitView",
        "skView",
        "activityIndicatorView",
        "barButtonItem",
        "barButtonItemGroup",
        "button",
        "collectionReusableView",
        "collectionView",
        "collectionViewCell",
        "collectionViewCellContentView",
        "collectionViewController",
        "collectionViewFlowLayout",
        "collectionViewLayout",
        "colorWell",
        "command",
        "containerView",
        "control",
        "customObject",
        "datePicker",
        "gestureRecognizer",
        "imagePickerController",
        "imageView",
        "label",
        "pongPressGestureRecognizer", // `ibtool` calls it a long press.
        "menu",
        "navigationBar",
        "navigationController",
        "navigationItem",
        "pageControl",
        "pageViewController",
        "panGestureRecognizer",
        "pasteControl",
        "pickerView",
        "pinchGestureRecognizer",
        "progressView",
        "refreshControl",
        "rotationGestureRecognizer",
        "screenEdgePanGestureRecognizer",
        "scrollView",
        "searchBar",
        "segmentedControl",
        "slider",
        "splitViewController",
        "stackView",
        "stepper",
        "swipeGestureRecognizer",
        "switch",
        "tabBar",
        "tabBarController",
        "tabBarItem",
        "tableView",
        "tableViewCell",
        "tableViewCellContentView",
        "tableViewController",
        "tapGestureRecognizer",
        "textField",
        "textView",
        "toolbar",
        "view",
        "viewController",
        "viewLayoutGuide",
        "visualEffectView",
        "webView",
        "wkWebView",
    ]
    .iter()
    .position(|name| *name == element.name)
    .unwrap_or(OUTSIDE)
}

/// The rank of each element and of what it holds, by identifier.
pub(super) fn class_ranks<'a>(element: &'a Element, ranks: &mut BTreeMap<&'a str, usize>) {
    let id = element.attribute("id");
    ranks.extend(id.map(|id| (id, class_rank(element))));
    for child in &element.children {
        class_ranks(child, ranks);
    }
}

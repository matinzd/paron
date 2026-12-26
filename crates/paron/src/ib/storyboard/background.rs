//! Background views: the one of a collection view, and the ones that `ibtool` leaves out.

use super::menu::descendants;
use crate::formats::xml::Element;

const KEYS: [&str; 3] = [
    "backgroundView",
    "selectedBackgroundView",
    "multipleSelectionBackgroundView",
];

/// The background view of a collection view, which is one of its views too.
pub(super) fn of(element: &Element) -> Option<&Element> {
    let mut children = element
        .children
        .iter()
        .filter(|_| element.name == "collectionView");
    children.find(|child| child.attribute("key") == Some("backgroundView"))
}

/// Whether `ibtool` leaves this child out. A table and a cell only have a background view
/// through an outlet.
fn is_left_out(parent: &Element, child: &Element) -> bool {
    let is_background = child
        .attribute("key")
        .is_some_and(|key| KEYS.contains(&key));
    is_background
        && match parent.name.as_str() {
            "tableView" | "tableViewCell" | "collectionViewCell" | "collectionReusableView" => true,
            "collectionView" => child.attribute("key") != Some("backgroundView"),
            _ => false,
        }
}

/// Take out what `ibtool` leaves out.
pub(super) fn remove_left_out(element: &mut Element) {
    let mut children = std::mem::take(&mut element.children);
    children.retain(|child| !is_left_out(element, child));
    children.iter_mut().for_each(remove_left_out);
    element.children = children;
}

/// Name the views that `ibtool` leaves out.
pub(super) fn left_out(element: &Element, warnings: &mut Vec<String>) {
    for child in &element.children {
        if is_left_out(element, child) {
            let is_connected = descendants(child).iter().any(|it| it.name == "connections");
            let connections = match is_connected {
                true => ", with its connections",
                false => "",
            };
            warnings.push(format!(
                "the {} of {} is left out{connections}: only an outlet can set it",
                child.attribute("key").unwrap_or_default(),
                element.attribute("id").unwrap_or_default()
            ));
        }
        left_out(child, warnings);
    }
}

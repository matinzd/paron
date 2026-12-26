//! The objects beside the controller of a scene, or at the top of a xib: views, gesture
//! recognizers, objects of the program, and buttons and items of bars.
//!
//! In a storyboard they are in the nib of the controller, which keeps them.

use super::{
    Attributes, Graph, at, bar_items, class_for_element, controller, custom_class, gesture, id_of,
    refuse_others, runtime_attributes, variation, view_tree,
};
use crate::formats::xml::Element;

/// The stock class of an object that is compiled, and `None` for a placeholder or a controller.
fn class(element: &Element) -> Option<&'static str> {
    match element.name.as_str() {
        "customObject" => Some("UICustomObject"),
        "barButtonItem" => Some("UIBarButtonItem"),
        "navigationItem" => Some("UINavigationItem"),
        _ if controller::is_controller(element) => None,
        name => gesture::class(element).or_else(|| class_for_element(name).ok()),
    }
}

pub(super) fn is_compiled(element: &Element) -> bool {
    class(element).is_some()
}

/// The ones among the objects of a scene or a xib.
pub(super) fn of(objects: &Element) -> impl Iterator<Item = &Element> {
    objects.children.iter().filter(|it| is_compiled(it))
}

/// Add an object to the nib. Returns its stock class and what is at the top of the nib for it.
pub(super) fn add(
    graph: &mut Graph,
    element: &Element,
) -> Result<(&'static str, Vec<usize>), String> {
    let class = class(element).ok_or_else(|| format!("<{}> is not supported yet", element.name))?;
    let objects = match element.name.as_str() {
        "customObject" => vec![custom_object(graph, element, class)?],
        "barButtonItem" => {
            let button = bar_items::button(graph, element)?;
            vec![bar_item(graph, element, button)?]
        }
        "navigationItem" => {
            let item = bar_items::navigation_item(graph, element, None)?;
            vec![bar_item(graph, element, item)?]
        }
        _ if gesture::is_recognizer(element) => vec![gesture::add(graph, element)?.1],
        _ => view_tree(graph, element, None)?,
    };
    Ok((class, objects))
}

/// Note the views of a button or an item of a bar, for the lists of what changes.
fn bar_item(graph: &mut Graph, element: &Element, object: usize) -> Result<usize, String> {
    let views = bar_items::views([element]).into_iter();
    let views = views.map(|view| Ok(graph.ids[id_of(view)?]));
    let views = views.collect::<Result<_, String>>()?;
    let held = variation::Held::with_views(views, variation::Kind::BarItem);
    graph.held.insert(object, held);
    Ok(object)
}

/// An object of the program that is no view.
fn custom_object(graph: &mut Graph, element: &Element, stock_class: &str) -> Result<usize, String> {
    refuse_others(
        element,
        &["connections", "userDefinedRuntimeAttributes"],
        &[],
    )?;
    let class = custom_class(element, graph.context.module);
    let object = match class.filter(|class| class != "NSObject") {
        None => graph.push(stock_class, Attributes::new(), false),
        Some(class) => {
            let names = [
                ("UIClassName", class.as_str()),
                ("UIOriginalClassName", stock_class),
            ];
            let names = names.map(|(key, name)| (key, at(graph.string(name))));
            graph.push("UIClassSwapper", names.to_vec(), false)
        }
    };
    graph.ids.insert(id_of(element)?.to_string(), object);
    runtime_attributes(graph, element, object)?;
    Ok(object)
}

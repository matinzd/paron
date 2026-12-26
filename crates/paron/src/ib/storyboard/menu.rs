//! The menu of a button, which can be in a bar.

use std::collections::BTreeSet;

use super::{Attributes, Element, Graph, Value, at, id_of, inlined, keyed, refuse_others, text_of};

/// The menus and commands a menu holds, which are also the ones a nib lists under it.
fn children(menu: &Element) -> &[Element] {
    menu.child("children")
        .map_or(&[], |children| &children.children)
}

/// The elements that can have a menu.
pub(super) const HOLDERS: [&str; 2] = ["button", "barButtonItem"];

/// The menu of a button.
pub(super) fn of(button: &Element) -> Option<&Element> {
    keyed(button, "menu", "menu")
}

/// Refuse the menus of a scene or a xib that `ibtool` refuses, and an action that goes to
/// something that is not there. The nib does not say where an action goes: UIKit sends it
/// to the first object that answers to it.
pub(super) fn check(root: &Element) -> Result<(), String> {
    let all = descendants(root);
    let place = |id: &str| {
        let mut all = all.iter();
        all.find(|element| element.attribute("id") == Some(id))
    };
    for button in all
        .iter()
        .filter(|element| HOLDERS.contains(&element.name.as_str()))
    {
        let Some(menu) = of(button) else {
            continue;
        };
        let held = descendants(menu);
        let mut identifiers = BTreeSet::new();
        let mut tags = BTreeSet::new();
        for element in &held {
            if element.name == "menu" {
                let identifier = named(element, "identifier")?;
                if let Some(identifier) =
                    identifier.filter(|name| !identifiers.insert(name.clone()))
                {
                    return Err(format!(
                        "two menus inside one <menu> have the identifier {identifier:?}"
                    ));
                }
            } else if element.name == "command" {
                // The two commands can be told apart by actions of the first responder.
                let mut selector = "";
                for action in actions(element) {
                    let destination = action.attribute("destination").unwrap_or_default();
                    let Some(destination) = place(destination) else {
                        return Err(format!(
                            "the action of a <command> goes to {destination:?}, which this \
                             cannot find"
                        ));
                    };
                    let is_first_responder =
                        destination.attribute("placeholderIdentifier") == Some("IBFirstResponder");
                    selector = action
                        .attribute("selector")
                        .filter(|_| is_first_responder)
                        .unwrap_or_default();
                }
                let tag = named(element, "propertyListString")?;
                if let Some(tag) = tag.filter(|tag| !tags.insert((selector, tag.clone()))) {
                    return Err(format!(
                        "two commands inside one <menu> have the same action and the property \
                         list {tag:?}"
                    ));
                }
            }
        }
        let is_on = |name| button.attribute(name) == Some("YES");
        if button.name == "button"
            && is_on("changesSelectionAsPrimaryAction")
            && is_on("showsMenuAsPrimaryAction")
            && !held.iter().any(|element| element.name == "command")
        {
            return Err("the menu of a pop-up button has no command".to_string());
        }
    }
    Ok(())
}

/// The commands in the menu of a button that have an action, each with it. The nib of a xib
/// has these as connections, and the one of a storyboard only the name, in the command.
pub(super) fn sent(button: &Element) -> Vec<(&Element, &Element)> {
    let held = of(button).map(descendants).unwrap_or_default();
    held.into_iter()
        .filter(|element| element.name == "command")
        .filter_map(|command| Some((command, actions(command).last()?)))
        .collect()
}

/// The text of a property that identifies an element. An empty one is the same as none.
fn named(element: &Element, key: &str) -> Result<Option<String>, String> {
    Ok(text_of(element, key)?.filter(|text| !text.is_empty()))
}

pub(super) fn descendants(root: &Element) -> Vec<&Element> {
    let children = root.children.iter();
    children
        .flat_map(|child| [vec![child], descendants(child)].concat())
        .collect()
}

/// A menu with everything inside it.
///
/// `ibtool` makes up a new identifier each time for a menu without one, and for a command
/// without a property list. This takes the id in the document, so that the same document
/// always gives the same nib. `button` is the one that has the menu.
pub(super) fn object(graph: &mut Graph, menu: &Element, button: &Element) -> Result<usize, String> {
    refuse_attributes(menu, &["key", "title", "identifier", "id", "userLabel"])?;
    refuse_others(menu, &["children", "menuOptions"], &["title", "identifier"])?;
    let id = id_of(menu)?;
    let title = text_of(menu, "title")?.unwrap_or_default();
    let title = graph.text(menu, "title", &title)?;
    let identifier = text_of(menu, "identifier")?.filter(|identifier| !identifier.is_empty());
    let identifier = identifier.unwrap_or_else(|| format!("com.apple.ib.menu.dynamic.{id}"));
    let identifier = graph.string(&identifier);
    let options = flags(
        keyed(menu, "menuOptions", "menuOptions"),
        &[
            ("displayInline", 1),
            ("destructive", 1 << 1),
            ("singleSelection", 1 << 5),
        ],
    )?;
    let held = children(menu)
        .iter()
        .map(|child| match child.name.as_str() {
            "menu" => object(graph, child, button),
            "command" => command(graph, child, button.name == "barButtonItem"),
            name => Err(format!("a <{name}> in a <menu> is not supported yet")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let list = graph.push("NSMutableArray", inlined(&held), false);
    let preferences = graph.push(
        "UIMenuDisplayPreferences",
        vec![(
            "maximumNumberOfTitleLines",
            Value::Eight(i64::MAX.to_le_bytes()),
        )],
        false,
    );
    let automatic = || Value::Eight((-1_i64).to_le_bytes());
    let object = graph.push(
        "UIMenu",
        vec![
            ("title", at(title)),
            ("accessibilityIdentifier", Value::Nil),
            ("preferredDisplayMode", Value::Small(0)),
            ("identifier", at(identifier)),
            ("options", Value::Small(options)),
            ("preferredElementSize", automatic()),
            ("resolvedElementSize", automatic()),
            ("children", at(list)),
            ("displayPreferences", at(preferences)),
        ],
        false,
    );
    graph.ids.insert(id.to_string(), object);
    graph.contents.insert(object, held);
    Ok(object)
}

fn command(graph: &mut Graph, command: &Element, is_in_bar: bool) -> Result<usize, String> {
    refuse_attributes(
        command,
        &[
            "title",
            "discoverabilityTitle",
            "propertyListString",
            "menuElementState",
            "id",
            "userLabel",
        ],
    )?;
    refuse_others(
        command,
        &["connections", "menuElementAttributes"],
        &["title", "discoverabilityTitle", "propertyListString"],
    )?;
    let id = id_of(command)?;
    let title = text_of(command, "title")?.unwrap_or_default();
    let mut attributes: Attributes = vec![
        ("title", at(graph.text(command, "title", &title)?)),
        ("accessibilityIdentifier", Value::Nil),
        ("preferredDisplayMode", Value::Small(0)),
    ];
    if let Some(title) = text_of(command, "discoverabilityTitle")? {
        let title = graph.text(command, "discoverabilityTitle", &title)?;
        attributes.push(("discoverabilityTitle", at(title)));
    }
    let mut selector = "";
    for action in actions(command) {
        selector = match action.attribute("selector") {
            Some(selector) if action.name == "action" => selector,
            _ => {
                return Err(format!(
                    "a <{}> of a <command> is not supported yet",
                    action.name
                ));
            }
        };
    }
    if graph.context.is_xib() {
        selector = "";
    }
    // In a bar, a command without a property list has none, and an action that nothing
    // answers to tells it apart.
    let tag = named(command, "propertyListString")?;
    let action = match (is_in_bar, selector, &tag) {
        (true, "", None) => format!(".unimplementedUICommandAction-{id}"),
        _ => selector.to_string(),
    };
    attributes.push(("action", at(graph.string(&action))));
    let made_up = (!is_in_bar).then(|| format!("com.apple.command-tag.ib.{id}"));
    if let Some(tag) = tag.or(made_up) {
        attributes.push(("propertyList", at(graph.string(&tag))));
    }
    let looks = flags(
        keyed(command, "menuElementAttributes", "attributes"),
        &[("disabled", 1), ("destructive", 1 << 1), ("hidden", 1 << 2)],
    )?;
    if looks != 0 {
        let looks = graph.add("NSNumber", vec![("NS.intval", Value::Small(looks))]);
        attributes.push(("attributes", at(looks)));
    }
    let state = super::choice(command, "menuElementState", &["off", "on", "mixed"])?;
    attributes.extend(state.map(|state| ("states", state)));
    let object = graph.push("UICommand", attributes, false);
    graph.ids.insert(id.to_string(), object);
    Ok(object)
}

fn actions(command: &Element) -> impl Iterator<Item = &Element> {
    command
        .children_named("connections")
        .flat_map(|connections| &connections.children)
}

/// The sum of the options an element turns on.
fn flags(element: Option<&Element>, known: &[(&str, u8)]) -> Result<u8, String> {
    let Some(element) = element else {
        return Ok(0);
    };
    let names: Vec<&str> = known.iter().map(|(name, _)| *name).chain(["key"]).collect();
    refuse_attributes(element, &names)?;
    let is_on = |name: &str| element.attribute(name) == Some("YES");
    Ok(known
        .iter()
        .filter(|(name, _)| is_on(name))
        .map(|(_, flag)| flag)
        .sum())
}

/// Refuse a setting that is not one of these. `ibtool` stops at some, such as the image or
/// the shortcut of a command, and says nothing about the others.
fn refuse_attributes(element: &Element, known: &[&str]) -> Result<(), String> {
    let mut names = element.attributes.keys().map(String::as_str);
    match names.find(|name| !known.contains(name)) {
        Some(name) => Err(format!(
            "{name} of a <{}> is not supported yet",
            element.name
        )),
        None => Ok(()),
    }
}

/// Add a warning for each command whose actions do not all work: it has only the last, and
/// UIKit connects none of a xib.
pub(super) fn left_out(document: &Element, warnings: &mut Vec<String>) {
    let is_xib = document.child("scenes").is_none();
    for command in descendants(document) {
        let count = actions(command).count();
        if command.name != "command" || count == 0 {
            continue;
        }
        let title = command.attribute("title").unwrap_or_default();
        if is_xib {
            warnings.push(format!(
                "the command {title:?} does nothing: UIKit does not connect the action of a \
                 command in a xib"
            ));
        } else if count > 1 {
            warnings.push(format!(
                "the command {title:?} has more than one action, and only the last is in the nib"
            ));
        }
    }
}

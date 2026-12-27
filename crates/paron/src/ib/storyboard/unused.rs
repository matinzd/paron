//! The settings of a document that the compiler never looked at. Without this, a setting that it does
//! not know would be lost without a word.

use crate::formats::xml::Element;
use std::collections::BTreeMap;

/// Elements that say nothing more about the app: what Interface Builder draws, which program wrote
/// the document, what the document uses, and colours, which have a reader that refuses what it
/// doesn't know.
const NOTES: [&str; 11] = [
    "accessibilityOverrides",
    "attributedString",
    "color",
    "dependencies",
    "designables",
    "device",
    "inferredMetricsTieBreakers",
    "nil",
    "point",
    "resources",
    "userGuides",
];

/// Elements of which a view can have several, so that the key says which setting it is.
const KEYED: [&str; 7] = [
    "color",
    "directionalEdgeInsets",
    "edgeInsets",
    "inset",
    "rect",
    "size",
    "string",
];

/// Settings of any element that are only for Interface Builder.
const FOR_INTERFACE_BUILDER: [&str; 14] = [
    "ambiguous",
    "customSize",
    "fixedFrame",
    "freeformSize",
    "hasAttributedTitle",
    "misplaced",
    "placeholderIntrinsicHeight",
    "placeholderIntrinsicWidth",
    "propertyAccessControl",
    "sceneID",
    "sceneMemberID",
    "simulatedAppContext",
    "userLabel",
    "verifyAmbiguity",
];

/// Settings of an element that `ibtool` does not write either, some of them only when another
/// setting is there: a button with a configuration does not have the colours of its states.
const LEFT_OUT: [(&str, &str); 39] = [
    ("accessibilityTraits", "none"),
    ("activityIndicatorView", "hidden"),
    ("audiovisualMediaTypes", "none"),
    ("audiovisualMediaTypes", "video"),
    ("barButtonItem", "landscapeImageCatalog"),
    ("barButtonItem", "largeContentSizeImageCatalog"),
    ("barButtonItem", "selected"),
    ("buttonConfiguration", "title"),
    ("color", "titleColor"),
    ("color", "titleShadowColor"),
    ("constraint", "constant"),
    ("dataDetectorTypes", "none"),
    ("fontDescription", "family"),
    ("imageReference", "symbolScale"),
    ("imageView", "catalog"),
    ("label", "minimumFontSize"),
    ("label", "textAlignment"),
    ("navigationBar", "opaque"),
    ("outletCollection", "appends"),
    ("paragraphStyle", "allowsDefaultTighteningForTruncation"),
    ("paragraphStyle", "defaultTabInterval"),
    ("paragraphStyle", "tighteningFactorForTruncation"),
    ("placeholder", "customClass"),
    ("placeholder", "customModule"),
    ("placeholder", "customModuleProvider"),
    ("searchBar", "opaque"),
    ("searchBar", "searchResultsButtonSelected"),
    ("searchBar", "selectedScopeButtonIndex"),
    ("segmentedControl", "segmentControlStyle"),
    ("tabBarItem", "landscapeImageCatalog"),
    ("tabBarItem", "largeContentSizeImageCatalog"),
    ("tableView", "separatorInsetReference"),
    ("tableViewCell", "hidesAccessoryWhenEditing"),
    ("tableViewCell", "rowHeight"),
    ("tableViewCell", "shouldIndentWhileEditing"),
    ("tableViewCellContentView", "tableViewCell"),
    ("textField", "textAlignment"),
    ("userDefinedRuntimeAttribute", "localized"),
    ("value", "type"),
];

fn is_note(element: &Element) -> bool {
    NOTES.contains(&element.name.as_str()) || element.name.starts_with("simulated")
}

/// Whether `ibtool` leaves out what an element of this kind says under this name.
fn is_left_out(kind: &str, name: &str) -> bool {
    FOR_INTERFACE_BUILDER.contains(&name) || LEFT_OUT.contains(&(kind, name))
}

/// What is not used, and the kinds of the elements that have it, with the first of them.
type Found = BTreeMap<(String, String), (String, usize)>;

pub(super) fn settings(document: &Element) -> Vec<String> {
    let mut found = Found::new();
    let children = document.children.iter();
    children.for_each(|child| find(child, ("document", ""), &mut found));
    let warnings = found.into_iter().map(|((name, kind), (first, count))| {
        let others = match count {
            1 => String::new(),
            _ => format!(" and {} more", count - 1),
        };
        format!(
            "Paron does not know {name} of a <{kind}> ({first}{others}), so the app does not get it"
        )
    });
    warnings.collect()
}

/// Note what nobody looked at in `element`. `holder` is the kind and the identifier of the nearest
/// element that has one.
fn find<'a>(element: &'a Element, mut holder: (&'a str, &'a str), found: &mut Found) {
    let kind = element.name.as_str();
    let mut add = |what: String, (kind, id): (&str, &str)| {
        let found = found.entry((what, kind.to_string()));
        found.or_insert_with(|| (id.to_string(), 0)).1 += 1;
    };
    let key = element.attributes.get("key");
    if let Some(key) = key.filter(|key| KEYED.contains(&kind) && element.is_unasked_for(key)) {
        if !is_left_out(kind, key) {
            add(format!("the <{kind}> {key}"), holder);
        }
        return;
    }
    if is_note(element) {
        return;
    }
    if let Some(id) = element.attributes.get("id") {
        holder = (kind, id);
    }
    let unasked: Vec<&str> = element.unasked().collect();
    // Something else says that a whole element is not used, or stops the build.
    let is_used =
        |name: &String| name != "id" && name != "key" && !unasked.contains(&name.as_str());
    if element.attributes.keys().any(is_used) {
        for name in unasked.iter().filter(|name| !is_left_out(kind, name)) {
            add(format!("the setting {name}"), holder);
        }
    }
    for child in &element.children {
        find(child, holder, found);
    }
}

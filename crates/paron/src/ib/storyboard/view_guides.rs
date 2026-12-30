//! The layout guides of a view: its safe area, the keyboard, and the content and the frame of
//! one that scrolls.
//!
//! A nib has a guide twice: once in the view, if a constraint uses it, and once without a view
//! in the list of its objects.

use super::menu::descendants;
use super::{Graph, at, id_of, system_constraint};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// What a guide is for, in the order that `ibtool` lists the ones of a view.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Content,
    Frame,
    Keyboard,
    SafeArea,
}

/// A guide that the document gives to a view.
pub(super) struct Guide<'a> {
    pub(super) element: &'a Element,
    pub(super) kind: Kind,
}

/// The guides of a view. Only one that scrolls has its content and its frame.
pub(super) fn of(view: &Element) -> Vec<Guide<'_>> {
    let scrolls = ["scrollView", "textView", "tableView", "collectionView"];
    let is_scrolling = scrolls.contains(&view.name.as_str());
    let declared = view.children_named("viewLayoutGuide");
    let mut guides: Vec<Guide> = declared
        .filter_map(|element| {
            let kind = match element.attribute("key")? {
                "contentLayoutGuide" if is_scrolling => Kind::Content,
                "frameLayoutGuide" if is_scrolling => Kind::Frame,
                "keyboard" => Kind::Keyboard,
                "safeArea" => Kind::SafeArea,
                _ => return None,
            };
            Some(Guide { element, kind })
        })
        .collect();
    guides.sort_by_key(|guide| guide.kind);
    guides
}

/// The safe area that the document gives to a view.
pub(super) fn safe_area(view: &Element) -> Option<&Element> {
    let mut guides = of(view).into_iter();
    let safe_area = guides.find(|guide| guide.kind == Kind::SafeArea);
    safe_area.map(|guide| guide.element)
}

/// Reserve an object for each guide of a view that a constraint can use. The content and the
/// frame of a table or a collection view are only in the list, because a constraint to one of
/// them stops `ibtool`.
pub(super) fn declare(graph: &mut Graph, view: &Element, unnamed: usize) -> Result<(), String> {
    let is_list = ["tableView", "collectionView"].contains(&view.name.as_str());
    for guide in of(view) {
        if is_list && guide.kind <= Kind::Frame {
            continue;
        }
        let object = graph.reserve(match guide.kind {
            Kind::Content => "_UIScrollViewLayoutGuide",
            _ => "UILayoutGuide",
        });
        graph.ids.insert(id_of(guide.element)?.to_string(), object);
        let listed = listed(graph, guide.kind, unnamed);
        graph.listed_instead.insert(object, listed);
    }
    Ok(())
}

/// Add a warning for each guide that should follow a keyboard that floats. `ibtool` leaves the
/// setting out, and says nothing.
pub(super) fn left_out(document: &Element, warnings: &mut Vec<String>) {
    for guide in descendants(document) {
        if guide.name == "viewLayoutGuide"
            && guide.attribute("followsUndockedKeyboard") == Some("YES")
        {
            warnings.push(format!(
                "left out, because a nib has no place for it: followsUndockedKeyboard of a \
                 <viewLayoutGuide> {}",
                guide.attribute("id").unwrap_or_default()
            ));
        }
    }
}

/// The guide without a view that a nib lists for one of the document.
pub(super) fn listed(graph: &mut Graph, kind: Kind, unnamed: usize) -> usize {
    let mut attributes = vec![
        ("UILayoutGuideOwningView", Value::Nil),
        ("UILayoutGuideIdentifier", at(unnamed)),
        ("UILayoutGuideOwningViewIsLocked", Value::Flag),
        ("UILayoutGuideShouldBeArchived", Value::Flag),
        ("UILayoutGuideAllowsNegativeDimensions", Value::Flag),
    ];
    let class = match kind {
        Kind::Keyboard => {
            attributes.push(("UIKeyboardLayoutGuideFollowsUndocked", Value::Flag));
            "UIKeyboardLayoutGuide"
        }
        _ => "UILayoutGuide",
    };
    graph.add(class, attributes)
}

/// Fill in a guide, with the constraints that pin it to its view until the system moves it.
pub(super) fn fill(graph: &mut Graph, guide: &Guide, view: usize) -> Result<(), String> {
    // The ones that are only in the list.
    let Some(object) = graph.ids.get(id_of(guide.element)?).copied() else {
        return Ok(());
    };
    // Each side with its attribute, and whether the guide comes first.
    let (identifier, sides): (_, &[(&str, u8, bool)]) = match guide.kind {
        Kind::Content => (
            "UIScrollView-contentLayoutGuide",
            &[("minX", 1, true), ("minY", 3, true)],
        ),
        Kind::Frame => (
            "UIScrollView-frameLayoutGuide",
            &[
                ("minX", 1, true),
                ("minY", 3, true),
                ("width", 7, true),
                ("height", 8, true),
            ],
        ),
        Kind::Keyboard => ("UIViewKeyboardLayoutGuide", &[]),
        Kind::SafeArea => (
            "UIViewSafeAreaLayoutGuide",
            &[
                ("top", 3, true),
                ("left", 1, true),
                ("bottom", 4, false),
                ("right", 2, false),
            ],
        ),
    };
    let sides: Vec<usize> = sides
        .iter()
        .map(|(side, attribute, is_first)| {
            let name = format!("{identifier}-{side}");
            let (first, second) = match is_first {
                true => (object, view),
                false => (view, object),
            };
            system_constraint(graph, &name, *attribute, first, second)
        })
        .collect();
    let constraints = match sides.as_slice() {
        [] => Value::Nil,
        sides => at(graph.collection("NSArray", sides)),
    };
    let identifier = graph.string(identifier);
    let is_safe_area = match guide.kind {
        Kind::SafeArea => Value::Empty,
        _ => Value::Flag,
    };
    graph.fill(
        object,
        vec![
            ("UILayoutGuideOwningView", at(view)),
            ("UILayoutGuideIdentifier", at(identifier)),
            ("UILayoutGuideOwningViewIsLocked", Value::Empty),
            ("UILayoutGuideShouldBeArchived", is_safe_area.clone()),
            ("UILayoutGuideAllowsNegativeDimensions", is_safe_area),
            ("UILayoutGuideSystemConstraints", constraints),
        ],
    );
    Ok(())
}

//! Which view holds a constraint, and the order of the constraints that a view holds. `ibtool` does
//! not always leave a constraint where the document has it, and sorts the ones of each view.

use super::layout::Frames;
use super::{id_of, variation};
use crate::formats::xml::Element;
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Where an object is: what holds it, and the place of its corner in that.
struct Object {
    holder: Option<String>,
    is_guide: bool,
    corner: [f64; 2],
    height: f64,
    /// Whether it is a view that is only there for some size classes.
    is_left_out: bool,
}

/// The objects of a document, by their identifiers.
type Holders = BTreeMap<String, Object>;

/// Give each constraint to the view that holds it in the nib. It stays where it is if it names its
/// holder. When one of the two views it relates is the other one or is around it, that is the
/// view. Any other constraint stays too.
pub(super) fn settle(document: &mut Element) -> Result<(), String> {
    let mut holders = Holders::new();
    read(document, None, &Frames::default(), &mut holders);
    let mut moved = BTreeMap::new();
    take(document, &holders, &mut moved)?;
    give(document, &mut moved);
    Ok(())
}

/// The document with the constraints of each view in the order of `ibtool`, which measures where
/// the views are in the nib.
pub(super) fn with_sorted_constraints(document: &Element, frames: &Frames) -> Element {
    let mut holders = Holders::new();
    read(document, None, frames, &mut holders);
    let mut document = document.clone();
    sort(&mut document, &holders);
    document
}

fn read(element: &Element, holder: Option<&str>, frames: &Frames, holders: &mut Holders) {
    let id = element.attribute("id");
    if let Some(id) = id {
        let (x, y, _, height) = frames.document_frame_of(element);
        let object = Object {
            holder: holder.map(str::to_string),
            is_guide: element.name.ends_with("LayoutGuide"),
            corner: [x, y],
            height,
            is_left_out: false,
        };
        // Of an identifier that is there twice, the first place counts, so that the chain of
        // holders always ends.
        holders.entry(id.to_string()).or_insert(object);
    }
    for child in &element.children {
        read(child, id.or(holder), frames, holders);
    }
    for id in variation::left_out(element) {
        if let Some(view) = holders.get_mut(id) {
            view.is_left_out = true;
        }
    }
}

/// An object, and what is around it.
fn chain<'a>(object: &'a str, holders: &'a Holders) -> impl Iterator<Item = &'a str> {
    std::iter::successors(Some(object), |id| holders.get(*id)?.holder.as_deref())
}

/// Whether a view is an object, or is around it.
fn is_around(view: &str, object: &str, holders: &Holders) -> bool {
    let is_view = holders.get(view).is_some_and(|object| !object.is_guide);
    is_view && chain(object, holders).any(|id| id == view)
}

/// Take out the constraints that belong to another view, by its identifier.
fn take(
    element: &mut Element,
    holders: &Holders,
    moved: &mut BTreeMap<String, Vec<Element>>,
) -> Result<(), String> {
    if element.child("constraints").is_some() {
        let own = id_of(element)?.to_string();
        let lists = element.children.iter_mut();
        for list in lists.filter(|child| child.name == "constraints") {
            for mut constraint in std::mem::take(&mut list.children) {
                let first = constraint.attribute("firstItem").unwrap_or(&own);
                let second = constraint.attribute("secondItem");
                let holder = match second {
                    _ if first == own || second == Some(&own) => &own,
                    Some(second) if is_around(first, second, holders) => first,
                    Some(second) if is_around(second, first, holders) => second,
                    _ => &own,
                };
                if holder == own {
                    list.children.push(constraint);
                    continue;
                }
                let (holder, first) = (holder.to_string(), first.to_string());
                constraint.attributes.insert("firstItem".to_string(), first);
                moved.entry(holder).or_default().push(constraint);
            }
        }
    }
    let mut children = element.children.iter_mut();
    children.try_for_each(|child| take(child, holders, moved))
}

fn give(element: &mut Element, moved: &mut BTreeMap<String, Vec<Element>>) {
    let own = element.attribute("id").and_then(|id| moved.remove(id));
    if let Some(constraints) = own {
        element.children.push(Element {
            name: "constraints".to_string(),
            children: constraints,
            ..Element::default()
        });
    }
    element
        .children
        .iter_mut()
        .for_each(|child| give(child, moved));
}

/// Sort the constraints of each view. Those that `ibtool` does not tell apart keep their order.
fn sort(element: &mut Element, holders: &Holders) {
    if let Some(own) = element.attribute("id").map(str::to_string) {
        let is_list = |child: &Element| child.name == "constraints";
        let (lists, mut parts): (Vec<_>, Vec<_>) = std::mem::take(&mut element.children)
            .into_iter()
            .partition(is_list);
        let has_list = !lists.is_empty();
        // The order of the views can go in a circle, so this is not a sort of the standard library.
        let mut constraints: Vec<Element> = Vec::new();
        for constraint in lists.into_iter().flat_map(|list| list.children) {
            let is_before =
                |other: &Element| compare(other, &constraint, &own, holders) != Ordering::Greater;
            let index = constraints.partition_point(is_before);
            constraints.insert(index, constraint);
        }
        if has_list {
            parts.push(Element {
                name: "constraints".to_string(),
                children: constraints,
                ..Element::default()
            });
        }
        element.children = parts;
    }
    let children = element.children.iter_mut();
    children.for_each(|child| sort(child, holders));
}

/// What a constraint is about, in the order of `ibtool`.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// It relates the centre of the holder, or the holder and the centre of a view.
    Centre,
    /// It relates a view and the holder, or is the size of one view.
    Holder,
    /// It relates two views inside the holder.
    Views,
    /// It gives two views inside the holder the same width or height.
    SameSize,
}

/// The attributes in the order of `ibtool`.
const ATTRIBUTES: [&str; 20] = [
    "centerXWithinMargins",
    "centerX",
    "rightMargin",
    "leftMargin",
    "right",
    "left",
    "trailingMargin",
    "leadingMargin",
    "trailing",
    "leading",
    "width",
    "centerYWithinMargins",
    "centerY",
    "topMargin",
    "bottomMargin",
    "bottom",
    "top",
    "firstBaseline",
    "baseline",
    "height",
];

/// Compare two constraints of one view. First come those that only name the view itself, and then
/// the others by the first other view that they name.
fn compare(one: &Element, other: &Element, own: &str, holders: &Holders) -> Ordering {
    let by_view = match [one, other].map(|constraint| other_view(constraint, own)) {
        [Some(one), Some(other)] => compare_views(one, other, holders),
        [one, other] => one.is_some().cmp(&other.is_some()),
    };
    by_view.then_with(|| about(one, own).cmp(&about(other, own)))
}

/// The items of a constraint.
fn items<'a>(constraint: &'a Element, own: &'a str) -> [&'a str; 2] {
    ["firstItem", "secondItem"].map(|key| constraint.attribute(key).unwrap_or(own))
}

/// The first item of a constraint that is not its holder.
fn other_view<'a>(constraint: &'a Element, own: &'a str) -> Option<&'a str> {
    let mut items = items(constraint, own).into_iter();
    items.find(|item| *item != own)
}

/// Compare two views by how far their corners are from the corner of the nearest view around both.
/// A view that is left out is in no view. Then nothing is around both, and `ibtool` measures from
/// the bottom of the outermost view of each.
fn compare_views(one: &str, other: &str, holders: &Holders) -> Ordering {
    let chains = [one, other].map(|view| {
        let around = |id: &&str| {
            let object = holders.get(*id).filter(|object| !object.is_left_out);
            object?.holder.as_deref()
        };
        let chain = std::iter::successors(Some(view), around);
        chain.collect::<Vec<_>>()
    });
    let around = chains[0].iter().find(|id| chains[1].contains(id));
    let [distance, other_distance] = chains.each_ref().map(|chain| {
        let inside = chain.iter().take_while(|id| Some(*id) != around);
        let corners = inside.filter_map(|id| Some(holders.get(*id)?.corner));
        let [x, y] = corners.fold([0.0, 0.0], |[x, y], corner| [x + corner[0], y + corner[1]]);
        let outermost = chain.last().filter(|_| around.is_none());
        match outermost.and_then(|id| holders.get(*id)) {
            Some(outermost) => x.hypot(2.0 * outermost.corner[1] + outermost.height - y),
            None => x.hypot(y),
        }
    });
    distance
        .total_cmp(&other_distance)
        .then_with(|| one.cmp(other))
}

/// What a constraint says, to compare it with another one about the same view.
fn about(constraint: &Element, own: &str) -> (Kind, [Option<usize>; 2], u32, u8) {
    let attributes = ["firstAttribute", "secondAttribute"].map(|key| constraint.attribute(key));
    let is_centre = |name: Option<&str>| name.is_some_and(|name| name.starts_with("center"));
    let [first, second] = items(constraint, own);
    let is_between_views = first != own && second != own;
    let kind = match attributes {
        [Some("width"), Some("width")] | [Some("height"), Some("height")] if is_between_views => {
            Kind::SameSize
        }
        _ if is_between_views => Kind::Views,
        _ if attributes.into_iter().any(is_centre) => Kind::Centre,
        _ => Kind::Holder,
    };

    let priority = constraint.attribute("priority");
    let priority = priority.and_then(|priority| priority.parse().ok());
    let relation = match constraint.attribute("relation") {
        Some("lessThanOrEqual") => 0,
        Some("greaterThanOrEqual") => 1,
        _ => 2,
    };
    (
        kind,
        attributes.map(|name| ATTRIBUTES.iter().position(|it| Some(*it) == name)),
        // The bits of numbers that are not negative have the order of the numbers.
        priority.unwrap_or(1000.0_f32).to_bits(),
        relation,
    )
}

#[cfg(test)]
mod tests {
    use super::super::layout::Frames;
    use super::{settle, with_sorted_constraints};
    use crate::formats::xml::{Element, parse};

    /// The constraints of a view with the identifier `top` after settling, in their order.
    fn settled(inside: &str) -> Vec<String> {
        let mut top = parse(&format!("<view id=\"top\">{inside}</view>")).expect("a document");
        settle(&mut top).expect("settles");
        let top = with_sorted_constraints(&top, &Frames::default());
        let list = top.child("constraints").expect("constraints");
        let id = |constraint: &Element| constraint.attribute("id").expect("an id").to_string();
        list.children.iter().map(id).collect()
    }

    fn view(id: &str, x: u32, y: u32, inside: &str) -> String {
        format!("<view id=\"{id}\"><rect key=\"frame\" x=\"{x}\" y=\"{y}\"/>{inside}</view>")
    }

    /// A constraint for the width of each view, with the identifier of the view.
    fn widths(views: &[&str]) -> String {
        let width = |id: &&str| {
            format!("<constraint firstItem=\"{id}\" firstAttribute=\"width\" id=\"{id}\"/>")
        };
        let widths: String = views.iter().map(width).collect();
        format!("<constraints>{widths}</constraints>")
    }

    #[test]
    fn a_constraint_that_names_its_holder_or_two_other_views_stays() {
        // UIKit does not accept the constraints of `inner` here, but ibtool leaves them in it.
        let constraints = "<constraints>\
             <constraint firstItem=\"box\" firstAttribute=\"width\" id=\"size\"/>\
             <constraint firstItem=\"inner\" firstAttribute=\"top\" secondItem=\"near\" \
              secondAttribute=\"top\" id=\"own\"/>\
             <constraint firstItem=\"top\" firstAttribute=\"top\" secondItem=\"box\" \
              secondAttribute=\"top\" id=\"moved\"/></constraints>";
        let inside = view("near", 0, 0, "") + &view("inner", 0, 50, constraints);
        assert_eq!(settled(&view("box", 0, 0, &inside)), ["moved"]);
    }

    #[test]
    fn views_are_compared_in_the_nearest_view_around_both() {
        // From the corner of `top`, `right` is nearer than `below`. Measured with ibtool.
        let inside = view("right", 140, 10, "") + &view("below", 10, 120, "");
        let views = view("box", 20, 79, &inside) + &widths(&["right", "below", "box"]);
        assert_eq!(settled(&views), ["box", "below", "right"]);
    }

    #[test]
    fn three_views_that_go_in_a_circle_have_an_order() {
        // `far` is before `deep` and `deep` before `near`, but `near` is before `far`.
        let inside = view("deep", 100, 0, "") + &view("far", 0, 99, "");
        let views = view("box", 0, 100, &inside) + &view("near", 145, 0, "");
        let all = views + &widths(&["deep", "near", "far", "box"]);
        assert_eq!(settled(&all).len(), 4);
    }

    #[test]
    fn a_view_with_the_identifier_of_the_one_around_it_does_not_hold_itself() {
        // A size class can keep a copy of a view inside the view itself.
        let copy = view("box", 0, 0, &view("box", 0, 0, ""));
        assert_eq!(settled(&(copy + &widths(&["box"]))), ["box"]);
    }
}

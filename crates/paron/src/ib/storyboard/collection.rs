//! Collection views: their layouts, and the cells, headers and footers a program asks for.

use super::table::nibs;
use super::{
    Attributes, Built, Context, Graph, Scope, VIEW_PARTS, at, background, choice,
    declared_constraints, guides, id_of, inset, keyed, layout, name_class, number_attribute,
    pair_text, refuse_others, runtime_attributes, same, scroll, size_of, variation,
};
use crate::formats::xml::Element;
use crate::ib::nib::Value;

/// The elements a collection view can have as its layout.
const LAYOUTS: [&str; 2] = ["collectionViewFlowLayout", "collectionViewLayout"];

/// The headers and footers of the sections, with what UIKit calls their kinds.
const BARS: [(&str, &str); 2] = [
    ("sectionHeaderView", "UICollectionElementKindSectionHeader"),
    ("sectionFooterView", "UICollectionElementKindSectionFooter"),
];

fn cells(view: &Element) -> &[Element] {
    view.child("cells")
        .filter(|_| view.name == "collectionView")
        .map_or(&[], |cells| &cells.children)
}

/// The header and then the footer of the sections, with what UIKit calls their kinds.
fn bars(view: &Element) -> impl Iterator<Item = (&'static str, &Element)> {
    BARS.iter().filter_map(|(key, kind)| {
        let mut bars = view.children_named("collectionReusableView");
        let bar = bars.find(|bar| bar.is_for(key))?;
        Some((*kind, bar))
    })
}

/// The cells, headers and footers a program asks for, by reuse identifier.
pub(super) fn prototypes(view: &Element) -> impl Iterator<Item = &Element> {
    parts(view).filter(|part| identifier(part).is_some())
}

/// The cells, headers and footers without an identifier. `ibtool` leaves them out, with their
/// connections.
pub(super) fn left_out(view: &Element) -> impl Iterator<Item = &Element> {
    parts(view).filter(|part| identifier(part).is_none())
}

/// The cells, headers and footers, with or without an identifier.
pub(super) fn parts(view: &Element) -> impl Iterator<Item = &Element> {
    let bars = bars(view).map(|(_, bar)| bar);
    cells(view).iter().chain(bars)
}

pub(super) fn identifier(element: &Element) -> Option<&str> {
    element
        .attribute("reuseIdentifier")
        .filter(|identifier| !identifier.is_empty())
}

/// Remove the size of a header or a footer that is left out from the layout. `ibtool` does that
/// for the ones that it comes to before a part with an identifier, and it goes backwards if an
/// odd number of cells is around the view.
pub(super) fn settle(view: &mut Element, is_in_cell: bool) {
    let mut parts: Vec<&Element> = parts(view).collect();
    if is_in_cell {
        parts.reverse();
    }
    let unnamed = parts.iter().take_while(|part| identifier(part).is_none());
    let sizes = unnamed.filter_map(|part| match part.attribute("key")? {
        "sectionHeaderView" => Some("headerReferenceSize"),
        "sectionFooterView" => Some("footerReferenceSize"),
        _ => None,
    });
    let sizes: Vec<Option<&str>> = sizes.map(Some).collect();
    for child in &mut view.children {
        let is_kept = |size: &Element| !sizes.contains(&size.attribute("key"));
        if LAYOUTS.contains(&child.name.as_str()) {
            child.children.retain(is_kept);
        }
    }
}

/// Add a warning for each cell, header and footer that no program can ask for.
pub(super) fn warn_of_left_out(element: &Element, warnings: &mut Vec<String>) {
    for view in left_out(element) {
        warnings.push(format!(
            "the <{}> {} has no reuse identifier, so it is left out",
            view.name,
            view.attribute("id").unwrap_or_default()
        ));
    }
    for child in &element.children {
        warn_of_left_out(child, warnings);
    }
}

pub(super) fn layout_of(view: &Element) -> Option<&Element> {
    let mut layouts = view.children.iter();
    layouts.find(|child| LAYOUTS.contains(&child.name.as_str()))
}

fn stock_layout(layout: &Element) -> &'static str {
    match layout.name.as_str() {
        "collectionViewFlowLayout" => "UICollectionViewFlowLayout",
        _ => "UICollectionViewLayout",
    }
}

/// Reserve the object of a layout, because an outlet can go to it.
pub(super) fn declare(graph: &mut Graph, view: &Element) -> Result<(), String> {
    if view.name != "collectionView" {
        return Ok(());
    }
    let layout = layout_of(view).ok_or("a collection view has no layout")?;
    let class = match layout.attribute("customClass") {
        Some(_) => "UIClassSwapper",
        None => stock_layout(layout),
    };
    let object = graph.reserve(class);
    graph.ids.insert(id_of(layout)?.to_string(), object);
    Ok(())
}

/// What a collection view has after what every view has.
pub(super) fn attributes(
    graph: &mut Graph,
    scope: &Scope,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let known = [&VIEW_PARTS[..], &LAYOUTS, &["cells"]].concat();
    let keys = [&BARS.map(|(key, _)| key)[..], &["backgroundView"]].concat();
    refuse_others(element, &known, &keys)?;
    scroll::attributes(graph, element, attributes)?;

    let layout = layout_of(element).ok_or("a collection view has no layout")?;
    let object = graph.ids[id_of(layout)?];
    let mut own = layout_attributes(layout)?;
    estimated_size(graph, layout, object)?;
    runtime_attributes(graph, layout, object)?;
    name_class(graph, layout, stock_layout(layout), &mut own);
    graph.fill(object, own);
    attributes.push(("UICollectionLayout", at(object)));
    if let Some(background) = background::of(element) {
        attributes.push(("UIBackgroundView", at(graph.ids[id_of(background)?])));
    }
    attributes.push(("UIAllowsUserInitiatedMultipleSelection", Value::Empty));

    let named = |element| Some((identifier(element)?.to_string(), element));
    let cells = nibs(graph, scope, cells(element).iter().filter_map(named))?;
    let bars =
        bars(element).filter_map(|(kind, bar)| Some((format!("{kind}/{}", identifier(bar)?), bar)));
    let bars = nibs(graph, scope, bars)?;
    for (key, objects) in [
        (
            "UICollectionViewCellPrototypeNibExternalObjects",
            cells.as_ref().map(|nibs| nibs.external),
        ),
        (
            "UICollectionViewSupplementaryViewPrototypeNibExternalObjects",
            bars.as_ref().map(|nibs| nibs.external),
        ),
        (
            "UICollectionViewCellNibDict",
            cells.as_ref().map(|nibs| nibs.entries),
        ),
        (
            "UICollectionViewSupplementaryViewNibDict",
            bars.as_ref().map(|nibs| nibs.entries),
        ),
    ] {
        attributes.extend(objects.map(|objects| (key, at(objects))));
    }
    attributes.push((
        "UICollectionViewPrefetchingEnabled",
        super::boolean(element.flag("prefetchingEnabled", true)),
    ));
    if element.flag("springLoaded", false) {
        attributes.push(("UISpringLoaded", Value::Empty));
    }
    Ok(())
}

/// What a layout says. A layout that is no flow layout says only its class.
fn layout_attributes(layout: &Element) -> Result<Attributes, String> {
    let known = ["size", "inset", "userDefinedRuntimeAttributes"];
    refuse_others(layout, &known, &[])?;
    let mut attributes = Attributes::new();
    if layout.name != "collectionViewFlowLayout" {
        return Ok(attributes);
    }
    for (key, name) in [
        ("UIInteritemSpacing", "minimumInteritemSpacing"),
        ("UILineSpacing", "minimumLineSpacing"),
    ] {
        let spacing = number_attribute(layout, name)?.unwrap_or(0.0);
        if !same(spacing, 10.0) {
            attributes.push((key, Value::Number(spacing as f32)));
        }
    }
    for (key, name, normal) in [
        ("UIItemSize", "itemSize", (50.0, 50.0)),
        ("UIHeaderReferenceSize", "headerReferenceSize", (0.0, 0.0)),
        ("UIFooterReferenceSize", "footerReferenceSize", (0.0, 0.0)),
    ] {
        let size = size_of(layout, name)?.unwrap_or(super::point(0.0, 0.0));
        if size != super::point(normal.0, normal.1) {
            attributes.push((key, size));
        }
    }
    let insets = inset(layout, "sectionInset")?;
    let insets = insets.filter(|insets| *insets != super::rect(0.0, 0.0, 0.0, 0.0));
    attributes.extend(insets.map(|insets| ("UISectionInset", insets)));
    for (key, name, choices) in [
        (
            "UISectionInsetReference",
            "sectionInsetReference",
            &["contentInset", "safeArea", "layoutMargins"][..],
        ),
        (
            "UIScrollDirection",
            "scrollDirection",
            &["vertical", "horizontal"],
        ),
    ] {
        attributes.extend(choice(layout, name, choices)?.map(|value| (key, value)));
    }
    Ok(attributes)
}

/// The size that a flow layout estimates for its cells, which the loader sets last, like a
/// runtime attribute.
fn estimated_size(graph: &mut Graph, layout: &Element, object: usize) -> Result<(), String> {
    let (width, height) = if layout.flag("automaticEstimatedItemSize", false) {
        // `UICollectionViewFlowLayout.automaticSize`
        (f64::MAX, f64::MAX)
    } else {
        let Some(size) = keyed(layout, "size", "estimatedItemSize") else {
            return Ok(());
        };
        let side = |name| number_attribute(size, name).map(|side| side.unwrap_or(0.0));
        let (width, height) = (side("width")?, side("height")?);
        if same(width, 0.0) && same(height, 0.0) {
            return Ok(());
        }
        (width, height)
    };
    let size = graph.string(&pair_text(width, height));
    let size = vec![("NS.special", Value::Small(2)), ("NS.sizeval", at(size))];
    let size = graph.add("NSValue", size);
    graph.runtime_attribute(object, "estimatedItemSize", at(size));
    Ok(())
}

/// What a header, a footer or a cell has after what every view has.
pub(super) fn reusable_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let content = content_view(element);
    let parts: &[&str] = match content {
        Some(_) => &["collectionViewCellContentView"],
        None => &["subviews"],
    };
    let known = [&VIEW_PARTS[..], parts].concat();
    refuse_others(
        element,
        &known,
        &content.map_or(vec![], |_| vec!["contentView"]),
    )?;
    if let Some(identifier) = element.attribute("reuseIdentifier") {
        attributes.push(("UIReuseIdentifier", at(graph.string(identifier))));
    }
    if let Some(content) = content {
        attributes.extend([
            ("UISystemBackgroundView", Value::Nil),
            ("UIContentConfigurationView", Value::Nil),
            ("UIContentView", at(graph.ids[id_of(content)?])),
        ]);
    }
    Ok(())
}

pub(super) fn content_view(cell: &Element) -> Option<&Element> {
    let mut children = cell.children.iter();
    children
        .find(|child| child.is_for("contentView"))
        .filter(|_| cell.name == "collectionViewCell")
}

/// Whether the content view of a cell is a plain `<view>`, which has its constraints in the cell.
pub(super) fn has_old_content_view(cell: &Element) -> bool {
    content_view(cell).is_some_and(|content| content.name == "view")
}

/// List what is in a cell. The content view that a document has as a plain `<view>`, which is
/// older than `<collectionViewCellContentView>`, is not listed, and its constraints come last. What
/// the cell has beside it, such as the preview of a segue, comes after the guides.
pub(super) fn list_contents(graph: &mut Graph, cell: &Element) -> Result<(), String> {
    if let Some(content) = content_view(cell).filter(|content| content.name == "view") {
        let content = graph.ids[id_of(content)?];
        let mut contents = graph.contents.remove(&content).unwrap_or_default();
        contents.sort_by_key(|object| graph.objects[*object].class == "NSLayoutConstraint");
        for object in &contents {
            if let Some(related) = graph.contents.get_mut(object) {
                related.retain(|object| *object != content);
            }
        }
        let own = graph.contents.entry(graph.ids[id_of(cell)?]).or_default();
        let is_guide = |object: &&usize| graph.objects[**object].class == "UILayoutGuide";
        let guides = contents.iter().take_while(is_guide).count();
        let others = own.iter().copied().filter(|object| *object != content);
        contents.splice(guides..guides, others);
        *own = contents;
        // `ibtool` has the changes of the content view as changes of the cell.
        let cell = graph.ids[id_of(cell)?];
        graph.listed_instead.insert(content, cell);
        if let Some(changes) = graph.changes.remove(&content) {
            graph.changes.entry(cell).or_default().extend(changes);
        }
    }
    Ok(())
}

/// Whether `ibtool` makes the content view as large as its cell with constraints: if it has
/// constraints of its own, and always in a xib for iOS 17 and later.
pub(super) fn fills_cell(context: Context, content: &Element) -> bool {
    let is_new_xib = context.is_xib() && !layout::is_old(context.minimum_os);
    is_new_xib || declared_constraints(content).next().is_some()
}

/// The constraints that `ibtool` adds to a cell, to give its content view the cell's size.
pub(super) fn built(graph: &mut Graph, cell: &Element) -> Result<Built, String> {
    let mut built = Built::default();
    let content = content_view(cell).filter(|content| fills_cell(graph.context, content));
    if let Some(content) = content {
        let (cell, content) = (graph.ids[id_of(cell)?], graph.ids[id_of(content)?]);
        let identifier = at(graph.string("UIIBSystemGenerated"));
        for attribute in [5, 6, 3, 4] {
            let mut attributes = guides::equal_attributes(attribute, cell, content);
            attributes.push(("NSLayoutIdentifier", identifier.clone()));
            let constraint = graph.add("NSLayoutConstraint", attributes);
            built.constraints.push(constraint);
        }
    }
    Ok(built)
}

/// Give the content view of each cell an identifier if it has none, and the constraints and
/// the safe area that the document has in the cell instead.
pub(super) fn name_content_views(element: &mut Element) -> Result<(), String> {
    if element.name == "collectionViewCell" {
        name_content_view(element)?;
    }
    element.children.iter_mut().try_for_each(name_content_views)
}

fn name_content_view(cell: &mut Element) -> Result<(), String> {
    let Some(id) = cell.attribute("id").map(str::to_string) else {
        return Ok(());
    };
    let is_old = |child: &Element| child.name == "view" && child.is_for("contentView");
    let is_layout =
        |part: &Element| ["constraints", "viewLayoutGuide"].contains(&part.name.as_str());
    let (mut moved, mut kept): (Vec<Element>, Vec<Element>) = std::mem::take(&mut cell.children)
        .into_iter()
        .partition(is_layout);
    let Some(content) = kept.iter_mut().find(|child| is_old(child)) else {
        kept.append(&mut moved);
        cell.children = kept;
        return Ok(());
    };

    // Interface Builder never gives it an identifier. `ibtool` then drops views or constraints.
    let own = content.attribute("id").map(str::to_string);
    let holds = |child: &Element| child.name == "subviews" || is_layout(child);
    if own.is_some() && (!moved.is_empty() || content.children.iter().any(holds)) {
        return Err(format!(
            "the content view of the cell {id} is a <view> with an identifier, which is not supported"
        ));
    }
    let name = own.unwrap_or_else(|| format!("{id}-contentView"));

    let constraints = moved.iter_mut().flat_map(|part| &mut part.children);
    for item in constraints.flat_map(|constraint| {
        let items = constraint.attributes.iter_mut();
        items.filter(|(key, _)| ["firstItem", "secondItem"].contains(&key.as_str()))
    }) {
        if *item.1 == id {
            *item.1 = name.clone();
        }
    }
    // `ibtool` takes nothing else from it.
    content.attributes = [("id", name.as_str()), ("key", "contentView")]
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .into();
    let used = ["rect", "autoresizingMask", "subviews"];
    content
        .children
        .retain(|child| used.contains(&child.name.as_str()));
    content.children.append(&mut moved);
    let variations = kept.iter_mut().filter(|child| child.name == "variation");
    let masks: Vec<Element> = variations.filter_map(variation::take_masks).collect();
    let content = kept.iter_mut().find(|child| is_old(child));
    content.expect("found above").children.extend(masks);
    cell.children = kept;
    Ok(())
}

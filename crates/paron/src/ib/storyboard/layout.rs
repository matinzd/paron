//! Where the views of a storyboard are, and how large.
//!
//! `ibtool` does not use the frames of the document as they are. It gives the view of
//! each controller the size of the screen that is selected in Interface Builder, and
//! then resizes the views inside by their autoresizing masks. Without a known screen,
//! the result depends on the deployment target of the app. `docs/STORYBOARDS.md` has
//! the rules.

use std::collections::{BTreeMap, BTreeSet};

use crate::formats::xml::Element;

use super::{
    Context, Frame, PlugIn, Scene, SizeClasses, autoresizing, connections_in, controller, controls,
    declared_connections, frame_of, id_of, parts, related_by_layout, table, variation, view_of,
};

/// A width and a height.
type Size = (f64, f64);

/// Give a `<rect>` to each view whose place the document has as the distances to the edges
/// of the view around it, which is `outer` for `element`. One that says it in another way
/// than Interface Builder did keeps its `<frame>`, which is refused.
pub(super) fn place_insets(element: &mut Element, outer: Option<Size>) {
    let is_inset = |child: &&mut Element| child.name == "frame" && child.is_for("frameInset");
    let mask = autoresizing(element);
    if let (Some(inset), Some(outer)) = (element.children.iter_mut().find(is_inset), outer) {
        let horizontal = ["minX", "width", "maxX"].map(|name| side(inset, name));
        let vertical = ["minY", "height", "maxY"].map(|name| side(inset, name));
        let horizontal = from_edges(mask & 7, horizontal, outer.0);
        let vertical = from_edges(mask >> 3, vertical, outer.1);
        if let (Some((x, width)), Some((y, height))) = (horizontal, vertical) {
            let frame = [("x", x), ("y", y), ("width", width), ("height", height)];
            inset.name = "rect".to_string();
            inset.attributes = frame
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .into();
            let key = ("key".to_string(), "frame".to_string());
            inset.attributes.extend([key]);
        }
    }
    let size = element.child("rect").map(|_| match frame_of(element) {
        (0.0, 0.0, 0.0, 0.0) => (NO_FRAME.2, NO_FRAME.3),
        (.., width, height) => (width, height),
    });
    for child in &mut element.children {
        place_insets(child, size.or(outer));
    }
}

fn side(inset: &Element, name: &str) -> f64 {
    let side = inset.attribute(name).and_then(|side| side.parse().ok());
    side.unwrap_or(0.0)
}

/// The origin and the size of a view on one axis. `mask` has what resizes: the space
/// before the view, the view, and the space after it.
fn from_edges(mask: u8, [before, size, after]: [f64; 3], outer: f64) -> Option<Size> {
    match mask {
        0 | 4 => Some((before, size)),
        1 => Some((outer - after - size, size)),
        2 => Some((before, outer - before - after)),
        // The space before it is a part of all the space.
        5 => Some(((outer - size) * before, size)),
        _ => None,
    }
}

/// The first system for which `ibtool` keeps the frame that the document has.
const KEEPS_FRAMES: u32 = 17;

/// What a view gets that has no frame, or an empty one at the origin.
const NO_FRAME: Frame = (0.0, 0.0, 1000.0, 1000.0);

/// Where the views are, by identifier. One that is missing is where the document has it.
#[derive(Debug, Default)]
pub(super) struct Frames {
    /// What the nib has.
    placed: BTreeMap<String, Frame>,
    /// The views without a frame and what is inside them, before the size of the screen
    /// counts. With a screen, these are not rounded.
    filled: BTreeMap<String, Frame>,
}

impl Frames {
    /// The frames that the views of a document get.
    pub(super) fn of(document: &Element, context: Context) -> Result<Frames, String> {
        if document.child("scenes").is_some() {
            let scenes = &super::scenes_of(document)?;
            return Ok(Frames::of_storyboard(
                document,
                Context { scenes, ..context },
            ));
        }
        let objects = document.child("objects");
        let objects = objects.map_or(&[][..], |objects| &objects.children);
        let roots: Vec<_> = objects
            .iter()
            .filter(|child| child.name != "placeholder")
            .collect();
        Ok(Frames::of_xib(document, &roots, context))
    }

    /// The frames that the views of a xib get.
    fn of_xib(document: &Element, roots: &[&Element], context: Context) -> Frames {
        let mut frames = Frames::default();
        for root in roots {
            let view = match controller::is_controller(root) {
                true => view_of(root),
                false => Some(*root),
            };
            if let Some(view) = view {
                frames.add_root(document, view, freeform_size(root), context);
            }
        }
        frames
    }

    /// `typed` is the size that the controller of the view has in the document.
    fn add_root(
        &mut self,
        document: &Element,
        root: &Element,
        typed: Option<Size>,
        context: Context,
    ) {
        self.fill_empty(root);
        let with_screen = [
            "collectionView",
            "scrollView",
            "tableView",
            "textView",
            "view",
        ];
        let has_screen = with_screen.contains(&root.name.as_str())
            && context.plug_in >= PlugIn::SCREENS_IN_XIBS
            // The view has a size that was typed in, or that is its own.
            && !root.children.iter().any(|child| {
                child.is_for("simulatedDestinationMetrics")
                    && child.name != "simulatedScreenMetrics"
            });
        if is_old(context.minimum_os) && has_screen {
            let (x, y, ..) = self.filled_frame_of(root);
            let screen = screen(document);
            let (width, height) = typed.or(screen).unwrap_or(any_screen(document));
            self.resize_root(root, (x, y, width, height), screen.is_some());
        }
    }

    /// The frames that the views of a storyboard get.
    fn of_storyboard(document: &Element, context: Context) -> Frames {
        let is_old = is_old(context.minimum_os);
        let has_any_screen = is_old || (is_for_pads(document) && has_traits(document));
        let mut layout = Layout {
            holders: holders(context.scenes),
            containers: containers(context.scenes),
            presenters: presenters(context.scenes),
            screen: screen(document),
            without_screen: has_any_screen.then_some(any_screen(document)),
            is_old,
            given: BTreeMap::new(),
            visited: BTreeSet::new(),
            frames: Frames::default(),
        };
        let beside = context.scenes.iter().flat_map(|scene| &scene.beside);
        let views = context.scenes.iter().filter_map(Scene::view);
        for view in views.chain(beside.copied()) {
            layout.frames.fill_empty(view);
            if context.plug_in < PlugIn::SIZED_SWITCHES {
                layout.frames.size_switches(view);
            }
        }
        // Without a screen, `ibtool` goes on from what it rounded.
        if layout.screen.is_none() {
            layout.frames.filled = layout.frames.placed.clone();
        }
        for scene in context.scenes {
            layout.lay_out(scene);
        }
        layout.frames
    }

    /// Where a view is in the nib.
    pub(super) fn frame_of(&self, element: &Element) -> Frame {
        controls::least_size(element, self.document_frame_of(element))
    }

    /// The same, for a control that has another size than the document says.
    pub(super) fn document_frame_of(&self, element: &Element) -> Frame {
        let id = element.attribute("id").unwrap_or_default();
        let placed = self.placed.get(id).copied();
        placed.unwrap_or_else(|| frame_of(element))
    }

    /// Where a view is before the size of the screen counts.
    fn filled_frame_of(&self, element: &Element) -> Frame {
        let id = element.attribute("id").unwrap_or_default();
        let filled = self.filled.get(id).copied();
        filled.unwrap_or_else(|| frame_of(element))
    }

    /// Give [`NO_FRAME`] to the views that need it, in `view` and inside it.
    fn fill_empty(&mut self, view: &Element) {
        let rows = table::sections(view).iter().flat_map(table::cells);
        let cells = rows.chain(super::prototypes(view));
        for part in parts(view).into_iter().chain(cells) {
            self.fill_empty(part);
        }
        if let (true, Ok(id)) = (frame_of(view) == (0.0, 0.0, 0.0, 0.0), id_of(view)) {
            self.filled.insert(id.to_string(), NO_FRAME);
            self.placed.insert(id.to_string(), NO_FRAME);
            let (.., width, height) = NO_FRAME;
            if resizes_parts(view) {
                self.resize_parts(view, (0.0, 0.0), (width, height), None, &BTreeSet::new());
            }
        }
    }

    /// Give the view that all the others are in a new frame, and resize the others for it.
    fn resize_root(&mut self, root: &Element, new: Frame, has_screen: bool) {
        let Ok(id) = id_of(root) else { return };
        let (.., old_width, old_height) = self.filled_frame_of(root);
        self.placed.insert(id.to_string(), new);
        // With a screen, `ibtool` also resizes the views that have constraints. Without one,
        // it does not ask the view whether it resizes the others.
        let fixed = match has_screen {
            true => BTreeSet::new(),
            false => placed(root),
        };
        if !has_screen || resizes_parts(root) {
            let (x, y, width, height) = new;
            // `ibtool` rounds to whole points of a screen that has its origin at the bottom.
            let origin = Some((x, -y - height));
            let old = (old_width, old_height);
            self.resize_parts(root, old, (width, height), origin, &fixed);
        }
    }

    /// Give each switch in an element the size it had in an old document.
    fn size_switches(&mut self, element: &Element) {
        if let (true, Ok(id)) = (element.name == "switch", id_of(element)) {
            let filled = controls::old_switch_frame(self.filled_frame_of(element));
            let placed = controls::old_switch_frame(self.frame_of(element));
            self.filled.insert(id.to_string(), filled);
            self.placed.insert(id.to_string(), placed);
        }
        for child in &element.children {
            self.size_switches(child);
        }
    }

    /// Resize the views inside `parent`, but not the ones in `fixed`, for its new size.
    /// `origin` is where `parent` is on the screen, if it is on one.
    fn resize_parts(
        &mut self,
        parent: &Element,
        old: Size,
        new: Size,
        origin: Option<(f64, f64)>,
        fixed: &BTreeSet<&str>,
    ) {
        let is_kept = ["tableViewCell", "collectionViewCell", "collectionView"];
        if old == new || is_kept.contains(&parent.name.as_str()) {
            return;
        }
        let absent = variation::left_out(parent);
        for part in parts(parent) {
            let Ok(id) = id_of(part) else { continue };
            if fixed.contains(id) || absent.contains(&id) {
                continue;
            }
            let (x, y, width, height) = self.filled_frame_of(part);
            let mask = autoresizing(part);
            let horizontal = resized(mask & 7, (x, width), old.0, new.0);
            let vertical = resized(mask >> 3, (y, height), old.1, new.1);

            let (left, bottom) = origin.unwrap_or_default();
            let (new_x, new_width) = rounded(mask & 7, horizontal, left);
            let (new_y, new_height) = rounded(mask >> 3, vertical, bottom);
            self.placed
                .insert(id.to_string(), (new_x, new_y, new_width, new_height));
            let size = if origin.is_some() {
                (new_width, new_height)
            } else {
                let filled = (horizontal.0, vertical.0, horizontal.1, vertical.1);
                self.filled.insert(id.to_string(), filled);
                (horizontal.1, vertical.1)
            };
            let origin = origin.map(|(x, y)| (x + new_x, y + new_y));
            if resizes_parts(part) {
                self.resize_parts(part, (width, height), size, origin, fixed);
            }
        }
    }
}

/// Whether a new size of a view changes the frames of the views inside it.
fn resizes_parts(view: &Element) -> bool {
    view.flag("autoresizesSubviews", true)
}

/// Whether the app runs on a system before [`KEEPS_FRAMES`].
pub(super) fn is_old(minimum_os: Option<&str>) -> bool {
    major_version(minimum_os).is_some_and(|version| version < KEEPS_FRAMES)
}

/// The `16` in `16.4`.
pub(super) fn major_version(version: Option<&str>) -> Option<u32> {
    version?.split('.').next()?.parse().ok()
}

/// The size of a view on an old system if the document selects no screen.
fn any_screen(document: &Element) -> Size {
    if has_traits(document) {
        (600.0, 600.0)
    } else {
        any_device(document)
    }
}

struct Layout<'a> {
    holders: BTreeMap<&'a str, &'a Scene<'a>>,
    containers: BTreeMap<&'a str, (&'a Scene<'a>, &'a Element)>,
    presenters: BTreeMap<&'a str, &'a Scene<'a>>,
    /// The size of the screen that is selected in the document, if `ibtool` knows it.
    screen: Option<Size>,
    /// The size of a view if there is no such screen. `None` is the one in the document.
    without_screen: Option<Size>,
    /// Whether the app runs on a system before [`KEEPS_FRAMES`].
    is_old: bool,
    /// What [`Layout::size_around`] found for each scene.
    given: BTreeMap<&'a str, Option<Size>>,
    /// The scenes that have their frames, or are getting them.
    visited: BTreeSet<&'a str>,
    frames: Frames,
}

impl<'a> Layout<'a> {
    /// Find the frames of the views in a scene.
    fn lay_out(&mut self, scene: &'a Scene<'a>) {
        if !self.visited.insert(scene.id) {
            return;
        }
        let Some(view) = scene.view() else { return };
        let (x, y, width, height) = self.frames.filled_frame_of(view);
        let (width, height) = match (self.screen, self.without_screen) {
            (Some(screen), _) => self.given_size(scene).unwrap_or(screen),
            (None, Some(size)) => freeform_size(scene.controller).unwrap_or(size),
            (None, None) => (width, height),
        };
        let (x, y) = if self.is_old { (0.0, 0.0) } else { (x, y) };
        let new = (x, y, width, height);
        self.frames.resize_root(view, new, self.screen.is_some());
    }

    /// The size a controller has from itself, or from what is around it. `None` is the whole
    /// screen.
    fn given_size(&mut self, scene: &'a Scene<'a>) -> Option<Size> {
        freeform_size(scene.controller).or_else(|| self.size_around(scene))
    }

    /// The size a controller has from the controller or the view that holds it, or else the one
    /// that is around the controller that leads to it.
    fn size_around(&mut self, scene: &'a Scene<'a>) -> Option<Size> {
        if let Some(size) = self.given.get(scene.id) {
            return *size;
        }
        // Scenes can lead to each other, and in a damaged document also hold each other.
        self.given.insert(scene.id, None);
        let size = self
            .size_from_holder(scene)
            .or_else(|| self.size_from_container(scene))
            .or_else(|| self.size_from_presenter(scene));
        self.given.insert(scene.id, size);
        size
    }

    /// The size of the navigation or tab bar controller that a controller starts in.
    fn size_from_holder(&mut self, scene: &Scene) -> Option<Size> {
        let holder = *self.holders.get(scene.id)?;
        self.given_size(holder)
    }

    /// The size around the first controller that leads to a controller.
    fn size_from_presenter(&mut self, scene: &Scene) -> Option<Size> {
        let presenter = *self.presenters.get(scene.id)?;
        self.size_around(presenter)
    }

    /// The size of the first container view that shows a controller.
    fn size_from_container(&mut self, scene: &Scene) -> Option<Size> {
        let (outside, container) = *self.containers.get(scene.id)?;
        self.lay_out(outside);
        let (.., width, height) = self.frames.frame_of(container);
        Some((width, height))
    }
}

/// The navigation or tab bar controller that each controller starts in, by the
/// identifier of the controller inside.
fn holders<'a>(scenes: &'a [Scene<'a>]) -> BTreeMap<&'a str, &'a Scene<'a>> {
    let mut holders = BTreeMap::new();
    for scene in scenes {
        for segue in declared_connections(scene.controller) {
            if segue.attribute("kind") == Some("relationship")
                && let Some(inside) = segue.attribute("destination")
            {
                holders.entry(inside).or_insert(scene);
            }
        }
    }
    holders
}

/// The first container view that shows each controller, with the scene it is in, by the
/// identifier of the controller inside.
fn containers<'a>(scenes: &'a [Scene<'a>]) -> BTreeMap<&'a str, (&'a Scene<'a>, &'a Element)> {
    let mut containers = BTreeMap::new();
    for scene in scenes {
        let beside = scene.beside.iter().copied();
        let roots = std::iter::once(scene.controller).chain(beside);
        for (container, segue) in roots.flat_map(connections_in) {
            if segue.attribute("kind") == Some("embed")
                && let Some(inside) = segue.attribute("destination")
            {
                containers.entry(inside).or_insert((scene, container));
            }
        }
    }
    containers
}

/// The first controller with a segue to each controller, by the identifier of the controller that
/// the segue leads to. `ibtool` has no size for a custom segue. With several segues to one
/// controller, it takes any of them, and not always the same one.
fn presenters<'a>(scenes: &'a [Scene<'a>]) -> BTreeMap<&'a str, &'a Scene<'a>> {
    let mut presenters = BTreeMap::new();
    for scene in scenes {
        let beside = scene.beside.iter().copied();
        let roots = std::iter::once(scene.controller).chain(beside);
        for (_, segue) in roots.flat_map(connections_in) {
            let kind = segue.attribute("kind");
            if segue.name == "segue"
                && !matches!(kind, Some("custom" | "embed" | "relationship"))
                && let Some(shown) = segue.attribute("destination")
            {
                presenters.entry(shown).or_insert(scene);
            }
        }
    }
    presenters
}

/// The size that was typed in for a controller.
fn freeform_size(controller: &Element) -> Option<Size> {
    let size = controller
        .children_named("size")
        .find(|size| size.is_for("freeformSize"))?;
    let side = |name: &str| size.attribute(name)?.parse().ok();
    Some((side("width")?, side("height")?))
}

/// The views that constraints or a stack view place, and not their frames.
fn placed(view: &Element) -> BTreeSet<&str> {
    fn visit<'a>(
        element: &'a Element,
        related: &mut BTreeSet<&'a str>,
        without_frame: &mut BTreeSet<&'a str>,
    ) {
        // Only a document without a known screen gets here, and that has no size class.
        related.extend(related_by_layout(SizeClasses::default(), element));
        if !element.flag("translatesAutoresizingMaskIntoConstraints", true) {
            without_frame.extend(element.attribute("id"));
        }
        for child in &element.children {
            visit(child, related, without_frame);
        }
    }
    let (mut related, mut without_frame) = (BTreeSet::new(), BTreeSet::new());
    visit(view, &mut related, &mut without_frame);
    &related & &without_frame
}

/// Where a view starts and how long it is in one direction, after the length of its
/// parent changes from `old` to `new`.
///
/// The bits of `mask` are the parts that can change: 1 is the space before the view, 2
/// the view, and 4 the space after it.
fn resized(mask: u8, (start, length): (f64, f64), old: f64, new: f64) -> (f64, f64) {
    let grown = new - old;
    let after = old - start - length;
    // The fractions of a document do not always add up exactly.
    let is_nothing = |sum: f64| sum.abs() < 1e-6;
    // Two parts change in proportion to what they are.
    let shared = |first: f64, second: f64| {
        let total = first + second;
        let part = |part: f64| {
            if is_nothing(total) {
                grown / 2.0
            } else {
                part * (total + grown) / total
            }
        };
        (part(first).max(0.0), part(second).max(0.0))
    };
    match mask {
        1 => (start + grown, length),
        2 => (start, (length + grown).max(0.0)),
        3 => shared(start, length),
        // One point next to the full length counts as centred.
        5 if start == 0.0 && is_nothing(after.abs() - 1.0) => {
            (after.midpoint(grown).max(0.0), length)
        }
        5 if start == 0.0 && after != 0.0 => ((after + grown).max(0.0), length),
        5 => (shared(start, after).0, length),
        6 if length == 0.0 => (start, (after + grown).max(0.0)),
        6 if is_nothing(length + after) => (start, 0.0),
        6 => (start, shared(length, after).0),
        7 if old == 0.0 => (grown / 3.0, grown / 3.0),
        7 => (start * new / old, length * new / old),
        _ => (start, length),
    }
}

/// What [`resized`] gives, in whole points of the screen. `origin` is where the parent
/// starts there. A view that no `mask` changes keeps its fractions.
fn rounded(mask: u8, (start, length): (f64, f64), origin: f64) -> (f64, f64) {
    if matches!(mask, 0 | 4) {
        return (start, length);
    }
    // The largest whole number that is not more than the value, or than 1/256 above it.
    let whole = |value: f64| (origin + value + 1.0 / 256.0).ceil() - 1.0 - origin;
    let first = whole(start);
    (first, whole(start + length) - first)
}

fn has_traits(document: &Element) -> bool {
    document.flag("useTraitCollections", false)
}

/// The size of the screen that is selected in a document, if `ibtool` knows it.
fn screen(document: &Element) -> Option<Size> {
    let device = document.child("device")?;
    let id = device.attribute("id")?;
    let layout = device.attribute("layout").or_else(|| {
        let adaptation = device.child("adaptation")?;
        adaptation.attribute("id")
    });
    let is_landscape = device.attribute("orientation") == Some("landscape");

    let has_traits = has_traits(document);
    if let Some((_, width, height)) = PHONES.iter().find(|(name, ..)| *name == id) {
        if !has_traits && is_for_pads(document) {
            return Some(PAD);
        }
        // These two are not in the simulator any more, and `ibtool` takes another one.
        let is_replaced = ["retina3_5", "retina6_72"].contains(&id);
        return Some(if is_landscape && !is_replaced {
            (*height, *width)
        } else {
            (*width, *height)
        });
    }
    let (_, width, height, narrow) = *PADS.iter().find(|(name, ..)| *name == id)?;
    let (width, height) = if is_landscape {
        (height, width)
    } else {
        (width, height)
    };
    // Two apps beside each other, with a bar between them.
    const BAR: f64 = 10.0;
    let width = match (layout, id, is_landscape) {
        (Some("splitview1_2"), "ipad8_5", true) => 574.5,
        (Some("splitview1_2"), "ipad8_5", false) => 375.5,
        (Some("splitview1_3" | "splitview2_3"), "ipad8_5", false) => return None,
        (Some("splitview1_2"), _, true) => (width - BAR) / 2.0,
        (Some("splitview1_2"), _, false) => return None,
        (Some("splitview1_3"), ..) => narrow,
        (Some("splitview2_3"), ..) => width - BAR - narrow,
        _ => width,
    };
    // Without trait collections, a document is for one kind of device.
    Some(if has_traits || is_for_pads(document) {
        (width, height)
    } else {
        PHONE
    })
}

/// The size classes of the screen that is selected in a document, or any if there is none.
pub(super) fn size_classes(document: &Element) -> SizeClasses {
    match screen(document) {
        None => SizeClasses::default(),
        // A phone on its side. Only a large one is wide.
        Some((_, height)) if height < 500.0 => SizeClasses::of(height > 400.0, false),
        Some((width, _)) => SizeClasses::of(width > 650.0, true),
    }
}

/// Whether a document is only for the iPad.
fn is_for_pads(document: &Element) -> bool {
    document.attribute("targetRuntime") == Some("iOS.CocoaTouch.iPad")
}

/// The device that `ibtool` takes if it cannot take the selected one.
fn any_device(document: &Element) -> Size {
    if is_for_pads(document) { PAD } else { PHONE }
}

const PHONE: Size = (393.0, 852.0);
const PAD: Size = (820.0, 1180.0);

/// The phones of Interface Builder in portrait: identifier, width and height.
const PHONES: [(&str, f64, f64); 14] = [
    ("retina3_5", 393.0, 852.0),
    ("retina4_0", 320.0, 568.0),
    ("retina4_7", 375.0, 667.0),
    ("retina5_5", 414.0, 736.0),
    ("retina5_9", 375.0, 812.0),
    ("retina6_0", 390.0, 844.0),
    ("retina6_1", 414.0, 896.0),
    ("retina6_12", 393.0, 852.0),
    ("retina6_3", 402.0, 874.0),
    ("retina6_5", 414.0, 896.0),
    ("retina6_54", 420.0, 912.0),
    ("retina6_7", 430.0, 932.0),
    ("retina6_72", 393.0, 852.0),
    ("retina6_9", 440.0, 956.0),
];

/// The tablets in portrait: identifier, width, height, and the width of an app that has
/// a third of the screen.
const PADS: [(&str, f64, f64, f64); 7] = [
    ("ipad7_9", 744.0, 1133.0, 320.0),
    ("ipad8_5", 756.0, 1158.0, 375.0),
    ("ipad9_7", 768.0, 1024.0, 320.0),
    ("ipad10_2", 810.0, 1080.0, 320.0),
    ("ipad10_9rounded", 820.0, 1180.0, 375.0),
    ("ipad11_0rounded", 834.0, 1210.0, 375.0),
    ("ipad12_9rounded", 1024.0, 1366.0, 375.0),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    use crate::formats::xml;
    use crate::ib::storyboard::{compile, scenes_of, subviews};

    #[test]
    fn the_screen_is_the_one_ibtool_takes() {
        let size = |traits: &str, device: &str| {
            let document = format!("<document {traits}><device {device}/></document>");
            screen(&xml::parse(&document).expect("parses"))
        };
        let with_traits = |device: &str| size("useTraitCollections=\"YES\"", device);
        for (device, expected) in [
            ("id=\"retina6_1\"", Some((414.0, 896.0))),
            (
                "id=\"retina6_1\" orientation=\"landscape\"",
                Some((896.0, 414.0)),
            ),
            (
                "id=\"retina6_72\" orientation=\"landscape\"",
                Some((393.0, 852.0)),
            ),
            (
                "id=\"ipad9_7\" orientation=\"landscape\"",
                Some((1024.0, 768.0)),
            ),
            (
                "id=\"ipad9_7\" layout=\"splitview1_3\"",
                Some((320.0, 1024.0)),
            ),
            (
                "id=\"ipad9_7\" layout=\"splitview2_3\"",
                Some((438.0, 1024.0)),
            ),
            ("id=\"ipad9_7\" layout=\"splitview1_2\"", None),
            (
                "id=\"ipad8_5\" layout=\"splitview1_2\"",
                Some((375.5, 1158.0)),
            ),
            ("id=\"ipad10_5\"", None),
        ] {
            assert_eq!(with_traits(device), expected, "{device}");
        }
        assert_eq!(size("", "id=\"retina4_7\""), Some((375.0, 667.0)));
        assert_eq!(size("", "id=\"ipad9_7\""), Some(PHONE));
        // A document that is only for the iPad.
        let pads = "targetRuntime=\"iOS.CocoaTouch.iPad\"";
        assert_eq!(size(pads, "id=\"ipad9_7\""), Some((768.0, 1024.0)));
        assert_eq!(size(pads, "id=\"retina4_7\""), Some(PAD));
        assert_eq!(size(pads, "id=\"ipad10_5\""), None);
        let pads = format!("{pads} useTraitCollections=\"YES\"");
        assert_eq!(size(&pads, "id=\"retina4_7\""), Some((375.0, 667.0)));
        let old = "<document useTraitCollections=\"YES\"><device id=\"ipad7_9\" \
                   orientation=\"landscape\"><adaptation id=\"splitview1_2\"/></device></document>";
        let old = screen(&xml::parse(old).expect("parses"));
        assert_eq!(old, Some((561.5, 744.0)));
    }

    #[test]
    fn the_view_of_a_xib_is_as_large_as_ibtool_makes_it() {
        let frame = |version: u32, target: &str, kind: &str, device: &str, metrics: &str| {
            let document = format!(
                "<document useTraitCollections=\"YES\">{device}<dependencies><plugIn \
                 identifier=\"com.apple.InterfaceBuilder.IBCocoaTouchPlugin\" \
                 version=\"{version}\"/></dependencies><objects><{kind} id=\"R-1\">\
                 <rect key=\"frame\" x=\"10\" y=\"20\" width=\"200\" height=\"100\"/>\
                 {metrics}</{kind}></objects></document>"
            );
            let document = xml::parse(&document).expect("parses");
            let context = Context {
                document: None,
                resources: None,
                module: None,
                scenes: &[],
                is_base: false,
                minimum_os: Some(target),
                plug_in: PlugIn::of(&document),
                is_colour_matched: true,
                uses_auto_layout: true,
                size_classes: SizeClasses::default(),
                frames: &Frames::default(),
                others: &RefCell::default(),
            };
            let objects = document.child("objects").expect("has objects");
            let root = &objects.children[0];
            Frames::of_xib(&document, &[root], context).frame_of(root)
        };
        let phone = "<device id=\"retina6_12\"/>";
        let metrics = |kind: &str| format!("<{kind} key=\"simulatedDestinationMetrics\"/>");
        let own = (10.0, 20.0, 200.0, 100.0);
        let screen = (10.0, 20.0, 393.0, 852.0);

        assert_eq!(frame(22504, "16.4", "view", phone, ""), screen);
        assert_eq!(frame(22504, "16.4", "scrollView", phone, ""), screen);
        assert_eq!(frame(22504, "16.4", "imageView", phone, ""), own);
        assert_eq!(frame(22504, "17.0", "view", phone, ""), own);
        assert_eq!(frame(6170, "16.4", "view", phone, ""), own);
        let without_device = frame(22504, "16.4", "view", "", "");
        assert_eq!(without_device, (10.0, 20.0, 600.0, 600.0));
        for (kind, expected) in [
            ("freeformSimulatedSizeMetrics", own),
            ("nil", own),
            ("simulatedScreenMetrics", screen),
        ] {
            let frame = frame(22504, "16.4", "view", phone, &metrics(kind));
            assert_eq!(frame, expected, "{kind}");
        }
    }

    #[test]
    fn the_views_in_a_xib_are_resized_as_ibtool_does() {
        let phone = "<device id=\"retina6_12\"/>";
        let flag = "autoresizesSubviews=\"NO\"";
        let constrained = "translatesAutoresizingMaskIntoConstraints=\"NO\"";
        let sized = "<rect key=\"frame\" x=\"0\" y=\"0\" width=\"200\" height=\"100\"/>";
        for (device, root, frame, view, expected) in [
            (phone, "", sized, "", 243.0),
            ("", "", sized, "", 450.0),
            (phone, flag, sized, "", 50.0),
            ("", flag, sized, "", 450.0),
            (phone, "", sized, constrained, 243.0),
            ("", "", sized, constrained, 50.0),
            // Without a frame, the flag counts for the first size and not for the second.
            (phone, "", "", "", 443.0),
            ("", "", "", "", 650.0),
            (phone, flag, "", "", 50.0),
            ("", flag, "", "", 0.0),
        ] {
            let document = format!(
                "<document useTraitCollections=\"YES\">{device}<dependencies><plugIn \
                 identifier=\"com.apple.InterfaceBuilder.IBCocoaTouchPlugin\" \
                 version=\"22504\"/></dependencies><objects><view id=\"R-1\" {root}>{frame}\
                 <subviews><view id=\"K-1\" {view}>\
                 <rect key=\"frame\" x=\"10\" y=\"10\" width=\"50\" height=\"20\"/>\
                 <autoresizingMask key=\"autoresizingMask\" widthSizable=\"YES\"/></view>\
                 </subviews><constraints><constraint id=\"C-1\" firstItem=\"K-1\" \
                 firstAttribute=\"leading\" secondItem=\"R-1\" \
                 secondAttribute=\"leading\"/></constraints></view></objects></document>"
            );
            let document = xml::parse(&document).expect("parses");
            let context = Context {
                document: None,
                resources: None,
                module: None,
                scenes: &[],
                is_base: false,
                minimum_os: Some("16.4"),
                plug_in: PlugIn::of(&document),
                is_colour_matched: true,
                uses_auto_layout: true,
                size_classes: SizeClasses::default(),
                frames: &Frames::default(),
                others: &RefCell::default(),
            };
            let objects = document.child("objects").expect("has objects");
            let root = &objects.children[0];
            let view = &subviews(root)[0];
            let frame = Frames::of_xib(&document, &[root], context).frame_of(view);
            assert_eq!(frame, (10.0, 10.0, expected, 20.0));
        }
    }

    #[test]
    fn a_view_is_resized_by_its_mask_as_ibtool_does() {
        // Mask, the view, and the view after its parent goes from 400 to 696.
        for (mask, view, expected) in [
            (0, (10.5, 20.25), (10.5, 20.25)),
            (1, (10.0, 20.0), (306.0, 20.0)),
            (2, (10.0, 20.0), (10.0, 316.0)),
            (3, (10.0, 389.0), (17.0, 678.0)),
            (5, (0.0, 1.0), (695.0, 1.0)),
            (5, (0.0, 399.0), (148.0, 399.0)),
            (5, (0.0, 400.0), (148.0, 400.0)),
            (5, (50.0, 299.0), (196.0, 299.0)),
            (6, (400.0, 0.0), (400.0, 296.0)),
            (6, (1.0, 0.0), (1.0, 695.0)),
            (6, (12.0, 388.0), (12.0, 684.0)),
        ] {
            let resized = rounded(mask, resized(mask, view, 400.0, 696.0), 0.0);
            assert_eq!(resized, expected, "mask {mask} of {view:?}");
        }
    }

    /// The frames of the views in a storyboard.
    fn placed(document: &Element) -> BTreeMap<String, Frame> {
        let scenes = scenes_of(document).expect("has scenes");
        let context = Context {
            document: None,
            resources: None,
            module: None,
            scenes: &scenes,
            is_base: false,
            minimum_os: None,
            plug_in: PlugIn::default(),
            is_colour_matched: true,
            uses_auto_layout: true,
            size_classes: SizeClasses::default(),
            frames: &Frames::default(),
            others: &RefCell::default(),
        };
        let frames = Frames::of_storyboard(document, context);
        let placed = frames.placed.into_iter();
        placed.map(|(id, frame)| (id.to_string(), frame)).collect()
    }

    #[test]
    fn a_controller_in_the_header_of_a_table_has_the_width_of_the_document() {
        // `ibtool` makes the header as wide as the table, and still gives the controller
        // inside it the width that the header has in the document.
        let document = "<document useTraitCollections=\"YES\"><device id=\"retina6_1\"/><scenes>\
             <scene><objects><tableViewController id=\"A\"><tableView key=\"view\" id=\"T\">\
             <rect key=\"frame\" x=\"0\" y=\"0\" width=\"393\" height=\"852\"/>\
             <containerView key=\"tableHeaderView\" id=\"H\">\
             <rect key=\"frame\" x=\"0\" y=\"0\" width=\"393\" height=\"60\"/><connections>\
             <segue id=\"E\" kind=\"embed\" destination=\"B\"/></connections></containerView>\
             </tableView></tableViewController></objects></scene>\
             <scene><objects><viewController id=\"B\"><view key=\"view\" id=\"V\"/>\
             </viewController></objects></scene></scenes></document>";
        let document = xml::parse(document).expect("parses");
        let placed = placed(&document);
        assert_eq!(placed["T"], (0.0, 0.0, 414.0, 896.0));
        assert_eq!(placed["V"], (0.0, 0.0, 393.0, 60.0));
    }

    #[test]
    fn a_controller_has_the_size_around_the_one_that_leads_to_it() {
        // The first controller has a second one in a container, and that one leads to a third.
        let size = |in_second: &str, segue: &str, in_third: &str| {
            let document = format!(
                "<document useTraitCollections=\"YES\"><device id=\"retina6_12\"/><scenes>\
                 <scene><objects><viewController id=\"A\"><view key=\"view\" id=\"A-V\"><subviews>\
                 <containerView id=\"A-C\">\
                 <rect key=\"frame\" x=\"0\" y=\"40\" width=\"300\" height=\"500\"/><connections>\
                 <segue id=\"A-S\" kind=\"embed\" destination=\"B\"/></connections></containerView>\
                 </subviews></view></viewController></objects></scene>\
                 <scene><objects><viewController id=\"B\"><view key=\"view\" id=\"B-V\"/>\
                 {in_second}<connections><segue id=\"B-S\" {segue} destination=\"C\"/></connections>\
                 </viewController></objects></scene>\
                 <scene><objects><viewController id=\"C\"><view key=\"view\" id=\"C-V\"/>\
                 {in_third}</viewController></objects></scene></scenes></document>"
            );
            let (.., width, height) = placed(&xml::parse(&document).expect("parses"))["C-V"];
            (width, height)
        };
        let typed = "<size key=\"freeformSize\" width=\"222\" height=\"333\"/>";
        for kind in ["show", "showDetail", "presentation", "push", "modal"] {
            let segue = format!("kind=\"{kind}\"");
            assert_eq!(size("", &segue, ""), (300.0, 500.0), "{kind}");
        }
        // The size that was typed in for a controller is only its own.
        assert_eq!(size(typed, "kind=\"show\"", ""), (300.0, 500.0));
        assert_eq!(size("", "kind=\"show\"", typed), (222.0, 333.0));
        // `ibtool` does not know what a custom segue does.
        let custom = "kind=\"custom\" customClass=\"Slide\"";
        assert_eq!(size("", custom, ""), (393.0, 852.0));
    }

    #[test]
    fn scenes_that_hold_each_other_do_not_stop_the_compiler() {
        let scene = |id: &str, other: &str| {
            format!(
                "<scene><objects><viewController storyboardIdentifier=\"{id}\" id=\"{id}\">\
                 <view key=\"view\" id=\"{id}-V\"><subviews><containerView id=\"{id}-C\">\
                 <connections><segue id=\"{id}-S\" kind=\"embed\" destination=\"{other}\"/>\
                 </connections></containerView></subviews></view></viewController></objects></scene>"
            )
        };
        let document = format!(
            "<document useTraitCollections=\"YES\"><device id=\"retina6_1\"/><scenes>{}{}{}\
             </scenes></document>",
            scene("A", "B"),
            scene("B", "A"),
            scene("C", "C")
        );
        let document = xml::parse(&document).expect("parses");
        compile(&document, "Main", None).expect("compiles");
    }
}

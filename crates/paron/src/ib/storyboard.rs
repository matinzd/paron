//! Compiling a `.storyboard` into a `.storyboardc`.
//!
//! A storyboard is XML; a compiled one is an `Info.plist` naming its entry point
//! and one nib per scene. A xib is XML too, and compiles to one nib. `paron::ib::nib`
//! writes the nibs — this builds the object graphs they hold, mirroring what
//! `ibtool` produces for the same file (see `docs/STORYBOARDS.md` for the
//! encoding each attribute uses).
//!
//! What is not supported stops the build, or is left out with a warning. `docs/LIMITATIONS.md` has
//! the list, and the few cases that compile in another way than with `ibtool` without a message.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;

use crate::formats::xml::{Element, escape};
use crate::ib::colour::{Colour, Components, Place};
use crate::ib::nib::{Nib, Value};
use controller::stock_class;
use guides::Built;
use text::attributed_text;
use view_guides::safe_area;

mod accessibility;
mod auto_layout;
mod background;
mod bar_items;
mod beside;
mod button;
mod collection;
mod colours;
mod connections;
mod controller;
mod controller_nib;
mod controls;
mod digits;
mod effect;
mod font;
mod framework;
mod gesture;
mod graph;
mod guides;
mod holders;
mod image;
mod input;
mod label;
mod layout;
mod list_content;
mod margins;
mod menu;
mod order;
mod outlet_collections;
mod picker;
mod previewing;
mod read;
mod runtime;
mod scroll;
mod segue;
mod stack;
mod tab_bar;
mod table;
mod text;
mod text_field;
mod unused;
mod variation;
mod view;
mod view_guides;
mod wires;

use accessibility::accessibility;
use auto_layout::{constraint, ratio, system_constraint};
use button::{button_attributes, button_background, control_attributes, title_size};
use colours::{
    ColourName, black, clear, colour_attributes, colour_object, colour_of, colour_parts,
    describe_colour, described_colour, label_colour, named_colour, read_colour, warn_of_missing,
};
use controller_nib::{Added, add_controller, controller_nib, navigation_title};
pub(super) use digits::same;
use digits::{all_digits, pair_text, rect_text, three_digits};
use font::{
    font, font_object, font_size, known_text_style, named_font, plain_font, system_font, text_style,
};
use graph::{
    Frame, Graph, Look, Node, at, boolean, frame_of, inlined, number, outlet, point, proxies, rect,
    truth,
};
use image::{
    asks_for_a_symbol, content_mode, image_object, image_of, image_view_attributes, is_inside,
    symbol_configuration,
};
use label::{label_attributes, text_alignment};
use margins::{Margins, directional_margins, has_margins, margins};
use order::{
    OUTSIDE, by_depth, class_rank, class_ranks, from_the_last, held_views, in_document, left_out,
    prototypes, starts_cell, walk, with_cells,
};
use previewing::Previews;
pub(super) use read::number_attribute;
use read::{choice, decoded, id_of, inset, is_nil, keyed, size_of, text_of};
use runtime::runtime_attributes;
use text_field::text_field_attributes;
use variation::SizeClasses;
use view::{
    Scope, autoresizing, build_tree, build_view, class_for_element, class_of, constraints,
    custom_class, declared_constraints, name_class, parts, related_by_layout, settings, subviews,
    tint, view_attributes, view_nib, view_tree, white,
};
use wires::{
    OWNER, Wires, Written, connections, connections_in, control_event, declared_by,
    declared_connections, refuse_other_sources,
};

/// One compiled file: a name inside the `.storyboardc` and its bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// What an object says about itself, in the order `ibtool` has it.
type Attributes = Vec<(&'static str, Value)>;

/// What a compiled storyboard holds.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledStoryboard {
    pub files: Vec<CompiledFile>,
}

/// What every nib of a document depends on.
#[derive(Debug, Clone, Copy)]
struct Context<'a> {
    /// The storyboard, which can have a tint for all of its scenes.
    document: Option<&'a Element>,
    /// The document's `<resources>`, which describe the colours of the asset catalogue and the images.
    resources: Option<&'a Element>,
    /// The Swift module being built, which a class of the target belongs to.
    module: Option<&'a str>,
    /// The scenes a segue can lead to.
    scenes: &'a [Scene<'a>],
    /// Whether the texts can have translations: the document is in `Base.lproj`.
    is_base: bool,
    /// The oldest system the app runs on. `None` is the newest one.
    minimum_os: Option<&'a str>,
    /// The version of the Interface Builder plug-in that wrote the document.
    plug_in: PlugIn,
    /// Whether the colours are the ones the document means, which they are since Xcode 8.
    is_colour_matched: bool,
    /// The size classes whose values are where they always are, and not only in the lists of
    /// [`variation`].
    size_classes: SizeClasses,
    /// The views that are not where the document has them.
    frames: &'a layout::Frames,
    /// The errors after the first one. See [`Context::try_each`].
    others: &'a RefCell<Vec<String>>,
}

/// The version of the Interface Builder plug-in that wrote a document.
///
/// `ibtool` compiles a document the way it was in the Xcode that wrote it, so an old one
/// has other stock settings. One that names no version, such as a document that was
/// written by hand, counts as the oldest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct PlugIn(u32);

impl PlugIn {
    /// The first one whose buttons have no colours of their own.
    const PLAIN_BUTTONS: PlugIn = PlugIn(57);
    /// The first one whose grouped tables can have no separators, or etched ones.
    const GROUPED_SEPARATORS: PlugIn = PlugIn(73);
    /// The first one that keeps the size of a switch.
    const SIZED_SWITCHES: PlugIn = PlugIn(879);
    /// The first one whose text fields need `usesAttributedText` for an attributed text.
    const PLAIN_FIELDS: PlugIn = PlugIn(1908);
    /// The first one with the button fonts of iOS 7.
    const BUTTON_FONTS: PlugIn = PlugIn(3717);
    /// The first one whose xibs have a screen.
    const SCREENS_IN_XIBS: PlugIn = PlugIn(6171);

    fn of(document: &Element) -> PlugIn {
        let versions = document
            .children_named("dependencies")
            .flat_map(|dependencies| dependencies.children_named("plugIn"))
            .filter_map(|plug_in| {
                plug_in
                    .attribute("version")?
                    .split('.')
                    .next()?
                    .parse()
                    .ok()
            });
        versions.map(PlugIn).next().unwrap_or_default()
    }
}

/// How a document is compiled, apart from what it says itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options<'a> {
    /// The Swift module of the target the document belongs to. A custom class that
    /// inherits its module from the target is looked up there; without one, it is looked
    /// up in the module the document names.
    pub module: Option<&'a str>,
    /// Whether the document [`is_base`]. The program looks up each text of one that is,
    /// in the `.strings` file with the name of the document.
    pub is_base: bool,
    /// The deployment target of the app, such as `16.4`. `None` is the newest system.
    pub minimum_os: Option<&'a str>,
}

impl<'a> Context<'a> {
    /// Whether the document is a xib, which has no scenes.
    fn is_xib(&self) -> bool {
        self.scenes.is_empty()
    }

    /// Do the work for each item, also after one with an error. The first error is the result, and
    /// the others go into the context.
    fn try_each<T>(
        &self,
        items: impl IntoIterator<Item = T>,
        mut work: impl FnMut(T) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut errors = items.into_iter().filter_map(|item| work(item).err());
        let first = errors.next();
        // Not borrowed while the work goes on, which can have other errors in it.
        let others: Vec<String> = errors.collect();
        self.others.borrow_mut().extend(others);
        first.map_or(Ok(()), Err)
    }

    fn text_source(&self) -> text::Source {
        text::Source {
            plug_in: self.plug_in,
            is_xib: self.is_xib(),
        }
    }

    /// Where the colours of the document are, apart from the ones that say so themselves.
    fn colour_place(&self) -> Place {
        match self.is_xib() {
            true => Place::Xib,
            false => Place::Storyboard,
        }
    }

    /// Whether the views of the scenes have a safe area that they don't mention.
    fn uses_safe_areas(&self) -> bool {
        self.document
            .is_some_and(|document| document.flag("useSafeAreas", false))
    }

    /// Whether the views of the scenes can have the old layout guides, which need Auto Layout. A xib
    /// has no scenes.
    fn can_have_old_guides(&self) -> bool {
        self.document
            .is_some_and(|document| !self.is_xib() && auto_layout::is_on(document))
    }

    /// Whether the document says that it is for a system before iOS 17. Then its views
    /// have the old layout guides next to a safe area.
    fn is_for_old_guides(&self) -> bool {
        let dependencies = self
            .document
            .and_then(|document| document.child("dependencies"));
        let deployment = dependencies.and_then(|dependencies| dependencies.child("deployment"));
        let version = deployment.and_then(|deployment| deployment.attribute("version"));
        version
            .and_then(|version| version.parse().ok())
            .is_some_and(|version: u32| version < 0x1100)
    }

    /// Where a view is in the nib.
    fn frame_of(&self, element: &Element) -> Frame {
        self.frames.frame_of(element)
    }

    /// The scene a segue leads to.
    fn destination(&self, segue: &Element) -> Result<&'a Scene<'a>, String> {
        let id = segue.attribute("destination").unwrap_or_default();
        self.scenes
            .iter()
            .find(|scene| scene.id == id)
            .ok_or_else(|| format!("a segue leads to {id}, which is not a scene"))
    }
}

/// [`compile_for`] the newest system, with the texts as they are.
pub fn compile(
    document: &Element,
    name: &str,
    module: Option<&str>,
) -> Result<CompiledStoryboard, String> {
    let options = Options {
        module,
        ..Options::default()
    };
    compile_for(document, name, options)
}

/// Whether `ibtool` takes the texts of a document from the language of the user: the
/// document, or what it compiles into, is in `Base.lproj`.
pub fn is_base(source: &Path, target: &Path) -> bool {
    [source, target].iter().any(|path| {
        path.parent()
            .is_some_and(|folder| folder.ends_with("Base.lproj"))
    })
}

/// Refuse a deployment target that names no version.
pub fn check_target(minimum_os: Option<&str>) -> Result<(), String> {
    match minimum_os {
        Some(version) if version.split('.').any(|part| part.parse::<u32>().is_err()) => Err(
            format!("the deployment target '{version}' is not a version"),
        ),
        _ => Ok(()),
    }
}

/// Compile a document: a storyboard has scenes, a xib has its objects at the top.
pub fn compile_for(
    document: &Element,
    name: &str,
    options: Options,
) -> Result<CompiledStoryboard, String> {
    compile_with(document, name, options, &RefCell::default())
}

/// Every reason why [`compile_for`] refuses a document. A part of a view or a scene that is refused
/// can hide more of them.
pub fn refusals(document: &Element, name: &str, options: Options) -> Vec<String> {
    let others = RefCell::default();
    let first = compile_with(document, name, options, &others).err();
    let mut seen = BTreeSet::new();
    let all = first.into_iter().chain(others.into_inner());
    all.filter(|error| seen.insert(error.clone())).collect()
}

fn compile_with(
    document: &Element,
    name: &str,
    options: Options,
    others: &RefCell<Vec<String>>,
) -> Result<CompiledStoryboard, String> {
    check_target(options.minimum_os)?;
    let system = document.attribute("targetRuntime");
    if let Some(system) = system.filter(|system| !system.starts_with("iOS.")) {
        return Err(format!(
            "the document is for {system}, and only documents for iOS are compiled"
        ));
    }
    let is_storyboard = document.child("scenes").is_some();
    // A xib for iOS 17 or later has what is there for any size class.
    let size_classes = match is_storyboard || layout::is_old(options.minimum_os) {
        true => layout::size_classes(document),
        false => SizeClasses::default(),
    };
    let mut document = document.clone();
    text::settle(&mut document);
    auto_layout::settle(&mut document);
    connections::remove_lost(&mut document);
    previewing::settle(&mut document)?;
    holders::settle(&mut document)?;
    variation::settle(&mut document, size_classes);
    background::remove_left_out(&mut document);
    if is_storyboard {
        table::settle(&mut document, false);
        outlet_collections::settle(&mut document);
    }
    table::put_own_views_first(&mut document);
    collection::name_content_views(&mut document)?;
    list_content::settle(&mut document)?;
    picker::place_refresh_controls(&mut document)?;
    controller::add_navigation_bars(&mut document)?;
    layout::place_insets(&mut document, None);
    let context = Context {
        document: None,
        resources: document.child("resources"),
        module: options.module,
        scenes: &[],
        is_base: options.is_base,
        minimum_os: options.minimum_os,
        plug_in: PlugIn::of(&document),
        is_colour_matched: document.flag("colorMatched", false),
        size_classes,
        frames: &layout::Frames::default(),
        others,
    };
    let frames = &layout::Frames::of(&document, context)?;
    let context = Context { frames, ..context };
    let document = &holders::with_sorted_constraints(&document, frames);
    if !is_storyboard {
        let nib = compile_xib(document, context)?;
        return Ok(CompiledStoryboard {
            files: vec![CompiledFile {
                name: format!("{name}.nib"),
                bytes: nib.write(),
            }],
        });
    }
    let compiled = compile_storyboard(document, context)?;
    // The identifier of a scene is a part of the name.
    match compiled.files.iter().find(|file| file.name.contains('/')) {
        Some(file) => Err(format!("a scene can't have the file {}", file.name)),
        None => Ok(compiled),
    }
}

/// Compile a xib into one nib.
///
/// A xib is a view and the placeholders that load it. Its nib holds no layout guide
/// that no constraint uses: the loader takes the first view in the
/// top-level list as the owner's view, which is what `initWithNibName:` expects.
fn compile_xib(document: &Element, context: Context) -> Result<Nib, String> {
    if document.name == "archive" {
        return Err("the document has the format of Xcode 4: save it again with Xcode".to_string());
    }
    let objects = document.child("objects").ok_or("a xib has no <objects>")?;

    // The placeholders name what the loader passes in.
    let placeholders: Vec<(&str, Option<&str>)> = objects
        .children_named("placeholder")
        .map(|placeholder| {
            let identifier = placeholder.attribute("placeholderIdentifier");
            (identifier.unwrap_or_default(), placeholder.attribute("id"))
        })
        .collect();
    if placeholders.is_empty() {
        return Err("a xib declares no placeholders".to_string());
    }

    refuse_uncompiled(objects, context)?;
    let is_object = |child: &&Element| child.name != "placeholder";
    let roots: Vec<&Element> = objects.children.iter().filter(is_object).collect();
    menu::check(objects)?;

    let controllers = roots.iter().filter(|root| controller::is_controller(root));
    let controllers: Vec<Scene> = controllers
        .map(|controller| Scene::of_xib(objects, controller))
        .collect::<Result<_, String>>()?;
    let mut graph = Graph::new(context);
    let mut proxies = proxies(&mut graph, &placeholders).into_iter();
    // The objects can be anywhere between the placeholders.
    let mut top_level = Vec::new();
    let mut scenes = controllers.iter();
    for object in &objects.children {
        if object.name == "placeholder" {
            top_level.extend(proxies.next());
        } else if controller::is_controller(object) {
            let scene = scenes.next().ok_or("a controller has no scene")?;
            top_level.push(add_controller(
                &mut graph,
                scene,
                None,
                &mut Added::default(),
            )?);
            settings(&mut graph, &in_document(object))?;
        } else {
            top_level.extend(beside::add(&mut graph, object)?.1);
            settings(&mut graph, &in_document(object))?;
        }
    }
    let bars = controllers
        .iter()
        .flat_map(|scene| bar_items::order(scene.controller));
    let sources = in_document(objects).into_iter().chain(bars).collect();
    let connections = connections(&mut graph, objects, sources, None)?;
    graph.finish(&top_level, &connections)
}

/// A scene of a storyboard: a view controller, and how the others find it.
#[derive(Debug)]
struct Scene<'a> {
    /// Everything the scene holds, of which the controller is one object.
    element: &'a Element,
    controller: &'a Element,
    /// The views, gesture recognizers and other objects beside the controller.
    beside: Vec<&'a Element>,
    id: &'a str,
    /// The name of its nib, which is also what a segue calls it.
    name: String,
    is_initial: bool,
    /// The identifier its first responder goes by in connections.
    first_responder: Option<&'a str>,
}

impl<'a> Scene<'a> {
    fn new(scene: &'a Element, initial: Option<&str>) -> Result<Scene<'a>, String> {
        let objects = scene.child("objects").ok_or("a scene has no <objects>")?;
        let children = objects.children.iter();
        let mut controllers = children.filter(|child| controller::is_controller(child));
        let controller = controllers.next().ok_or("a scene has no view controller")?;
        let id = id_of(controller)?;
        if let Some(other) = controllers.next() {
            return Err(format!(
                "the scene of {id} has another controller, {}",
                id_of(other)?
            ));
        }
        let name = match controller.attribute("storyboardIdentifier") {
            Some(identifier) => identifier.to_string(),
            None if controller.name == "hostingController" => format!("UIHostingController-{id}"),
            None => format!("{}-{id}", stock_class(controller)),
        };
        let first_responder = objects
            .children_named("placeholder")
            .find(|child| child.attribute("placeholderIdentifier") == Some("IBFirstResponder"))
            .and_then(|child| child.attribute("id"));
        Ok(Scene {
            element: scene,
            controller,
            beside: beside::of(objects).collect(),
            id,
            name,
            is_initial: initial == Some(id),
            first_responder,
        })
    }

    /// A controller at the top of a xib. Its view is in the same nib, and no segue leads to it.
    fn of_xib(objects: &'a Element, controller: &'a Element) -> Result<Scene<'a>, String> {
        let id = id_of(controller)?;
        if controller.name == "collectionViewController" {
            return Err(format!(
                "{id} is a <collectionViewController> in a xib, which has no view with ibtool"
            ));
        }
        if view_of(controller)
            .and_then(picker::refresh_control_of)
            .is_some()
        {
            return Err(format!(
                "{id} has a <refreshControl> in a xib, which ibtool leaves out"
            ));
        }
        Ok(Scene {
            element: objects,
            controller,
            beside: Vec::new(),
            id,
            name: String::new(),
            is_initial: false,
            first_responder: None,
        })
    }

    /// Refuse what `ibtool` leaves out without a message: the first responder in an outlet. The
    /// system finds it only for an action.
    fn refuse_outlets_to_first_responder(&self) -> Result<(), String> {
        let Some(first_responder) = self.first_responder else {
            return Ok(());
        };
        let found = connections_in(self.element).into_iter().find(|(_, it)| {
            it.name != "action" && it.attribute("destination") == Some(first_responder)
        });
        match found {
            Some((source, _)) => Err(format!(
                "a connection of {} goes to the first responder, which `ibtool` leaves out",
                id_of(source)?
            )),
            None => Ok(()),
        }
    }

    /// Whether a program can ask for it, which keeps it in the build.
    fn is_entry_point(&self) -> bool {
        self.is_initial || self.controller.attribute("storyboardIdentifier").is_some()
    }

    fn view(&self) -> Option<&'a Element> {
        view_of(self.controller)
    }

    fn view_nib_name(&self) -> Result<Option<String>, String> {
        self.view()
            .map(|view| Ok(format!("{}-view-{}", self.id, id_of(view)?)))
            .transpose()
    }

    fn is_navigation_controller(&self) -> bool {
        self.controller.name == "navigationController"
    }

    /// Every segue that starts here, first the ones the controller performs itself.
    /// A relationship is not one: its destination is part of this scene's nib.
    fn segues(&self) -> Vec<&'a Element> {
        let beside = self.beside.iter().copied();
        let segues = connections_in(self.controller)
            .into_iter()
            .chain(beside.flat_map(connections_in))
            .filter(|(_, segue)| {
                segue.name == "segue" && segue.attribute("kind") != Some("relationship")
            });
        let (own, triggered): (Vec<_>, Vec<_>) =
            segues.partition(|(source, _)| std::ptr::eq(*source, self.controller));
        own.into_iter()
            .chain(triggered)
            .map(|(_, segue)| segue)
            .collect()
    }

    /// The scenes whose controllers this one's nib holds, each with its relationship: what a
    /// navigation controller starts with, the tabs of a tab bar controller, or the columns of a
    /// split view controller.
    fn held(&self, context: Context<'a>) -> Result<Vec<Held<'a>>, String> {
        let known = controller::relationships(self.controller);
        let mut held: Vec<Held> = Vec::new();
        for segue in declared_connections(self.controller) {
            if segue.attribute("kind") != Some("relationship") {
                continue;
            }
            let name = segue.attribute("relationship").unwrap_or_default();
            if !known.contains(&name) {
                return Err(format!(
                    "a <{}> with the relationship '{name}' is not supported yet",
                    self.controller.name
                ));
            }
            if name != "viewControllers" && held.iter().any(|it| it.relationship == name) {
                return Err(format!("{} has a second {name}", self.id));
            }
            held.push(Held {
                scene: context.destination(segue)?,
                relationship: name,
                maker: segue.attribute("destinationCreationSelector"),
            });
        }
        let holds_another = held.iter().any(|it| it.scene.is_navigation_controller());
        if self.is_navigation_controller() && holds_another {
            return Err("a navigation controller holds another one".to_string());
        }
        if held.iter().any(|it| it.maker.is_some()) && held.iter().any(|it| it.maker.is_none()) {
            return Err(format!(
                "{} has a destinationCreationSelector for only some of its controllers, which \
                 stops ibtool too",
                self.id
            ));
        }
        Ok(held)
    }

    /// Whether the nib of the controller has a connection, and not the one of its view.
    /// `own` is [`Scene::in_controller_nib`].
    fn is_in_controller_nib(
        &self,
        own: &BTreeSet<&str>,
        (source, connection): (&Element, &Element),
    ) -> bool {
        let is_own = |id: Option<&str>| id.is_some_and(|id| own.contains(id));
        let destination = connection.attribute("destination");
        let is_controller = std::ptr::eq(source, self.controller);
        is_own(source.attribute("id"))
            && (["segue", previewing::STORAGE, previewing::REGISTRANT]
                .contains(&connection.name.as_str())
                || is_own(destination)
                || (!is_controller && destination == self.first_responder))
    }

    /// The objects that are in the nib of the controller, by identifier.
    fn in_controller_nib(&self) -> BTreeSet<&'a str> {
        let beside = self.beside.iter().copied();
        let mut own: BTreeSet<&str> = bar_items::in_controller_nib(self.controller)
            .chain(beside.clone().flat_map(ids))
            .collect();
        // A cell that a program asks for has its own nib.
        let views = beside.flat_map(|it| [vec![it], menu::descendants(it)].concat());
        for id in views.flat_map(prototypes).flat_map(ids) {
            own.remove(id);
        }
        own
    }

    /// What has a connection: the controller with everything inside, and what is
    /// beside it.
    fn parts(&self) -> Vec<&'a Element> {
        let controller = std::iter::once(self.controller);
        controller.chain(self.beside.iter().copied()).collect()
    }

    /// Everything beside the controller that can have connections. The objects are first, and
    /// then what each of them holds, the last of them first. In the nib of another controller,
    /// `ibtool` does not have the views the other way round.
    fn beside_sources(&self, is_mirrored: bool) -> Result<Vec<&'a Element>, String> {
        let mut order = self.beside.clone();
        for element in self.beside.iter().rev() {
            refuse_other_sources(element)?;
            order.extend(&walk(element, false, is_mirrored)[1..]);
        }
        Ok(order)
    }

    /// What its popovers point at, in the nib of the controller or in the one of its view.
    fn anchors(
        &self,
        own: &BTreeSet<&str>,
        in_controller: bool,
    ) -> Vec<(&'static str, &'a str, &'a str)> {
        let mut anchors = segue::anchors(self);
        anchors.retain(|(_, _, to)| own.contains(to) == in_controller);
        anchors
    }

    /// What the view's nib refers to and the controller's nib holds, by
    /// identifier: the controller, what its bars show, and the segues that its views
    /// trigger. The loader passes each to the view's nib under a name that says its
    /// position here: the segues of a view come after the ones of the views around it.
    fn upstream(&self) -> Result<Vec<&'a str>, String> {
        let own = self.in_controller_nib();
        let segues = self.segues();
        let is_segue = |id: &str| segues.iter().any(|it| it.attribute("id") == Some(id));
        let previews = Previews::of(self).ids();
        let mut upstream = self.connected()?;
        upstream.retain(|id| own.contains(id) || is_segue(id) || previews.contains(id));
        Ok(upstream)
    }

    /// Everything that the connections of the view's nib and of its cells have at an end, in
    /// the order in which `ibtool` counts what is outside a nib.
    fn connected(&self) -> Result<Vec<&'a str>, String> {
        refuse_other_sources(self.controller)?;
        let mut sources = with_cells(self.controller, true);
        sources.extend(self.beside_sources(true)?);
        sources.extend(bar_items::order(self.controller));
        let anchors = self.anchors(&self.in_controller_nib(), false);
        self.ends_of(
            &self.parts(),
            sources,
            &by_depth(self.controller, false)[1..],
            &anchors,
        )
    }

    /// The same for the nib of one cell of a table or a collection view, which the nib of
    /// `holders` has inside.
    fn connected_to_cell(
        &self,
        cell: &'a Element,
        holders: &[&'a Element],
    ) -> Result<Vec<&'a str>, String> {
        let is_in_cell = self.is_in_cell(cell);
        let sources = with_cells(cell, !is_in_cell);
        self.ends_of(holders, sources, &by_depth(cell, is_in_cell), &[])
    }

    /// Whether an odd number of cells is around what a cell holds, with that cell.
    fn is_in_cell(&self, cell: &Element) -> bool {
        fn find(holder: &Element, cell: &Element, is_in_cell: bool) -> Option<bool> {
            holder.children.iter().find_map(|child| {
                let is_in_cell = is_in_cell != starts_cell(&holder.name, child);
                if std::ptr::eq(child, cell) {
                    return Some(is_in_cell);
                }
                find(child, cell, is_in_cell)
            })
        }
        find(self.element, cell, false).unwrap_or_default()
    }

    /// `holders` are what the nib itself has. Only their classes count for the order.
    fn ends_of(
        &self,
        holders: &[&'a Element],
        sources: Vec<&'a Element>,
        triggering: &[&'a Element],
        anchors: &[(&'static str, &'a str, &'a str)],
    ) -> Result<Vec<&'a str>, String> {
        let own = self.in_controller_nib();
        let points: BTreeSet<&str> = anchors.iter().map(|(_, segue, _)| *segue).collect();
        let mut triggered = Vec::new();
        let connections = triggering.iter().copied().flat_map(declared_connections);
        for segue in connections.filter(|connection| connection.name == "segue") {
            let id = id_of(segue)?;
            if !points.contains(id) {
                triggered.push(id);
            }
        }
        let is_of_cell = !sources
            .first()
            .is_some_and(|root| controller::is_controller(root));
        let mut views = sources.clone();
        views.retain(|view| !own.contains(id_of(view).unwrap_or_default()));
        let previews = previewing::numbered(self.element, &views, is_of_cell)?;
        let declared = declared_by(sources);
        let mut wires = Wires::of(declared.filter(|it| !self.is_in_controller_nib(&own, *it)))?;
        wires.outlets.extend(previews);
        wires.outlets.extend(anchors);
        let segues = self.segues();
        let is_segue = |id: &str| segues.iter().any(|it| it.attribute("id") == Some(id));
        let mut ends = Vec::new();
        for id in wires.sorted_from(self.id, holders).ends() {
            if (points.contains(id) || !is_segue(id)) && !ends.contains(&id) {
                ends.push(id);
            }
        }
        // The segues that views trigger are after everything else.
        ends.extend(triggered);
        Ok(ends)
    }
}

/// A scene whose controller is in the nib of another one.
struct Held<'a> {
    scene: &'a Scene<'a>,
    relationship: &'a str,
    /// The method of the program that makes the controller.
    maker: Option<&'a str>,
}

/// The view a controller loads. One with `nil` has no nib for its view.
fn view_of(controller: &Element) -> Option<&Element> {
    controller
        .children
        .iter()
        .find(|child| child.is_for("view") && child.name != "nil")
}

/// The identifiers of an element and of everything inside it.
fn ids(root: &Element) -> impl Iterator<Item = &str> {
    let all = std::iter::once(root).chain(menu::descendants(root));
    all.filter_map(|element| element.attribute("id"))
}

fn upstream_name(position: usize) -> String {
    format!("UpstreamPlaceholder-{}", position + 1)
}

fn scenes_of(document: &Element) -> Result<Vec<Scene<'_>>, String> {
    let initial = document.attribute("initialViewController");
    document
        .children_named("scenes")
        .flat_map(|scenes| scenes.children_named("scene"))
        .map(|scene| Scene::new(scene, initial))
        .collect()
}

/// Compile a storyboard document.
fn compile_storyboard(document: &Element, context: Context) -> Result<CompiledStoryboard, String> {
    if document.name != "document" {
        return Err(format!("expected a <document>, found <{}>", document.name));
    }

    let initial = document.attribute("initialViewController");
    let scenes = scenes_of(document)?;
    if initial.is_some() && !scenes.is_empty() && !scenes.iter().any(|scene| scene.is_initial) {
        return Err("the entry point names no scene".to_string());
    }
    let context = Context {
        document: Some(document),
        scenes: &scenes,
        ..context
    };
    let Reachable { listed, loaded } = reachable(context)?;

    let mut files = Vec::new();
    context.try_each(&scenes, |scene| {
        if loaded.contains(scene.id) {
            refuse_uncompiled(scene.element, context)?;
            scene.refuse_outlets_to_first_responder()?;
            menu::check(scene.element)?;
        }
        if listed.contains(scene.id) {
            files.push(CompiledFile {
                name: format!("{}.nib", scene.name),
                bytes: controller_nib(scene, context)?.write(),
            });
        }
        if let (true, Some(view), Some(name)) = (
            loaded.contains(scene.id),
            scene.view(),
            scene.view_nib_name()?,
        ) {
            files.push(CompiledFile {
                name: format!("{name}.nib"),
                bytes: view_nib(scene, view, context)?.write(),
            });
        }
        Ok(())
    })?;

    let listed: Vec<&Scene> = scenes
        .iter()
        .filter(|scene| listed.contains(scene.id))
        .collect();
    let others = scenes.iter().filter(|scene| loaded.contains(scene.id));
    let others = others.filter(|scene| scene.controller.name == controller::PLACEHOLDER);
    let others: Vec<&Scene> = others.collect();
    files.push(CompiledFile {
        name: "Info.plist".to_string(),
        bytes: catalogue_plist(&listed, &others).into_bytes(),
    });
    Ok(CompiledStoryboard { files })
}

/// The oldest system that the nibs are for. For an older one, `ibtool` writes more: other
/// nibs beside the first, and what a button without a configuration needs.
const OLDEST_SYSTEM: u32 = 15;

/// A warning if the app also runs on a system that is older than the nibs are for.
pub fn target_warning(minimum_os: Option<&str>) -> Option<String> {
    let version = layout::major_version(minimum_os)?;
    (version < OLDEST_SYSTEM).then(|| {
        format!(
            "the deployment target is {}, but storyboards and xibs are compiled for iOS \
             {OLDEST_SYSTEM} and later: on an older system, a screen can look wrong or fail to load",
            minimum_os.unwrap_or_default()
        )
    })
}

/// What a document says that its compiled form does not hold, one line for each object.
/// The screen still works without it. A scene that nothing leads to says nothing.
pub fn warnings(document: &Element, is_base: bool) -> Vec<String> {
    let mut document = without_unused_scenes(document);
    let mut warnings = Vec::new();
    auto_layout::left_out(&document, &mut warnings);
    auto_layout::settle(&mut document);
    text::settle(&mut document);
    if document.child("scenes").is_some() {
        table::settle(&mut document, false);
    }
    let document = &document;
    if is_base {
        text::lost_in_base(document, &mut warnings);
    }
    let source = text::Source {
        plug_in: PlugIn::of(document),
        is_xib: document.child("scenes").is_none(),
    };
    text::left_out(document, source, &mut warnings);
    menu::left_out(document, &mut warnings);
    bar_items::left_out(document, &mut warnings);
    gesture::left_out(document, &mut warnings);
    effect::left_out(document, &mut warnings);
    framework::left_out(document, &mut warnings);
    picker::left_out(document, &mut warnings);
    list_content::left_out(document, &mut warnings);
    segue::left_out(document, &mut warnings);
    connections::warn_of_lost(document, &mut warnings);
    warn_of_missing(document, &mut warnings);
    view_guides::left_out(document, &mut warnings);
    collection::warn_of_left_out(document, &mut warnings);
    table::warn_of_left_out(document, &mut warnings);
    background::left_out(document, &mut warnings);
    for constraint in menu::descendants(document) {
        let is_used = constraint.name == "constraint" && !constraint.flag("placeholder", false);
        let mut variations = constraint.children_named("variation").filter(|_| is_used);
        if variations.any(|variation| variation.attribute("constant").is_none()) {
            warnings.push(format!(
                "a size class of the constraint {} has no constant, so it changes nothing",
                constraint.attribute("id").unwrap_or_default()
            ));
        }
        let multiplier = constraint.attribute("multiplier").filter(|_| is_used);
        if let Some(text) = multiplier.filter(|text| ratio(text).is_none()) {
            warnings.push(format!(
                "the constraint {} multiplies by '{text}', which counts as 1",
                constraint.attribute("id").unwrap_or_default()
            ));
        }
    }
    warnings
}

/// What to say about a document that [`compile_for`] has just compiled: the [`warnings`], and the
/// settings that it did not look at, which the app does not get.
pub fn warnings_after_compiling(document: &Element, is_base: bool) -> Vec<String> {
    // The warnings look at settings too, and do not give them to the app.
    let unused = unused_settings(document);
    let mut warnings = warnings(document, is_base);
    warnings.extend(unused);
    warnings
}

fn unused_settings(document: &Element) -> Vec<String> {
    let mut document = without_unused_scenes(document);
    auto_layout::settle(&mut document);
    unused::settings(&document)
}

/// The document as far as it compiles.
fn without_unused_scenes(document: &Element) -> Element {
    let mut used = document.clone();
    let Ok(scenes) = scenes_of(document) else {
        return used;
    };
    let context = Context {
        document: None,
        resources: None,
        module: None,
        scenes: &scenes,
        is_base: false,
        minimum_os: None,
        plug_in: PlugIn::default(),
        is_colour_matched: true,
        size_classes: SizeClasses::default(),
        frames: &layout::Frames::default(),
        others: &RefCell::default(),
    };
    let Ok(Reachable { loaded, .. }) = reachable(context) else {
        return used;
    };
    let is_unused = |element: &Element| {
        scenes
            .iter()
            .any(|scene| scene.element == element && !loaded.contains(scene.id))
    };
    for scenes in used.children.iter_mut().filter(|it| it.name == "scenes") {
        scenes.children.retain(|scene| !is_unused(scene));
    }
    used
}

/// The scenes something leads to, by identifier. `ibtool` leaves the others out.
struct Reachable<'a> {
    /// The ones a program or a segue asks for, which have a nib of their own.
    listed: BTreeSet<&'a str>,
    /// Those, and the ones another scene's nib holds.
    loaded: BTreeSet<&'a str>,
}

fn reachable(context: Context<'_>) -> Result<Reachable<'_>, String> {
    let entry_points = context.scenes.iter().filter(|scene| scene.is_entry_point());
    let mut listed: BTreeSet<&str> = entry_points.map(|scene| scene.id).collect();
    let mut loaded = BTreeSet::new();
    let mut pending: Vec<&Scene> = context
        .scenes
        .iter()
        .filter(|scene| scene.is_entry_point())
        .collect();
    while let Some(scene) = pending.pop() {
        if !loaded.insert(scene.id) {
            continue;
        }
        pending.extend(scene.held(context)?.iter().map(|held| held.scene));
        for segue in scene.segues() {
            if segue.attribute("kind") != Some("unwind") {
                let destination = context.destination(segue)?;
                listed.insert(destination.id);
                pending.push(destination);
            }
        }
    }
    Ok(Reachable { listed, loaded })
}

/// Refuse a scene that uses something this does not compile.
///
/// A refresh control left out gives a screen that does not respond, so the build stops
/// instead.
fn refuse_uncompiled(element: &Element, context: Context) -> Result<(), String> {
    let refused = match element.name.as_str() {
        "frame" => Some(element),
        _ if variation::refused(element).is_some() => variation::refused(element),
        // `menu::object` checks what is inside.
        "menu" if element.is_for("menu") => return Ok(()),
        "menu" => Some(element),
        "gestureRecognizers" => element.children.first(),
        "objects" => element.children.iter().find(|object| {
            !beside::is_compiled(object)
                && !controller::COMPILED.contains(&object.name.as_str())
                && !["placeholder", "exit", controller::PLACEHOLDER].contains(&object.name.as_str())
        }),
        name if !menu::HOLDERS.contains(&name) && element.child("menu").is_some() => {
            element.child("menu")
        }
        name => element.children_named("attributedString").find(|text| {
            !matches!(
                (name, text.attribute("key")),
                // Comments on an object.
                (_, Some("userComments"))
                    | ("label" | "textField" | "textView", Some("attributedText"))
                    | ("state" | "refreshControl", Some("attributedTitle"))
                    | (
                        "buttonConfiguration",
                        Some("attributedTitle" | "attributedSubtitle")
                    )
            )
        }),
    };
    match refused {
        Some(refused) => Err(format!("<{}> is not supported yet", refused.name)),
        None => context.try_each(&element.children, |it| refuse_uncompiled(it, context)),
    }
}

/// The parts of a view that are compiled for all of them, or that `ibtool` leaves out.
const VIEW_PARTS: [&str; 15] = [
    "rect",
    "autoresizingMask",
    "color",
    "connections",
    "constraints",
    "accessibility",
    "directionalEdgeInsets",
    "edgeInsets",
    "gestureRecognizers",
    "inset",
    "size",
    "point",
    "viewLayoutGuide",
    "userDefinedRuntimeAttributes",
    "variation",
];

/// Whether only the canvas of Interface Builder uses a part of an element: a simulated bar,
/// the size to draw a view at, or the place of the view. Or whether it says nothing, like the
/// `<animations/>` of Xcode 6.
fn is_for_canvas(part: &Element) -> bool {
    let key = part.attribute("key").unwrap_or_default();
    part.name.starts_with("simulated")
        || key.starts_with("simulated")
        || key == "canvasLocation"
        || (part.name == "animations" && part.children.is_empty())
}

/// Refuse what an element has that is not of these kinds and not under these keys.
/// [`refuse_uncompiled`] has checked the attributed strings.
fn refuse_others(element: &Element, known: &[&str], keys: &[&str]) -> Result<(), String> {
    let refused = element.children.iter().find(|child| {
        let key = child.attribute("key").unwrap_or_default();
        child.name != "attributedString"
            && !known.contains(&child.name.as_str())
            && !keys.contains(&key)
            && !is_for_canvas(child)
    });
    match refused {
        Some(refused) => {
            let key = refused.attribute("key").map(|key| format!(" for {key}"));
            Err(format!(
                "a <{}>{} of a <{}> is not supported yet",
                refused.name,
                key.unwrap_or_default(),
                element.name
            ))
        }
        None => Ok(()),
    }
}

/// The `Info.plist` that names the storyboard's entry point, and the nib of every
/// scene a program or a segue can ask for. `others` stand for scenes of other storyboards.
fn catalogue_plist(scenes: &[&Scene], others: &[&Scene]) -> String {
    let reference = |scene: &&Scene| {
        let entries: String = [
            ("UIReferencedBundleIdentifier", "bundleIdentifier"),
            ("UIReferencedControllerIdentifier", "referencedIdentifier"),
            ("UIReferencedStoryboardName", "storyboardName"),
        ]
        .into_iter()
        .filter_map(|(key, name)| Some((key, scene.controller.attribute(name)?)))
        .map(|(key, value)| {
            let value = escape(value);
            format!("\t\t\t<key>{key}</key>\n\t\t\t<string>{value}</string>\n")
        })
        .collect();
        let name = escape(&scene.name);
        format!("\t\t<key>{name}</key>\n\t\t<dict>\n{entries}\t\t</dict>\n")
    };
    let references: String = others.iter().map(reference).collect();
    let references = match others {
        [] => String::new(),
        _ => format!(
            "\t<key>UIViewControllerIdentifiersToExternalStoryboardReferences</key>\n\
             \t<dict>\n{references}\t</dict>\n"
        ),
    };
    let entry_point = scenes
        .iter()
        .find(|scene| scene.is_initial)
        .map(|scene| {
            format!(
                "\t<key>UIStoryboardDesignatedEntryPointIdentifier</key>\n\
                 \t<string>{}</string>\n",
                escape(&scene.name)
            )
        })
        .unwrap_or_default();
    let names: String = scenes
        .iter()
        .map(|scene| {
            let name = escape(&scene.name);
            format!("\t\t<key>{name}</key>\n\t\t<string>{name}</string>\n")
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n{entry_point}\
         \t<key>UIStoryboardVersion</key>\n\t<integer>1</integer>\n{references}\
         \t<key>UIViewControllerIdentifiersToNibNames</key>\n\t<dict>\n{names}\
         \t</dict>\n</dict>\n</plist>\n"
    )
}

#[cfg(test)]
mod tests;

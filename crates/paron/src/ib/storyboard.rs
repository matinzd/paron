//! Compiling a `.storyboard` into a `.storyboardc`.
//!
//! A storyboard is XML; a compiled one is an `Info.plist` naming its entry point
//! and one nib per scene. A xib is XML too, and compiles to one nib. `paron::ib::nib`
//! writes the nibs — this builds the object graphs they hold, mirroring what
//! `ibtool` produces for the same file (see `docs/STORYBOARDS.md` for the
//! encoding each attribute uses).
//!
//! The subset is what a simple screen needs: a view controller with a view, and
//! views inside it — labels, buttons and other controls, text fields, image views,
//! stack views, scroll views, tables, collection views — laid out with frames or Auto Layout constraints,
//! the outlets and actions that connect them, and the segues between scenes, inside a
//! navigation, tab bar or split view controller or not.
//! Anything else is refused rather than compiled wrong.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use crate::formats::xml::{Element, escape};
use crate::formats::xmlplist::decode_base64;
use crate::ib::colour::{self, Colour, Components, Place};
use crate::ib::nib::{Attribute, ClassEntry, Nib, Object, Value};
use controller::stock_class;
use guides::Built;
use text::attributed_text;
use view_guides::{Kind, safe_area};

mod background;
mod bar_items;
mod beside;
mod collection;
mod connections;
mod controller;
mod controls;
mod effect;
mod framework;
mod gesture;
mod guides;
mod holders;
mod input;
mod layout;
mod list_content;
mod menu;
mod outlet_collections;
mod picker;
mod previewing;
mod scroll;
mod segue;
mod stack;
mod tab_bar;
mod table;
mod text;
mod unused;
mod variation;
mod view_guides;

use previewing::Previews;
use variation::SizeClasses;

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
            .is_some_and(|document| document.attribute("useSafeAreas") == Some("YES"))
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
        is_colour_matched: document.attribute("colorMatched") == Some("YES"),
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
    text::settle(&mut document);
    if document.child("scenes").is_some() {
        table::settle(&mut document, false);
    }
    let mut warnings = Vec::new();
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
        let is_used =
            constraint.name == "constraint" && constraint.attribute("placeholder") != Some("YES");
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
    unused::settings(&without_unused_scenes(document))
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

// ---- Building object graphs ----

/// An object being built: its class and its attributes, by name.
struct Node {
    class: String,
    attributes: Attributes,
    /// Whether a value that is equal is this object. One that UIKit works out is not.
    is_shared: bool,
}

/// What an image is and how it is drawn.
#[derive(PartialEq)]
struct Look {
    attributes: Attributes,
    /// The scale and the colours of a symbol.
    scale: Option<Value>,
    colours: Vec<usize>,
}

/// Collects the objects of one nib.
///
/// A [`Value::Integer`] refers to an object by the order it was reserved in.
/// [`Graph::nib`] renumbers them, so the order things are built in is free.
struct Graph<'a> {
    context: Context<'a>,
    objects: Vec<Node>,
    /// The object each storyboard identifier became, for connections and
    /// constraints to resolve.
    ids: BTreeMap<String, usize>,
    /// What each object holds that the nib lists as objects of their own.
    contents: BTreeMap<usize, Vec<usize>>,
    /// The views and constraints that are not there where the lists of the size classes are not
    /// read.
    absent: BTreeSet<usize>,
    /// The margins of the views that have some of their own.
    margins: BTreeMap<usize, Margins>,
    /// The properties the document sets by name once the objects exist, each with its
    /// object.
    runtime_attributes: Vec<(usize, usize)>,
    /// The accessibility settings of each object that has them.
    accessibility: Vec<usize>,
    /// The font of every attributed text that gives none.
    plain_font: Option<usize>,
    /// The shadow that every text field gives its text.
    field_shadow: Option<usize>,
    /// The paragraph styles of attributed texts, each with what else its text looks like.
    paragraphs: Vec<(Vec<(&'static str, usize)>, usize)>,
    /// The images, each with what makes it equal to another one.
    images: Vec<(Look, usize)>,
    /// The short texts of the text views, which are one object for each text.
    short_texts: BTreeMap<String, usize>,
    /// What changes with the size class, by the view or the constraint.
    changes: BTreeMap<usize, Vec<variation::Change>>,
    /// What each view holds, which decides the order of the changes.
    held: BTreeMap<usize, variation::Held>,
    /// What the nib lists for some objects: an empty guide for each guide of a view, and the cell for
    /// an old content view.
    listed_instead: BTreeMap<usize, usize>,
    /// The empty list that the tab bars of controllers without tabs share.
    no_tabs: Option<usize>,
    /// Whether the nib is the one of controllers, so that its bars are theirs.
    is_of_controllers: bool,
    /// For the nib of each cell: its reuse identifier, the dictionary of what it refers to
    /// outside itself, and the identifiers. Some of those objects come after the table.
    passed_to_cells: Vec<(String, usize, Vec<String>)>,
}

impl<'a> Graph<'a> {
    /// A graph holding the root, which is always object zero.
    fn new(context: Context<'a>) -> Graph<'a> {
        let mut graph = Graph {
            context,
            objects: Vec::new(),
            ids: BTreeMap::new(),
            contents: BTreeMap::new(),
            absent: BTreeSet::new(),
            margins: BTreeMap::new(),
            runtime_attributes: Vec::new(),
            accessibility: Vec::new(),
            plain_font: None,
            field_shadow: None,
            paragraphs: Vec::new(),
            images: Vec::new(),
            short_texts: BTreeMap::new(),
            changes: BTreeMap::new(),
            held: BTreeMap::new(),
            listed_instead: BTreeMap::new(),
            no_tabs: None,
            is_of_controllers: false,
            passed_to_cells: Vec::new(),
        };
        graph.reserve("NSObject");
        graph
    }

    /// Reserve an object, returning its index. Attributes are added afterwards,
    /// because they may refer to objects that come later.
    fn reserve(&mut self, class: &str) -> usize {
        self.add(class, Vec::new())
    }

    /// Fill in an object's attributes.
    fn fill(&mut self, object: usize, attributes: Attributes) {
        self.objects[object].attributes = attributes;
    }

    /// Add an object whose attributes are already known.
    ///
    /// Strings, fonts, colours and images are values: two that are equal are one object,
    /// which every place that uses it refers to. So is an array with nothing in it.
    fn add(&mut self, class: &str, attributes: Attributes) -> usize {
        const SHARED: [&str; 11] = [
            "UIImageNibPlaceholder",
            "NSString",
            "NSLocalizableString",
            "NSNumber",
            "NSDate",
            "NSLocale",
            "NSDictionary",
            // The attributes of a bold font.
            "NSMutableDictionary",
            "UIColor",
            "UIFont",
            "UIFontDescriptor",
        ];
        if SHARED.contains(&class) || (class == "NSArray" && attributes.len() == 1) {
            let equal = |node: &Node| {
                node.is_shared && node.class == class && node.attributes == attributes
            };
            if let Some(index) = self.objects.iter().position(equal) {
                return index;
            }
        }
        self.push(class, attributes, true)
    }

    fn push(&mut self, class: &str, attributes: Attributes, is_shared: bool) -> usize {
        self.objects.push(Node {
            class: class.to_string(),
            attributes,
            is_shared,
        });
        self.objects.len() - 1
    }

    fn string(&mut self, text: &str) -> usize {
        self.add(
            "NSString",
            vec![("NS.bytes", Value::Bytes(text.as_bytes().to_vec()))],
        )
    }

    /// A text that the user reads: the `property` of the element that `owner` is.
    ///
    /// In a document in `Base.lproj`, it also says which entry of the `.strings` file has
    /// its translation, and the text for a language without one. `ibtool` never lets an
    /// empty text be translated.
    fn text(&mut self, owner: &Element, property: &str, text: &str) -> Result<usize, String> {
        if !self.context.is_base || text.is_empty() {
            return Ok(self.string(text));
        }
        let key = self.string(&format!("{}.{property}", id_of(owner)?));
        let base = self.string(text);
        Ok(self.add(
            "NSLocalizableString",
            vec![
                ("NS.bytes", Value::Bytes(text.as_bytes().to_vec())),
                ("NSKey", at(key)),
                ("NSDev", at(base)),
            ],
        ))
    }

    /// A collection, as the nib expresses one: its entries one after another. A
    /// dictionary is the same, with each key before its value.
    fn collection(&mut self, class: &str, entries: &[usize]) -> usize {
        self.add(class, inlined(entries))
    }

    /// What a nib refers to outside itself, as a dictionary has it: each name, and the
    /// object. As text, `UpstreamPlaceholder-10` comes before `UpstreamPlaceholder-2`.
    fn upstream(&mut self, ids: &[impl AsRef<str>]) -> Result<Vec<usize>, String> {
        let names = (0..ids.len()).map(upstream_name);
        let mut named: Vec<(String, &str)> = names.zip(ids.iter().map(AsRef::as_ref)).collect();
        named.sort();
        let mut entries = Vec::new();
        for (name, id) in named {
            entries.push(self.string(&name));
            let object = self.ids.get(id);
            let object =
                object.ok_or_else(|| format!("a connection to {id}, and this cannot find {id}"))?;
            if self.objects[*object].class == "_UILayoutGuide" {
                return Err(format!(
                    "a connection to the layout guide {id} of a controller"
                ));
            }
            entries.push(*object);
        }
        Ok(entries)
    }

    /// How far a margin of a view is from the edge, or the center, with this
    /// `NSLayoutAttribute`.
    fn margin(&self, view: usize, edge: u8) -> f64 {
        let margins = self.margins.get(&view).unwrap_or(&Margins::STANDARD);
        match edge {
            3 => margins.top,
            4 => margins.bottom,
            1 | 5 => margins.left,
            // `ibtool` rounds these to whole points.
            9 => ((margins.left - margins.right) / 2.0).round(),
            10 => ((margins.top - margins.bottom) / 2.0).round(),
            _ => margins.right,
        }
    }

    /// Have the loader set a property of an object by its name.
    fn runtime_attribute(&mut self, object: usize, path: &str, value: Value) {
        let path = self.string(path);
        let pair = self.add(
            "UINibKeyValuePair",
            vec![
                ("UIObject", at(object)),
                ("UIValue", value),
                ("UIKeyPath", at(path)),
            ],
        );
        self.runtime_attributes.push((object, pair));
    }

    /// The objects the nib lists: the ones at the top, what each of those holds, and
    /// so on down.
    fn listed(&self, top_level: &[usize]) -> Vec<usize> {
        self.by_level(top_level, |_| {})
    }

    /// The same objects as `ibtool` numbers them: at each level, the ones that are not there come
    /// after the others. For a view in a view that is not there, `ibtool` can have another number.
    fn numbered(&self, top_level: &[usize]) -> Vec<usize> {
        self.by_level(top_level, |level| {
            level.sort_by_key(|object| self.absent.contains(object));
        })
    }

    fn by_level(&self, top_level: &[usize], arrange: impl Fn(&mut Vec<usize>)) -> Vec<usize> {
        let mut objects = Vec::new();
        let mut seen: BTreeSet<usize> = top_level.iter().copied().collect();
        let mut level = top_level.to_vec();
        while !level.is_empty() {
            let contents = level.iter().filter_map(|object| self.contents.get(object));
            let contents = contents.flatten().copied();
            let mut next = contents.filter(|object| seen.insert(*object)).collect();
            arrange(&mut next);
            objects.append(&mut level);
            level = next;
        }
        objects
    }

    /// Fill in the root with the lists it points at, and build the nib.
    fn finish(mut self, top_level: &[usize], connections: &[usize]) -> Result<Nib, String> {
        for (cell, dictionary, ids) in std::mem::take(&mut self.passed_to_cells) {
            let objects = self.upstream(&ids);
            let objects = objects.map_err(|error| format!("the cell '{cell}' has {error}"))?;
            self.fill(dictionary, inlined(&objects));
        }
        let objects = self.listed(top_level);
        let accessibility = std::mem::take(&mut self.accessibility);
        let accessibility = self.collection("NSArray", &accessibility);
        // `ibtool` counts the objects from one, and sorts the numbers as text: 10 comes
        // before 2.
        let numbered = self.numbered(top_level);
        let number = |object: &usize| {
            let position = numbered.iter().position(|other| other == object);
            position.map(|position| (position + 1).to_string())
        };
        let mut runtime_attributes = std::mem::take(&mut self.runtime_attributes);
        runtime_attributes.sort_by_key(|(object, _)| number(object));
        let runtime_attributes: Vec<usize> =
            runtime_attributes.iter().map(|(_, pair)| *pair).collect();
        let runtime_attributes = self.collection("NSArray", &runtime_attributes);

        let roots = top_level;
        let top_level = self.collection("NSArray", top_level);
        let objects = self.collection("NSArray", &objects);
        let connections = self.collection("NSArray", connections);
        let empty = self.collection("NSArray", &[]);
        let lists = [
            ("UINibTopLevelObjectsKey", at(top_level)),
            ("UINibObjectsKey", at(objects)),
        ];
        self.fill(0, lists.to_vec());
        let changes = variation::lists(&mut self, roots);
        let changes = self.collection("NSArray", &changes);
        self.fill(
            0,
            vec![
                ("UINibTopLevelObjectsKey", at(top_level)),
                ("UINibObjectsKey", at(objects)),
                ("UINibConnectionsKey", at(connections)),
                ("UINibVisibleWindowsKey", at(empty)),
                ("UINibAccessibilityConfigurationsKey", at(accessibility)),
                ("UINibTraitStorageListsKey", at(changes)),
                ("UINibKeyValuePairsKey", at(runtime_attributes)),
                ("IBUINibLNEVersionKey", Value::Small(1)),
            ],
        );
        Ok(self.nib())
    }

    /// The objects in the order `ibtool` numbers them: each one where it is first
    /// referred to, following every attribute to its end before the next. An item only
    /// points back at its navigation bar, which is numbered where its controller has it.
    fn order(&self) -> Vec<usize> {
        let mut seen = vec![false; self.objects.len()];
        let mut order = Vec::with_capacity(self.objects.len());
        let mut pending = vec![0];
        while let Some(object) = pending.pop() {
            let object = self.first_equal(object, &order);
            if std::mem::replace(&mut seen[object], true) {
                continue;
            }
            order.push(object);
            let node = &self.objects[object];
            let mut keys = node.attributes.iter().map(|(key, _)| *key);
            let is_item = keys.any(|key| key == "UILargeTitleDisplayMode");
            pending.extend(
                node.attributes
                    .iter()
                    .rev()
                    .filter_map(|(key, value)| match value {
                        Value::Integer(_) if is_item && *key == "UINavigationBar" => None,
                        Value::Integer(index) => Some(*index as usize),
                        _ => None,
                    }),
            );
        }
        order
    }

    /// The object that stands for this one. 2 and 2.0 are equal, and so are dictionaries
    /// that hold equal things: the nib has only the one it comes to first.
    fn first_equal(&self, object: usize, order: &[usize]) -> usize {
        let node = &self.objects[object];
        if !node.is_shared || !["NSNumber", "NSDictionary"].contains(&node.class.as_str()) {
            return object;
        }
        let equal = order
            .iter()
            .find(|other| self.objects[**other].is_shared && self.are_equal(object, **other));
        equal.copied().unwrap_or(object)
    }

    /// Whether two objects say the same, with everything they refer to.
    fn are_equal(&self, one: usize, other: usize) -> bool {
        if one == other {
            return true;
        }
        let (one, other) = (&self.objects[one], &self.objects[other]);
        if one.class != other.class || one.attributes.len() != other.attributes.len() {
            return false;
        }
        let mut pairs = one.attributes.iter().zip(&other.attributes);
        if one.class == "NSNumber" {
            return pairs.all(|((_, one), (_, other))| as_double(one) == as_double(other));
        }
        pairs.all(|((key, one), (other_key, other))| {
            key == other_key
                && match (one, other) {
                    (Value::Integer(one), Value::Integer(other)) => {
                        self.are_equal(*one as usize, *other as usize)
                    }
                    _ => one == other,
                }
        })
    }

    /// Number the objects and lay their values out in that order.
    fn nib(self) -> Nib {
        let order = self.order();
        let mut numbers = vec![0; self.objects.len()];
        for (number, object) in order.iter().enumerate() {
            numbers[*object] = number;
        }
        for object in 0..self.objects.len() {
            numbers[object] = numbers[self.first_equal(object, &order)];
        }

        let mut keys: Vec<String> = Vec::new();
        let mut classes: Vec<String> = Vec::new();
        let mut values = Vec::new();
        let mut objects = Vec::with_capacity(order.len());
        for node in order.iter().map(|object| &self.objects[*object]) {
            objects.push(Object {
                class: intern(&mut classes, &node.class),
                first_value: values.len() as u32,
                value_count: node.attributes.len() as u32,
            });
            for (index, (key, value)) in node.attributes.iter().enumerate() {
                let key = match *key {
                    "NS.object" => intern(&mut keys, &format!("{key}.{index}")),
                    key => intern(&mut keys, key),
                };
                values.push(Attribute {
                    key,
                    value: match value {
                        Value::Integer(index) => at(numbers[*index as usize]),
                        other => other.clone(),
                    },
                });
            }
        }

        // A colour, a font and a cell's content name the class to use where theirs is
        // missing.
        let mut fallbacks: BTreeMap<&str, [u8; 4]> = BTreeMap::new();
        for (class, fallback) in [
            ("UIColor", "NSColor"),
            ("UIFont", "NSFont"),
            ("UITableViewCellContentView", "UIView"),
        ] {
            if classes.iter().any(|name| name == class) {
                fallbacks.insert(class, intern(&mut classes, fallback).to_le_bytes());
            }
        }
        let entries = classes
            .into_iter()
            .map(|name| ClassEntry {
                extra: fallbacks.get(name.as_str()).copied(),
                name,
            })
            .collect();

        Nib {
            objects,
            keys,
            values,
            classes: entries,
            header_constant: 10,
            trailer: b"LNE\0".to_vec(),
        }
    }
}

fn inlined(entries: &[usize]) -> Attributes {
    let entries = entries
        .iter()
        .map(|entry| ("UINibEncoderEmptyKey", at(*entry)));
    std::iter::once(("NSInlinedValue", Value::Empty))
        .chain(entries)
        .collect()
}

/// The index of a name in a table, adding it when it is new.
fn intern(table: &mut Vec<String>, name: &str) -> u32 {
    let index = table.iter().position(|entry| entry == name);
    index.unwrap_or_else(|| {
        table.push(name.to_string());
        table.len() - 1
    }) as u32
}

/// A rectangle as the nib holds it: a `07` marker and four doubles.
fn rect(x: f64, y: f64, width: f64, height: f64) -> Value {
    let mut bytes = vec![0x07];
    for value in [x, y, width, height] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Value::Bytes(bytes)
}

/// A point, the same way.
fn point(x: f64, y: f64) -> Value {
    let mut bytes = vec![0x07];
    for value in [x, y] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Value::Bytes(bytes)
}

/// A number, in the narrowest form that holds it, as `ibtool` writes one.
fn number(value: i64) -> Value {
    match value {
        0..=0x7f => Value::Small(value as u8),
        0x80..=0x7fff => Value::Short(value as i16),
        0x8000..=0x7fff_ffff => Value::Long(value as i32),
        _ => Value::Eight(value.to_le_bytes()),
    }
}

/// What a number object holds, however it is written.
fn as_double(value: &Value) -> Option<f64> {
    match value {
        Value::Small(value) => Some((*value).into()),
        Value::Short(value) => Some((*value).into()),
        Value::Long(value) => Some((*value).into()),
        Value::Eight(bytes) => i32::try_from(i64::from_le_bytes(*bytes))
            .ok()
            .map(Into::into),
        Value::Double(value) => Some(*value),
        _ => None,
    }
}

/// A referenced object, which most attributes express as an integer index.
fn at(index: usize) -> Value {
    Value::Integer(index as i32)
}

/// Where a view is and how large: x, y, width and height.
type Frame = (f64, f64, f64, f64);

/// The frame an element carries, with IB's defaults when it has none.
fn frame_of(element: &Element) -> Frame {
    let rect = keyed(element, "rect", "frame");
    let read = |key: &str| -> f64 {
        rect.and_then(|rect| rect.attribute(key))
            .and_then(|value| value.parse().ok())
            .unwrap_or(0.0)
    };
    (read("x"), read("y"), read("width"), read("height"))
}

/// The objects the loader passes in, each a proxy naming what it stands for.
fn proxies(graph: &mut Graph, placeholders: &[(&str, Option<&str>)]) -> Vec<usize> {
    let mut proxies = Vec::new();
    for (name, id) in placeholders {
        let string = graph.string(name);
        let proxy = graph.add(
            "UIProxyObject",
            vec![("UIProxiedObjectIdentifier", at(string))],
        );
        if let Some(id) = id {
            graph.ids.insert(id.to_string(), proxy);
        }
        proxies.push(proxy);
    }
    proxies
}

/// A connection that sets a property of one object to another.
fn outlet(graph: &mut Graph, property: &str, source: usize, destination: usize) -> usize {
    let name = graph.string(property);
    graph.add(
        "UIRuntimeOutletConnection",
        vec![
            ("UILabel", at(name)),
            ("UISource", at(source)),
            ("UIDestination", at(destination)),
        ],
    )
}

/// The connections that start at an element.
fn declared_connections(element: &Element) -> impl Iterator<Item = &Element> {
    element
        .children_named("connections")
        .flat_map(|connections| &connections.children)
}

/// Every connection an element and what it holds declare, each with the element
/// that declares it. The bars of a table and a background view come first, and what is in the
/// bars after the view.
fn connections_in(element: &Element) -> Vec<(&Element, &Element)> {
    let mut found: Vec<(&Element, &Element)> = declared_connections(element)
        .map(|connection| (element, connection))
        .collect();
    // A command of a menu has its action itself.
    let children = element.children.iter();
    let mut children: Vec<&Element> = children.filter(|child| child.name != "menu").collect();
    children.sort_by_key(|child| bar_items::segue_rank(child));
    for child in children {
        found.extend(connections_in(child));
    }
    found
}

/// The views an element holds, the sections of a table, and the objects at the top of a
/// xib. `ibtool` has the cells of a section from the last to the first.
fn held_views(element: &Element) -> Vec<&Element> {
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
fn by_depth(root: &Element, is_in_cell: bool) -> Vec<&Element> {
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
fn prototypes(view: &Element) -> impl Iterator<Item = &Element> {
    table::prototypes(view).chain(collection::prototypes(view))
}

/// Everything inside an element, also in the cells that have a nib of their own or would have
/// one. This is the order in which `ibtool` counts what is outside a nib: what one view holds,
/// and then what each of those holds, the last of them first.
fn with_cells(root: &Element, is_reversed: bool) -> Vec<&Element> {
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
fn left_out(view: &Element) -> impl Iterator<Item = &Element> {
    table::left_out(view).chain(collection::left_out(view))
}

/// An element and the views inside it, each before what it holds.
fn in_document(root: &Element) -> Vec<&Element> {
    let mut order = vec![root];
    order.extend(held_views(root).into_iter().flat_map(in_document));
    order
}

/// An element and the views inside it: what one holds together, and then what each of
/// those holds, the last of them first. `ibtool` takes connections that are otherwise equal in
/// this order, and accessibility settings. In a xib it takes them [`in_document`].
fn from_the_last(root: &Element) -> Vec<&Element> {
    walk(root, false, false)
}

/// Whether one more cell is around a view than around what holds it, by the name of the holder.
/// In a cell, `ibtool` has the views the other way round, and in a cell inside that one the
/// first way again. A cell that is an ordinary header or subview does not count, and a view
/// beside a controller counts as a cell.
fn starts_cell(holder: &str, view: &Element) -> bool {
    match holder {
        "prototypes" | "cells" => true,
        "collectionView" => view.name == "collectionReusableView",
        "objects" => !controller::is_controller(view),
        _ => false,
    }
}

/// `is_in_cell` is whether an odd number of cells is around what the root holds.
fn walk(root: &Element, is_in_cell: bool, is_mirrored: bool) -> Vec<&Element> {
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
const OUTSIDE: usize = 9;

/// Where the class of an object comes among the ones a nib connects. `ibtool` sorts by the
/// names of its own classes, which an object with a class of the app keeps.
fn class_rank(element: &Element) -> usize {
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
fn class_ranks<'a>(element: &'a Element, ranks: &mut BTreeMap<&'a str, usize>) {
    let id = element.attribute("id");
    ranks.extend(id.map(|id| (id, class_rank(element))));
    for child in &element.children {
        class_ranks(child, ranks);
    }
}

/// What stands for the file's owner of a scene, which has no identifier in the document.
const OWNER: &str = "IBFilesOwner";

/// One object in an outlet collection.
struct Collected<'a> {
    source: &'a str,
    property: &'a str,
    destination: &'a str,
    class: &'a str,
    appends: bool,
}

/// What a nib connects, each end by its identifier in the document.
#[derive(Default)]
struct Wires<'a> {
    collected: Vec<Collected<'a>>,
    /// The property, the source and the destination of each.
    outlets: Vec<(&'a str, &'a str, &'a str)>,
    /// The event, the selector, the source and the destination of each.
    actions: Vec<(i64, &'a str, &'a str, &'a str)>,
}

/// The connections of a nib as objects in it, in the order `ibtool` lists them.
struct Written {
    collections: Vec<usize>,
    outlets: Vec<usize>,
    actions: Vec<usize>,
}

/// The connections that each of these elements declares, with the element.
fn declared_by(sources: Vec<&Element>) -> impl Iterator<Item = (&Element, &Element)> {
    sources
        .into_iter()
        .flat_map(|source| declared_connections(source).map(move |connection| (source, connection)))
}

impl<'a> Wires<'a> {
    fn of(declared: impl Iterator<Item = (&'a Element, &'a Element)>) -> Result<Wires<'a>, String> {
        let mut wires = Wires::default();
        for (source, connection) in declared {
            // The outlets of previews have an order of their own.
            if [previewing::STORAGE, previewing::REGISTRANT].contains(&connection.name.as_str()) {
                continue;
            }
            // The controller performs its own segues.
            if connection.name != "segue" {
                wires.add(source, connection)?;
            } else if !controller::is_controller(source) {
                wires.add_segue(source, connection)?;
            }
        }
        Ok(wires)
    }

    /// Add the segue that a view triggers: a connection to its template.
    fn add_segue(&mut self, source: &'a Element, segue: &'a Element) -> Result<(), String> {
        let (from, template) = (id_of(source)?, id_of(segue)?);
        match source.name.as_str() {
            "containerView" => self.outlets.push(("containerView", template, from)),
            "tableViewCell" | "collectionViewCell" => {
                let property = table::segue_property(segue)?;
                let mut outlets = self.outlets.iter();
                if outlets.any(|(name, source, _)| (*name, *source) == (property, from)) {
                    return Err("a second <segue> from one cell is not supported".to_string());
                }
                self.outlets.push((property, from, template));
            }
            _ => {
                let mut actions = self.actions.iter();
                if actions
                    .any(|(_, selector, source, _)| (*selector, *source) == ("perform:", from))
                {
                    return Err("a second <segue> from one control is not supported".to_string());
                }
                self.actions
                    .push((segue::trigger(source)?, "perform:", from, template));
            }
        }
        Ok(())
    }

    fn add(&mut self, source: &'a Element, connection: &'a Element) -> Result<(), String> {
        let kind = connection.name.as_str();
        let from = id_of(source)?;
        let required = |name: &str| {
            connection
                .attribute(name)
                .ok_or_else(|| format!("an <{kind}> of {from} has no {name}"))
        };
        match kind {
            "outlet" => {
                let to = required("destination")?;
                self.outlets.push((required("property")?, from, to));
            }
            "outletCollection" => {
                let property = required("property")?;
                let to = required("destination")?;
                let is_of_a_view = property == "gestureRecognizers"
                    && !controller::is_controller(source)
                    && !gesture::is_recognizer(source);
                self.collected.push(Collected {
                    source: from,
                    property,
                    destination: to,
                    class: connection.attribute("collectionClass").unwrap_or("NSArray"),
                    appends: is_of_a_view || connection.attribute("appends") == Some("YES"),
                });
            }
            "action" => {
                let event = match source.name.as_str() {
                    "barButtonItem" => 0,
                    _ if gesture::is_recognizer(source) => 0,
                    _ => control_event(required("eventType")?)?,
                };
                let to = required("destination")?;
                self.actions.push((event, required("selector")?, from, to));
            }
            _ => return Err(format!("<{kind}> is not supported yet")),
        }
        Ok(())
    }

    fn extend(&mut self, other: Wires<'a>) {
        self.collected.extend(other.collected);
        self.outlets.extend(other.outlets);
        self.actions.extend(other.actions);
    }

    /// Bring them in the order `ibtool` lists them: collections, then outlets, each by name,
    /// then the actions by event and name. Those that are the same go by the class of the
    /// source and then of the destination. The collections of one object stay in the order of
    /// the document.
    fn sort(&mut self, ranks: &BTreeMap<&str, usize>) {
        self.sort_from(&[], ranks);
    }

    /// The same, but the outlets of the controllers `first` are before all others, and their other
    /// connections before those that have the same name.
    fn sort_from(&mut self, first: &[&str], ranks: &BTreeMap<&str, usize>) {
        let rank = |id: &str| ranks.get(id).copied().unwrap_or(OUTSIDE);
        let source = |id: &str| (!first.contains(&id), rank(id));
        self.merge_collected(source, rank);
        self.outlets.sort_by_key(|(property, from, to)| {
            (!first.contains(from), *property, rank(from), rank(to))
        });
        self.actions
            .sort_by_key(|(event, selector, from, to)| (*event, *selector, source(from), rank(to)));
    }

    /// Merge the collections of all objects by name, but keep what is in those of one object in the
    /// order of the document. When the two contradict each other, `ibtool` does not always give the
    /// same order.
    fn merge_collected(
        &mut self,
        source_rank: impl Fn(&str) -> (bool, usize),
        rank: impl Fn(&str) -> usize,
    ) {
        // Each waits for those of the same object before it, so it goes by the last of their names.
        let mut last: BTreeMap<&str, (&str, usize)> = BTreeMap::new();
        let mut sources = BTreeMap::new();
        let collected = std::mem::take(&mut self.collected).into_iter();
        let mut keyed: Vec<_> = collected
            .map(|it| {
                let own = (it.property, rank(it.destination));
                let name = last.entry(it.source).or_insert(own);
                if it.property > name.0 {
                    *name = own;
                }
                let next = sources.len();
                let position = *sources.entry(it.source).or_insert(next);
                ((name.0, source_rank(it.source), name.1, position), it)
            })
            .collect();
        keyed.sort_by_key(|(key, _)| *key);
        self.collected = keyed.into_iter().map(|(_, it)| it).collect();
    }

    /// Bring them in the order in which a scene numbers what the nib of its view refers to.
    /// With a view that has recognizers of several classes, the order of `ibtool` follows from
    /// the identifiers of the connections too. It only decides how the nib numbers them.
    fn sorted_from(mut self, first: &str, elements: &[&Element]) -> Wires<'a> {
        let mut ranks = BTreeMap::new();
        for element in elements {
            class_ranks(element, &mut ranks);
        }
        self.sort_from(&[first], &ranks);
        self
    }

    /// Bring them in that order for a nib that has what is in `elements`, but only refers to
    /// what is `outside`. In a xib, the elements hold controllers.
    fn sorted(mut self, elements: &[&Element], outside: &BTreeSet<&str>) -> Wires<'a> {
        let mut ranks = BTreeMap::new();
        let held = elements.iter().filter(|element| element.name == "objects");
        let held = held.flat_map(|objects| &objects.children);
        let controllers = held.filter(|object| controller::is_controller(object));
        let controllers: Vec<&str> = controllers.filter_map(|it| it.attribute("id")).collect();
        for element in elements {
            class_ranks(element, &mut ranks);
        }
        ranks.retain(|id, _| !outside.contains(id));
        self.sort_from(&controllers, &ranks);
        self
    }

    /// The source and the destination of each one.
    fn ends(&self) -> Vec<&'a str> {
        let collected = self.collected.iter();
        let collected = collected.flat_map(|it| [it.source, it.destination]);
        let outlets = self.outlets.iter().flat_map(|(_, from, to)| [*from, *to]);
        let actions = self
            .actions
            .iter()
            .flat_map(|(_, _, from, to)| [*from, *to]);
        collected.chain(outlets).chain(actions).collect()
    }

    /// Make the objects for them.
    fn write(self, graph: &mut Graph) -> Result<Written, String> {
        let ends = |graph: &Graph, from: &str, to: &str| -> Result<_, String> {
            let object = |id: &str| {
                graph.ids.get(id).copied().ok_or_else(|| {
                    format!("{from} is connected to {to}, and this cannot find {id}")
                })
            };
            let (source, destination) = (object(from)?, object(to)?);
            if graph.objects[destination].class == "_UILayoutGuide" {
                return Err(format!(
                    "a connection of {from} goes to a layout guide of a controller"
                ));
            }
            Ok((source, destination))
        };
        let mut written = Written {
            collections: Vec::new(),
            outlets: Vec::new(),
            actions: Vec::new(),
        };
        // A collection has the place of the first object in it.
        let mut positions = BTreeMap::new();
        let mut collections: Vec<(&Collected, Vec<&str>)> = Vec::new();
        for it in &self.collected {
            let next = collections.len();
            let position = *positions.entry((it.source, it.property)).or_insert(next);
            if position == next {
                collections.push((it, Vec::new()));
            }
            collections[position].1.push(it.destination);
        }
        for (collection, destinations) in collections {
            let from = collection.source;
            let mut destinations = destinations
                .into_iter()
                .map(|to| Ok(ends(graph, from, to)?.1))
                .collect::<Result<Vec<_>, String>>()?;
            // What is outside the nib is the last, in the order the nib refers to it.
            destinations.sort_by_key(|object| {
                let is_outside = graph.objects[*object].class == "UIProxyObject";
                is_outside.then_some(*object)
            });
            let source = graph.ids[from];
            let name = graph.string(collection.property);
            let destinations = graph.collection("NSMutableArray", &destinations);
            let class = graph.string(collection.class);
            written.collections.push(graph.add(
                "UIRuntimeOutletCollectionConnection",
                vec![
                    ("UILabel", at(name)),
                    ("UISource", at(source)),
                    ("UIDestination", at(destinations)),
                    ("runtimeCollectionClassName", at(class)),
                    (
                        "addsContentToExistingCollection",
                        boolean(collection.appends),
                    ),
                ],
            ));
        }
        for (property, from, to) in self.outlets {
            let (source, destination) = ends(graph, from, to)?;
            let outlet = outlet(graph, property, source, destination);
            written.outlets.push(outlet);
        }
        for (event, selector, from, to) in self.actions {
            let (source, destination) = ends(graph, from, to)?;
            let selector = graph.string(selector);
            let mut attributes = vec![
                ("UILabel", at(selector)),
                ("UISource", at(source)),
                ("UIDestination", at(destination)),
            ];
            // The action of a command, a button in a bar or a recognizer has none.
            if event != 0 {
                attributes.push(("UIEventMask", number(event)));
            }
            let action = graph.add("UIRuntimeEventConnection", attributes);
            written.actions.push(action);
        }
        Ok(written)
    }
}

/// Refuse the connections of anything that cannot have them here.
fn refuse_other_sources(element: &Element) -> Result<(), String> {
    let mut known = from_the_last(element);
    for controller in std::iter::once(element).chain(&element.children) {
        if controller::is_controller(controller) {
            known.extend(bar_items::order(controller));
        }
    }
    // The nib of the controller has the connections of its bars, and the nib of a cell that a
    // program asks for has the cell's own.
    let views = known.iter();
    let apart = views.flat_map(|view| prototypes(view).chain(left_out(view)));
    let apart: Vec<&Element> = apart
        .flat_map(connections_in)
        .map(|(source, _)| source)
        .collect();
    known.extend(apart);
    known.extend(bar_items::bars(element));
    // `segue::template` has checked the ones of segues.
    let missed = connections_in(element).into_iter().find(|(source, _)| {
        source.name != "segue" && !known.iter().any(|known| std::ptr::eq(*known, *source))
    });
    match missed {
        Some((source, _)) => Err(format!(
            "the connections of a <{}> are not supported yet",
            source.name
        )),
        None => Ok(()),
    }
}

/// The connections declared inside an element, without the ones that are in the nib of the
/// controller of `scene`. That is for the nib of its view, which the controller loads.
/// `sources` are what can have some, in the order that counts for those that are otherwise
/// equal.
fn connections<'a>(
    graph: &mut Graph,
    element: &Element,
    mut sources: Vec<&'a Element>,
    scene: Option<&Scene<'a>>,
) -> Result<Vec<usize>, String> {
    refuse_other_sources(element)?;
    let mut parts = vec![element];
    if let Some(scene) = scene {
        parts = scene.parts();
        sources.extend(scene.beside_sources(true)?);
        // What is outside the nib has the order in which the nib refers to it.
        let upstream = scene.upstream()?;
        sources.sort_by_key(|source| {
            let mut outside = upstream.iter();
            let position = outside.position(|id| source.attribute("id") == Some(id));
            position.unwrap_or(usize::MAX)
        });
    }
    let mut wires = Wires::default();
    if let Some(view) = scene.and_then(Scene::view) {
        wires.outlets.push(("view", OWNER, id_of(view)?));
    }
    if graph.context.is_xib() {
        for (command, action) in sources.iter().flat_map(|source| menu::sent(source)) {
            let selector = action.attribute("selector").unwrap_or_default();
            let destination = action.attribute("destination").unwrap_or_default();
            let action = (0, selector, id_of(command)?, destination);
            wires.actions.push(action);
        }
    }
    let own = scene.map(Scene::in_controller_nib).unwrap_or_default();
    let root = scene.map_or(element, |scene| scene.element);
    let mut views = sources.clone();
    views.retain(|view| !own.contains(id_of(view).unwrap_or_default()));
    let is_cell = element.name != "objects" && scene.is_none();
    wires
        .outlets
        .extend(previewing::listed(root, &views, is_cell)?);
    let declared = declared_by(sources)
        .filter(|declared| !scene.is_some_and(|scene| scene.is_in_controller_nib(&own, *declared)));
    wires.extend(Wires::of(declared)?);
    wires.outlets.extend(
        scene
            .into_iter()
            .flat_map(|scene| scene.anchors(&own, false)),
    );
    let written = wires.sorted(&parts, &own).write(graph)?;
    Ok([written.collections, written.outlets, written.actions].concat())
}

/// The `UIControl.Event` bit an action's event has.
fn control_event(name: &str) -> Result<i64, String> {
    let bit = match name {
        "touchDown" => 0,
        "touchDownRepeat" => 1,
        "touchDragInside" => 2,
        "touchDragOutside" => 3,
        "touchDragEnter" => 4,
        "touchDragExit" => 5,
        "touchUpInside" => 6,
        "touchUpOutside" => 7,
        "touchCancel" => 8,
        "valueChanged" => 12,
        "primaryActionTriggered" => 13,
        "editingDidBegin" => 16,
        "editingChanged" => 17,
        "editingDidEnd" => 18,
        "editingDidEndOnExit" => 19,
        other => return Err(format!("the control event '{other}' is not supported yet")),
    };
    Ok(1 << bit)
}

fn boolean(value: bool) -> Value {
    if value { Value::Empty } else { Value::Flag }
}

/// A controller's nib: the controller and the ones it holds, the loader proxies, and
/// the connections every scene needs.
fn controller_nib<'a>(scene: &'a Scene<'a>, context: Context<'a>) -> Result<Nib, String> {
    let mut graph = Graph::new(context);
    graph.is_of_controllers = true;
    let mut added = Added::default();
    let controller = add_controller(&mut graph, scene, None, &mut added)?;

    // Each controller has a proxy of its own for the storyboard: this one the last, and
    // the ones it holds the ones before the others, from the last to the first.
    let held = added.controllers.len() - 1;
    let mut placeholders = vec![("UIStoryboardPlaceholder", None); held];
    placeholders.extend([
        ("IBFilesOwner", None),
        ("IBFirstResponder", scene.first_responder),
        ("UIStoryboardPlaceholder", None),
    ]);
    let mut top_level = proxies(&mut graph, &placeholders);
    let owner = top_level[held];
    let mut storyboards = top_level.clone();
    storyboards.drain(held..held + 2);
    for controller in &added.controllers {
        let id = controller.scene.first_responder;
        graph
            .ids
            .extend(id.map(|id| (id.to_string(), top_level[held + 1])));
    }

    graph.ids.insert(OWNER.to_string(), owner);
    let written = controller_connections(&mut graph, &added)?;
    let mut connections = written.collections;
    for position in added.storyboard_order() {
        if added.controllers[position].scene.controller.name == controller::PLACEHOLDER {
            continue;
        }
        // The proxies are in reverse.
        let storyboard = storyboards[held - position];
        let object = added.controllers[position].object;
        connections.push(outlet(&mut graph, "storyboard", object, storyboard));
    }
    connections.extend(written.outlets);
    connections.extend(written.actions);
    // The others are before and after the controller, by the names of the stock classes.
    let mut objects = std::mem::take(&mut added.beside);
    let class = controller::sorting_class(scene.controller);
    objects.push((&class, controller));
    objects.sort_by_key(|(class, _)| *class);
    // Those of most other frameworks are before the placeholders.
    let first = objects
        .iter()
        .take_while(|(class, _)| *class < "NS")
        .count();
    let objects: Vec<usize> = objects.into_iter().map(|(_, object)| object).collect();
    top_level.extend(&objects[first..]);
    top_level.splice(..0, objects[..first].iter().copied());
    graph.finish(&top_level, &connections)
}

/// The connections of controllers that are in their own nib: the ones of what their bars
/// show, of the segues they perform, and the controller the scene's view belongs to, set on
/// the file's owner. Also adds the accessibility settings of the views in their bars.
fn controller_connections(graph: &mut Graph, added: &Added) -> Result<Written, String> {
    let mut wires = Wires::default();
    for (position, AddedController { scene, .. }) in added.controllers.iter().enumerate() {
        let bars = bar_items::order(scene.controller);
        let shown = [scene.beside_sources(position == 0)?, bars].concat();
        settings(graph, &shown)?;
        let own_bars = bar_items::bars(scene.controller).collect();
        let own = scene.in_controller_nib();
        let order = [vec![scene.controller], own_bars, shown];
        let order = order.concat();
        let mut sources = order.clone();
        sources.retain(|view| own.contains(id_of(view).unwrap_or_default()));
        let previews = previewing::listed_of_controller(scene.element, &sources)?;
        wires.outlets.extend(previews);
        let declared = declared_by(order);
        let declared = declared.filter(|it| scene.is_in_controller_nib(&own, *it));
        wires.extend(Wires::of(declared)?);
        wires.outlets.extend(scene.anchors(&own, true));
    }
    let first = added.controllers.first().map(|first| first.scene.id);
    let owner = first.map(|first| ("sceneViewController", OWNER, first));
    wires.outlets.extend(owner);
    let mut ranks = BTreeMap::new();
    for AddedController { scene, .. } in &added.controllers {
        for part in scene.parts() {
            class_ranks(part, &mut ranks);
        }
    }
    // The templates of segues go by the names of their classes.
    let mut templates = Vec::new();
    for position in added.segue_order() {
        let performer = added.controllers[position].scene;
        let segues = performer.segues();
        let segues = segues
            .into_iter()
            .map(id_of)
            .collect::<Result<Vec<_>, _>>()?;
        let previews = Previews::of(performer);
        for template in previews.with(segues).into_iter().rev() {
            let class = &*graph.objects[graph.ids[template]].class;
            templates.push((class, template));
            let controller = ("viewController", template, performer.id);
            wires.outlets.push(controller);
        }
    }
    let classes: BTreeSet<&str> = templates.iter().map(|(class, _)| *class).collect();
    for (class, template) in templates {
        ranks.insert(template, classes.range(..class).count());
    }
    wires.sort(&ranks);
    let outlets = std::mem::take(&mut wires.outlets);
    wires.outlets = added.outlet_order(outlets);
    wires.write(graph)
}

/// The controllers of one nib, each before the ones it holds.
#[derive(Default)]
struct Added<'a> {
    controllers: Vec<AddedController<'a>>,
    /// The class of each object beside a controller, and the object, those of one scene from the
    /// last to the first.
    beside: Vec<(&'static str, usize)>,
    /// What a controller whose view refers to nothing in the nib has for that.
    no_externals: Option<usize>,
}

struct AddedController<'a> {
    scene: &'a Scene<'a>,
    object: usize,
    /// The name that decides its place.
    class: String,
    /// The positions of the ones it holds.
    held: Vec<usize>,
    /// How many controllers it is in.
    depth: usize,
    /// What the bars of the ones it is in show for it.
    navigation_item: Option<usize>,
    tab_bar_item: Option<usize>,
}

/// The orders `ibtool` lists the connections of the controllers in, as positions.
///
/// With controllers three deep, its order of the `storyboard` connections of those that
/// hold others changes from run to run. This has one of the orders it can give. The place of
/// one that a split view controller has for a small screen can be another one too.
impl Added<'_> {
    /// The outlets of the controllers are before all others, by name, but those of a controller
    /// wait for the ones of the controllers around it. When the two contradict each other, `ibtool`
    /// does not always give the same order. `outlets` are in the order of their names.
    fn outlet_order<'a>(
        &self,
        outlets: Vec<(&'a str, &'a str, &'a str)>,
    ) -> Vec<(&'a str, &'a str, &'a str)> {
        let controllers = self.controllers.iter().map(|added| added.scene.id);
        let positions: BTreeMap<&str, usize> = controllers.zip(0..).collect();
        let mut own = vec![VecDeque::new(); positions.len()];
        let mut others = Vec::new();
        for outlet in outlets {
            match positions.get(outlet.1) {
                Some(position) => own[*position].push_back(outlet),
                None => others.push(outlet),
            }
        }
        let mut order = Vec::new();
        let mut next = BTreeSet::new();
        let mut reached = vec![0];
        loop {
            while let Some(position) = reached.pop() {
                if let Some((name, ..)) = own[position].front() {
                    next.insert((*name, position));
                } else {
                    reached.extend(&self.controllers[position].held);
                }
            }
            let Some((_, position)) = next.pop_first() else {
                break;
            };
            order.extend(own[position].pop_front());
            reached.push(position);
        }
        order.extend(others);
        order
    }

    fn storyboard_order(&self) -> Vec<usize> {
        fn below(added: &Added, position: usize, order: &mut Vec<usize>) {
            let held = &added.controllers[position].held;
            order.extend(held);
            for position in held.iter().rev() {
                below(added, *position, order);
            }
        }
        let mut order = vec![0];
        for position in &self.controllers[0].held {
            order.push(*position);
            below(self, *position, &mut order);
        }
        order.sort_by_key(|position| {
            let controller = &self.controllers[*position];
            let holds_others = controller.class != "UIViewController";
            let group = holds_others.then_some((controller.depth, &controller.class));
            (!holds_others, group)
        });
        order
    }

    fn segue_order(&self) -> Vec<usize> {
        fn below(added: &Added, position: usize, order: &mut Vec<usize>) {
            order.push(position);
            for position in added.controllers[position].held.iter().rev() {
                below(added, *position, order);
            }
        }
        let mut order = vec![0];
        for position in &self.controllers[0].held {
            below(self, *position, &mut order);
        }
        order.sort_by_key(|position| &self.controllers[*position].class);
        order
    }
}

/// The controller that holds another one.
#[derive(Clone, Copy)]
struct Parent {
    controller: usize,
    depth: usize,
    /// Whether the program sees the other one as its child.
    is_listed: bool,
    navigation_bar: Option<usize>,
    tab_bar: Option<usize>,
}

/// Add a scene's controller, and the ones it holds.
fn add_controller<'a>(
    graph: &mut Graph<'a>,
    scene: &'a Scene<'a>,
    parent: Option<Parent>,
    added: &mut Added<'a>,
) -> Result<usize, String> {
    let element = scene.controller;
    refuse_controller_contents(element)?;
    let is_placeholder = element.name == controller::PLACEHOLDER;
    if graph.ids.contains_key(scene.id) {
        return Err(format!("the controller {} is held twice", scene.id));
    }

    // The loader makes a stock controller directly. A swapper is what gives it
    // another class, or an identity that something outside the storyboard uses, or
    // lets the program make it.
    let custom_class = custom_class(element, graph.context.module);
    let made_by_program = graph.context.scenes.iter().any(|other| {
        let relationships = declared_connections(other.controller);
        let mut all = other.segues().into_iter().chain(relationships);
        all.any(|segue| {
            segue.attribute("destination") == Some(scene.id)
                && segue.attribute("destinationCreationSelector").is_some()
        })
    });
    let has_identity = scene.is_entry_point() || made_by_program;
    let is_swapped = custom_class.is_some() || (has_identity && !is_placeholder);
    let stock_class = match is_placeholder {
        true => "UIStoryboardViewControllerPlaceholder".to_string(),
        false => stock_class(element),
    };
    let controller = graph.reserve(match is_swapped {
        true => "UIClassSwapper",
        false => &stock_class,
    });
    graph.ids.insert(scene.id.to_string(), controller);
    runtime_attributes(graph, element, controller)?;

    let is_navigation = scene.is_navigation_controller();
    let mut reserve = |name, has: bool| {
        let bar = has.then(|| bar_items::reserve(graph, element, name));
        bar.flatten()
    };
    let has_bar = is_navigation || element.name == "imagePickerController";
    let navigation_bar = reserve("navigationBar", has_bar);
    if is_navigation && navigation_bar.is_none() {
        return Err("a navigation controller has no navigation bar".to_string());
    }
    let toolbar = reserve("toolbar", has_bar);
    let tab_bar = reserve("tabBar", element.name == "tabBarController");
    let toolbar_items = bar_items::buttons(graph, element, "toolbarItems")?;
    let bar_above = parent.and_then(|parent| parent.navigation_bar);
    let navigation_item = navigation_item(graph, element, bar_above)?;
    let is_tab = parent.is_some_and(|parent| parent.tab_bar.is_some());
    let tab_bar_item = tab_bar::item(graph, element, is_tab)?;
    let templates = segue::templates(graph, &scene.segues())?;
    let (previews, lists_of_previews) = Previews::of(scene).add(graph)?;
    let own_view = scene.view().filter(|_| graph.context.is_xib());
    let view = own_view
        .map(|view| view_of_xib(graph, scene, view))
        .transpose()?;
    let mut beside = Vec::new();
    for element in &scene.beside {
        let (class, objects) = beside::add(graph, element)?;
        beside.extend(objects.into_iter().map(|object| (class, object)));
    }
    added.beside.extend(beside.iter().rev());
    let position = added.controllers.len();
    added.controllers.push(AddedController {
        scene,
        object: controller,
        class: controller::sorting_class(element),
        held: Vec::new(),
        depth: parent.map_or(0, |parent| parent.depth + 1),
        navigation_item,
        tab_bar_item,
    });

    let declared = |name, item: Option<usize>| item.filter(|_| element.child(name).is_some());
    // These go by the names of the properties. The columns of a split view controller come
    // before what the controller shows, and its supplementary one is in between.
    let mut contents: Vec<usize> = navigation_bar.into_iter().collect();
    contents.extend(declared("navigationItem", navigation_item));
    let supplementary = contents.len();
    contents.extend(tab_bar);
    contents.extend(declared("tabBarItem", tab_bar_item));
    contents.extend(toolbar);
    contents.extend(view);
    contents.extend(previews);
    contents.extend(&templates);
    contents.extend(&toolbar_items);
    let views = bar_items::views_of_controller(element);
    let views = views.into_iter().map(|view| Ok(graph.ids[id_of(view)?]));
    let views = views.collect::<Result<Vec<_>, String>>()?;
    let mut attributes = Vec::new();
    attributes.extend(view.map(|view| ("UIView", at(view))));
    if let Some(title) = text_of(element, "title")? {
        attributes.push(("UITitle", at(graph.text(element, "title", &title)?)));
    }
    attributes.extend(tab_bar_item.map(|item| ("UITabBarItem", at(item))));
    attributes.extend(navigation_item.map(|item| ("UINavigationItem", at(item))));
    let is_apart = !graph.context.is_xib();
    let upstream = is_apart
        .then(|| scene.upstream())
        .transpose()?
        .unwrap_or_default();
    let other_nib = element.attribute("nibName");
    let has_own_nib = is_apart && scene.view().is_some();
    if let Some(name) = other_nib.filter(|_| !has_own_nib) {
        attributes.push(("UINibName", at(graph.string(name))));
    }
    if let Some(name) = scene.view_nib_name()?.filter(|_| is_apart) {
        let external = graph.upstream(&upstream)?;
        // An empty one is shared with the other controllers, but with no other object.
        let table = match (external.is_empty(), added.no_externals) {
            (true, Some(table)) => table,
            _ => graph.push("NSDictionary", inlined(&external), false),
        };
        if external.is_empty() {
            added.no_externals = Some(table);
        }
        attributes.push(("UIExternalObjectsTableForViewLoading", at(table)));
        attributes.push(("UINibName", at(graph.string(&name))));
    } else if !upstream.is_empty() {
        return Err(format!(
            "the connections of {} are not supported yet, because it has no view",
            scene.id
        ));
    }
    if is_placeholder {
        attributes = vec![("UIStoryboardIdentifier", at(graph.string(&scene.name)))];
    } else {
        controller::identifiers(graph, element, &mut attributes);
    }
    let listed_by = parent.filter(|parent| parent.is_listed);
    attributes.extend(listed_by.map(|parent| ("UIParentViewController", at(parent.controller))));

    let mut inside = Vec::new();
    for held in scene.held(graph.context)? {
        let parent = Parent {
            controller,
            depth: added.controllers[position].depth,
            is_listed: held.relationship != controller::COMPACT,
            navigation_bar,
            tab_bar,
        };
        let next = added.controllers.len();
        added.controllers[position].held.push(next);
        let object = add_controller(graph, held.scene, Some(parent), added)?;
        inside.push((held, object));
    }
    // These are in the order of the document, and the children are not.
    let makers = inside.iter().filter_map(|(held, _)| held.maker);
    let makers: Vec<usize> = makers.map(|maker| graph.string(maker)).collect();
    let column = |name| {
        let found = inside.iter().find(|(held, _)| held.relationship == name);
        found.map(|(_, object)| *object)
    };
    let compact = column(controller::COMPACT);
    let has_columns = element.name == "splitViewController";
    let mut views = views;
    views.extend(view);
    views.extend(beside.iter().map(|(_, object)| *object));
    views.extend(inside.iter().map(|(_, object)| *object));
    if has_columns {
        contents.splice(
            supplementary..supplementary,
            column("supplementaryViewController"),
        );
        let first = [
            compact,
            column("detailViewController"),
            column("masterViewController"),
        ];
        contents.splice(0..0, first.into_iter().flatten());
    } else {
        contents.extend(inside.iter().map(|(_, object)| *object));
    }
    graph.contents.insert(controller, contents);
    inside.retain(|(held, _)| held.relationship != controller::COMPACT);
    inside.sort_by_key(|(held, _)| controller::column(held.relationship));
    let held: Vec<usize> = inside.iter().map(|(_, object)| *object).collect();
    let views = variation::Held::with_views(views, variation::Kind::Plain);
    graph.held.insert(controller, views);
    if element.attribute("autoresizesArchivedViewToFullSize") == Some("NO") && !is_placeholder {
        attributes.push(("UIAutoresizesArchivedViewToFullSize", Value::Flag));
    }
    if !toolbar_items.is_empty() && !is_placeholder {
        let items = graph.collection("NSArray", &toolbar_items);
        attributes.push(("UIToolbarItems", at(items)));
    }
    if !makers.is_empty() {
        let makers = graph.collection("NSArray", &makers);
        attributes.push(("UIChildViewControllerSelectors", at(makers)));
    }
    if !held.is_empty() {
        let children = graph.collection("NSMutableArray", &held);
        attributes.push(("UIChildViewControllers", at(children)));
    }
    if !templates.is_empty() {
        let templates = graph.collection("NSArray", &templates);
        attributes.push(("UIStoryboardSegueTemplates", at(templates)));
    }
    attributes.extend(lists_of_previews);
    if !beside.is_empty() {
        let beside: Vec<usize> = beside.iter().map(|(_, object)| *object).collect();
        let beside = graph.collection("NSArray", &beside);
        let key = "UITopLevelObjectsToKeepAliveFromStoryboard";
        attributes.push((key, at(beside)));
    }
    if !is_placeholder {
        controller::presentation(graph, element, &mut attributes)?;
    }
    if element.attribute("clearsSelectionOnViewWillAppear") == Some("NO") {
        attributes.push(("UIClearsSelectionOnViewWillAppear", Value::Flag));
    }
    // What a bar shows for the controllers that this one holds.
    let shown = |item: fn(&AddedController) -> Option<usize>| bar_items::Shows {
        items: added.controllers[position]
            .held
            .iter()
            .filter_map(|held| item(&added.controllers[*held]))
            .collect(),
        controller: Some(controller),
    };
    controller::attributes(graph, element, &mut attributes)?;
    if has_columns {
        let has_supplementary = inside
            .iter()
            .any(|(held, _)| held.relationship == "supplementaryViewController");
        controller::split_view(element, has_supplementary, compact, &mut attributes)?;
    }
    if let Some(bar) = navigation_bar {
        if is_navigation && !held.is_empty() {
            let controllers = graph.collection("NSMutableArray", &held);
            attributes.push(("UIViewControllers", at(controllers)));
        }
        attributes.push(("UINavigationBar", at(bar)));
        let shows = shown(|held| held.navigation_item);
        bar_items::fill_bar(graph, element, "navigationBar", bar, shows)?;
        if let Some(bar) = toolbar {
            let shows = bar_items::Shows::default();
            bar_items::fill_bar(graph, element, "toolbar", bar, shows)?;
            attributes.push(("UIToolbar", at(bar)));
        }
        let is = |name, value| element.attribute(name) == Some(value);
        for (key, is_set) in [
            ("UINavigationBarHidden", is("navigationBarHidden", "YES")),
            ("UIToolbarShown", is("toolbarHidden", "NO")),
            (
                "UINavigationControllerCondensesBarsWhenKeyboardAppears",
                is("hidesBarsWhenKeyboardAppears", "YES"),
            ),
            (
                "UINavigationControllerCondensesBarsOnSwipe",
                is("hidesBarsOnSwipe", "YES"),
            ),
            (
                "UINavigationControllerHidesBarsWhenVerticallyCompact",
                is("hidesBarsWhenVerticallyCompact", "YES"),
            ),
            (
                "UINavigationControllerHidesBarsOnTap",
                is("hidesBarsOnSwipe", "YES"),
            ),
        ] {
            attributes.extend(is_set.then_some((key, Value::Empty)));
        }
        if element.attribute("allowsImageEditing") == Some("YES") {
            attributes.push(("UIAllowsImageEditing", Value::Empty));
        }
    }
    if element.name == "tabBarController" {
        if let Some(bar) = tab_bar {
            let shows = shown(|held| held.tab_bar_item);
            bar_items::fill_bar(graph, element, "tabBar", bar, shows)?;
            attributes.push(("UITabBar", at(bar)));
        }
        for key in ["UICustomizableViewControllers", "UIViewControllers"] {
            let controllers = graph.collection("NSMutableArray", &held);
            attributes.push((key, at(controllers)));
        }
    }
    if is_swapped {
        let class = custom_class.as_ref().unwrap_or(&stock_class);
        attributes.push(("UIClassName", at(graph.string(class))));
        attributes.push(("UIOriginalClassName", at(graph.string(&stock_class))));
    }
    graph.fill(controller, attributes);
    Ok(controller)
}

/// The view of a controller at the top of a xib.
fn view_of_xib(graph: &mut Graph, scene: &Scene, view: &Element) -> Result<usize, String> {
    match view_tree(graph, view, Some(scene))?[..] {
        [view] => Ok(view),
        _ => Err(format!("{} has more than one object", id_of(view)?)),
    }
}

/// Refuse what a controller's element holds and this does not compile. What only
/// the canvas uses is left out: a simulated bar, or a size to draw at.
fn refuse_controller_contents(controller: &Element) -> Result<(), String> {
    const KNOWN: [&str; 12] = [
        "extendedEdge",
        "layoutGuides",
        "userDefinedRuntimeAttributes",
        "navigationItem",
        "navigationBar",
        "tabBar",
        "tabBarItem",
        "toolbar",
        "toolbarItems",
        "connections",
        "nil",
        "size",
    ];
    let is_compiled = |child: &Element| {
        KNOWN.contains(&child.name.as_str())
            || ["title", "view", "contentSizeForViewInPopover"]
                .contains(&child.attribute("key").unwrap_or_default())
            || is_for_canvas(child)
    };
    let refused = controller.children.iter().find(|child| !is_compiled(child));
    match refused {
        Some(refused) => Err(format!("<{}> is not supported yet", refused.name)),
        None => Ok(()),
    }
}

/// What a navigation bar shows for a controller, if its element says or if it is
/// in one already.
fn navigation_item(
    graph: &mut Graph,
    controller: &Element,
    bar: Option<usize>,
) -> Result<Option<usize>, String> {
    let Some(element) = controller.child("navigationItem") else {
        let Some(bar) = bar else {
            return Ok(None);
        };
        let mut attributes = navigation_title(graph, controller)?;
        attributes.extend([
            ("UILargeTitleDisplayMode", Value::Small(0)),
            ("UINavigationBar", at(bar)),
        ]);
        return Ok(Some(graph.add("UINavigationItem", attributes)));
    };
    bar_items::navigation_item(graph, element, bar).map(Some)
}

/// The title in a navigation bar: the one of the item, or of a controller without one.
fn navigation_title(graph: &mut Graph, element: &Element) -> Result<Attributes, String> {
    let title = text_of(element, "title")?.unwrap_or_default();
    if title.is_empty() {
        return Ok(Vec::new());
    }
    // `ibtool` takes the spaces off, and puts a title of only spaces in quotes.
    let is_space = |letter: char| letter.is_whitespace() || letter == '\u{200b}';
    // Then it is no longer a text for translation.
    let title = match title.trim_matches(is_space) {
        "" => graph.string(&format!("“{title}”")),
        shown if shown != title => graph.string(shown),
        _ => graph.text(element, "title", &title)?,
    };
    let no_attributes = graph.collection("NSDictionary", &[]);
    let styled = graph.add(
        "NSAttributedString",
        vec![("NSString", at(title)), ("NSAttributes", at(no_attributes))],
    );
    Ok(vec![
        ("UITitle", at(title)),
        ("UIAttributedTitle", at(styled)),
    ])
}

/// A view's nib: the view tree, and the connections between it, its controller,
/// and the program.
fn view_nib(scene: &Scene, view: &Element, context: Context) -> Result<Nib, String> {
    let mut graph = Graph::new(context);
    let upstream: Vec<(String, &str)> = scene
        .upstream()?
        .into_iter()
        .enumerate()
        .map(|(position, id)| (upstream_name(position), id))
        .collect();
    let mut placeholders = vec![
        ("IBFilesOwner", None),
        ("IBFirstResponder", scene.first_responder),
    ];
    placeholders.extend(upstream.iter().map(|(name, id)| (name.as_str(), Some(*id))));
    let mut top_level = proxies(&mut graph, &placeholders);
    let owner = top_level[0];
    graph.ids.insert(OWNER.to_string(), owner);

    let tree = view_tree(&mut graph, view, Some(scene))?;
    settings(&mut graph, &from_the_last(view))?;
    // The objects at the top are in the order of their classes.
    let place = if class_rank(view) < OUTSIDE {
        0
    } else {
        top_level.len()
    };
    top_level.splice(place..place, tree.iter().copied());
    let mut sources = from_the_last(scene.controller);
    sources.extend(bar_items::order(scene.controller));
    let mut connected = connections(&mut graph, scene.controller, sources, Some(scene))?;
    if let [_, source] = tree[..] {
        // The first of the outlets, which come after the collections.
        let mut listed = connected.iter();
        let is_collection =
            |it: &usize| graph.objects[*it].class == "UIRuntimeOutletCollectionConnection";
        let collections = listed.position(|it| !is_collection(it));
        let collections = collections.unwrap_or(connected.len());
        let outlet = outlet(&mut graph, "staticDataSource", owner, source);
        connected.insert(collections, outlet);
    }
    graph.finish(&top_level, &connected)
}

// ---- Views ----

/// What a view tree shares while its views are being built.
#[derive(Default)]
struct Scope<'a> {
    /// Every item a constraint relates. A view that none does keeps its frame.
    constrained: BTreeSet<&'a str>,
    /// The size classes that have or do not have a view.
    presence: variation::Presence<'a>,
    /// The labels that UIKit fills in, in a cell of one of its styles.
    cell_labels: BTreeSet<&'a str>,
    /// The content views of the cells of a collection view.
    collection_content: BTreeSet<&'a str>,
    /// The content view of each effect view, with that view.
    effect_content: BTreeMap<&'a str, &'a Element>,
    /// What the constraints of ordinary views relate, with the constraint.
    related_outside: BTreeMap<&'a str, &'a Element>,
    /// The view that each text view is in, which can have its tint. The bars of a table are
    /// not in here.
    text_view_holders: BTreeMap<&'a str, &'a Element>,
    /// The empty identifier the placeholder guides share.
    unnamed: usize,
    /// The scene whose controller loads the view.
    scene: Option<&'a Scene<'a>>,
    /// The scene that has the cell whose nib this is.
    around: Option<&'a Scene<'a>>,
    /// The view that all the others are in.
    root: Option<&'a Element>,
    /// Whether that view is in a bar.
    is_in_bar: bool,
}

impl Scope<'_> {
    fn is_root(&self, view: &Element) -> bool {
        self.root.is_some_and(|root| std::ptr::eq(root, view))
    }
}

/// Build a view and what it holds, and return it.
fn build_tree<'a>(
    graph: &mut Graph,
    root: &'a Element,
    scope: &mut Scope<'a>,
) -> Result<usize, String> {
    // Reserved before any is filled in, because a constraint can name a view that
    // comes after it.
    scope.unnamed = graph.string("");
    scope.root = Some(root);
    declare(graph, root, scope)?;
    for (content, constraint) in &scope.related_outside {
        if let Some(effect) = scope.effect_content.get(content) {
            return Err(format!(
                "the constraint {} relates a view to the content view of the <visualEffectView> \
                 {}. An app built with Xcode stops when it loads that. Relate the view to the \
                 effect view instead",
                id_of(constraint)?,
                id_of(effect)?
            ));
        }
    }
    if let Some(scene) = scope.scene.filter(|_| !graph.context.is_xib()) {
        guides::declare(graph, scene)?;
    }
    let is_scene_view = scope.scene.is_some();
    let frame = graph.context.frame_of(root);
    build_view(graph, scope, root, frame, is_scene_view)?;
    Ok(graph.ids[id_of(root)?])
}

/// Build a view and what it holds, for the controller of a scene if one loads it. The rows
/// of a table are a second object at the top of the nib.
fn view_tree(
    graph: &mut Graph,
    root: &Element,
    scene: Option<&Scene>,
) -> Result<Vec<usize>, String> {
    let mut scope = Scope {
        scene,
        ..Scope::default()
    };
    let mut tree = vec![build_tree(graph, root, &mut scope)?];
    if !table::sections(root).is_empty() {
        if scene.is_none_or(|scene| scene.controller.name != "tableViewController") {
            return Err("a table view with static cells needs a table view controller".to_string());
        }
        tree.push(table::data_source(graph, &scope, root)?);
    }
    Ok(tree)
}

/// Add the accessibility settings of the views among some elements.
fn settings(graph: &mut Graph, elements: &[&Element]) -> Result<(), String> {
    for element in elements {
        let is_view = element.name != "tableViewSection" && !bar_items::is_part(element);
        if let (true, Some(object)) = (is_view, graph.ids.get(id_of(element)?)) {
            accessibility(graph, element, *object)?;
        }
    }
    Ok(())
}

fn id_of(element: &Element) -> Result<&str, String> {
    element
        .attribute("id")
        .ok_or_else(|| format!("a <{}> has no id", element.name))
}

/// The views an element holds.
fn subviews(element: &Element) -> &[Element] {
    element
        .child("subviews")
        .map_or(&[], |subviews| &subviews.children)
}

/// Every constraint an element holds in the document.
fn declared_constraints(element: &Element) -> impl Iterator<Item = &Element> {
    element
        .children_named("constraints")
        .flat_map(|constraints| &constraints.children)
}

/// What the constraints an element holds relate, and what a stack view arranges, by
/// identifier.
fn related_by_layout(classes: SizeClasses, element: &Element) -> impl Iterator<Item = &str> {
    let constrained = declared_constraints(element).flat_map(|constraint| {
        let first = constraint.attribute("firstItem");
        let first = first.or_else(|| element.attribute("id"));
        first.into_iter().chain(constraint.attribute("secondItem"))
    });
    constrained.chain(stack::arranged(classes, element))
}

/// Whether a view has a constraint for its own width or height, which is a number.
fn has_size(element: &Element) -> bool {
    constraints(element).any(|constraint| is_size_of(element, constraint))
}

/// Whether a constraint that a view holds is its own width or height.
fn is_size_of(view: &Element, constraint: &Element) -> bool {
    let first = constraint.attribute("firstItem");
    (first.is_none() || first == view.attribute("id"))
        && constraint.attribute("secondItem").is_none()
}

/// The constraints an element holds, without the ones Interface Builder keeps
/// only for itself and removes at build time.
fn constraints(element: &Element) -> impl Iterator<Item = &Element> {
    declared_constraints(element)
        .filter(|constraint| constraint.attribute("placeholder") != Some("YES"))
}

/// Reserve an object for every view, constraint and layout guide in a tree, by id.
fn declare<'a>(
    graph: &mut Graph,
    element: &'a Element,
    scope: &mut Scope<'a>,
) -> Result<(), String> {
    let id = id_of(element)?;
    let class = match element.attribute("customClass") {
        // The loader makes the class it names out of the stock one's attributes.
        Some(_) => "UIClassSwapper",
        None => class_of_view(scope, element)?,
    };
    let view = graph.reserve(class);
    graph.ids.insert(id.to_string(), view);
    if let Some(margins) = Margins::of(element)? {
        graph.margins.insert(view, margins);
    }
    view_guides::declare(graph, element, scope.unnamed)?;
    collection::declare(graph, element)?;
    for constraint in constraints(element) {
        let object = graph.reserve(class_of(constraint, "NSLayoutConstraint"));
        graph.ids.insert(id_of(constraint)?.to_string(), object);
    }
    // A constraint removed at build time still says its views do not use their
    // frames: the program replaces it with one of its own.
    scope.presence.read_views(element)?;
    scope
        .constrained
        .extend(related_by_layout(graph.context.size_classes, element));
    if element.name == "tableViewCell" {
        let labels = table::LABELS.iter();
        let labels = labels.filter_map(|name| element.attribute(name));
        scope.cell_labels.extend(labels);
    }
    let content = collection::content_view(element);
    let content = content.and_then(|content| content.attribute("id"));
    scope.collection_content.extend(content);
    let content = effect::content_view(element);
    let content = content.and_then(|content| content.attribute("id"));
    scope.effect_content.extend(content.map(|id| (id, element)));
    let is_ordinary = !["visualEffectView", "tableViewCellContentView"]
        .contains(&element.name.as_str())
        && !scope.effect_content.contains_key(id);
    for constraint in constraints(element).filter(|_| is_ordinary) {
        let items = ["firstItem", "secondItem"].map(|item| constraint.attribute(item));
        let items = items.into_iter().flatten();
        scope
            .related_outside
            .extend(items.map(|item| (item, constraint)));
    }
    let text_views = parts(element).into_iter();
    let text_views =
        text_views.filter(|part| part.name == "textView" && element.name != "tableView");
    let held = text_views.filter_map(|view| Some((view.attribute("id")?, element)));
    scope.text_view_holders.extend(held);
    let cells = table::sections(element).iter().flat_map(table::cells);
    let context = graph.context;
    let children = parts(element).into_iter().chain(cells);
    context.try_each(children, |child| declare(graph, child, scope))
}

/// The views the document has inside a view, in the order the view has them.
fn parts(element: &Element) -> Vec<&Element> {
    match element.name.as_str() {
        "tableView" => {
            let bars = table::bars(element).rev();
            bars.chain(picker::refresh_control_of(element)).collect()
        }
        "tableViewCell" => element
            .child("tableViewCellContentView")
            .into_iter()
            .collect(),
        "collectionViewCell" => collection::content_view(element).into_iter().collect(),
        "visualEffectView" => effect::content_view(element).into_iter().collect(),
        "collectionView" => background::of(element).into_iter().collect(),
        _ => subviews(element).iter().collect(),
    }
}

/// The stock class of a view.
fn class_of_view(scope: &Scope, element: &Element) -> Result<&'static str, String> {
    let class = class_for_element(&element.name)?;
    let id = element.attribute("id");
    if id.is_some_and(|id| scope.effect_content.contains_key(id)) {
        return Ok("_UIVisualEffectContentView");
    }
    let is_in_cell = id.is_some_and(|id| scope.cell_labels.contains(id));
    Ok(if class == "UILabel" && is_in_cell {
        "UITableViewLabel"
    } else {
        class
    })
}

/// Fill in one view and everything inside it.
fn build_view(
    graph: &mut Graph,
    scope: &Scope,
    element: &Element,
    frame: Frame,
    is_scene_view: bool,
) -> Result<(), String> {
    let object = graph.ids[id_of(element)?];
    let stock_class = class_of_view(scope, element)?;
    let parts = parts(element);
    let mut children = parts
        .iter()
        .map(|child| id_of(child).map(|id| graph.ids[id]))
        .collect::<Result<Vec<_>, _>>()?;
    if element.name == "tableViewCell" {
        if let Some(configuration) = list_content::of(element) {
            children.push(list_content::view(graph, element, configuration, frame)?);
        }
        children.push(table::separator(graph, element, frame)?);
    }
    let is_plain = ["view", "scrollView", "stackView", "glkView"].contains(&element.name.as_str());
    let has_guides = is_scene_view && is_plain;
    // `ibtool` has it for a header or a footer of a collection view too.
    let is_bar = element.name == "collectionReusableView" && scope.is_root(element);
    // And for a view beside the controller.
    let is_beside = is_beside(graph, scope, element);
    let can_have_safe_area = has_guides || is_bar || (is_beside && is_plain);
    let has_safe_area =
        safe_area(element).is_some() || (can_have_safe_area && graph.context.uses_safe_areas());
    let has_old_guides = has_guides && !graph.context.is_xib();
    let guides = match scope.scene.filter(|_| has_old_guides) {
        Some(scene) => {
            let is_enough = has_safe_area && !graph.context.is_for_old_guides();
            guides::build(graph, scene, object, is_enough)?
        }
        None => collection::built(graph, element)?,
    };
    let absent = variation::absent_views(graph.context.size_classes, element)?;
    let absent: Vec<usize> = absent
        .iter()
        .filter_map(|id| graph.ids.get(*id).copied())
        .collect();
    let mut installed_views = children.clone();
    let refresh = picker::refresh_control_of(element).map(id_of).transpose()?;
    let refresh = refresh.map(|id| graph.ids[id]);
    installed_views.retain(|view| !absent.contains(view) && Some(*view) != refresh);
    let segments = picker::segments(graph, element)?;
    let drawn_segments = picker::drawn(element, &segments)?;
    let (mut attributes, held) = view_attributes(
        graph,
        scope,
        element,
        frame,
        object,
        match element.name.as_str() {
            // Its content view has a place of its own.
            "visualEffectView" => &[],
            "segmentedControl" => &drawn_segments,
            _ => &installed_views,
        },
        &guides,
    )?;
    runtime_attributes(graph, element, object)?;
    let mut first = Vec::from_iter(refresh);
    match element.name.as_str() {
        "label" => label_attributes(graph, element, &mut attributes)?,
        "button" => button_attributes(graph, element, &mut attributes)?,
        "textField" => text_field_attributes(graph, element, &mut attributes)?,
        "imageView" => image_view_attributes(graph, element, &mut attributes)?,
        "tableView" => table::attributes(graph, scope, element, &mut attributes)?,
        "tableViewCell" => {
            let content = children[0];
            table::cell_attributes(graph, element, content, frame, &mut attributes)?;
        }
        "collectionView" => collection::attributes(graph, scope, element, &mut attributes)?,
        "collectionViewCell" | "collectionReusableView" => {
            collection::reusable_attributes(graph, element, &mut attributes)?;
        }
        "scrollView" => scroll::attributes(graph, element, &mut attributes)?,
        "textView" => input::text_view(graph, scope, element, &mut attributes)?,
        "searchBar" => input::search_bar(graph, element, &mut attributes)?,
        "stackView" => stack::attributes(graph, element, &installed_views, &mut attributes)?,
        "navigationBar" | "tabBar" | "toolbar" => {
            (first, children) = bar_items::bar(graph, element, object, &mut attributes)?;
        }
        "visualEffectView" => effect::attributes(graph, element, &mut attributes)?,
        name if framework::class(name).is_some() => {
            framework::attributes(graph, element, &mut attributes)?;
        }
        _ => controls::attributes(graph, element, &segments, &mut attributes)?,
    }
    let own_constraints = variation::own_constraints(graph, element, &scope.presence)?;
    let in_bar = bar_items::views(bar_items::held(element));
    let in_bar = in_bar.into_iter().map(|view| Ok(graph.ids[id_of(view)?]));
    let in_bar = in_bar.collect::<Result<Vec<_>, String>>()?;
    let content = effect::content_view(element);
    let shown = content
        .map(|content| shown_in(graph, content))
        .transpose()?
        .unwrap_or_default();
    installed_views.extend(&in_bar);
    installed_views.extend(&shown);
    let kind = match element.name.as_str() {
        "visualEffectView" => variation::Kind::Effect,
        "tableViewCellContentView" => variation::Kind::CellContent,
        "view" if scope.collection_content.contains(id_of(element)?) => {
            variation::Kind::OldCellContent
        }
        _ if scope.effect_content.contains_key(id_of(element)?) => variation::Kind::EffectContent,
        _ => variation::Kind::Plain,
    };
    let can_hold = variation::Held {
        views: match in_bar.is_empty() {
            true => [&*children, &*shown].concat(),
            false => in_bar,
        },
        installed_views,
        constraints: held,
        installed: own_constraints.installed.clone(),
        kind,
    };
    variation::view(graph, scope, element, can_hold)?;
    name_class(graph, element, stock_class, &mut attributes);
    graph.fill(object, attributes);

    // `ibtool` lists an empty guide for the view of a scene that can use the safe area, and
    // for each guide that any view declares, whether or not a constraint uses it.
    let mut contents = Vec::new();
    for guide in view_guides::of(element) {
        let own = graph.ids.get(id_of(guide.element)?);
        let listed = own.map(|own| graph.listed_instead[own]);
        contents.push(match listed {
            Some(listed) => listed,
            None => view_guides::listed(graph, guide.kind, scope.unnamed),
        });
    }
    if has_safe_area && safe_area(element).is_none() {
        contents.push(view_guides::listed(graph, Kind::SafeArea, scope.unnamed));
    }
    if element.name == "visualEffectView" {
        // What the content view shows is beside it.
        contents.splice(..0, children.drain(..));
        contents.extend(shown);
    }
    contents.extend(first);
    let before = contents.len();
    contents.extend(&own_constraints.listed);
    graph.absent.extend(own_constraints.absent);
    graph.absent.extend(absent);
    let own_constraints = contents.len() - before;
    contents.extend(&guides.guides);
    match element.name.as_str() {
        "tableViewCell" if list_content::of(element).is_none() => {
            let mut cell = table::cell_contents(graph, element)?;
            let after_guides = cell.split_off(table::before_guides(graph, element)?);
            let views = contents.len() - own_constraints;
            contents.splice(views..views, after_guides);
            contents.splice(..0, cell);
        }
        "tableViewCell" => {}
        "collectionView" => {
            let layout = collection::layout_of(element).map(id_of).transpose()?;
            let layout = layout.map(|id| graph.ids[id]);
            contents.splice(..0, children.into_iter().chain(layout));
        }
        _ => contents.extend(children),
    }
    if let Some(menu) = menu::of(element) {
        contents.push(graph.ids[id_of(menu)?]);
    }
    if let Some((storage, is_of_accessory)) = previewing::storage_of(graph, element)? {
        // The objects of a cell go by the names of the properties.
        let is_cell = element.name == "tableViewCell" && list_content::of(element).is_none();
        let position = match (is_of_accessory, is_cell) {
            (true, _) => 0,
            (false, true) => table::before_guides(graph, element)?,
            (false, false) => contents.len(),
        };
        contents.insert(position, storage);
    }
    graph.contents.insert(object, contents);
    let context = graph.context;
    context.try_each(parts, |child| {
        let frame = match element.name.as_str() {
            "tableView" => table::bar_frame(graph.context, element, child)?,
            _ => graph.context.frame_of(child),
        };
        build_view(graph, scope, child, frame, false)
    })?;
    if element.name == "collectionViewCell" {
        collection::list_contents(graph, element)?;
    }
    Ok(())
}

/// The views in a view that are there where the lists of the size classes are not read.
fn shown_in(graph: &Graph, element: &Element) -> Result<Vec<usize>, String> {
    let absent = variation::absent_views(graph.context.size_classes, element)?;
    let views = parts(element).into_iter().map(id_of);
    let views = views.filter(|id| !id.as_ref().is_ok_and(|id| absent.contains(id)));
    views.map(|id| Ok(graph.ids[id?])).collect()
}

/// What every kind of view carries, and the constraints this one holds.
fn view_attributes(
    graph: &mut Graph,
    scope: &Scope,
    element: &Element,
    (x, y, width, height): Frame,
    object: usize,
    children: &[usize],
    guides: &Built,
) -> Result<(Attributes, Vec<usize>), String> {
    let id = id_of(element)?;
    let is = |name: &str, value: &str| element.attribute(name) == Some(value);

    // A view's bounds are its size; where it sits is its centre.
    let mut attributes = Attributes::new();
    if (width, height) != (0.0, 0.0) {
        attributes.push(("UIBounds", rect(0.0, 0.0, width.abs(), height.abs())));
    }
    let centre = (x + width / 2.0, y + height / 2.0);
    if centre != (0.0, 0.0) {
        attributes.push(("UICenter", point(centre.0, centre.1)));
    }

    let subviews = [children, &guides.guides].concat();
    if !subviews.is_empty() {
        let array = graph.collection("NSMutableArray", &subviews);
        attributes.push(("UISubviews", at(array)));
    }
    let background = match colour_of(graph, element, "backgroundColor")? {
        None if element.name == "tableView" && !variation::changes(element, "backgroundColor") => {
            table::background(graph, element)
        }
        None if framework::is_scene_kit(element) => Some(white(graph)),
        background => background,
    };
    attributes.extend(background.map(|colour| ("UIBackgroundColor", at(colour))));
    attributes.push(("UIDeepDrawRect", Value::Empty));
    let is_symbol = element
        .child("preferredSymbolConfiguration")
        .is_some_and(asks_for_a_symbol)
        && ["image", "highlightedImage"].iter().any(|key| {
            element.attribute(key).is_some() || keyed(element, "imageReference", key).is_some()
        });
    // A search bar goes by what is behind it, whatever the document says.
    let is_opaque = match element.name.as_str() {
        "navigationBar" | "searchBar" => is("translucent", "NO"),
        _ if framework::is_sprite_kit(element) => !is("allowsTransparency", "YES"),
        _ => !is("opaque", "NO") && !is_symbol,
    };
    if is_opaque {
        attributes.push(("UIOpaque", Value::Empty));
    }
    let is_hidden = match element.name.as_str() {
        // This one shows or hides itself when it stops, whatever the document says.
        "activityIndicatorView" if !is("animating", "YES") => is("hidesWhenStopped", "YES"),
        _ => is("hidden", "YES"),
    };
    if is_hidden {
        attributes.push(("UIHidden", Value::Empty));
    }
    if let Some(tag) = number_attribute(element, "tag")?.filter(|tag| *tag != 0.0) {
        attributes.push(("UITag", number(tag as i64)));
    }
    if is("userInteractionEnabled", "NO") {
        attributes.push(("UIUserInteractionDisabled", Value::Empty));
    }
    if is("multipleTouchEnabled", "YES") {
        attributes.push(("UIMultipleTouchEnabled", Value::Empty));
    }
    if !is("autoresizesSubviews", "NO") {
        attributes.push(("UIAutoresizeSubviews", Value::Empty));
    }
    // Auto Layout: whether the frame still counts. A view that constraints place has the
    // mask that changes nothing. The view of a controller has the frame that the controller
    // gives it, unless a constraint says how large it is. Nothing else in the nib places
    // the view of a xib.
    let is_root = scope.is_root(element);
    let is_placed = is("translatesAutoresizingMaskIntoConstraints", "NO")
        && (scope.constrained.contains(id)
            || (is_root && scope.scene.is_none() && !scope.is_in_bar));
    let is_without_frame = if is_root && scope.scene.is_some() {
        has_size(element)
    } else if is_root && scope.is_in_bar {
        false
    } else if is_root && graph.is_of_controllers {
        // Beside a controller, one that Interface Builder removes counts too.
        declared_constraints(element).any(|constraint| is_size_of(element, constraint))
    } else {
        is_placed
            || (scope.collection_content.contains(id)
                && collection::fills_cell(graph.context, element))
    };
    // The mask is a bit field carried in the value itself, not an object.
    let keeps_mask =
        graph.context.is_xib() && !is_root && !layout::is_old(graph.context.minimum_os);
    let mask = if is_placed && !keeps_mask {
        FIXED
    } else {
        autoresizing(element)
    };
    if mask != 0 {
        attributes.push(("UIAutoresizingMask", Value::Small(mask)));
    }
    if element.name == "visualEffectView" || scope.effect_content.contains_key(id) {
        attributes.push(("UIShouldNotAdaptToMaterials", Value::Empty));
    }
    // A segmented control shows that it is off by its alpha.
    let is_dimmed = element.name == "segmentedControl" && is("enabled", "NO");
    let alpha = number_attribute(element, "alpha")?;
    if let Some(alpha) = is_dimmed.then_some(0.5).or(alpha) {
        attributes.push(("UIAlpha", Value::Number(alpha as f32)));
    }
    if let Some(stretch) = keyed(element, "rect", "contentStretch") {
        let part = |name| Ok::<_, String>(number_attribute(stretch, name)?.unwrap_or(0.0));
        let stretch = [part("x")?, part("y")?, part("width")?, part("height")?];
        // The whole view is what it has without the setting.
        let mut sides = stretch.into_iter().zip([0.0, 0.0, 1.0, 1.0]);
        if !sides.all(|(side, whole)| same(side, whole)) {
            let [x, y, width, height] = stretch;
            attributes.push(("UIContentStretch", rect(x, y, width, height)));
        }
    }
    if is("clearsContextBeforeDrawing", "NO") {
        attributes.push(("UIClearsContextBeforeDrawing", Value::Flag));
    }
    let content_mode = element.attribute("contentMode").and_then(content_mode);
    if let Some(content_mode @ 1..) = content_mode {
        attributes.push(("UIContentMode", Value::Small(content_mode)));
    }
    // A text view that does not scroll shows all of its text.
    let is_unclipped = element.name == "textView" && is("scrollEnabled", "NO");
    if is("clipsSubviews", "YES") && !is_unclipped {
        attributes.push(("UIClipsToBounds", Value::Empty));
    }
    let tint_key = match element.name.as_str() {
        // These have it at another place.
        "tabBar" | "refreshControl" => None,
        "segmentedControl" => Some("UISegmentedControlTintColor"),
        _ => Some("UITintColor"),
    };
    if let Some(key) = tint_key {
        let tint = tint(graph, scope, element)?;
        attributes.extend(tint.map(|colour| (key, at(colour))));
    }

    // The constraints this view holds, and its safe area when one of those uses it.
    // `ibtool` does not say it for the background of a collection view.
    let is_background = is("key", "backgroundView");
    if is_without_frame && !is_background {
        attributes.push((
            "UIViewDoesNotTranslateAutoresizingMaskIntoConstraints",
            Value::Empty,
        ));
    }
    let held = constraints(element)
        .map(|element| constraint(graph, element, object))
        .collect::<Result<Vec<_>, _>>()?;
    let installed = variation::own_constraints(graph, element, &scope.presence)?.installed;
    let own = [(&*guides.constraints), &installed].concat();
    if !own.is_empty() {
        let array = graph.collection("NSMutableArray", &own);
        attributes.push(("UIViewAutolayoutConstraints", at(array)));
    }
    if let Some(guide) = safe_area(element) {
        let id = id_of(guide)?;
        let guide = graph.ids[id];
        // An old document has the guide of a content view in the cell, and `ibtool` moves it.
        let is_moved = element.name == "view"
            && scope.collection_content.contains(id_of(element)?)
            && !children.is_empty();
        // The view of a scene keeps the guide of a constraint that is not there now.
        let is_root = scope.is_root(element);
        let mut own = constraints(element).zip(&held);
        let is_used = own.any(|(constraint, object)| {
            let items = [
                constraint.attribute("firstItem"),
                constraint.attribute("secondItem"),
            ];
            items.contains(&Some(id)) && (is_root || installed.contains(object))
        });
        if is_used || is_moved {
            let array = graph.collection("NSMutableArray", &[guide]);
            attributes.push(("UIViewLayoutGuides", at(array)));
        }
    }
    for guide in view_guides::of(element) {
        view_guides::fill(graph, &guide, object)?;
    }
    for (key, kind, unset, stock) in [
        (
            "UIViewContentHuggingPriority",
            "HuggingPriority",
            250.0,
            stock_hugging(element),
        ),
        (
            "UIViewContentCompressionResistancePriority",
            "CompressionResistancePriority",
            750.0,
            (750.0, 750.0),
        ),
    ] {
        let horizontal = number_attribute(element, &format!("horizontal{kind}"))?.unwrap_or(unset);
        let vertical = number_attribute(element, &format!("vertical{kind}"))?.unwrap_or(unset);
        if (horizontal, vertical) != stock {
            let pair = format!("{{{horizontal}, {vertical}}}");
            attributes.push((key, at(graph.string(&pair))));
        }
    }

    margins(element, &mut attributes)?;
    if let Some(identifier) = text_of(element, "restorationIdentifier")? {
        attributes.push(("UIRestorationIdentifier", at(graph.string(&identifier))));
    }
    let semantic = choice(
        element,
        "semanticContentAttribute",
        &[
            "unspecified",
            "playback",
            "spatial",
            "forceLeftToRight",
            "forceRightToLeft",
        ],
    )?;
    attributes.push((
        "UIViewSemanticContentAttribute",
        semantic.unwrap_or(Value::Small(0)),
    ));
    let storage = previewing::storage(graph, element)?;
    attributes.extend(storage);
    attributes.push(("UIViewLargeContentStoredProperties", Value::Nil));
    Ok((attributes, held))
}

/// Whether a view is one of those beside a controller, and not inside one of them.
fn is_beside(graph: &Graph, scope: &Scope, view: &Element) -> bool {
    graph.is_of_controllers && !scope.is_in_bar && scope.is_root(view)
}

/// The tint a view has itself. The view of a controller, a view beside it, and its bars and the
/// views in its items, have the one of the storyboard, unless the document gives them one.
fn tint(graph: &mut Graph, scope: &Scope, element: &Element) -> Result<Option<usize>, String> {
    let is_scene_view = scope.scene.is_some() && scope.is_root(element);
    let is_of_bars = graph.is_of_controllers
        && matches!(
            element.attribute("key"),
            Some("navigationBar" | "toolbar" | "titleView" | "customView")
        );
    let is_own = keyed(element, "color", "tintColor").is_some();
    let id = element.attribute("id");
    let effect = id.and_then(|id| scope.effect_content.get(id));
    if let Some(vibrancy) = effect.and_then(|view| view.child("vibrancyEffect")) {
        return effect::tint(graph, vibrancy).map(Some);
    }
    match graph.context.document {
        Some(document)
            if (is_scene_view || is_of_bars || is_beside(graph, scope, element)) && !is_own =>
        {
            colour_of(graph, document, "tintColor")
        }
        _ => colour_of(graph, element, "tintColor"),
    }
}

/// The white that some views have where the document has no colour.
fn white(graph: &mut Graph) -> usize {
    named_colour(graph, "whiteColor", Components::Grey(1.0), 1.0)
}

/// How firmly a new object of the class keeps to the size of its content, across and
/// down. `ibtool` writes only what differs from that.
fn stock_hugging(element: &Element) -> (f64, f64) {
    match element.name.as_str() {
        "activityIndicatorView"
        | "navigationBar"
        | "pageControl"
        | "pickerView"
        | "searchBar"
        | "stepper"
        | "switch"
        | "tabBar"
        | "toolbar" => (750.0, 750.0),
        "progressView" | "segmentedControl" | "slider" => (250.0, 750.0),
        _ if picker::has_wheels(element) && picker::is_timer(element) => (750.0, 750.0),
        "button"
            if ["detailDisclosure", "infoLight", "infoDark", "contactAdd"]
                .iter()
                .any(|kind| element.attribute("buttonType") == Some(*kind)) =>
        {
            (750.0, 750.0)
        }
        _ => (250.0, 250.0),
    }
}

/// The class an element's `customClass` names, as the runtime knows it: a Swift
/// class is found by its mangled name, which carries its module. A class of the
/// target takes `target_module`, whatever the document last called it.
fn custom_class(element: &Element, target_module: Option<&str>) -> Option<String> {
    let class = element.attribute("customClass")?;
    let named = element.attribute("customModule");
    let module = match element.attribute("customModuleProvider") {
        None | Some("") => named,
        Some(_) => target_module.or(named),
    };
    Some(match module {
        Some(module) => format!("_TtC{}{module}{}{class}", module.len(), class.len()),
        None => class.to_string(),
    })
}

/// The class to list for an object: its own, or the one that the loader swaps for the
/// document's `customClass`.
fn class_of<'a>(element: &Element, stock: &'a str) -> &'a str {
    match element.attribute("customClass") {
        Some(_) => "UIClassSwapper",
        None => stock,
    }
}

/// Name the class the loader makes, when it is not the stock one.
fn name_class(graph: &mut Graph, element: &Element, stock: &str, attributes: &mut Attributes) {
    if let Some(class) = custom_class(element, graph.context.module) {
        attributes.push(("UIClassName", at(graph.string(&class))));
        attributes.push(("UIOriginalClassName", at(graph.string(stock))));
    }
}

/// A numeric attribute, if the element has it.
pub(super) fn number_attribute(element: &Element, name: &str) -> Result<Option<f64>, String> {
    element
        .attribute(name)
        .map(|text| {
            text.parse()
                .map_err(|error| format!("<{}> has {name}=\"{text}\": {error}", element.name))
        })
        .transpose()
}

// ---- Auto Layout ----

/// An attribute a constraint relates: its `NSLayoutAttribute` number, the plain
/// attribute behind a margin one, and which way that margin lies.
fn layout_attribute(name: &str) -> Result<(u8, u8, f64), String> {
    let plain = |number| (number, number, 0.0);
    Ok(match name {
        "left" => plain(1),
        "right" => plain(2),
        "top" => plain(3),
        "bottom" => plain(4),
        "leading" => plain(5),
        "trailing" => plain(6),
        "width" => plain(7),
        "height" => plain(8),
        "centerX" => plain(9),
        "centerY" => plain(10),
        "baseline" => plain(11),
        "firstBaseline" => plain(12),
        "leftMargin" => (13, 1, 1.0),
        "rightMargin" => (14, 2, -1.0),
        "topMargin" => (15, 3, 1.0),
        "bottomMargin" => (16, 4, -1.0),
        "leadingMargin" => (17, 5, 1.0),
        "trailingMargin" => (18, 6, -1.0),
        "centerXWithinMargins" => (19, 9, 1.0),
        "centerYWithinMargins" => (20, 10, 1.0),
        other => {
            return Err(format!(
                "Interface Builder has no layout attribute '{other}'. The last baseline is \
                 'baseline'"
            ));
        }
    })
}

/// Fill in one constraint; `owner` is the view that holds it, which is what a
/// constraint relates when it names no first item.
///
/// Every attribute is written twice. The `V2` keys carry what the storyboard
/// says; the plain ones say the same without margins, for a system that has none.
fn constraint(graph: &mut Graph, element: &Element, owner: usize) -> Result<usize, String> {
    let id = id_of(element)?;
    let name = |key| element.attribute(key);
    let item = |graph: &Graph, item: &str| {
        graph.ids.get(item).copied().ok_or_else(|| {
            format!("the constraint {id} refers to {item}, which is not supported yet")
        })
    };

    let first = match name("firstItem") {
        Some(first) => item(graph, first)?,
        None => owner,
    };
    let attribute = name("firstAttribute")
        .ok_or_else(|| format!("the constraint {id} has no firstAttribute"))?;
    let (attribute, plain, side) = layout_attribute(attribute)?;
    let mut plain_offset = -side * graph.margin(first, plain);
    let mut related = vec![first];
    let mut attributes = vec![
        ("NSFirstItem", at(first)),
        ("NSFirstAttributeV2", Value::Small(attribute)),
        ("NSFirstAttribute", Value::Small(plain)),
    ];
    match name("relation") {
        None | Some("equal") => {}
        Some("lessThanOrEqual") => attributes.push(("NSRelation", number(-1))),
        Some("greaterThanOrEqual") => attributes.push(("NSRelation", number(1))),
        Some(other) => return Err(format!("the constraint {id} has the relation '{other}'")),
    }
    if let Some(text) = name("multiplier") {
        // `ibtool` takes 1 for what it cannot read: see `warnings`.
        let multiplier = ratio(text).unwrap_or(1.0);
        if !same(multiplier.into(), 1.0) {
            attributes.push(("NSMultiplier", Value::Double(multiplier.into())));
        }
    }
    if let Some(second) = name("secondItem") {
        let attribute = name("secondAttribute")
            .ok_or_else(|| format!("the constraint {id} has no secondAttribute"))?;
        let (attribute, plain, side) = layout_attribute(attribute)?;
        let second = item(graph, second)?;
        plain_offset += side * graph.margin(second, plain);
        related.push(second);
        attributes.push(("NSSecondItem", at(second)));
        attributes.push(("NSSecondAttributeV2", Value::Small(attribute)));
        attributes.push(("NSSecondAttribute", Value::Small(plain)));
    }

    // Standard spacing is a name the system resolves; the number beside it is
    // only what the canvas shows.
    let own = variation::with_constant(graph.context.size_classes, element)?;
    let symbolic = match (own.attribute("symbolic"), own.attribute("symbolType")) {
        (None, None) => false,
        (Some("YES"), None) | (_, Some("standard")) => true,
        _ => {
            return Err(format!(
                "the constraint {id} uses spacing that is not supported yet"
            ));
        }
    };
    let constant = if symbolic {
        attributes.push(("NSSymbolicConstant", at(graph.string("NSSpace"))));
        0.0
    } else {
        number_attribute(own, "constant")?.unwrap_or(0.0)
    };
    if constant != 0.0 {
        attributes.push(("NSConstantV2", Value::Double(constant)));
    }
    attributes.push(("NSShouldBeArchived", Value::Empty));
    match number_attribute(element, "priority")? {
        None | Some(1000.0) => {}
        Some(priority) => attributes.push(("NSPriority", number(priority as i64))),
    }
    if let Some(identifier) = name("identifier") {
        attributes.push(("NSLayoutIdentifier", at(graph.string(identifier))));
    }
    if constant + plain_offset != 0.0 {
        attributes.push(("NSConstant", Value::Double(constant + plain_offset)));
    }

    name_class(graph, element, "NSLayoutConstraint", &mut attributes);

    let object = graph.ids[id];
    // The nib lists what a constraint further out relates before its siblings.
    for item in &mut related {
        *item = graph.listed_instead.get(item).copied().unwrap_or(*item);
    }
    graph.contents.insert(object, related);
    graph.fill(object, attributes);
    variation::constraint(graph, element, object)?;
    Ok(object)
}

/// A multiplier: a number, a ratio such as `16:9` or `1/3`, or a percentage. `ibtool` keeps
/// it to single precision, and reads only digits above zero: not `-1`, `.5` or `1e2`.
fn ratio(text: &str) -> Option<f32> {
    let number = |text: &str| {
        let text = text.trim();
        let (whole, fraction) = text.split_once('.').unwrap_or((text, "0"));
        let is_digits = |it: &str| !it.is_empty() && it.bytes().all(|it| it.is_ascii_digit());
        let is_zero = text.bytes().all(|it| matches!(it, b'0' | b'.'));
        if !is_digits(whole) || !is_digits(fraction) || is_zero {
            return None;
        }
        text.parse::<f32>().ok()
    };
    if let Some((width, height)) = text.split_once([':', '/']) {
        return Some(number(width)? / number(height)?);
    }
    match text.trim().strip_suffix('%') {
        Some(percentage) => Some(number(percentage)? / 100.0),
        None => number(text),
    }
}

/// A constraint of the system, which makes an attribute of two objects equal.
fn system_constraint(
    graph: &mut Graph,
    name: &str,
    attribute: u8,
    first: usize,
    second: usize,
) -> usize {
    let identifier = graph.string(name);
    graph.add(
        "NSLayoutConstraint",
        vec![
            ("NSFirstItem", at(first)),
            ("NSFirstAttributeV2", Value::Small(attribute)),
            ("NSFirstAttribute", Value::Small(attribute)),
            ("NSSecondItem", at(second)),
            ("NSSecondAttributeV2", Value::Small(attribute)),
            ("NSSecondAttribute", Value::Small(attribute)),
            ("NSShouldBeArchived", Value::Flag),
            ("NSLayoutIdentifier", at(identifier)),
        ],
    )
}

// ---- What each kind of view carries ----

/// The element name that stands for a stock class.
fn class_for_element(name: &str) -> Result<&'static str, String> {
    Ok(match name {
        "view" | "containerView" => "UIView",
        "label" => "UILabel",
        "button" => "UIButton",
        "textField" => "UITextField",
        "imageView" => "UIImageView",
        "tableView" => "UITableView",
        "collectionView" => "UICollectionView",
        "collectionReusableView" => "UICollectionReusableView",
        "collectionViewCell" => "UICollectionViewCell",
        "collectionViewCellContentView" => "UIView",
        "tableViewCell" => "UITableViewCell",
        "tableViewCellContentView" => "UITableViewCellContentView",
        "scrollView" => "UIScrollView",
        "textView" => "UITextView",
        "searchBar" => "UISearchBar",
        "navigationBar" => "UINavigationBar",
        "tabBar" => "UITabBar",
        "toolbar" => "UIToolbar",
        "stackView" => "UIStackView",
        "control" => "UIControl",
        "switch" => "UISwitch",
        "slider" => "UISlider",
        "stepper" => "UIStepper",
        "progressView" => "UIProgressView",
        "pageControl" => "UIPageControl",
        "segmentedControl" => "UISegmentedControl",
        "datePicker" => "UIDatePicker",
        "pickerView" => "UIPickerView",
        "colorWell" => "UIColorWell",
        "pasteControl" => "UIPasteControl",
        "refreshControl" => "UIRefreshControl",
        "activityIndicatorView" => "UIActivityIndicatorView",
        "visualEffectView" => "UIVisualEffectView",
        other => match framework::class(other) {
            Some(class) => class,
            None => return Err(format!("<{other}> is not supported yet")),
        },
    })
}

/// The mask of a view that keeps its size and its distance to the top and the left.
const FIXED: u8 = 4 | 32;

/// A view's autoresizing mask. One that says nothing keeps its place from the top
/// left, which is what Interface Builder draws.
fn autoresizing(element: &Element) -> u8 {
    match (element.name.as_str(), element.attribute("key")) {
        ("tabBar", Some("tabBar")) => return 2 | 8,
        ("navigationBar", Some("navigationBar")) => return 2,
        _ => {}
    }
    let Some(mask) = element.child("autoresizingMask") else {
        return FIXED;
    };
    // The bits of `UIView.AutoresizingMask`.
    let mask = [
        ("flexibleMinX", 1),
        ("widthSizable", 2),
        ("flexibleMaxX", 4),
        ("flexibleMinY", 8),
        ("heightSizable", 16),
        ("flexibleMaxY", 32),
    ]
    .into_iter()
    .filter(|(name, _)| mask.attribute(name) == Some("YES"))
    .map(|(_, bit)| bit)
    .sum();
    match (element.name.as_str(), mask) {
        ("toolbar", 0) => 2 | 8,
        (_, mask) => mask,
    }
}

fn label_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let is = |name: &str| element.attribute(name) == Some("YES");
    let is_attributed = is("usesAttributedText");
    let attributed = match is_attributed {
        true => attributed_text(graph, element, "attributedText")?,
        false => None,
    };
    let text = match &attributed {
        Some(attributed) => Some(graph.string(&attributed.text())),
        None if is_attributed => None,
        None => match text_of(element, "text")? {
            Some(text) => Some(graph.text(element, "text", &text)?),
            None => None,
        },
    };
    let text = text.map_or(Value::Nil, at);
    attributes.push(("UIText", text));
    if is("adjustsFontForContentSizeCategory") {
        attributes.push(("UIAdjustsFontForContentSizeCategory", Value::Empty));
    }
    if is("showsExpansionTextWhenTruncated") {
        attributes.push(("UIShowsExpansionTextWhenTruncated", Value::Empty));
    }
    let (font, colour) = match &attributed {
        Some(text) => (
            at(match text.first("NSFont") {
                Some(font) => font,
                None => plain_font(graph),
            }),
            text.first_colour(),
        ),
        None if is_attributed => (Value::Nil, None),
        None => (
            at(font_object(graph, element.child("fontDescription"), 17.0)?),
            colour_of(graph, element, "textColor")?,
        ),
    };
    attributes.push(("UIFont", font));
    let colour = colour.unwrap_or_else(|| label_colour(graph));
    attributes.push(("UITextColor", at(colour)));
    if !is_nil(element, "highlightedColor") {
        let highlighted = match colour_of(graph, element, "highlightedColor")? {
            Some(colour) => colour,
            None => black(graph),
        };
        attributes.push(("UIHighlightedColor", at(highlighted)));
    }
    if let Some(colour) = colour_of(graph, element, "shadowColor")? {
        attributes.push(("UIShadowColor", at(colour)));
    }
    let offset = size_of(element, "shadowOffset")?.unwrap_or(point(0.0, -1.0));
    if offset != point(0.0, 0.0) {
        attributes.push(("UIShadowOffset", offset));
    }
    if let Some(lines) = number_attribute(element, "numberOfLines")? {
        attributes.push(("UINumberOfLines", number(lines as i64)));
    }
    match element.attribute("baselineAdjustment") {
        Some("alignBaselines") => {}
        Some("none") => attributes.push(("UIBaselineAdjustment", Value::Small(2))),
        _ => attributes.push(("UIBaselineAdjustment", Value::Small(1))),
    }
    let mut minimum_scale = None;
    if element.attribute("adjustsFontSizeToFit") != Some("NO") {
        attributes.push(("UIAdjustsFontSizeToFit", Value::Empty));
        // The document gives either; the label wants both.
        let size = match &attributed {
            Some(text) => text.font_size(graph).unwrap_or(17.0),
            None if is_attributed => 17.0,
            None => font_size(element.child("fontDescription"), 17.0)?,
        };
        let scale = number_attribute(element, "minimumScaleFactor")?.filter(|scale| *scale > 0.0);
        let minimum = number_attribute(element, "minimumFontSize")?.filter(|size| *size > 0.0);
        minimum_scale = scale.or(minimum.map(|minimum| minimum / size));
        // Without a font there is no size to scale.
        let has_font = !is_attributed || attributed.is_some();
        // Interface Builder has a scaled size in quarters of a point.
        let quarters = |scale: f64| (f64::from(scale as f32) * size * 4.0).round() / 4.0;
        let scaled = scale.map(|scale| has_font.then(|| quarters(scale)));
        if let Some(size) = scaled.unwrap_or(minimum).filter(|size| *size > 0.0) {
            attributes.push(("UIMinimumFontSize", Value::Number(size as f32)));
        }
    }
    let line_break = match element.attribute("lineBreakMode") {
        Some("wordWrap") => 0,
        Some("characterWrap") => 1,
        Some("clip") => 2,
        Some("headTruncation") => 3,
        Some("middleTruncation") => 5,
        _ => 4,
    };
    if line_break != 4 {
        attributes.push(("UILineBreakMode", Value::Small(line_break)));
    }
    let strategy = keyed(element, "lineBreakStrategy", "lineBreakStrategy")
        .filter(|strategy| strategy.attribute("standard") != Some("YES"))
        .map(|strategy| {
            let bit = |name, bit| u8::from(strategy.attribute(name) == Some("YES")) * bit;
            bit("pushOut", 1) | bit("hangulWordPriority", 2)
        });
    attributes.extend(strategy.map(|bits| ("UILineBreakStrategy", Value::Small(bits))));
    let alignment = match &attributed {
        Some(text) => text.alignment().unwrap_or(4),
        None if is_attributed => 0,
        None => text_alignment(element),
    };
    attributes.push(("UITextAlignment", Value::Small(alignment)));
    if element.attribute("enabled") == Some("NO") {
        attributes.push(("UIEnabled", Value::Flag));
    }
    if let Some(text) = &attributed {
        let text = text.label_object(graph, element, line_break, strategy)?;
        attributes.push(("UIAttributedText", at(text)));
    }
    if is("enablesMarqueeWhenAncestorFocused") {
        attributes.push(("UIEnablesMarqueeWhenAncestorFocused", Value::Empty));
    }
    if let Some(scale) = minimum_scale {
        attributes.push(("UIMinimumScaleFactor", Value::Number(scale as f32)));
    }
    if is("adjustsLetterSpacingToFitWidth") {
        attributes.push(("UIAdjustsLetterSpacingToFit", Value::Empty));
    }
    if let Some(width) =
        number_attribute(element, "preferredMaxLayoutWidth")?.filter(|width| *width > 0.0)
    {
        attributes.push(("UIPreferredMaxLayoutWidth", Value::Number(width as f32)));
    }
    attributes.push((
        "UIDisableUpdateTextColorOnTraitCollectionChange",
        if is_attributed || is_nil(element, "textColor") {
            Value::Flag
        } else {
            Value::Empty
        },
    ));
    if element.attribute("sizingRule") == Some("oversize") {
        attributes.push(("UILetterformAwareSizingRule", Value::Small(1)));
    }
    Ok(())
}

/// `textAlignment`, as `NSTextAlignment`'s numbers.
fn text_alignment(element: &Element) -> u8 {
    match element.attribute("textAlignment") {
        Some("center") => 1,
        Some("right") => 2,
        Some("justified") => 3,
        Some("natural") => 4,
        _ => 0,
    }
}

/// What every control has: its state, where its content sits, and what it shows.
fn control_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    for (name, value, key) in [
        ("highlighted", "YES", "UIHighlighted"),
        ("selected", "YES", "UISelected"),
        ("enabled", "NO", "UIDisabled"),
    ] {
        if element.attribute(name) == Some(value) {
            attributes.push((key, Value::Empty));
        }
    }
    let vertical = choice(
        element,
        "contentVerticalAlignment",
        &["center", "top", "bottom", "fill"],
    )?;
    if let Some(alignment) = vertical {
        attributes.push(("UIContentVerticalAlignment", alignment.clone()));
        attributes.push(("UIContentVerticalAlignment2", alignment));
    }
    let horizontal = choice(
        element,
        "contentHorizontalAlignment",
        &["center", "left", "right", "fill", "leading", "trailing"],
    )?;
    // In the middle, the date goes to the right.
    let horizontal = horizontal.or(picker::is_compact(element).then_some(Value::Small(5)));
    attributes.extend(horizontal.map(|alignment| ("UIContentHorizontalAlignment", alignment)));
    let is = |name: &str| element.attribute(name) == Some("YES");
    let has_pointer = match element.name.as_str() {
        "button" => is("pointerInteraction"),
        name => name == "segmentedControl",
    };
    if has_pointer {
        attributes.push(("UIPointerInteractionEnabled", Value::Empty));
    }
    if is("showsMenuAsPrimaryAction") {
        attributes.push(("UIContextMenuIsPrimary", Value::Empty));
    }
    if let Some(tip) = text_of(element, "toolTip")? {
        attributes.push(("UIToolTip", at(graph.string(&tip))));
    }
    Ok(())
}

fn button_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let is = |name: &str| element.attribute(name) == Some("YES");
    control_attributes(graph, element, attributes)?;

    let kind = match element.attribute("buttonType") {
        Some("custom") | None => 0,
        Some("system" | "roundedRect") => 1,
        Some("detailDisclosure") => 2,
        Some("infoLight") => 3,
        Some("infoDark") => 4,
        Some("contactAdd") => 5,
        Some("plain") => 6,
        Some("close") => 7,
        Some(other) => return Err(format!("the button type '{other}' is not supported yet")),
    };
    // The others draw a symbol of their own, and have no text.
    let has_title = matches!(kind, 0 | 1 | 6);
    // With a configuration, the titles and the font of the button itself are not used.
    let configuration = keyed(element, "buttonConfiguration", "configuration");
    if has_title && kind != 6 && configuration.is_none() {
        let content = button_content(graph, element)?;
        attributes.extend(content.map(|content| ("UIButtonStatefulContent", at(content))));
    }
    let line_break = choice(
        element,
        "lineBreakMode",
        &[
            "wordWrap",
            "characterWrap",
            "clip",
            "headTruncation",
            "tailTruncation",
            "middleTruncation",
        ],
    )?;
    match (line_break, element.attribute("lineBreakMode")) {
        (_, None | Some("middleTruncation")) => {}
        (mode, Some(_)) => {
            attributes.push(("UILineBreakMode", mode.unwrap_or(Value::Small(0))));
        }
    }
    if is("reversesTitleShadowWhenHighlighted") {
        attributes.push(("UIReversesTitleShadowWhenHighlighted", Value::Empty));
    }
    if is("showsTouchWhenHighlighted") {
        attributes.push(("UIShowsTouchWhenHighlighted", Value::Empty));
    }
    if element.attribute("adjustsImageWhenHighlighted") != Some("NO") {
        attributes.push(("UIAdjustsImageWhenHighlighted", Value::Empty));
    }
    if element.attribute("adjustsImageWhenDisabled") != Some("NO") {
        attributes.push(("UIAdjustsImageWhenDisabled", Value::Empty));
    }
    if kind != 0 {
        attributes.push(("UIButtonType", Value::Small(kind)));
    }
    if is("adjustsImageSizeForAccessibilityContentSizeCategory") {
        attributes.push((
            "UIAdjustsImageSizeForAccessibilityContentSizeCategory",
            Value::Empty,
        ));
    }
    if has_title && configuration.is_none() {
        let size = title_size(graph.context, element);
        let font = font_object(graph, element.child("fontDescription"), size)?;
        attributes.push(("UIFont", at(font)));
    }
    let role = choice(
        element,
        "role",
        &["normal", "primary", "cancel", "destructive"],
    )?;
    attributes.extend(role.map(|role| ("UIButtonRole", role)));
    for (name, key) in [
        ("contentEdgeInsets", "UIContentEdgeInsets"),
        ("titleEdgeInsets", "UITitleEdgeInsets"),
    ] {
        attributes.extend(inset(element, name)?.map(|inset| (key, inset)));
    }
    let shadow = size_of(element, "titleShadowOffset")?;
    attributes.extend(shadow.map(|offset| ("UITitleShadowOffset", offset)));
    let inset = inset(element, "imageEdgeInsets")?;
    attributes.extend(inset.map(|inset| ("UIImageEdgeInsets", inset)));
    let style = choice(
        element,
        "preferredBehavioralStyle",
        &["automatic", "pad", "mac"],
    )?;
    attributes.extend(style.map(|style| ("UIBehavioralStyle", style)));
    if is("springLoaded") {
        attributes.push(("UISpringLoaded", Value::Empty));
    }
    if let Some(menu) = menu::of(element) {
        attributes.push(("UIButtonMenu", at(menu::object(graph, menu, element)?)));
    }
    if is("changesSelectionAsPrimaryAction") {
        attributes.push(("UIButtonChangesSelectionAsPrimaryAction", Value::Empty));
    }
    let configuration = match configuration {
        Some(configuration) => at(button_configuration(graph, element, configuration)?),
        None => Value::Nil,
    };
    attributes.push(("UIButtonConfiguration", configuration));
    Ok(())
}

/// The look of a button in one of the four styles: plain, gray, tinted and filled.
fn button_configuration(
    graph: &mut Graph,
    button: &Element,
    element: &Element,
) -> Result<usize, String> {
    if element.attribute("style").is_none() {
        return Err("a <buttonConfiguration> without a style is not supported".to_string());
    }
    let pick = |name, choices: &[&str]| {
        choice(element, name, choices).map(|value| value.unwrap_or(Value::Small(0)))
    };
    let style = pick("style", &["plain", "gray", "tinted", "filled"])?;
    let corners = match element.attribute("cornerStyle") {
        Some("fixed") => number(-1),
        _ => pick(
            "cornerStyle",
            &["dynamic", "small", "medium", "large", "capsule"],
        )?,
    };
    let size = pick("buttonSize", &["medium", "small", "mini", "large"])?;
    // What UIKit gives a button with these settings. It works them out again when it
    // draws the button, because the document does not set them.
    let radius = match (&size, &corners) {
        (Value::Small(1 | 2), _) => 14.0,
        (Value::Small(3), Value::Small(0)) => 25.0,
        (Value::Small(3), _) => 25.0 * 0.35,
        (_, Value::Small(0)) => 17.0,
        _ => 17.0 * 0.35,
    };
    let base = read_colour(graph, element, "baseBackgroundColor")?;
    let tint = read_colour(graph, button, "tintColor")?;
    // The tint is behind the button whatever the style, and wins over the base colour. Two
    // that are equal are one object, which stays as it is unless the system names it.
    let is_base = tint == base && !matches!(tint, Some((ColourName::System(_), _)));
    let colour = match (tint.filter(|_| !is_base), base, &style) {
        (Some((_, tint)), ..) => Colour {
            alpha: 0.18,
            ..tint
        },
        (None, Some((_, base)), _) => base,
        (None, None, style) => {
            let (rgb, alpha) = match style {
                Value::Small(1) => ([120.0, 120.0, 128.0], 0.16),
                Value::Small(2) => ([0.0, 136.0, 255.0], 0.18),
                _ => ([0.0, 136.0, 255.0], 1.0),
            };
            Colour {
                components: Components::Rgb(rgb.map(|part| part / 255.0)),
                alpha,
            }
        }
    };
    // A plain button has nothing behind it, which its tint can say too.
    let is_plain = style == Value::Small(0) && base.is_none();
    let is_clear = matches!(tint, Some((ColourName::System("clearColor"), _)));
    let own_clear = match is_plain && is_clear {
        true => colour_of(graph, button, "tintColor")?,
        false => None,
    };
    let colour = match own_clear {
        Some(clear) => clear,
        None if is_plain && tint.is_none() => clear(graph),
        None => graph.push("UIColor", colour_attributes(Vec::new(), &colour), false),
    };
    let background = button_background(graph, Some(element), radius, colour)?;

    let mut colour = |name| colour_of(graph, element, name).map(|it| it.map_or(Value::Nil, at));
    let base_background = colour("baseBackgroundColor")?;
    let base_foreground = colour("baseForegroundColor")?;
    let image = image_of(graph, element, "image")?;
    let symbol = symbol_configuration(graph, element, "preferredSymbolConfigurationForImage")?;
    let title = configured_text(
        graph,
        button,
        element,
        "title",
        "titleFontDescription",
        "attributedTitle",
    )?;
    let subtitle = configured_text(
        graph,
        button,
        element,
        "subtitle",
        "subtitleFontDescription",
        "attributedSubtitle",
    )?;
    let placement = match element.attribute("imagePlacement") {
        None | Some("leading") => 2,
        Some("top") => 1,
        Some("bottom") => 4,
        Some("trailing") => 8,
        Some("all") => 15,
        Some(other) => return Err(format!("imagePlacement=\"{other}\" is not supported yet")),
    };
    let padding = |name, default| {
        number_attribute(element, name)
            .map(|padding| Value::Number(padding.unwrap_or(default) as f32))
    };
    let mut attributes = vec![
        ("UIButtonConfigurationButtonStyle", style),
        ("UIButtonConfigurationBackground", at(background)),
        ("UIButtonConfigurationCornerStyle", corners),
        ("UIButtonConfigurationButtonSize", size),
        (
            "UIButtonConfigurationMacIdiomStyle",
            pick(
                "macIdiomStyle",
                &["automatic", "bordered", "borderless", "borderlessTinted"],
            )?,
        ),
        ("UIButtonConfigurationBaseBackgroundColor", base_background),
        ("UIButtonConfigurationBaseForegroundColor", base_foreground),
        ("UIButtonConfigurationImage", image.map_or(Value::Nil, at)),
        (
            "UIButtonConfigurationPreferredSymbolConfigurationForImage",
            symbol.map_or(Value::Nil, at),
        ),
        ("UIButtonConfigurationSymbolContentTransition", Value::Nil),
        (
            "UIButtonConfigurationShowsActivityIndicator",
            truth(element.attribute("showsActivityIndicator") == Some("YES")),
        ),
        ("UIButtonConfigurationTitle", at(title)),
        ("UIButtonConfigurationSubtitle", at(subtitle)),
    ];
    if let Some(insets) = keyed(element, "directionalEdgeInsets", "contentInsets") {
        let mut edges = Vec::new();
        for edge in ["top", "leading", "bottom", "trailing"] {
            edges.push(all_digits(number_attribute(insets, edge)?.unwrap_or(0.0)));
        }
        let insets = graph.string(&format!("{{{}}}", edges.join(", ")));
        attributes.push(("UIButtonConfigurationContentInset", at(insets)));
    }
    attributes.extend([
        (
            "UIButtonConfigurationImagePlacement",
            Value::Small(placement),
        ),
        (
            "UIButtonConfigurationImagePadding",
            padding("imagePadding", 0.0)?,
        ),
        (
            "UIButtonConfigurationTitlePadding",
            padding("titlePadding", 1.0)?,
        ),
        (
            "UIButtonConfigurationTitleAlignment",
            pick(
                "titleAlignment",
                &["automatic", "leading", "center", "trailing"],
            )?,
        ),
    ]);
    Ok(graph.add("UIButtonConfiguration", attributes))
}

/// The size of the system font of a button that has no other font.
fn title_size(context: Context, button: &Element) -> f64 {
    let has_configuration = keyed(button, "buttonConfiguration", "configuration").is_some();
    match button.attribute("buttonType") {
        _ if has_configuration => 16.0,
        _ if context.plug_in < PlugIn::BUTTON_FONTS => 17.0,
        Some("system" | "roundedRect") => 15.0,
        _ => 18.0,
    }
}

/// What is behind a button with a configuration: `colour` and corners of `radius`, unless
/// the document sets its own. The nib says for each setting whether the document did.
fn button_background(
    graph: &mut Graph,
    configuration: Option<&Element>,
    radius: f64,
    colour: usize,
) -> Result<usize, String> {
    let is_button = configuration.is_some();
    let element =
        configuration.and_then(|element| keyed(element, "backgroundConfiguration", "background"));
    let numbers = |name| match element {
        Some(element) => number_attribute(element, name),
        None => Ok(None),
    };
    let (own_colour, stroke, image) = match element {
        Some(element) => (
            colour_of(graph, element, "backgroundColor")?,
            colour_of(graph, element, "strokeColor")?,
            image_of(graph, element, "image")?,
        ),
        None => (None, None, None),
    };
    let own_radius = numbers("cornerRadius")?;
    let outset = numbers("strokeOutset")?;
    let mode = element
        .and_then(|element| element.attribute("imageContentMode"))
        .and_then(content_mode);
    let stroke = stroke.unwrap_or_else(|| clear(graph));
    let insets = at(graph.string("{0, 0, 0, 0}"));
    let zero = || Value::Small(0);
    Ok(graph.add(
        "UIBackgroundConfiguration",
        vec![
            ("customView", Value::Nil),
            ("hasCustomized-customView", Value::Flag),
            ("cornerRadius", Value::Double(own_radius.unwrap_or(radius))),
            ("hasCustomized-cornerRadius", truth(own_radius.is_some())),
            ("maskedCorners", Value::Small(15)),
            ("hasCustomized-maskedCorners", Value::Flag),
            ("backgroundColor", at(own_colour.unwrap_or(colour))),
            ("hasCustomized-backgroundColor", truth(own_colour.is_some())),
            ("backgroundColorTransformerIdentifier", zero()),
            (
                "hasCustomized-backgroundColorTransformerIdentifier",
                Value::Flag,
            ),
            ("visualEffect", Value::Nil),
            ("hasCustomized-visualEffect", Value::Flag),
            ("visualEffectGroupName", Value::Nil),
            ("hasCustomized-visualEffectGroupName", Value::Flag),
            ("visualEffectblurClippingMode", zero()),
            ("image", image.map_or(Value::Nil, at)),
            ("hasCustomized-image", truth(image.is_some())),
            ("imageContentMode", Value::Small(mode.unwrap_or(0))),
            ("hasCustomized-imageContentMode", truth(mode.is_some())),
            ("backgroundInsets", insets),
            ("hasCustomized-backgroundInsets", Value::Flag),
            ("edgesAddingLayoutMarginsToBackgroundInsets", zero()),
            (
                "hasCustomized-edgesAddingLayoutMarginsToBackgroundInsets",
                Value::Flag,
            ),
            ("strokeColor", at(stroke)),
            ("hasCustomized-strokeColor", truth(is_button)),
            ("strokeColorTransformerIdentifier", zero()),
            (
                "hasCustomized-strokeColorTransformerIdentifier",
                Value::Flag,
            ),
            (
                "strokeWidth",
                Value::Double(numbers("strokeWidth")?.unwrap_or(is_button.into())),
            ),
            ("hasCustomized-strokeWidth", truth(is_button)),
            ("strokeOutset", Value::Double(outset.unwrap_or(0.0))),
            ("hasCustomized-strokeOutset", truth(outset.is_some())),
            ("strokeLocation", zero()),
            // The style of a cell in a plain table.
            ("defaultStyle", Value::Small((!is_button).into())),
            (
                "defaultStyle_v2",
                Value::Small(if is_button { 0 } else { 11 }),
            ),
        ],
    ))
}

/// The title or subtitle of a button configuration, with its font.
fn configured_text(
    graph: &mut Graph,
    button: &Element,
    element: &Element,
    key: &str,
    font_key: &str,
    attributed_key: &str,
) -> Result<usize, String> {
    if let Some(text) = attributed_text(graph, element, attributed_key)? {
        if !graph.context.is_base {
            return text.object(graph);
        }
        // `ibtool` keeps only the characters, and does not let them be translated.
        let string = graph.string(&text.text());
        let no_look = graph.collection("NSDictionary", &[]);
        return Ok(graph.add(
            "NSAttributedString",
            vec![("NSString", at(string)), ("NSAttributes", at(no_look))],
        ));
    }
    let text = text_of(element, key)?.unwrap_or_default();
    let string = graph.text(button, &format!("configuration.{key}"), &text)?;
    let mut attributes = vec![("NSString", at(string))];
    if !text.is_empty() {
        let mut entries = Vec::new();
        if let Some(description) = keyed(element, "fontDescription", font_key) {
            entries.push(graph.string("NSFont"));
            entries.push(font_object(graph, Some(description), 17.0)?);
        }
        let entries = graph.collection("NSDictionary", &entries);
        attributes.push(("NSAttributes", at(entries)));
    }
    Ok(graph.add("NSAttributedString", attributes))
}

fn truth(value: bool) -> Value {
    if value { Value::Empty } else { Value::Flag }
}

/// What a button shows in each state: the state's number, then its content. `None` if the
/// document says nothing about any of them.
fn button_content(graph: &mut Graph, element: &Element) -> Result<Option<usize>, String> {
    let mut entries = Vec::new();
    for (name, number) in [
        ("normal", 0),
        ("highlighted", 1),
        ("disabled", 2),
        ("selected", 4),
        ("focused", 8),
    ] {
        let state = element
            .children_named("state")
            .find(|state| state.is_for(name));
        let mut content = Vec::new();
        if let Some(state) = state {
            if let Some(title) = text_of(state, "title")? {
                let title = graph.text(element, &format!("{name}Title"), &title)?;
                content.push(("UITitle", at(title)));
            }
            if let Some(title) = attributed_text(graph, state, "attributedTitle")? {
                content.push(("UIAttributedTitle", at(title.object(graph)?)));
            }
            let image = image_of(graph, state, "image")?;
            content.extend(image.map(|image| ("UIImage", at(image))));
            let symbol = symbol_configuration(graph, state, "preferredSymbolConfiguration")?;
            content.extend(symbol.map(|symbol| ("UIImageSymbolConfiguration", at(symbol))));
            let background = image_of(graph, state, "backgroundImage")?;
            content.extend(background.map(|image| ("UIBackgroundImage", at(image))));
        }
        for (key, name) in [
            ("UITitleColor", "titleColor"),
            ("UIShadowColor", "titleShadowColor"),
        ] {
            let colour = match state {
                Some(state) => colour_of(graph, state, name)?,
                None => None,
            };
            let colour = match colour {
                None if number == 0 && graph.context.plug_in < PlugIn::PLAIN_BUTTONS => {
                    Some(black(graph))
                }
                colour => colour,
            };
            content.extend(colour.map(|colour| (key, at(colour))));
        }
        if !content.is_empty() {
            entries.push(graph.add("NSNumber", vec![("NS.intval", Value::Small(number))]));
            entries.push(graph.add("UIButtonContent", content));
        }
    }
    Ok((!entries.is_empty()).then(|| graph.push("NSMutableDictionary", inlined(&entries), false)))
}

/// An inset, which the document gives as the edges of a rectangle: top, left,
/// bottom, right.
fn inset(element: &Element, key: &str) -> Result<Option<Value>, String> {
    let Some(inset) = keyed(element, "inset", key) else {
        return Ok(None);
    };
    let edge = |name| number_attribute(inset, name).map(|edge| edge.unwrap_or(0.0));
    Ok(Some(rect(
        edge("minY")?,
        edge("minX")?,
        edge("maxY")?,
        edge("maxX")?,
    )))
}

fn size_of(element: &Element, key: &str) -> Result<Option<Value>, String> {
    let Some(size) = keyed(element, "size", key) else {
        return Ok(None);
    };
    let side = |name| number_attribute(size, name).map(|side| side.unwrap_or(0.0));
    Ok(Some(point(side("width")?, side("height")?)))
}

/// A property that is text. One with a line break or a space at its end is in a
/// child of its own.
fn text_of(element: &Element, key: &str) -> Result<Option<String>, String> {
    if let Some(text) = element.attribute(key) {
        return Ok(Some(text.to_string()));
    }
    let Some(child) = keyed(element, "string", key).or(keyed(element, "mutableString", key)) else {
        return Ok(None);
    };
    decoded(child)
        .map(Some)
        .map_err(|error| format!("the {key} of a <{}> {error}", element.name))
}

/// The text of an element. One that starts or ends with a space is in base64, without the
/// `=` at its end. `ibtool` finds no text in one that has them.
fn decoded(element: &Element) -> Result<String, &'static str> {
    if element.attribute("base64-UTF8") != Some("YES") {
        return Ok(element.text.clone());
    }
    if element.text.contains('=') {
        return Ok(String::new());
    }
    decode_base64(&element.text)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(|text| text::as_written(&text))
        .ok_or("is not valid base64")
}

/// The child of a kind that gives the property `key`.
fn keyed<'a>(element: &'a Element, kind: &'a str, key: &str) -> Option<&'a Element> {
    element.children_named(kind).find(|child| child.is_for(key))
}

/// The space between the edges of a view and its margins.
#[derive(Clone, Copy)]
struct Margins {
    top: f64,
    left: f64,
    bottom: f64,
    right: f64,
}

impl Margins {
    /// What the plain form of a margin constraint assumes of a view that says nothing.
    const STANDARD: Margins = Margins::equal(8.0);

    const fn equal(size: f64) -> Margins {
        Margins {
            top: size,
            left: size,
            bottom: size,
            right: size,
        }
    }

    /// The margins of a view that has some of its own.
    fn of(element: &Element) -> Result<Option<Margins>, String> {
        // This one has none, whatever the document says.
        if element.name == "navigationBar" {
            return Ok(Some(Margins::equal(0.0)));
        }
        let directional = directional_margins(element);
        let Some(margins) = directional.or(keyed(element, "edgeInsets", "layoutMargins")) else {
            let has_none = ["stackView", "mapView"].contains(&element.name.as_str());
            return Ok(has_none.then_some(Margins::equal(0.0)));
        };
        Margins::read(margins, directional.is_some()).map(Some)
    }

    /// What an element that says the four of them has.
    fn read(margins: &Element, is_directional: bool) -> Result<Margins, String> {
        let (left, right) = match is_directional {
            true => ("leading", "trailing"),
            false => ("left", "right"),
        };
        let edge = |name| number_attribute(margins, name).map(|edge| edge.unwrap_or(0.0));
        Ok(Margins {
            top: edge("top")?,
            left: edge(left)?,
            bottom: edge("bottom")?,
            right: edge(right)?,
        })
    }
}

/// The margins that start and end where the text does. Plain ones win, if a view that changes
/// with the size class has both.
fn directional_margins(element: &Element) -> Option<&Element> {
    keyed(element, "directionalEdgeInsets", "directionalLayoutMargins")
        .filter(|_| keyed(element, "edgeInsets", "layoutMargins").is_none())
}

/// Whether the document says how much space a view keeps around what it holds.
fn has_margins(element: &Element) -> bool {
    directional_margins(element).is_some()
        || keyed(element, "edgeInsets", "layoutMargins").is_some()
}

/// The space a view keeps around what it holds.
fn margins(element: &Element, attributes: &mut Attributes) -> Result<(), String> {
    if let Some(margins) = Margins::of(element)? {
        let margins = rect(margins.top, margins.left, margins.bottom, margins.right);
        attributes.push(("UIViewLayoutMargins", margins));
    }
    if element.attribute("layoutMarginsFollowReadableWidth") == Some("YES") {
        attributes.push(("UIViewLayoutMarginsFollowReadableWidth", Value::Empty));
    }
    if element.attribute("preservesSuperviewLayoutMargins") == Some("YES") {
        attributes.push(("UIViewPreservesSuperviewMargins", Value::Empty));
        // One bit for each edge.
        attributes.push(("UIViewPreservesSpecificSuperviewMargins", Value::Small(15)));
    }
    if element.name == "navigationBar" || directional_margins(element).is_some() {
        attributes.push(("UIViewLayoutMarginsAreDirectional", Value::Empty));
    }
    if element.attribute("insetsLayoutMarginsFromSafeArea") == Some("NO") {
        attributes.push(("UIViewInsetsLayoutMarginsFromSafeArea", Value::Small(0)));
    }
    Ok(())
}

/// The properties an element sets by name, which the loader does last.
fn runtime_attributes(graph: &mut Graph, element: &Element, object: usize) -> Result<(), String> {
    let declared = element
        .children_named("userDefinedRuntimeAttributes")
        .flat_map(|attributes| &attributes.children);
    controls::size_attribute(graph, element, object);
    for attribute in declared {
        let path = attribute
            .attribute("keyPath")
            .ok_or("a user-defined runtime attribute has no key path")?;
        let value = runtime_value(graph, attribute)
            .map_err(|error| format!("the runtime attribute '{path}': {error}"))?;
        graph.runtime_attribute(object, path, value);
    }
    Ok(())
}

fn runtime_value(graph: &mut Graph, attribute: &Element) -> Result<Value, String> {
    let text = attribute.attribute("value");
    // The rest are in a child of their own.
    let part = |name: &str| {
        let child = attribute
            .children
            .iter()
            .find(|child| child.is_for("value"))
            .ok_or("it has no value")?;
        number_attribute(child, name)?.ok_or_else(|| format!("its value has no {name}"))
    };
    let mut boxed = |kind, key, text: String| {
        let text = graph.string(&text);
        at(graph.add(
            "NSValue",
            vec![("NS.special", Value::Small(kind)), (key, at(text))],
        ))
    };
    Ok(match attribute.attribute("type").unwrap_or_default() {
        "nil" => Value::Nil,
        "boolean" => {
            let value = u8::from(text == Some("YES"));
            at(graph.add("NSNumber", vec![("NS.intval", Value::Small(value))]))
        }
        "number" => {
            let value = part("value")?;
            let value = match keyed(attribute, "integer", "value") {
                Some(_) => ("NS.intval", number(value as i64)),
                None => ("NS.dblval", Value::Double(value)),
            };
            at(graph.add("NSNumber", vec![value]))
        }
        "string" => {
            let text = text_of(attribute, "value")?.unwrap_or_default();
            let is_mutable = keyed(attribute, "mutableString", "value").is_some();
            let class = match is_mutable && text.contains(|letter| letter < ' ') {
                true => "NSMutableString",
                false => "NSString",
            };
            let bytes = Value::Bytes(text.into_bytes());
            at(graph.add(class, vec![("NS.bytes", bytes)]))
        }
        "point" => boxed(1, "NS.pointval", pair_text(part("x")?, part("y")?)),
        "size" => boxed(2, "NS.sizeval", pair_text(part("width")?, part("height")?)),
        "rect" => boxed(
            3,
            "NS.rectval",
            rect_text((part("x")?, part("y")?, part("width")?, part("height")?)),
        ),
        "range" => {
            let mut whole = |name| {
                let value = number(part(name)? as i64);
                Ok::<_, String>(at(graph.add("NSNumber", vec![("NS.intval", value)])))
            };
            let (length, location) = (whole("length")?, whole("location")?);
            at(graph.add(
                "NSValue",
                vec![
                    ("NS.special", Value::Small(4)),
                    ("NS.rangeval.length", length),
                    ("NS.rangeval.location", location),
                ],
            ))
        }
        "color" => at(colour_of(graph, attribute, "value")?.ok_or("it has no colour")?),
        "image" => at(image_object(
            graph,
            attribute,
            text.ok_or("it names no image")?,
            attribute.attribute("catalog"),
            false,
        )?),
        other => return Err(format!("the type '{other}' is not supported yet")),
    })
}

/// What an element tells assistive technology, and tests that look for it.
fn accessibility(graph: &mut Graph, element: &Element, object: usize) -> Result<(), String> {
    /// The bit each trait is, in `UIAccessibilityTraits`.
    const TRAITS: [(&str, i64); 16] = [
        ("button", 1),
        ("link", 1 << 1),
        ("image", 1 << 2),
        ("selected", 1 << 3),
        ("playsSound", 1 << 4),
        ("keyboardKey", 1 << 5),
        ("staticText", 1 << 6),
        ("summaryElement", 1 << 7),
        ("notEnabled", 1 << 8),
        ("updatesFrequently", 1 << 9),
        ("searchField", 1 << 10),
        ("startsMediaSession", 1 << 11),
        ("adjustable", 1 << 12),
        ("allowsDirectInteraction", 1 << 13),
        ("causesPageTurn", 1 << 14),
        ("header", 1 << 16),
    ];
    /// The elements that a `.strings` file can translate the accessibility texts of.
    const TRANSLATED: [&str; 11] = [
        "button",
        "imageView",
        "label",
        "pickerView",
        "progressView",
        "slider",
        "switch",
        "tableViewCell",
        "textField",
        "textView",
        "view",
    ];
    let Some(settings) = keyed(element, "accessibility", "accessibilityConfiguration") else {
        return Ok(());
    };
    let is_translated = TRANSLATED.contains(&element.name.as_str());
    // The misspelling is in the format.
    let mut attributes = vec![("UIAccessibileObject", at(object))];
    for (name, key) in [
        ("hint", "UIAccessibilityHint"),
        ("identifier", "UIAccessibilityIdentifier"),
        ("label", "UIAccessibilityLabel"),
    ] {
        if let Some(text) = text_of(settings, name)? {
            let text = match name {
                "hint" if is_translated => graph.text(element, "accessibilityHint", &text)?,
                "label" if is_translated => graph.text(element, "accessibilityLabel", &text)?,
                _ => graph.string(&text),
            };
            attributes.push((key, at(text)));
        }
    }
    if let Some(traits) = settings.child("accessibilityTraits") {
        let bits = TRAITS
            .iter()
            .filter(|(name, _)| traits.attribute(name) == Some("YES"))
            .map(|(_, bit)| bit)
            .sum();
        let bits = graph.add("NSNumber", vec![("NS.intval", number(bits))]);
        attributes.push(("UIAccessibilityTraits", at(bits)));
    }
    if let Some(is_element) = keyed(settings, "bool", "isElement") {
        let value = u8::from(is_element.attribute("value") == Some("YES"));
        let value = graph.add("NSNumber", vec![("NS.intval", Value::Small(value))]);
        attributes.push(("UIIsAccessibilityElement", at(value)));
    }
    let settings = graph.add("UIRuntimeAccessibilityConfiguration", attributes);
    graph.accessibility.push(settings);
    Ok(())
}

fn text_field_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let is = |name: &str| element.attribute(name) == Some("YES");
    control_attributes(graph, element, attributes)?;
    // The text of such a field has the font and the colour, and the field itself has none.
    let source = graph.context.text_source();
    let is_attributed = text::takes_attributed(element, source);
    let attributed = match text::has_attributed(element, source) {
        true => attributed_text(graph, element, "attributedText")?,
        false => None,
    };
    if is("adjustsFontForContentSizeCategory") {
        attributes.push(("UIAdjustsFontForContentSizeCategory", Value::Empty));
    }

    let font = match is_attributed {
        true => attributed.as_ref().and_then(|text| text.first("NSFont")),
        false => Some(font_object(graph, element.child("fontDescription"), 12.0)?),
    };
    attributes.extend(font.map(|font| ("UIFont", at(font))));
    if let Some(placeholder) = text_of(element, "placeholder")? {
        attributes.push((
            "UIPlaceholder",
            at(graph.text(element, "placeholder", &placeholder)?),
        ));
    }
    let alignment = match is_attributed {
        true => attributed.as_ref().and_then(|text| text.alignment()),
        false => Some(text_alignment(element)),
    };
    attributes.push(("UITextAlignment", Value::Small(alignment.unwrap_or(0))));
    let colour = match (is_attributed, &attributed) {
        (true, Some(attributed)) => {
            let text = attributed.field_object(graph)?;
            attributes.push(("UIAttributedText", at(text)));
            let text = text::mutable_string(graph, &attributed.text());
            attributes.push(("UIText", at(text)));
            attributed.first("NSColor")
        }
        (true, None) => None,
        (false, _) => {
            if let Some(text) = text_of(element, "text")?.filter(|text| !text.is_empty()) {
                attributes.push(("UIText", at(graph.text(element, "text", &text)?)));
            }
            let colour = colour_of(graph, element, "textColor")?;
            Some(colour.unwrap_or_else(|| label_colour(graph)))
        }
    };
    attributes.extend(colour.map(|colour| ("UITextColor", at(colour))));
    let background = image_of(graph, element, "background")?;
    attributes.extend(background.map(|image| ("UITextFieldBackground", at(image))));
    let disabled = image_of(graph, element, "disabledBackground")?;
    attributes.extend(disabled.map(|image| ("UITextFieldDisabledBackground", at(image))));
    let border = choice(
        element,
        "borderStyle",
        &["none", "line", "bezel", "roundedRect"],
    )?;
    attributes.extend(border.map(|border| ("UIBorderStyle", border)));
    if is("clearsOnBeginEditing") {
        attributes.push(("UIClearsOnBeginEditing", Value::Empty));
    }
    if element.attribute("adjustsFontSizeToFit") != Some("NO") {
        attributes.push(("UIAdjustsFontSizeToFit", Value::Empty));
    }
    if is("allowsEditingTextAttributes") {
        attributes.push(("UIAllowsEditingTextAttributes", Value::Empty));
    }
    let minimum = element
        .attribute("minimumFontSize")
        .and_then(|size| size.parse::<f32>().ok())
        .filter(|size| *size > 0.0);
    attributes.extend(minimum.map(|size| ("UIMinimumFontSize", Value::Number(size))));
    let clear_button = choice(
        element,
        "clearButtonMode",
        &["never", "whileEditing", "unlessEditing", "always"],
    )?;
    attributes.extend(clear_button.map(|mode| ("UIClearButtonMode", mode)));
    attributes.push(("UIClearButtonOffset", point(3.0, 1.0)));
    input::traits(graph, element, attributes)?;
    attributes.push((
        "UIDisableTextColorUpdateOnTraitCollectionChange",
        truth(attributed.is_none()),
    ));
    if element.attribute("borderStyle") == Some("roundedRect") || background.is_some() {
        attributes.push(("UIRoundedRectBackgroundCornerRadius", Value::Double(0.0)));
    }
    Ok(())
}

/// The position of an attribute's value among its choices, where `|` separates two
/// names of one, unless it is the first,
/// which is what an object has already.
fn choice(element: &Element, name: &str, choices: &[&str]) -> Result<Option<Value>, String> {
    let Some(value) = element.attribute(name) else {
        return Ok(None);
    };
    match choices
        .iter()
        .position(|choice| choice.split('|').any(|name| name == value))
    {
        Some(0) => Ok(None),
        Some(position) => Ok(Some(Value::Small(position as u8))),
        None => Err(format!("{name}=\"{value}\" is not supported yet")),
    }
}

fn image_view_attributes(
    graph: &mut Graph,
    element: &Element,
    attributes: &mut Attributes,
) -> Result<(), String> {
    let image = image_of(graph, element, "image")?;
    attributes.extend(image.map(|image| ("UIImage", at(image))));
    let highlighted = image_of(graph, element, "highlightedImage")?;
    attributes.extend(highlighted.map(|image| ("UIHighlightedImage", at(image))));
    if element.attribute("highlighted") == Some("YES") {
        attributes.push(("UIHighlighted", Value::Double(1.0)));
    }
    if element.attribute("adjustsImageSizeForAccessibilityContentSizeCategory") == Some("YES") {
        attributes.push((
            "UIAdjustsImageSizeForAccessibilityContentSizeCategory",
            Value::Empty,
        ));
    }
    let symbol = symbol_configuration(graph, element, "preferredSymbolConfiguration")?;
    attributes.extend(symbol.map(|symbol| ("UIPreferredSymbolConfiguration", at(symbol))));
    if element.attribute("adjustsImageWhenAncestorFocused") == Some("YES") {
        attributes.push(("UIAdjustsImageWhenAncestorFocused", Value::Empty));
    }
    Ok(())
}

/// The image an element names for `key`, in an attribute or in a reference that
/// also says how to draw it.
fn image_of(graph: &mut Graph, element: &Element, key: &str) -> Result<Option<usize>, String> {
    if let Some(name) = element.attribute(key) {
        let catalogue = variation::catalogue(element, key);
        return image_object(graph, element, name, catalogue, false).map(Some);
    }
    let Some(reference) = keyed(element, "imageReference", key) else {
        return Ok(None);
    };
    let name = reference
        .attribute("image")
        .ok_or_else(|| format!("the {key} names no image"))?;
    let catalogue = reference.attribute("catalog");
    image_object(graph, reference, name, catalogue, true).map(Some)
}

/// Whether the document has the image itself, as some old ones do. `ibtool` does not copy
/// it into the nib.
fn is_inside(image: &Element) -> bool {
    keyed(image, "mutableData", "keyedArchiveRepresentation").is_some()
}

/// An image that `element` names, which the loader finds by that name: one of the
/// program's, or a symbol of the system. A reference also says how to draw a symbol.
fn image_object(
    graph: &mut Graph,
    element: &Element,
    name: &str,
    catalogue: Option<&str>,
    is_reference: bool,
) -> Result<usize, String> {
    // An element that names two images has one `catalog` for both, so the
    // document's resources can say that this one is not in it.
    let described = graph.context.resources.and_then(|resources| {
        resources
            .children_named("image")
            .find(|image| image.attribute("name") == Some(name))
    });
    let name = match described.is_some_and(is_inside) {
        true => "_IBBrokenImage_",
        false => name,
    };
    let described = described.map(|image| image.attribute("catalog"));
    let is_system = catalogue == Some("system") && described.is_none_or(|of| of == catalogue);
    let name = at(graph.string(name));
    // The loader takes the size from the image itself.
    let size = if is_system { 0.0 } else { 1.0 };
    let mut attributes = vec![
        ("UIImageWidth", Value::Number(size)),
        ("UIImageHeight", Value::Number(size)),
        ("UIResourceName", name.clone()),
        (
            "UISystemSymbolResourceName",
            if is_system { name } else { Value::Nil },
        ),
    ];
    let mut scale = None;
    let mut colours = Vec::new();
    if is_reference && is_system {
        if let Some(value) = number_attribute(element, "variableValue")? {
            attributes.push(("UIImageVariableValue", Value::Double(value)));
        }
        scale = symbol_scale(element, "symbolScale")?;
        // `ibtool` leaves the other modes out.
        match element.attribute("renderingMode") {
            Some("original") => attributes.push(("UIRenderingMode", Value::Small(1))),
            Some("template") => attributes.push(("UIRenderingMode", Value::Small(2))),
            Some("hierarchical") => colours = hierarchical_colours(graph, element)?,
            _ => {}
        }
    }
    // Equal images are one object, with one configuration that no other object shares.
    let look = Look {
        attributes,
        scale,
        colours,
    };
    if let Some((_, image)) = graph.images.iter().find(|(other, _)| *other == look) {
        return Ok(*image);
    }
    let mut symbol = Attributes::new();
    symbol.extend(look.scale.clone().map(|scale| ("UISymbolScale", scale)));
    if !look.colours.is_empty() {
        let colours = graph.collection("NSArray", &look.colours);
        symbol.extend([
            ("UIHierarchicalColors", at(colours)),
            ("UIDerivativeHierarchicalColors", Value::Flag),
            ("UISpecifiedPrefersMulticolor", Value::Empty),
            ("UIPrefersMulticolor", Value::Flag),
            ("UISpecifiedPrefersMonochrome", Value::Empty),
            ("UIPrefersMonochrome", Value::Flag),
        ]);
    }
    let symbol = match symbol.is_empty() {
        true => Value::Nil,
        false => at(graph.add("UIImageSymbolConfiguration", symbol)),
    };
    let mut attributes = look.attributes.clone();
    attributes.push(("UISymbolImageConfiguration", symbol));
    attributes.push(("UIResourceCatalogName", Value::Nil));
    let image = graph.add("UIImageNibPlaceholder", attributes);
    graph.images.push((look, image));
    Ok(image)
}

/// The colours of the layers of a symbol, the first one for the layer in front.
fn hierarchical_colours(graph: &mut Graph, reference: &Element) -> Result<Vec<usize>, String> {
    let colours = reference.children_named("hierarchicalColors");
    let colours = colours.flat_map(|colours| colours.children_named("color"));
    colours
        .map(|colour| {
            let place = graph.context.colour_place();
            let (name, colour) = describe_colour(graph, colour, None, place)?;
            Ok(described_colour(graph, name, &colour))
        })
        .collect()
}

fn symbol_scale(element: &Element, name: &str) -> Result<Option<Value>, String> {
    match element.attribute(name) {
        Some("default") => Ok(Some(number(-1))),
        _ => choice(element, name, &["unspecified", "small", "medium", "large"]),
    }
}

/// Whether a `<preferredSymbolConfiguration>` says anything. An empty one is not in the nib.
fn asks_for_a_symbol(symbol: &Element) -> bool {
    let has = |name: &str| {
        symbol
            .attribute(name)
            .is_some_and(|value| value != "unspecified")
    };
    let kind = symbol.attribute("configurationType");
    matches!(kind, Some("font" | "pointSize")) || has("scale") || has("weight")
}

const SYMBOL_WEIGHTS: [&str; 10] = [
    "unspecified",
    "ultraLight",
    "thin",
    "light",
    "regular",
    "medium",
    "semibold",
    "bold",
    "heavy",
    "black",
];

/// The size and weight an element asks for its symbols in.
fn symbol_configuration(
    graph: &mut Graph,
    element: &Element,
    key: &str,
) -> Result<Option<usize>, String> {
    let symbol = keyed(element, "preferredSymbolConfiguration", key);
    let Some(symbol) = symbol.filter(|symbol| asks_for_a_symbol(symbol)) else {
        return Ok(None);
    };
    let kind = symbol.attribute("configurationType");
    let mut attributes = Vec::new();
    let scale = symbol_scale(symbol, "scale")?;
    attributes.extend(scale.map(|scale| ("UISymbolScale", scale)));
    let mut weight = choice(symbol, "weight", &SYMBOL_WEIGHTS)?;
    let mut size = number_attribute(symbol, "pointSize")?.filter(|_| kind == Some("pointSize"));
    let font = symbol.child("fontDescription");
    if let Some(font) = font.filter(|_| kind == Some("font")) {
        if let Some(style) = font.attribute("style") {
            let (style, ..) = text_style(style)?;
            let own_weight = match style {
                "UICTFontTextStyleHeadline" => 6,
                _ => 4,
            };
            let weight = weight.unwrap_or(Value::Small(own_weight));
            attributes.push(("UISymbolWeight", weight));
            attributes.push(("UITextStyle", at(graph.string(style))));
            return Ok(Some(graph.add("UIImageSymbolConfiguration", attributes)));
        }
        size = match font.attribute("type") {
            // The other fonts of the system have 12 when they give no size.
            Some("italicSystem") => number_attribute(font, "pointSize")?,
            _ => Some(font_size(Some(font), 0.0)?),
        };
        let of_font = match font.attribute("type") {
            Some("boldSystem") => Some(Value::Small(7)),
            Some("system") => choice(font, "weight", &SYMBOL_WEIGHTS)?,
            // Also for a bold font that the document names.
            Some("italicSystem") | None => None,
            Some(other) => return Err(format!("the font type '{other}' is not supported yet")),
        };
        weight = weight.or(of_font).or(Some(Value::Small(4)));
    }
    if let Some(size) = size.filter(|size| *size != 0.0) {
        attributes.push(("UIPointSize", Value::Number(size as f32)));
    }
    attributes.extend(weight.map(|weight| ("UISymbolWeight", weight)));
    Ok(Some(graph.add("UIImageSymbolConfiguration", attributes)))
}

/// `contentMode="left"` and friends, as UIRuntime's numbers. Xcode writes one of them with a
/// capital letter. `ibtool` ignores a name that it does not know.
fn content_mode(name: &str) -> Option<u8> {
    Some(match name {
        "scaleToFill" => 0,
        "scaleAspectFit" => 1,
        "scaleAspectFill" => 2,
        "redraw" => 3,
        "center" => 4,
        "top" => 5,
        "bottom" => 6,
        "left" => 7,
        "right" => 8,
        "TopLeft" => 9,
        "topRight" => 10,
        "bottomLeft" => 11,
        "bottomRight" => 12,
        _ => return None,
    })
}

/// A text style's name, its size at the user's default setting, and its size at the
/// smallest one, which is what `ibtool` writes.
const TEXT_STYLES: [(&str, f64, f64); 11] = [
    ("UICTFontTextStyleTitle0", 34.0, 31.0),
    ("UICTFontTextStyleTitle1", 28.0, 25.0),
    ("UICTFontTextStyleTitle2", 22.0, 19.0),
    ("UICTFontTextStyleTitle3", 20.0, 17.0),
    ("UICTFontTextStyleHeadline", 17.0, 14.0),
    ("UICTFontTextStyleBody", 17.0, 14.0),
    ("UICTFontTextStyleCallout", 16.0, 13.0),
    ("UICTFontTextStyleSubhead", 15.0, 12.0),
    ("UICTFontTextStyleFootnote", 13.0, 12.0),
    ("UICTFontTextStyleCaption1", 12.0, 11.0),
    ("UICTFontTextStyleCaption2", 11.0, 11.0),
];

fn known_text_style(name: &str) -> Option<(&'static str, f64, f64)> {
    let mut styles = TEXT_STYLES.into_iter();
    styles.find(|(known, ..)| *known == name)
}

fn text_style(name: &str) -> Result<(&'static str, f64, f64), String> {
    known_text_style(name).ok_or_else(|| format!("the text style '{name}' is not supported yet"))
}

/// The size of the font an element asks for, or `default` if it asks for none.
fn font_size(description: Option<&Element>, default: f64) -> Result<f64, String> {
    let Some(description) = description else {
        return Ok(default);
    };
    if let Some(style) = description.attribute("style") {
        return Ok(known_text_style(style).map_or(0.0, |(_, size, _)| size));
    }
    let size = number_attribute(description, "pointSize")?;
    if font_name(description).is_some() {
        return Ok(size.unwrap_or(0.0));
    }
    Ok(size.filter(|size| *size > 0.0).unwrap_or(12.0))
}

/// The font that an element asks for by its name, if that is not the font of the system.
fn font_name(description: &Element) -> Option<&str> {
    let name = description.attribute("name")?;
    let is_system = description.attribute("type").is_some() || name == ".AppleSystemUIFont";
    (!is_system).then_some(name)
}

/// The font an element asks for: one of the program's by name, a text style, or
/// the system font in some weight.
fn font_object(
    graph: &mut Graph,
    description: Option<&Element>,
    default: f64,
) -> Result<usize, String> {
    let asked = |name: &str| description.and_then(|description| description.attribute(name));
    let size = font_size(description, default)?;

    if let Some(style) = asked("style") {
        let Some((style, _, smallest)) = known_text_style(style) else {
            return Ok(empty_font(graph));
        };
        let (name, traits) = match style {
            "UICTFontTextStyleHeadline" => (".SFUI-Semibold", 2),
            _ => (".SFUI-Regular", 0),
        };
        let style = graph.string(style);
        let first = ("UIIBTextStyle", at(style));
        // The system decides the size, from the user's setting.
        return Ok(font(graph, name, first, 0.0, smallest, traits));
    }

    if let Some(name) = description.and_then(font_name) {
        return Ok(named_font(graph, name, size));
    }
    let kind = match asked("type") {
        Some("boldSystem") => "bold",
        Some("italicSystem") => "italic",
        Some("system") | None => asked("weight").unwrap_or("regular"),
        Some(other) => return Err(format!("the font type '{other}' is not supported yet")),
    };
    system_font(graph, kind, size)
}

/// What a font has that does not follow a text style.
const NO_SCALING: [(&str, Value); 3] = [
    ("UIFontTextStyleForScaling", Value::Nil),
    ("UIFontPointSizeForScaling", Value::Double(0.0)),
    ("UIFontMaximumPointSizeAfterScaling", Value::Double(0.0)),
];

/// The font of a text style that does not exist: `ibtool` writes one that says nothing.
fn empty_font(graph: &mut Graph) -> usize {
    let descriptor = graph.push(
        "UIFontDescriptor",
        vec![
            ("UIFontDescriptorAttributes", Value::Nil),
            ("UIFontDescriptorOptions", Value::Small(0)),
        ],
        false,
    );
    let mut attributes = vec![
        ("UIFontName", Value::Nil),
        ("UIFontDescriptor", at(descriptor)),
        ("UIFontPointSize", Value::Double(0.0)),
    ];
    attributes.extend(NO_SCALING);
    attributes.extend([
        ("UIFontTraits", Value::Small(0)),
        ("UISystemFont", Value::Flag),
        ("NSName", Value::Nil),
        ("NSSize", Value::Double(0.0)),
    ]);
    graph.push("UIFont", attributes, false)
}

/// The fonts of iOS that a document can name, each after its `UIFontTraits`.
const SYSTEM_FONTS: &str = include_str!("system_fonts.txt");

/// The traits of a font of iOS. `ibtool` does not know the other fonts.
fn system_font_traits(name: &str) -> Option<u8> {
    SYSTEM_FONTS
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(_, font)| *font == name)
        .and_then(|(traits, _)| traits.parse().ok())
}

/// A font by its name: one of iOS, or one of the program.
fn named_font(graph: &mut Graph, name: &str, size: f64) -> usize {
    // The font that iOS has in place of this one.
    let name = match name {
        "STHeitiSC-Light" => "PingFangSC-Light",
        name => name,
    };
    let known = system_font_traits(name);
    let point_size = graph.add("NSNumber", vec![("NS.dblval", Value::Double(size))]);
    let entries = [
        graph.string("NSFontNameAttribute"),
        graph.string(name),
        graph.string("NSFontSizeAttribute"),
        point_size,
    ];
    let entries = graph.collection("NSDictionary", &entries);
    let options = known.map_or(Value::Small(0), |_| number(0x8000_0000));
    let descriptor = graph.add(
        "UIFontDescriptor",
        vec![
            ("UIFontDescriptorAttributes", at(entries)),
            ("UIFontDescriptorOptions", options),
        ],
    );
    let name = graph.string(name);
    let mut attributes = vec![
        ("UIFontName", at(name)),
        ("UIFontDescriptor", at(descriptor)),
        ("UIFontPointSize", Value::Double(size)),
    ];
    if known.is_some() {
        attributes.extend(NO_SCALING);
    }
    attributes.extend([
        ("UIFontTraits", Value::Small(known.unwrap_or(0))),
        ("UISystemFont", Value::Flag),
        ("NSName", at(name)),
        ("NSSize", Value::Double(size)),
    ]);
    graph.add("UIFont", attributes)
}

/// The font of an attributed text that gives none. It looks like the usual font, but its
/// descriptor has no options and shares nothing with the others.
fn plain_font(graph: &mut Graph) -> usize {
    if let Some(font) = graph.plain_font {
        return font;
    }
    let entries = [
        graph.string("NSCTFontUIUsageAttribute"),
        graph.string("CTFontRegularUsage"),
        graph.string("NSFontSizeAttribute"),
        graph.add("NSNumber", vec![("NS.dblval", Value::Double(17.0))]),
    ];
    let entries = graph.push("NSDictionary", inlined(&entries), false);
    let descriptor = graph.add(
        "UIFontDescriptor",
        vec![
            ("UIFontDescriptorAttributes", at(entries)),
            ("UIFontDescriptorOptions", Value::Small(0)),
        ],
    );
    let first = ("UIFontDescriptor", at(descriptor));
    let font = font(graph, ".SFUI-Regular", first, 17.0, 17.0, 0);
    graph.plain_font = Some(font);
    font
}

/// The font of the system, in a weight or italic.
fn system_font(graph: &mut Graph, kind: &str, size: f64) -> Result<usize, String> {
    let point_size = graph.add("NSNumber", vec![("NS.dblval", Value::Double(size))]);
    // The face, what the system calls its use, and `UIFontTraits`.
    let (name, usage, traits) = match kind {
        "ultraLight" => (".SFUI-Ultralight", "CTFontUltraLightUsage", 16),
        "thin" => (".SFUI-Thin", "CTFontThinUsage", 4),
        "light" => (".SFUI-Light", "CTFontLightUsage", 8),
        "regular" => (".SFUI-Regular", "CTFontRegularUsage", 0),
        "medium" => (".SFUI-Medium", "CTFontMediumUsage", 0),
        "semibold" => (".SFUI-Semibold", "CTFontDemiUsage", 2),
        "bold" => (".SFUI-Bold", "CTFontEmphasizedUsage", 2),
        "heavy" => (".SFUI-Heavy", "CTFontHeavyUsage", 2),
        "black" => (".SFUI-Black", "CTFontBlackUsage", 2),
        "italic" => (".SFUI-RegularItalic", "CTFontObliqueUsage", 1),
        other => return Err(format!("the font weight '{other}' is not supported yet")),
    };
    let mut entries = Vec::new();
    if kind == "italic" {
        let italic = graph.add("NSNumber", vec![("NS.intval", Value::Small(1))]);
        let symbolic = graph.string("NSCTFontSymbolicTrait");
        entries.push(graph.string("NSCTFontTraitsAttribute"));
        entries.push(graph.collection("NSDictionary", &[symbolic, italic]));
    }
    entries.push(graph.string("NSCTFontUIUsageAttribute"));
    entries.push(graph.string(usage));
    if kind == "bold" {
        entries.push(graph.string("NSCTFontUIUsageOverrideAttribute"));
        entries.push(graph.string("CTFontBoldUsage"));
    }
    entries.push(graph.string("NSFontSizeAttribute"));
    entries.push(point_size);
    let class = match kind {
        "bold" => "NSMutableDictionary",
        _ => "NSDictionary",
    };
    let entries = graph.collection(class, &entries);
    let descriptor = graph.add(
        "UIFontDescriptor",
        vec![
            ("UIFontDescriptorAttributes", at(entries)),
            ("UIFontDescriptorOptions", number(0x8000_8404)),
        ],
    );
    let first = ("UIFontDescriptor", at(descriptor));
    Ok(font(graph, name, first, size, size, traits))
}

/// A font of the system: its face, what describes it, and its sizes.
fn font(
    graph: &mut Graph,
    name: &str,
    description: (&'static str, Value),
    point_size: f64,
    size: f64,
    traits: u8,
) -> usize {
    let name = graph.string(name);
    let mut attributes = vec![
        ("UIFontName", at(name)),
        description,
        ("UIFontPointSize", Value::Double(point_size)),
    ];
    attributes.extend(NO_SCALING);
    attributes.extend([
        ("UIFontTraits", Value::Small(traits)),
        ("UISystemFont", Value::Empty),
        ("NSName", at(name)),
        ("NSSize", Value::Double(size)),
    ]);
    graph.add("UIFont", attributes)
}

// ---- Colours ----

/// Whether an element says a property is nil, rather than saying nothing.
fn is_nil(element: &Element, key: &str) -> bool {
    element.children_named("nil").any(|nil| nil.is_for(key))
}

/// What names a colour, beside its components.
#[derive(Clone, Copy, PartialEq)]
enum ColourName<'a> {
    None,
    System(&'a str),
    /// One of an asset catalogue. The program looks it up by its name, and takes the
    /// components when the catalogue does not have it.
    Catalogue(&'a str),
}

/// The colour an element gives a property, if it gives one.
fn colour_of(graph: &mut Graph, element: &Element, key: &str) -> Result<Option<usize>, String> {
    let colour = read_colour(graph, element, key)?;
    Ok(colour.map(|(name, colour)| described_colour(graph, name, &colour)))
}

fn described_colour(graph: &mut Graph, name: ColourName, colour: &Colour) -> usize {
    let names = match name {
        ColourName::None => Vec::new(),
        ColourName::System(name) => vec![("UISystemColorName", at(graph.string(name)))],
        ColourName::Catalogue(name) => vec![
            ("UIDynamicCatalogName", at(graph.string(name))),
            ("UIDynamicCatalogUseNibBundle", Value::Empty),
        ],
    };
    if let ColourName::Catalogue(_) = name {
        // Two colours with one name are one object. The components of a view's colour win over
        // the ones that a text has for every colour.
        let is_known = *colour != colour::UNKNOWN;
        let mut objects = graph.objects.iter();
        let same_name =
            |node: &Node| node.class == "UIColor" && node.attributes.starts_with(&names);
        if let Some(index) = objects.position(same_name) {
            if is_known {
                graph.objects[index].attributes = colour_attributes(names, colour);
            }
            return index;
        }
    }
    colour_object(graph, names, colour)
}

fn read_colour<'a>(
    graph: &Graph,
    element: &'a Element,
    key: &str,
) -> Result<Option<(ColourName<'a>, Colour)>, String> {
    let Some(colour) = keyed(element, "color", key) else {
        return Ok(None);
    };
    if key == "tintColor" && system_name(colour) == Some("tintColor") {
        // A tint of "the tint" is no tint: a view takes the one of the view around it.
        return Ok(None);
    }
    // White follows the light or dark appearance here.
    let background = match (key, element.name.as_str()) {
        ("backgroundColor", "tableView")
            if variation::changes(element, key)
                && system_name(colour) == Some(SYSTEM_BACKGROUND) =>
        {
            None
        }
        ("backgroundColor", "textView" | "collectionView") => Some(SYSTEM_BACKGROUND),
        ("backgroundColor", "tableView") if !table::is_grouped(element) => {
            Some("tableBackgroundColor")
        }
        _ => None,
    };
    let is_in_text = element.name == "attributes";
    let is_matched = graph.context.is_colour_matched;
    let place = match is_in_text && !(is_matched && has_named_colour(element)) {
        true => Place::Attributes,
        false => graph.context.colour_place(),
    };
    let mut described = describe_colour(graph, colour, background, place)?;
    if is_in_text && is_matched && is_named(colour) && !graph.context.is_xib() {
        described.1 = colour::UNKNOWN;
    }
    if key == "backgroundColor" && table::says_its_own_background(element, described) {
        return Ok(None);
    }
    Ok(Some(described))
}

/// Whether one of the colours in an element is of an asset catalogue.
fn has_named_colour(element: &Element) -> bool {
    element.children_named("color").any(is_named)
}

fn is_named(colour: &Element) -> bool {
    colour.attribute("name").is_some() && colour.attribute("colorSpace").is_none()
}

/// What the system calls the background of its views.
const SYSTEM_BACKGROUND: &str = "systemBackgroundColor";

/// The name of a colour of the system.
fn system_name(colour: &Element) -> Option<&str> {
    // Xcode 11 wrote its own name, and beside it the one that older versions know.
    let attributes = [
        "systemColor",
        "xcode11CocoaTouchSystemColor",
        "cocoaTouchSystemColor",
    ];
    attributes
        .iter()
        .find_map(|attribute| colour.attribute(attribute))
}

/// The parts of a colour of an element, for a setting that is numbers and not an object.
fn colour_parts(graph: &Graph, element: &Element, key: &str) -> Result<Option<[f64; 4]>, String> {
    let Some(described) = keyed(element, "color", key) else {
        return Ok(None);
    };
    if system_name(described).is_some() {
        let (_, colour) = describe_colour(graph, described, None, graph.context.colour_place())?;
        return Ok(Some(colour::parts(&colour)));
    }
    let named = described.attribute("name");
    let named = named.filter(|_| described.attribute("colorSpace").is_none());
    let place = match graph.context.is_xib() {
        true => Place::Resources,
        false => Place::Numbers,
    };
    let (described, place) = match named {
        Some(name) if !graph.context.is_colour_matched => {
            let described = in_resources(graph, name)?;
            let colour = colour::read_unmatched_resource(described, place)?;
            return Ok(Some(colour::parts(&colour)));
        }
        Some(name) => (in_resources(graph, name)?, Place::Resources),
        None => (described, place),
    };
    colour::read_parts(described, place, graph.context.is_colour_matched).map(Some)
}

/// The colour of an asset catalogue, as the document has it.
fn in_resources<'a>(graph: &Graph<'a>, name: &str) -> Result<&'a Element, String> {
    let resources = graph.context.resources.into_iter();
    resources
        .flat_map(|resources| resources.children_named("namedColor"))
        .find(|colour| colour.attribute("name") == Some(name))
        .and_then(|colour| colour.child("color"))
        .ok_or_else(|| format!("the document's resources lack the colour {name}"))
}

/// Name the colours and the text styles that do not exist, and that `ibtool` does not mention. Where
/// `ibtool` stops for one, there is an error and no warning.
fn warn_of_missing(document: &Element, warnings: &mut Vec<String>) {
    let resources = document.children_named("resources");
    let images = resources.flat_map(|resources| resources.children_named("image"));
    for image in images.filter(|image| is_inside(image)) {
        warnings.push(format!(
            "the image {} is only in the document, so the app does not show it: add it to an asset \
             catalogue",
            image.attribute("name").unwrap_or_default()
        ));
    }
    let resources = document.children_named("resources");
    let named = resources.flat_map(|resources| resources.children_named("namedColor"));
    let named: BTreeSet<_> = named
        .filter_map(|colour| colour.attribute("name"))
        .collect();
    let is_matched = document.attribute("colorMatched") == Some("YES");
    let storyboard = document.child("scenes").map(|_| document);
    for element in std::iter::once(document).chain(menu::descendants(document)) {
        let id = element.attribute("id").unwrap_or("the document");
        let colours = element.children_named("color").filter(|it| is_named(it));
        for colour in colours.filter(|it| is_matched && can_be_missing(storyboard, it)) {
            let name = colour.attribute("name").unwrap_or_default();
            if !named.contains(name) {
                warnings.push(format!(
                    "the document does not have the components of the colour {name} of {id}, so \
                     the app needs the colour in its asset catalogue"
                ));
            }
        }
        let is_symbol = element.name == "preferredSymbolConfiguration";
        let font = element.child("fontDescription").filter(|_| !is_symbol);
        let style = font.and_then(|font| font.attribute("style"));
        if let Some(style) = style.filter(|style| known_text_style(style).is_none()) {
            warnings.push(format!(
                "the text style {style} of {id} does not exist, so its text has no font"
            ));
        }
    }
}

/// Whether `ibtool` goes on when the document does not have a colour of an asset catalogue. It
/// does for the tint of a storyboard and the background of a view, and stops for the others.
fn can_be_missing(storyboard: Option<&Element>, colour: &Element) -> bool {
    let tint = storyboard.and_then(|document| keyed(document, "color", "tintColor"));
    colour.is_for("backgroundColor") || tint.is_some_and(|tint| std::ptr::eq(tint, colour))
}

/// What a `<color>` says. `background` is what white and the background of the system are
/// called where it is.
fn describe_colour<'a>(
    graph: &Graph,
    element: &'a Element,
    background: Option<&'static str>,
    place: Place,
) -> Result<(ColourName<'a>, Colour), String> {
    let is_matched = graph.context.is_colour_matched;
    if let Some(name) = system_name(element) {
        let name = background
            .filter(|_| name == SYSTEM_BACKGROUND)
            .unwrap_or(name);
        let colour = colour::system(name)
            .ok_or_else(|| format!("the system colour {name} is not one this version knows"))?;
        return Ok((ColourName::System(name), colour));
    }
    if let Some(name) = element.attribute("name").filter(|_| is_named(element)) {
        let described = match in_resources(graph, name) {
            Err(_) if is_matched && can_be_missing(graph.context.document, element) => {
                return Ok((ColourName::Catalogue(name), colour::UNKNOWN));
            }
            described => described?,
        };
        if !is_matched {
            // `ibtool` converts it like one without a name, and so loses the name.
            let colour = colour::read_unmatched_resource(described, place)?;
            return Ok((ColourName::None, colour));
        }
        let colour = colour::read(described, Place::Resources, true)?;
        return Ok((ColourName::Catalogue(name), colour));
    }
    let mut colour = colour::read(element, place, is_matched)?;
    let name = match plain_name(&mut colour) {
        Some("whiteColor") => ColourName::System(background.unwrap_or("whiteColor")),
        Some(name) => ColourName::System(name),
        None => ColourName::None,
    };
    Ok((name, colour))
}

/// The name of white, black and clear, which `ibtool` gives a grey that is within the
/// precision of a component of one of them.
fn plain_name(colour: &mut Colour) -> Option<&'static str> {
    let Components::Grey(white) = &mut colour.components else {
        return None;
    };
    let near = |a: f64, b: f64| (a - b).abs() <= f32::EPSILON.into();
    let plain = [
        ("whiteColor", 1.0, 1.0),
        ("blackColor", 0.0, 1.0),
        ("clearColor", 0.0, 0.0),
    ];
    let (name, exact_white, exact_alpha) = plain
        .into_iter()
        .find(|plain| near(*white, plain.1) && near(colour.alpha, plain.2))?;
    (*white, colour.alpha) = (exact_white, exact_alpha);
    Some(name)
}

/// The colour of a text that has none of its own.
fn black(graph: &mut Graph) -> usize {
    named_grey(graph, "blackColor", 1.0)
}

fn clear(graph: &mut Graph) -> usize {
    named_grey(graph, "clearColor", 0.0)
}

fn named_grey(graph: &mut Graph, name: &str, alpha: f64) -> usize {
    named_colour(graph, name, Components::Grey(0.0), alpha)
}

fn named_colour(graph: &mut Graph, name: &str, components: Components, alpha: f64) -> usize {
    let colour = Colour { components, alpha };
    let name = ("UISystemColorName", at(graph.string(name)));
    colour_object(graph, vec![name], &colour)
}

/// The colour of a label that has none of its own.
fn label_colour(graph: &mut Graph) -> usize {
    named_grey(graph, "labelColor", 1.0)
}

/// A colour with the attributes that name it.
fn colour_object(graph: &mut Graph, names: Attributes, colour: &Colour) -> usize {
    graph.add("UIColor", colour_attributes(names, colour))
}

fn colour_attributes(mut attributes: Attributes, colour: &Colour) -> Attributes {
    let (parts, text, space): (Vec<_>, _, _) = match colour.components {
        Components::Grey(white) => (vec![("UIWhite", "UIWhite-Double", white)], "NSWhite", 4),
        Components::Rgb([red, green, blue]) => (
            vec![
                ("UIRed", "UIRed-Double", red),
                ("UIGreen", "UIGreen-Double", green),
                ("UIBlue", "UIBlue-Double", blue),
            ],
            "NSRGB",
            2,
        ),
    };
    let count = parts.len() as u8 + 1;
    attributes.push(("UIColorComponentCount", Value::Small(count)));
    let mut digits: Vec<String> = parts.iter().map(|part| three_digits(part.2)).collect();
    if !same(colour.alpha, 1.0) {
        digits.push(three_digits(colour.alpha));
    }
    let alpha = ("UIAlpha", "UIAlpha-Double", colour.alpha);
    for (key, exact_key, value) in parts.into_iter().chain([alpha]) {
        // In single precision, and again in double when that loses some.
        attributes.push((key, Value::Number(value as f32)));
        if !same(f64::from(value as f32), value) {
            attributes.push((exact_key, Value::Double(value)));
        }
    }
    attributes.push((text, Value::Bytes(digits.join(" ").into_bytes())));
    attributes.push(("NSColorSpace", Value::Small(space)));
    attributes
}

/// Whether two numbers are the same one. A margin of error would be wrong here:
/// `ibtool` leaves a value out only when nothing is lost by it.
#[expect(clippy::float_cmp, reason = "the values must be exactly equal")]
pub(super) fn same(a: f64, b: f64) -> bool {
    a == b
}

/// A point or a size as text, as the loader reads it.
fn pair_text(first: f64, second: f64) -> String {
    format!("{{{}, {}}}", all_digits(first), all_digits(second))
}

fn rect_text((x, y, width, height): Frame) -> String {
    format!("{{{}, {}}}", pair_text(x, y), pair_text(width, height))
}

/// A number as text with seventeen significant digits, as `%.17g` writes it.
fn all_digits(value: f64) -> String {
    let scientific = format!("{value:.16e}");
    let (digits, exponent) = scientific.split_once('e').expect("an exponent");
    let exponent: i32 = exponent.parse().expect("a number");
    let trim = |text: &str| match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').to_string(),
        false => text.to_string(),
    };
    if (-4..17).contains(&exponent) {
        return trim(&format!("{value:.*}", (16 - exponent) as usize));
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{}e{sign}{:02}", trim(digits), exponent.abs())
}

/// A number as text with three significant digits, as `%.3g` writes it.
fn three_digits(value: f64) -> String {
    let value = colour::significant(value, 3);
    if value == 0.0 || value.abs() >= 1e-4 {
        return value.to_string();
    }
    let text = format!("{value:e}");
    let (digits, exponent) = text.split_once("e-").expect("a small number");
    format!("{digits}e-{exponent:0>2}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::xml;

    fn source_text(name: &str) -> String {
        let path = crate::test_fixtures::fixture("StoryboardSample").join(name);
        std::fs::read_to_string(path).expect("read the sample")
    }

    fn source(name: &str) -> Element {
        xml::parse(&source_text(name)).expect("parses")
    }

    fn sample() -> Element {
        source("Main.storyboard")
    }

    #[test]
    fn a_multiplier_is_read_as_ibtool_reads_it() {
        // Measured with `ibtool` of Xcode 27.2.
        for (text, expected) in [
            ("0.25", 0.25),
            ("16:9", 16.0 / 9.0),
            ("1/3", 1.0 / 3.0),
            (" 1 / 3", 1.0 / 3.0),
            ("1:1.5", 1.0 / 1.5),
            ("150%", 1.5),
            ("50 %", 0.5),
        ] {
            assert_eq!(ratio(text), Some(expected), "{text}");
        }
        for text in [
            "", "0", "-1", "+2", ".5", "1.", "1e2", "1,5", "abc", "2 x", "1/", "/3", "1/0", "0/3",
            "1/3/2", "3/4:2", "1/3%", "0x10", "inf", "NaN",
        ] {
            assert_eq!(ratio(text), None, "{text}");
        }
        // Also for a number that single precision cannot hold.
        assert_eq!(ratio(&format!("1{}", "0".repeat(40))), Some(f32::INFINITY));
        assert_eq!(ratio(&format!("0.{}1", "0".repeat(50))), Some(0.0));
        let text = "<document><view><constraint id=\"a\" multiplier=\"-1\"/>\
                    <constraint id=\"b\" multiplier=\"-1\" placeholder=\"YES\"/></view></document>";
        let document = xml::parse(text).expect("parses");
        let warning = "the constraint a multiplies by '-1', which counts as 1";
        assert_eq!(warnings(&document, false), [warning]);
    }

    #[test]
    fn a_storyboard_compiles_to_a_catalogue_and_two_nibs() {
        let compiled = compile(&sample(), "Main", None).expect("compiles");
        let names: Vec<&str> = compiled.files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "UIViewController-VC-1.nib",
                "VC-1-view-V-1.nib",
                "Info.plist"
            ]
        );

        // The nibs parse back, and the view nib holds the label's text.
        let view = compiled
            .files
            .iter()
            .find(|f| f.name.contains("view"))
            .unwrap();
        let nib = Nib::parse(&view.bytes).expect("the view nib parses");
        assert!(nib.values.iter().any(|attribute| {
            matches!(&attribute.value, Value::Bytes(bytes) if bytes == b"From a storyboard")
        }));
        assert!(nib.classes.iter().any(|entry| entry.name == "UILabel"));

        let controller = &compiled.files[0];
        let nib = Nib::parse(&controller.bytes).expect("the controller nib parses");
        assert!(
            nib.classes
                .iter()
                .any(|entry| entry.name == "UIClassSwapper")
        );
    }

    #[test]
    fn the_catalogue_plist_names_the_entry_point() {
        let compiled = compile(&sample(), "Main", None).expect("compiles");
        let plist = compiled
            .files
            .iter()
            .find(|file| file.name == "Info.plist")
            .unwrap();
        let text = String::from_utf8(plist.bytes.clone()).unwrap();
        assert!(text.contains("UIStoryboardDesignatedEntryPointIdentifier"));
        assert!(text.contains("UIViewController-VC-1"));
    }

    #[test]
    fn a_view_carries_its_frame_and_centre() {
        let compiled = compile(&sample(), "Main", None).expect("compiles");
        let view = compiled
            .files
            .iter()
            .find(|f| f.name.contains("view"))
            .unwrap();
        let nib = Nib::parse(&view.bytes).expect("parses");
        let rects: Vec<(f64, f64)> = nib
            .values
            .iter()
            .filter_map(|attribute| match &attribute.value {
                // 0x07 then four little-endian doubles.
                Value::Bytes(bytes) if bytes.first() == Some(&0x07) && bytes.len() == 33 => {
                    let width = f64::from_le_bytes(bytes[17..25].try_into().unwrap());
                    let height = f64::from_le_bytes(bytes[25..33].try_into().unwrap());
                    Some((width, height))
                }
                _ => None,
            })
            .collect();
        // The view fills the screen; the label inside it is its own rectangle.
        assert!(
            rects.contains(&(393.0, 852.0)),
            "no full-screen view: {rects:?}"
        );
        assert!(
            rects.contains(&(353.0, 40.0)),
            "no label rectangle: {rects:?}"
        );
    }

    /// Everything a nib holds, one line for each object, in an order that does not
    /// depend on how the constraints and the segues were listed.
    ///
    /// `ibtool` sorts a view's constraints by a rule of its own, which says nothing
    /// about the layout they describe, and the connections of a controller's segues
    /// by another. So they are sorted here by what they say,
    /// and the objects numbered again from the root. The order of what changes with the size
    /// class follows the constraints, so that is sorted too, in a nib where they change.
    fn contents(nib: &Nib) -> Vec<String> {
        // Sorting gives the objects other numbers, which the next sorting is by.
        let sorted = in_order(&in_order(nib));
        // Only constraints that moved change the numbers, and nibs inside are now text.
        let is_rewritten = sorted
            .classes
            .iter()
            .any(|it| ["NSLayoutConstraint", "NSData"].contains(&it.name.as_str()));
        lines(if is_rewritten { &sorted } else { nib })
    }

    /// Everything a nib holds, one line for each object.
    fn lines(nib: &Nib) -> Vec<String> {
        nib.objects
            .iter()
            .enumerate()
            .map(|(index, object)| {
                let mut line = format!("{index} {}", nib.class_of(object).expect("a class"));
                for attribute in nib.attributes_of(object) {
                    let key = &nib.keys[attribute.key as usize];
                    line += &match &attribute.value {
                        Value::Bytes(bytes) => format!("  {key}={}", bytes.escape_ascii()),
                        value => format!("  {key}={value:?}"),
                    };
                }
                line
            })
            .collect()
    }

    /// A nib with its constraints, and what follows their order, in the order of what they say.
    fn in_order(nib: &Nib) -> Nib {
        /// How the classes start of the objects that are values, or that say what changes.
        const VALUES: [&str; 5] = ["NS", "_NS", "UITrait", "_UIAttribute", "_UIRelationship"];
        /// What an object says: all of it for a value or a constraint, and the number of a view.
        fn describe(nib: &Nib, index: i32) -> String {
            let object = &nib.objects[index as usize];
            let class = nib.class_of(object).expect("a class");
            let attributes = nib.attributes_of(object);
            match (class, attributes.first()) {
                ("NSString", Some(attribute)) => return format!("{:?}", attribute.value),
                ("UILayoutGuide", Some(owner)) => return format!("guide of {:?}", owner.value),
                _ if !VALUES.iter().any(|start| class.starts_with(start)) => {
                    return format!("{index}");
                }
                _ => {}
            }
            // In a set, the constraints have no order either.
            let is_set = class.ends_with("Set");
            let mut says: Vec<String> = Vec::new();
            for attribute in attributes {
                let key = match nib.keys[attribute.key as usize].as_str() {
                    _ if is_set => "",
                    key => key,
                };
                says.push(match attribute.value {
                    Value::Integer(index) => format!("{key} {} ", describe(nib, index)),
                    ref value => format!("{key} {value:?} "),
                });
            }
            if is_set {
                says.sort_unstable();
            }
            says.concat()
        }
        let describe = |index: i32| describe(nib, index);
        let class_at = |index: i32| nib.class_of(&nib.objects[index as usize]);
        let changes_constraints = nib.objects.iter().any(|object| {
            let is_storage = nib
                .class_of(object)
                .is_some_and(|class| class.ends_with("TraitStorage"));
            is_storage
                && nib.attributes_of(object).iter().any(|attribute| {
                    let key = nib.keys[attribute.key as usize].as_str();
                    let Value::Integer(index) = attribute.value else {
                        return false;
                    };
                    match key {
                        "UIObject" => class_at(index) == Some("NSLayoutConstraint"),
                        "UIKeyPath" => describe(index).contains("Constraints"),
                        _ => false,
                    }
                })
        });
        let is_unordered = |class: &str, value: &Value| match value {
            Value::Integer(index) => {
                let entry = class_at(*index).unwrap_or_default();
                entry == "NSLayoutConstraint"
                    || (changes_constraints
                        && (entry.ends_with("TraitStorage") || class == "NSSet"))
            }
            _ => false,
        };

        let mut graph = Graph {
            context: Context {
                document: None,
                resources: None,
                module: None,
                scenes: &[],
                is_base: false,
                minimum_os: None,
                plug_in: PlugIn::default(),
                is_colour_matched: true,
                size_classes: SizeClasses::default(),
                frames: &layout::Frames::default(),
                others: &RefCell::default(),
            },
            objects: Vec::new(),
            ids: BTreeMap::new(),
            contents: BTreeMap::new(),
            absent: BTreeSet::new(),
            margins: BTreeMap::new(),
            runtime_attributes: Vec::new(),
            accessibility: Vec::new(),
            plain_font: None,
            field_shadow: None,
            paragraphs: Vec::new(),
            images: Vec::new(),
            short_texts: BTreeMap::new(),
            changes: BTreeMap::new(),
            held: BTreeMap::new(),
            listed_instead: BTreeMap::new(),
            no_tabs: None,
            is_of_controllers: false,
            passed_to_cells: Vec::new(),
        };
        for object in &nib.objects {
            let class = nib.class_of(object).expect("a class");
            let mut attributes: Attributes = nib
                .attributes_of(object)
                .iter()
                .map(|attribute| {
                    let key = nib.keys[attribute.key as usize].clone();
                    let value = match &attribute.value {
                        // The nib of a prototype cell.
                        Value::Bytes(bytes) if bytes.starts_with(b"NIBArchive") => {
                            let nib = Nib::parse(bytes).expect("the nib inside parses");
                            Value::Bytes(contents(&nib).join("\n").into_bytes())
                        }
                        value => value.clone(),
                    };
                    (&*key.leak(), value)
                })
                .collect();
            if class.ends_with("Array") || class.ends_with("Set") {
                let mut sorted: Vec<Value> = attributes
                    .iter()
                    .map(|(_, value)| value.clone())
                    .filter(|value| is_unordered(class, value))
                    .collect();
                sorted.sort_by_key(|value| match value {
                    Value::Integer(index) => describe(*index),
                    _ => unreachable!("only objects are sorted"),
                });
                let mut sorted = sorted.into_iter();
                for (_, value) in &mut attributes {
                    if is_unordered(class, value) {
                        *value = sorted.next().expect("as many as were taken out");
                    }
                }
            }
            graph.push(class, attributes, false);
        }
        graph.nib()
    }

    /// Check one compiled file against what `ibtool` wrote for the same source.
    fn assert_same_as_ibtool(compiled: &CompiledStoryboard, name: &str, oracle: &str) {
        let file = compiled
            .files
            .iter()
            .find(|file| file.name == name)
            .unwrap_or_else(|| panic!("{name} was not compiled"));
        let ours = contents(&Nib::parse(&file.bytes).expect("our nib parses"));
        let theirs = contents(&compiled_by_ibtool(oracle));
        for (mine, expected) in ours.iter().zip(&theirs) {
            assert_eq!(mine, expected, "{oracle}: ours is first, ibtool's second");
        }
        assert_eq!(ours.len(), theirs.len(), "{oracle}: object count differs");
    }

    /// The oracle: what `ibtool` compiles this storyboard into, kept as a fixture.
    fn compiled_by_ibtool(name: &str) -> Nib {
        let bytes =
            std::fs::read(crate::test_fixtures::fixture("StoryboardSample/compiled").join(name))
                .unwrap_or_else(|error| panic!("read {name}: {error}"));
        Nib::parse(&bytes).expect("ibtool's nib parses")
    }

    #[test]
    fn a_compiled_storyboard_has_the_shape_ibtool_gives_it() {
        // Comparing against the compiler's own output is the only oracle worth
        // trusting here: the format is what it is because UIKit reads it.
        let compiled = compile(&sample(), "Main", None).expect("compiles");
        for name in ["UIViewController-VC-1.nib", "VC-1-view-V-1.nib"] {
            assert_same_as_ibtool(&compiled, name, name);
        }
        let labels = compile(&source("Labels.storyboard"), "Labels", None).expect("compiles");
        let view = &labels.files[1].name;
        assert_same_as_ibtool(&labels, view, "Labels-view.nib");
    }

    #[test]
    fn compiled_constraints_are_the_ones_ibtool_writes() {
        // A constraint of every kind: each relation, priorities, ratios, margins,
        // standard spacing, nested views, safe areas used and unused, and one that
        // Interface Builder keeps out of the build.
        let compiled = compile(&source("Constraints.storyboard"), "Main", None).expect("compiles");
        assert_same_as_ibtool(&compiled, "VC-1-view-V-1.nib", "Constraints-view.nib");
        let xib = compile(&source("Constraints.xib"), "Constraints", None).expect("compiles");
        assert_same_as_ibtool(&xib, "Constraints.nib", "Constraints.nib");
    }

    fn xib() -> Element {
        source("View.xib")
    }

    #[test]
    fn a_xib_compiles_to_one_nib() {
        let compiled = compile(&xib(), "View", None).expect("compiles");
        assert_eq!(compiled.files.len(), 1, "a xib is one nib");
        assert_eq!(compiled.files[0].name, "View.nib");

        let nib = Nib::parse(&compiled.files[0].bytes).expect("parses back");
        let classes: Vec<&str> = nib
            .classes
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert!(classes.contains(&"UIView"), "{classes:?}");
        assert!(classes.contains(&"UILabel"));
        // The two placeholders a xib always declares.
        let identifiers: Vec<&str> = nib
            .values
            .iter()
            .filter_map(|attribute| match &attribute.value {
                Value::Bytes(bytes) => std::str::from_utf8(bytes).ok(),
                _ => None,
            })
            .collect();
        assert!(identifiers.contains(&"IBFilesOwner"), "{identifiers:?}");
        assert!(identifiers.contains(&"IBFirstResponder"));
    }

    #[test]
    fn the_values_of_a_document_are_the_ones_ibtool_writes() {
        // Colours with more than ten digits, numbers with and without a fraction, tables with
        // a white background and other separators, the margins of a view and a stack view,
        // symbols with colours, the system font by its name, and a constraint that relates a
        // view further in. The numbers of a storyboard are less exact than those of a xib.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let values = source("Values.storyboard");
            let compiled = compile_for(&values, "Values", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Values.storyboardc"));
        }
        for name in ["Values", "SafeCell"] {
            let xib = compile(&source(&format!("{name}.xib")), name, None).expect("compiles");
            let nib = format!("{name}.nib");
            assert_same_as_ibtool(&xib, &nib, &nib);
        }
    }

    /// The font gives its size and weight. A font with a name is a regular one, also when it is bold.
    #[test]
    fn a_symbol_has_the_size_of_a_font() {
        let xib = compile(&source("SymbolFonts.xib"), "SymbolFonts", None).expect("compiles");
        assert_same_as_ibtool(&xib, "SymbolFonts.nib", "SymbolFonts.nib");
    }

    #[test]
    fn a_grouped_table_of_an_old_document_keeps_its_separators() {
        let separators = |version: u32| {
            let text = format!(
                "<document><dependencies><plugIn version=\"{version}\"/></dependencies><objects>\
                 <placeholder placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/>\
                 <tableView id=\"T-1\" style=\"grouped\" separatorStyle=\"none\"/>\
                 </objects></document>"
            );
            let compiled = compile(&xml::parse(&text).expect("parses"), "Table", None);
            let nib = Nib::parse(&compiled.expect("compiles").files[0].bytes).expect("parses");
            let is_line = |key: &String| key == "UISeparatorStyleIOS5AndLater";
            nib.keys.iter().any(is_line)
        };
        assert!(separators(72));
        assert!(!separators(73));
    }

    #[test]
    fn a_document_for_another_system_is_refused() {
        let text = "<document targetRuntime=\"AppleTV\"><objects/></document>";
        let error = compile(&xml::parse(text).expect("parses"), "View", None);
        let error = error.expect_err("is refused");
        assert!(error.contains("AppleTV"), "{error}");
    }

    #[test]
    fn the_old_layout_guides_are_the_ones_ibtool_writes() {
        // Guides with constraints, none at all, one of the two, both the other way round, and
        // views that have none: a table, and one with a safe area. The text is a long one.
        let compiled_for = |text: &str, target| {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let document = xml::parse(text).expect("parses");
            compile_for(&document, "LayoutGuides", options).expect("compiles")
        };
        let text = crate::test_fixtures::fixture("StoryboardSample/LayoutGuides.storyboard");
        let text = std::fs::read_to_string(text).expect("the storyboard");
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let compiled = compiled_for(&text, target);
            assert_same_catalogue(&compiled, &format!("{folder}LayoutGuides.storyboardc"));
        }
        // With safe areas, only the guides that the document has.
        let safe = text.replace(
            "useTraitCollections=",
            "useSafeAreas=\"YES\" useTraitCollections=",
        );
        let compiled = compiled_for(&safe, "17.0");
        assert_same_catalogue(&compiled, "SafeLayoutGuides.storyboardc");
    }

    #[test]
    fn collection_views_are_the_ones_ibtool_writes() {
        // Cells with the old and the new form of a content view, headers and footers, flow
        // layouts and layouts of the app, and views placed from the edges.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let document = source("Collections.storyboard");
            let compiled = compile_for(&document, "Collections", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Collections.storyboardc"));
            let cell = compile_for(&source("CollectionCell.xib"), "CollectionCell", options);
            let cell = cell.expect("compiles");
            let nib = "CollectionCell.nib";
            assert_same_as_ibtool(&cell, nib, &format!("{folder}{nib}"));
        }
    }

    #[test]
    fn background_views_are_the_ones_ibtool_writes() {
        // The one of a collection view is inside it. A cell has outlets to views beside the
        // controller, to its collection or table view, and to views in the background.
        let document = source("Backgrounds.storyboard");
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&document, "Backgrounds", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Backgrounds.storyboardc"));
        }
        // `ibtool` leaves these out too, the background without a message.
        let cell = "the <collectionViewCell> gno-ce-aaa has no reuse identifier, so it is left out";
        let background =
            "the selectedBackgroundView of two-ce-aaa is left out: only an outlet can set it";
        assert_eq!(warnings(&document, false), [cell, background]);
    }

    #[test]
    fn a_background_view_keeps_its_size() {
        // The collection view gets the size of the phone.
        let view = "<collectionView id=\"C-1\"><rect key=\"frame\" width=\"300\" height=\"400\"/>\
                    <autoresizingMask key=\"autoresizingMask\" widthSizable=\"YES\" heightSizable=\"YES\"/>\
                    <collectionViewFlowLayout key=\"collectionViewLayout\" id=\"L-1\"/>\
                    <view key=\"backgroundView\" id=\"B-1\"><rect key=\"frame\" width=\"300\" height=\"400\"/>\
                    <autoresizingMask key=\"autoresizingMask\" widthSizable=\"YES\" heightSizable=\"YES\"/>\
                    </view></collectionView>";
        let bounds = |class| values(view, class, "UIBounds");
        assert_eq!(bounds("UICollectionView"), [rect(0.0, 0.0, 393.0, 852.0)]);
        assert_eq!(bounds("UIView"), [rect(0.0, 0.0, 300.0, 400.0)]);
    }

    #[test]
    fn size_classes_are_the_ones_ibtool_writes() {
        // Every property that can change, views and constraints that come and go, and a cell of
        // a table. The storyboard is for a phone on its side, so the values where a system
        // without the lists finds them are the ones for that. A xib for iOS 17 has the ones for
        // any size class there, and its view comes before a placeholder.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let document = source("SizeClasses.storyboard");
            let compiled = compile_for(&document, "SizeClasses", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}SizeClasses.storyboardc"));
            let xib = compile_for(&source("SizeClasses.xib"), "SizeClasses", options);
            let nib = "SizeClasses.nib";
            assert_same_as_ibtool(&xib.expect("compiles"), nib, &format!("{folder}{nib}"));
        }
    }

    #[test]
    fn what_changes_in_an_old_cell_of_a_collection_is_what_ibtool_writes() {
        // The cells have a <view> as the content view, and say what changes in it: constraints,
        // views, both, and settings, also with views in other views.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let document = source("VariedCells.storyboard");
            let compiled = compile_for(&document, "VariedCells", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}VariedCells.storyboardc"));
        }
    }

    /// The values that the objects of a class have for a key, in the nib of a xib with one view,
    /// for an upright phone with a system that does not read the changes.
    fn values(view: &str, class: &str, key: &str) -> Vec<Value> {
        let text = format!(
            "<document><device id=\"retina6_12\"/><dependencies>\
             <plugIn identifier=\"com.apple.InterfaceBuilder.IBCocoaTouchPlugin\" version=\"22504\"/>\
             </dependencies><objects>\
             <placeholder placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/>{view}</objects></document>"
        );
        let options = Options {
            minimum_os: Some("16.4"),
            ..Options::default()
        };
        let compiled = compile_for(&xml::parse(&text).expect("parses"), "View", options);
        let nib = Nib::parse(&compiled.expect("compiles").files[0].bytes).expect("parses");
        let objects = nib.objects.iter();
        let objects = objects.filter(|object| nib.class_of(object) == Some(class));
        let values = objects.flat_map(|object| nib.attributes_of(object));
        let values = values.filter(|value| nib.keys[value.key as usize] == key);
        values.map(|value| value.value.clone()).collect()
    }

    #[test]
    fn a_size_class_reads_the_margins_of_the_kind_it_changes() {
        // The view has both kinds, and only the plain ones are in the view itself.
        let view = "<view id=\"V-1\">\
                    <edgeInsets key=\"layoutMargins\" top=\"1\" left=\"2\" bottom=\"3\" right=\"4\"/>\
                    <directionalEdgeInsets key=\"directionalLayoutMargins\" top=\"10\" leading=\"20\" \
                    bottom=\"30\" trailing=\"40\"/>\
                    <variation key=\"widthClass=regular\"><directionalEdgeInsets \
                    key=\"directionalLayoutMargins\" top=\"5\" leading=\"6\" bottom=\"7\" trailing=\"8\"/>\
                    </variation></view>";
        let leading = values(view, "NSValue", "NS.dirEdgeVal.leading");
        assert_eq!(leading, [Value::Double(6.0), Value::Double(20.0)]);
    }

    #[test]
    fn an_image_of_the_program_for_a_size_class_is_not_a_symbol() {
        // The phone is upright, so the height is regular. Nothing says where the photo is.
        let view = "<imageView id=\"I-1\" image=\"star\" highlightedImage=\"heart\" \
                    catalog=\"system\"><variation key=\"heightClass=regular\" image=\"photo\"/>\
                    </imageView>";
        let symbols = values(view, "UIImageNibPlaceholder", "UISystemSymbolResourceName");
        let photos = symbols.iter().filter(|symbol| **symbol == Value::Nil);
        assert_eq!((symbols.len(), photos.count()), (3, 1));
    }

    #[test]
    fn bars_are_the_ones_ibtool_writes() {
        // Buttons with every setting, a menu, views and groups; what they connect to, and what
        // connects to them; the bars of navigation and tab bar controllers with the look of old
        // and new systems; and bars that are views themselves.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&source("Bars.storyboard"), "Bars", options);
            let compiled = compiled.expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Bars.storyboardc"));
            let xib = compile_for(&source("Bars.xib"), "Bars", options).expect("compiles");
            assert_same_as_ibtool(&xib, "Bars.nib", &format!("{folder}Bars.nib"));
        }
    }

    #[test]
    fn what_a_bar_cannot_have_is_refused_by_name() {
        let item = |attributes: &str, inside: &str| {
            let item = format!("<barButtonItem id=\"B-1\" {attributes}>{inside}</barButtonItem>");
            refusal("", &format!("<toolbarItems>{item}</toolbarItems>"), "")
        };
        let action = "<action selector=\"go:\" destination=\"V-1\" id=\"A-1\"/>";
        let two = format!("<connections>{action}{action}</connections>");
        let to_responder = "<connections>\
                            <outlet property=\"next\" destination=\"R-1\" id=\"O-1\"/></connections>\
                            </viewController><placeholder id=\"R-1\" \
                            placeholderIdentifier=\"IBFirstResponder\"/></objects></scene>\
                            <scene><objects><viewController id=\"V-2\">";
        let navigation =
            |inside: &str| format!("<navigationItem id=\"N-1\">{inside}</navigationItem>");
        let both = "<barButtonItem key=\"leftBarButtonItem\" id=\"B-1\"/><leftBarButtonItems/>";
        let group = "<centerItemGroups><barButtonItemGroup id=\"G-1\" \
                     customizationDisposition=\"never\"/></centerItemGroups>";
        let wrong_group = "<centerItemGroups><view id=\"G-1\"/></centerItemGroups>";
        for (error, expected) in [
            (item("", &two), "B-1 has more than one action or segue"),
            (item("style=\"loud\"", ""), "the style 'loud'"),
            (
                item("systemItem=\"nap\"", ""),
                "item 'nap' is not supported",
            ),
            (
                item("", "<variation key=\"widthClass=compact\"/>"),
                "<variation>",
            ),
            (
                refusal("", to_responder, ""),
                "V-1 goes to the first responder",
            ),
            (
                refusal("", &navigation(both), ""),
                "has both leftBarButtonItems and",
            ),
            (
                refusal("", &navigation(group), ""),
                "customizationDisposition=\"never\"",
            ),
            (
                refusal("", &navigation("<leadingItemGroups/>"), ""),
                "<leadingItemGroups>",
            ),
            (
                refusal("", &navigation(wrong_group), ""),
                "a <view> in the place of a <barButtonItemGroup>",
            ),
            (
                refusal(
                    "<subviews><navigationBar id=\"T-1\"><items><barButtonItem id=\"B-1\"/></items></navigationBar></subviews>",
                    "",
                    "",
                ),
                "a <barButtonItem> in the place of a <navigationItem>",
            ),
            (
                refusal(
                    "<subviews><tabBar id=\"T-1\"><items><barButtonItem id=\"B-1\"/></items></tabBar></subviews>",
                    "",
                    "",
                ),
                "a <barButtonItem> in the place of a <tabBarItem>",
            ),
        ] {
            assert!(error.contains(expected), "{error}");
        }

        let bar = |bar: &str| {
            let text = format!(
                "<document initialViewController=\"V-1\"><scenes><scene><objects>\
                 <navigationController id=\"V-1\">{bar}<connections><segue \
                 id=\"S-1\" kind=\"relationship\" relationship=\"rootViewController\" \
                 destination=\"V-2\"/></connections></navigationController>\
                 <placeholder placeholderIdentifier=\"IBFirstResponder\" id=\"R-1\"/>\
                 </objects></scene><scene><objects><viewController id=\"V-2\"/></objects></scene></scenes></document>"
            );
            compile(&xml::parse(&text).expect("parses"), "Main", None).expect_err("is refused")
        };
        let items = "<navigationBar key=\"navigationBar\" id=\"T-0\"/><toolbar key=\"toolbar\" id=\"T-1\">\
                     <items><barButtonItem id=\"B-1\"/></items></toolbar>";
        let error = bar(items);
        assert!(
            error.contains("toolbar of a navigation controller has items"),
            "{error}"
        );
        let error =
            bar("<navigationBar key=\"navigationBar\" id=\"T-1\"><constraints/></navigationBar>");
        assert!(
            error.contains("<constraints> of the <navigationBar>"),
            "{error}"
        );
        let to_responder = "<navigationBar key=\"navigationBar\" id=\"T-1\"><connections>\
                            <outlet property=\"next\" destination=\"R-1\" id=\"O-1\"/></connections>\
                            </navigationBar>";
        let error = bar(to_responder);
        assert!(error.contains("T-1 goes to the first responder"), "{error}");
    }

    #[test]
    fn gesture_recognizers_are_the_ones_ibtool_writes() {
        // Every kind with every setting, in views, a table view and its cells; their actions,
        // segues and outlets; and beside the view of a xib.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let document = source("Gestures.storyboard");
            let compiled = compile_for(&document, "Gestures", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Gestures.storyboardc"));
            let xib = compile_for(&source("Gestures.xib"), "Gestures", options);
            let nib = "Gestures.nib";
            assert_same_as_ibtool(&xib.expect("compiles"), nib, &format!("{folder}{nib}"));
        }
    }

    #[test]
    fn effect_views_and_views_of_other_frameworks_are_the_ones_ibtool_writes() {
        // Every blur and vibrancy, what they hold, and an effect view as the view of a scene.
        // Web, map, SceneKit, SpriteKit, ARKit, Metal and OpenGL views, without settings and
        // with all of them, and a map as the view of a scene.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            for name in ["Effects", "Frameworks"] {
                let document = source(&format!("{name}.storyboard"));
                let compiled = compile_for(&document, name, options).expect("compiles");
                assert_same_catalogue(&compiled, &format!("{folder}{name}.storyboardc"));
            }
            let xib = compile_for(&source("Effects.xib"), "Effects", options);
            let nib = "Effects.nib";
            assert_same_as_ibtool(&xib.expect("compiles"), nib, &format!("{folder}{nib}"));
        }
    }

    #[test]
    fn controls_that_pick_something_are_the_ones_ibtool_writes() {
        // Segments with a title, an image, a width and an offset, every style of a date picker,
        // what a picker, a colour well and a paste control have, and the refresh control of a
        // table with and without a header.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let document = source("Pickers.storyboard");
            let compiled = compile_for(&document, "Pickers", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Pickers.storyboardc"));
            let xib = compile_for(&source("Pickers.xib"), "Pickers", options);
            let nib = "Pickers.nib";
            assert_same_as_ibtool(&xib.expect("compiles"), nib, &format!("{folder}{nib}"));
        }
    }

    #[test]
    fn what_a_control_that_picks_something_cannot_have_is_refused_by_name() {
        for (view, reason) in [
            (
                "<segmentedControl id=\"E-1\"><segments><segment/></segments></segmentedControl>",
                "a <segment> of E-1 has no title",
            ),
            (
                "<datePicker id=\"E-1\" datePickerMode=\"yearAndMonth\"/>",
                "datePickerMode=\"yearAndMonth\"",
            ),
            (
                "<datePicker id=\"E-1\" style=\"round\"/>",
                "style=\"round\"",
            ),
            (
                "<datePicker id=\"E-1\" useCurrentDate=\"NO\"/>",
                "the date picker E-1 does not use the current date",
            ),
            (
                "<datePicker id=\"E-1\"><date key=\"minimumDate\"/></datePicker>",
                "the minimumDate of a date picker has no",
            ),
            (
                "<pasteControl id=\"E-1\" cornerStyle=\"sharp\"/>",
                "cornerStyle=\"sharp\"",
            ),
        ] {
            let error = compile(&scene_with(view), "Main", None).expect_err(view);
            assert!(error.contains(reason), "{view}: {error}");
        }
    }

    #[test]
    fn what_a_nib_does_not_have_of_a_control_gives_a_warning() {
        let of = |control: &str| warnings(&scene_with(control), false);
        for (control, lost) in [
            (
                "<pasteControl id=\"E-1\" cornerRadius=\"4\"><color key=\"baseForegroundColor\" \
                 white=\"0\" alpha=\"1\"/></pasteControl>",
                "baseForegroundColor, cornerRadius of the <pasteControl> E-1",
            ),
            (
                "<segmentedControl id=\"E-1\" enabled=\"NO\" alpha=\"0.75\"><segments>\
                 <segment title=\"A\" image=\"a\"/></segments></segmentedControl>",
                "alpha, the title of a segment with an image of the <segmentedControl> E-1",
            ),
            (
                "<segmentedControl id=\"E-1\"><segments><segment title=\"A\"><imageReference \
                 key=\"image\" image=\"star\" catalog=\"system\"/></segment></segments>\
                 </segmentedControl>",
                "the title of a segment with an image of the <segmentedControl> E-1",
            ),
            (
                "<datePicker id=\"E-1\" datePickerMode=\"countDownTimer\" minuteInterval=\"5\" \
                 countDownDuration=\"600\"/>",
                "countDownDuration of the <datePicker> E-1",
            ),
        ] {
            let expected = format!("left out, because a nib has no place for it: {lost}");
            assert_eq!(of(control), [expected]);
        }
        for control in [
            "<pasteControl id=\"E-1\" cornerStyle=\"capsule\"/>",
            "<segmentedControl id=\"E-1\" alpha=\"0.75\"><segments>\
             <segment title=\"\" image=\"a\"/><segment title=\"A\"/></segments></segmentedControl>",
            "<datePicker id=\"E-1\" datePickerMode=\"countDownTimer\" minuteInterval=\"5\" \
             countDownDuration=\"300\"/>",
            "<datePicker id=\"E-1\" countDownDuration=\"600\"/>",
        ] {
            assert_eq!(of(control), [""; 0]);
        }
    }

    #[test]
    fn only_a_refresh_control_goes_from_the_controller_to_its_table() {
        let with = |extra: &str| {
            let text = format!(
                "<document initialViewController=\"C-1\"><scenes><scene sceneID=\"S-1\"><objects>\
                 <tableViewController id=\"C-1\"><tableView key=\"view\" id=\"T-1\"/>{extra}\
                 </tableViewController></objects></scene></scenes></document>"
            );
            let document = xml::parse(&text).expect("parses");
            compile(&document, "Main", None)
        };
        let without = with("").expect("compiles");
        let none = with("<nil key=\"refreshControl\"/>").expect("compiles");
        assert_eq!(none, without);
        let refused = with("<view key=\"refreshControl\" id=\"R-1\"/>");
        assert_eq!(refused, Err("<view> is not supported yet".to_string()));
    }

    #[test]
    fn the_smallest_size_of_a_scaled_font_is_in_quarters_of_a_point() {
        // Measured with `ibtool` of Xcode 27.2.
        for (size, scale, expected) in [
            ("22", "0.9", Some(19.75)),
            ("17", "0.7", Some(12.0)),
            ("17.25", "0.5", Some(8.75)),
            // With a scale of 64 bits, these go up.
            ("17.5", "0.35", Some(6.0)),
            ("12.5", "0.65", Some(8.0)),
            ("17.1", "1", Some(17.0)),
            ("17", "0.01", Some(0.25)),
            ("17", "0.001", None),
        ] {
            let label = format!(
                "<label id=\"E-1\" minimumScaleFactor=\"{scale}\"><fontDescription \
                 key=\"fontDescription\" type=\"system\" pointSize=\"{size}\"/></label>"
            );
            let compiled = compile(&scene_with(&label), "Main", None).expect("compiles");
            let file = compiled
                .files
                .iter()
                .find(|file| file.name.contains("view"));
            let nib = Nib::parse(&file.expect("has a view").bytes).expect("parses");
            let sizes = nib
                .objects
                .iter()
                .flat_map(|object| nib.attributes_of(object));
            let smallest = sizes
                .filter(|it| nib.keys[it.key as usize] == "UIMinimumFontSize")
                .map(|it| it.value.clone());
            let expected: Vec<Value> = expected.map(Value::Number).into_iter().collect();
            assert_eq!(smallest.collect::<Vec<_>>(), expected, "{scale} of {size}");
        }
    }

    /// A scene with one view inside its own.
    fn scene_with(view: &str) -> Element {
        let text = format!(
            "<document initialViewController=\"V-1\"><scenes><scene><objects>\
             <viewController id=\"V-1\"><view key=\"view\" id=\"W-1\"><subviews>{view}</subviews></view>\
             </viewController></objects></scene></scenes></document>"
        );
        xml::parse(&text).expect("parses")
    }

    #[test]
    fn what_a_view_of_another_framework_cannot_have_is_refused_by_name() {
        let frame = "<rect key=\"frame\" x=\"0\" y=\"0\" width=\"9\" height=\"9\"/>";
        for (view, reason) in [
            (
                format!(
                    "<visualEffectView id=\"E-1\">{frame}<blurEffect style=\"glass\"/></visualEffectView>"
                ),
                "a blur of the style glass",
            ),
            (
                format!(
                    "<visualEffectView id=\"E-1\">{frame}<vibrancyEffect style=\"glow\"/></visualEffectView>"
                ),
                "this style of a vibrancy",
            ),
            (
                format!("<visualEffectView id=\"E-1\">{frame}<subviews/></visualEffectView>"),
                "a <subviews> of a <visualEffectView>",
            ),
            (
                format!("<wkWebView id=\"E-1\">{frame}</wkWebView>"),
                "a <wkWebView> has no configuration",
            ),
            (
                format!(
                    "<wkWebView id=\"E-1\">{frame}<wkWebViewConfiguration key=\"configuration\"/></wkWebView>"
                ),
                "has no preferences",
            ),
            (
                format!("<mapView id=\"E-1\" mapType=\"paper\">{frame}</mapView>"),
                "this type of a <mapView>",
            ),
            (
                format!("<mapView id=\"E-1\" pitchButtonVisibility=\"often\">{frame}</mapView>"),
                "pitchButtonVisibility=\"often\"",
            ),
            (
                format!(
                    "<mapView id=\"E-1\">{frame}<globeMapConfiguration key=\"preferredConfiguration\"/></mapView>"
                ),
                "a <globeMapConfiguration> of a <mapView>",
            ),
            (
                format!("<mtkView id=\"E-1\" colorPixelFormat=\"R8Unorm\">{frame}</mtkView>"),
                "colorPixelFormat=\"R8Unorm\"",
            ),
            (
                format!("<skView id=\"E-1\">{frame}<subviews/></skView>"),
                "a <subviews> of a <skView>",
            ),
        ] {
            let error = compile(&scene_with(&view), "Main", None).expect_err(&view);
            assert!(error.contains(reason), "{view}: {error}");
        }
    }

    #[test]
    fn a_constraint_from_outside_to_the_content_of_an_effect_view_is_refused() {
        // `ibtool` gives the content view the class `UIView`, and UIKit stops the app.
        let scene = |item: &str| {
            scene_with(&format!(
                "<visualEffectView id=\"E-1\"><view key=\"contentView\" id=\"C-1\"/>\
                 </visualEffectView></subviews><constraints><constraint firstItem=\"{item}\" \
                 firstAttribute=\"top\" secondItem=\"W-1\" secondAttribute=\"top\" id=\"K-1\"/>\
                 </constraints><subviews>"
            ))
        };
        let error = compile(&scene("C-1"), "Main", None).expect_err("is refused");
        assert!(
            error.contains("the constraint K-1") && error.contains("E-1"),
            "{error}"
        );
        compile(&scene("E-1"), "Main", None).expect("compiles");
    }

    #[test]
    fn a_setting_of_a_framework_view_that_a_nib_has_no_place_for_gives_a_warning() {
        let of = |view: &str| warnings(&scene_with(view), false);
        assert_eq!(
            of("<mtkView id=\"E-1\" framebufferOnly=\"NO\" presentsWithTransaction=\"YES\"/>"),
            [
                "left out, because a nib has no place for it: framebufferOnly, \
              presentsWithTransaction of a <mtkView> E-1"
            ]
        );
        let map = |traffic: &str| {
            of(&format!(
                "<mapView id=\"E-1\"><imageryMapConfiguration key=\"preferredConfiguration\" \
                 showsTraffic=\"{traffic}\"/></mapView>"
            ))
        };
        assert_eq!(map("YES").len(), 1);
        assert!(map("NO").is_empty());
        let buildings =
            |value: &str| of(&format!("<mapView id=\"E-1\" showsBuildings=\"{value}\"/>"));
        assert!(buildings("NO")[0].contains("showsBuildings of a <mapView> E-1"));
        assert!(buildings("YES").is_empty());
        let old_web = |settings: &str| of(&format!("<webView id=\"E-1\" {settings}/>"));
        let deprecated =
            "the <webView> E-1 is a UIWebView, which is deprecated since iOS 12.0: use WKWebView";
        assert_eq!(
            old_web("paginationMode=\"unpaginated\" scalesPageToFit=\"YES\""),
            [deprecated]
        );
        let with_pages = old_web("paginationMode=\"leftToRight\"");
        assert!(with_pages[0].contains("paginationMode of a <webView> E-1"));
        assert_eq!(with_pages[1..], [deprecated]);
        let web = |types: &str| {
            of(&format!(
                "<wkWebView id=\"E-1\"><wkWebViewConfiguration key=\"configuration\">\
                 <audiovisualMediaTypes {types}/></wkWebViewConfiguration></wkWebView>"
            ))
        };
        assert!(web("audio=\"YES\"")[0].contains("only sound or only video"));
        assert!(web("audio=\"YES\" video=\"YES\"").is_empty());
        let api = |api: &str| {
            of(&format!(
                "<sceneKitView id=\"E-1\" preferredRenderingAPI=\"{api}\"/>"
            ))
        };
        assert!(api("openGLES2")[0].contains("not with openGLES2"));
        assert!(api("metal").is_empty() && api("0").is_empty() && api("1").is_empty());
        let vibrancy = |blur: &str, tint: &str| {
            of(&format!(
                "<visualEffectView id=\"E-1\"><view key=\"contentView\" id=\"C-1\">{tint}</view>\
                 <vibrancyEffect style=\"fill\"><blurEffect style=\"{blur}\"/></vibrancyEffect>\
                 </visualEffectView>"
            ))
        };
        assert!(vibrancy("dark", "")[0].contains("needs the blur of a system material"));
        assert!(vibrancy("systemMaterial", "").is_empty());
        let tint = "<color key=\"tintColor\" white=\"0\" alpha=\"1\"/>";
        assert!(vibrancy("systemMaterial", tint)[0].contains("the tint of the content of E-1"));
    }

    #[test]
    fn what_a_recognizer_cannot_have_is_refused_by_name() {
        let recognizer = |element: &str| {
            let text = format!(
                "<document initialViewController=\"V-1\"><scenes><scene><objects>\
                 <viewController id=\"V-1\"><view key=\"view\" id=\"W-1\"/></viewController>{element}\
                 </objects></scene></scenes></document>"
            );
            let document = xml::parse(&text).expect("parses");
            compile(&document, "Main", None).expect_err("is refused")
        };
        let action =
            |id: &str| format!("<action selector=\"go:\" destination=\"V-1\" id=\"{id}\"/>");
        let two = format!(
            "<tapGestureRecognizer id=\"T-1\"><connections>{}{}</connections></tapGestureRecognizer>",
            action("A-1"),
            action("A-2")
        );
        for (element, reason) in [
            (two.as_str(), "more than one action or segue"),
            (
                "<swipeGestureRecognizer id=\"T-1\" direction=\"diagonal\"/>",
                "the swipe direction 'diagonal'",
            ),
            (
                "<tapGestureRecognizer id=\"T-1\"><pressTypeMask key=\"allowedPressTypes\" \
                 pageUp=\"YES\"/></tapGestureRecognizer>",
                "'pageUp' of a <pressTypeMask>",
            ),
            (
                "<tapGestureRecognizer id=\"T-1\"><touchTypeMask/></tapGestureRecognizer>",
                "<touchTypeMask>",
            ),
            (
                "<tapGestureRecognizer id=\"T-1\"><connections><outlet property=\"delegate\" \
                 destination=\"F-1\"/></connections></tapGestureRecognizer>\
                 <placeholder placeholderIdentifier=\"IBFirstResponder\" id=\"F-1\"/>",
                "T-1 goes to the first responder",
            ),
            (
                "<hoverGestureRecognizer id=\"T-1\"/>",
                "<hoverGestureRecognizer>",
            ),
        ] {
            let error = recognizer(element);
            assert!(error.contains(reason), "{error}");
        }
    }

    #[test]
    fn a_setting_of_a_recognizer_that_ibtool_leaves_out_gives_a_warning() {
        let of = |element: &str| {
            let document = xml::parse(&format!("<document>{element}</document>")).expect("parses");
            warnings(&document, false)
        };
        let pan = "<panGestureRecognizer id=\"P-1\" name=\"drag\" allowedScrollTypesMask=\"3\">\
                   <eventButtonMask key=\"buttonMaskRequired\" secondary=\"YES\"/></panGestureRecognizer>";
        assert_eq!(
            of(pan),
            [
                "left out, because a nib has no place for it: allowedScrollTypesMask, name, \
                 buttonMaskRequired of a <panGestureRecognizer> P-1"
            ]
        );
        let tap = |setting: &str| of(&format!("<tapGestureRecognizer id=\"T-1\" {setting}/>"));
        assert_eq!(tap("requiresExclusiveTouchType=\"NO\"").len(), 1);
        assert_eq!(tap("requiresExclusiveTouchType=\"YES\""), [""; 0]);
    }

    #[test]
    fn a_setting_of_a_bar_that_ibtool_leaves_out_gives_a_warning() {
        let of = |text: &str| {
            let document = xml::parse(&format!("<document>{text}</document>")).expect("parses");
            warnings(&document, false)
        };
        assert_eq!(
            of(
                "<navigationItem id=\"N-1\" hidesBackButton=\"YES\" subtitle=\"\">\
                <barButtonItem key=\"leftBarButtonItem\" id=\"B-1\" selected=\"YES\"/></navigationItem>"
            ),
            [
                "left out, because a nib has no place for it: hidesBackButton of a <navigationItem> N-1",
                "left out, because a nib has no place for it: selected of a <barButtonItem> B-1",
            ]
        );
        assert_eq!(
            of(
                "<toolbarAppearance key=\"standardAppearance\" backgroundEffect=\"dark\">\
                <color key=\"backgroundColor\" white=\"1\"/>\
                <barButtonItemAppearance key=\"buttonAppearance\"/></toolbarAppearance>"
            ),
            [
                "left out, because a nib has no place for it: backgroundColor, backgroundEffect of a \
 <toolbarAppearance>"
            ]
        );
        let hides = |more: &str| {
            of(&format!(
                "<navigationController hidesBarsOnTap=\"YES\" {more}/>"
            ))
        };
        assert_eq!(hides("").len(), 1);
        assert_eq!(hides("hidesBarsOnSwipe=\"YES\"").len(), 0);
    }

    #[test]
    fn a_collection_cell_that_no_program_can_ask_for_gives_a_warning() {
        let view = "<collectionView id=\"C-1\"><cells>\
                    <collectionViewCell id=\"E-1\"/>\
                    <collectionViewCell id=\"E-2\" reuseIdentifier=\"used\"/></cells>\
                    <collectionReusableView key=\"sectionHeaderView\" id=\"H-1\" reuseIdentifier=\"\"/>\
                    </collectionView>";
        let document = xml::parse(view).expect("parses");
        assert_eq!(
            warnings(&document, false),
            [
                "the <collectionViewCell> E-1 has no reuse identifier, so it is left out",
                "the <collectionReusableView> H-1 has no reuse identifier, so it is left out",
            ]
        );
    }

    #[test]
    fn a_placeholder_without_a_name_is_kept_as_with_ibtool() {
        let text = "<document><objects><placeholder id=\"-1\"/><placeholder id=\"-2\" \
                    placeholderIdentifier=\"IBFirstResponder\"/><view id=\"V-1\"/></objects></document>";
        let compiled = compile(&xml::parse(text).expect("parses"), "Main", None).expect("compiles");
        let nib = Nib::parse(&compiled.files[0].bytes).expect("parses");
        let proxies = nib
            .objects
            .iter()
            .filter(|object| nib.classes[object.class as usize].name == "UIProxyObject");
        assert_eq!(proxies.count(), 2);
    }

    #[test]
    fn a_variation_of_a_constraint_without_a_constant_gives_a_warning() {
        let constraint = |attributes: &str| {
            let text = format!(
                "<document><view><constraints><constraint id=\"C-1\" {attributes}>\
                 <variation key=\"widthClass=regular\"/></constraint></constraints></view></document>"
            );
            warnings(&xml::parse(&text).expect("parses"), false)
        };
        assert_eq!(
            constraint(""),
            ["a size class of the constraint C-1 has no constant, so it changes nothing"]
        );
        assert_eq!(constraint("placeholder=\"YES\""), [""; 0]);
    }

    #[test]
    fn only_a_cell_that_repeats_or_is_static_counts_as_a_cell_around_a_table() {
        fn with_id<'a>(element: &'a Element, id: &str) -> Option<&'a Element> {
            if element.attribute("id") == Some(id) {
                return Some(element);
            }
            element.children.iter().find_map(|child| with_id(child, id))
        }
        let table = "<tableView id=\"T-9\"><tableViewCell key=\"tableHeaderView\"/>\
                     <prototypes><tableViewCell/></prototypes></tableView>";
        let cell = |inside: &str| format!("<tableViewCell>{inside}</tableViewCell>");
        let prototype = |inside: &str| {
            let cell = cell(inside);
            format!("<tableView><prototypes>{cell}</prototypes></tableView>")
        };
        let rows = cell(table);
        let part = |name| format!("<collectionView><{name}>{table}</{name}></collectionView>");
        for (document, counts) in [
            (table.to_string(), false),
            (prototype(table), true),
            (prototype(&prototype(table)), false),
            (prototype(&prototype(&prototype(table))), true),
            (
                format!("<tableViewSection><cells>{rows}</cells></tableViewSection>"),
                true,
            ),
            (part("collectionReusableView"), true),
            (part("cells"), true),
            (format!("<subviews>{rows}</subviews>"), false),
            (format!("<tableView><prototypes/>{rows}</tableView>"), false),
            (format!("<objects>{table}</objects>"), true),
            (
                format!("<objects><viewController>{table}</viewController></objects>"),
                false,
            ),
        ] {
            let mut document = xml::parse(&document).expect("parses");
            table::settle(&mut document, false);
            let table = with_id(&document, "T-9").expect("is still there");
            let is_moved = table.children_named("tableViewCell").next().is_none();
            assert_eq!(is_moved, counts, "{document:?}");
        }
    }

    #[test]
    fn a_layout_keeps_no_space_for_some_headers_that_are_left_out() {
        let size = |key| format!("<size key=\"{key}\" width=\"50\" height=\"20\"/>");
        let bar = |key, name| format!("<collectionReusableView key=\"{key}\" {name}/>");
        let named = "reuseIdentifier=\"a\"";
        let sizes = |bars: &str, is_in_cell| {
            let mut view = xml::parse(&format!(
                "<collectionView><collectionViewFlowLayout>{}{}</collectionViewFlowLayout>\
                 <cells><collectionViewCell {named}/></cells>{bars}</collectionView>",
                size("headerReferenceSize"),
                size("footerReferenceSize"),
            ))
            .expect("parses");
            collection::settle(&mut view, is_in_cell);
            let layout = view.child("collectionViewFlowLayout").expect("has one");
            let keys = layout.children.iter().map(|size| size.attribute("key"));
            keys.flatten().map(str::to_string).collect::<Vec<_>>()
        };
        let both = ["headerReferenceSize", "footerReferenceSize"];
        let header = bar("sectionHeaderView", "");
        let footer = bar("sectionFooterView", "");
        // The cell with an identifier comes first, or last inside another cell.
        assert_eq!(sizes(&format!("{header}{footer}"), false), both);
        assert!(sizes(&format!("{header}{footer}"), true).is_empty());
        let footer = bar("sectionFooterView", named);
        assert_eq!(sizes(&format!("{header}{footer}"), true), both);
    }

    #[test]
    fn connections_are_in_the_order_of_ibtool() {
        // The outlet collections of a controller, of a view that also has the controller in some,
        // which is outside the nib, and of a cell inside another cell. Then the outlets of two
        // controllers in one nib.
        let storyboard = source("OutletOrder.storyboard");
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&storyboard, "", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}OutletOrder.storyboardc"));
        }
    }

    #[test]
    fn the_outlet_collections_of_several_objects_are_merged_by_name() {
        let order = |collections: &[(&'static str, &'static str)]| -> String {
            let mut wires = Wires::default();
            for (source, property) in collections {
                wires.collected.push(Collected {
                    source,
                    property,
                    destination: "to",
                    class: "NSArray",
                    appends: false,
                });
            }
            wires.sort(&BTreeMap::from([("to", 1)]));
            wires.collected.iter().map(|it| it.property).collect()
        };
        assert_eq!(order(&[("1", "b"), ("2", "a"), ("3", "c")]), "abc");
        assert_eq!(order(&[("1", "a"), ("1", "c"), ("2", "b")]), "abc");
        assert_eq!(order(&[("1", "c"), ("1", "a"), ("2", "d")]), "cad");
        // Here `ibtool` does not always give the same order.
        assert_eq!(order(&[("1", "c"), ("1", "a"), ("2", "b")]), "bca");
    }

    #[test]
    fn a_constraint_is_in_the_view_that_ibtool_chooses() {
        // Constraints far from the views they relate, constraints of the cells of a table, and one
        // of a class of the app.
        let storyboard = source("Holders.storyboard");
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&storyboard, "", options).expect("compiles");
            let catalogue = format!("{folder}Holders.storyboardc");
            assert_same_catalogue(&compiled, &catalogue);
            // Here the order of the constraints counts too.
            let name = "one-ho-ctl-view-root-ho-vw.nib";
            let ours = compiled.files.iter().find(|file| file.name == name);
            let ours = Nib::parse(&ours.expect("the nib").bytes).expect("our nib parses");
            let theirs = compiled_by_ibtool(&format!("{catalogue}/{name}"));
            assert_eq!(lines(&ours), lines(&theirs), "{catalogue}");
        }
    }

    #[test]
    fn a_variation_can_be_for_the_mac_or_the_colours_of_the_screen_or_dark_mode() {
        let storyboard = source("Variations.storyboard");
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&storyboard, "", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Variations.storyboardc"));
        }
    }

    #[test]
    fn a_storyboard_for_the_ipad_has_the_size_of_the_ipad() {
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&source("Pads.storyboard"), "", options);
            let compiled = compiled.expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Pads.storyboardc"));
        }
    }

    #[test]
    fn a_storyboard_for_a_system_before_ios_17_has_the_old_guides_too() {
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&source("OldGuides.storyboard"), "", options);
            let compiled = compiled.expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}OldGuides.storyboardc"));
        }
        // Measured with ibtool: iOS 16 has them, and iOS 17 does not.
        let text = source_text("OldGuides.storyboard");
        let has_guides = |version: &str| {
            let text = text.replace("version=\"2304\"", &format!("version=\"{version}\""));
            let document = xml::parse(&text).expect("parses");
            let compiled = compile(&document, "", None).expect("compiles");
            let bytes = compiled.files.iter().map(|file| file.bytes.as_slice());
            bytes
                .flat_map(|bytes| bytes.windows(14))
                .any(|part| part == b"_UILayoutGuide")
        };
        assert_eq!(["4096", "4352"].map(has_guides), [true, false]);
    }

    #[test]
    fn details_of_real_projects_are_the_same_in_every_place() {
        // A table that says the colour which it has without it, the TextKit of a text view, a cell
        // whose switch is before its text, and views that only a wide screen has.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&source("Details.xib"), "Details", options);
            let ours = &compiled.expect("compiles").files[0].bytes;
            let ours = Nib::parse(ours).expect("our nib parses");
            let theirs = compiled_by_ibtool(&format!("{folder}Details.nib"));
            assert_eq!(lines(&ours), lines(&theirs), "{folder}");
        }
    }

    #[test]
    fn colours_and_text_styles_that_do_not_exist_are_the_ones_ibtool_writes() {
        // It also has a bar with two equal title settings, an empty `<animations>`, an image that
        // is only in the document, and symbol settings that ask for nothing.
        let storyboard = source("Missing.storyboard");
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&storyboard, "", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Missing.storyboardc"));
        }
        let warnings = warnings(&storyboard, false);
        for expected in [
            "the document does not have the components of the colour MissingTint of the document, \
             so the app needs the colour in its asset catalogue",
            "the document does not have the components of the colour Missing of l03-00-mis, so the \
             app needs the colour in its asset catalogue",
            "the text style Unknown of bt1-00-aaa does not exist, so its text has no font",
            "the image inside is only in the document, so the app does not show it: add it to an \
             asset catalogue",
        ] {
            assert!(warnings.iter().any(|it| it == expected), "{warnings:?}");
        }
    }

    #[test]
    fn what_stops_the_build_for_a_missing_name_gives_no_warning_too() {
        let document = |colour: &str, style: &str| {
            let text = format!(
                "<document colorMatched=\"YES\"><objects><placeholder \
                 placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/><label id=\"L-1\">\
                 <color key=\"{colour}\" name=\"Missing\"/></label><imageView id=\"I-1\">\
                 <preferredSymbolConfiguration key=\"preferredSymbolConfiguration\" \
                 configurationType=\"font\"><fontDescription key=\"fontDescription\" \
                 style=\"{style}\"/></preferredSymbolConfiguration></imageView></objects></document>"
            );
            xml::parse(&text).expect("parses")
        };
        let body = "UICTFontTextStyleBody";
        let background = document("backgroundColor", body);
        compile(&background, "Main", None).expect("compiles");
        assert_eq!(warnings(&background, false).len(), 1);
        for stopped in [
            document("textColor", body),
            document("backgroundColor", "Unknown"),
        ] {
            compile(&stopped, "Main", None).expect_err("is refused");
        }
        assert_eq!(warnings(&document("textColor", body), false), [""; 0]);
        assert_eq!(
            warnings(&document("backgroundColor", "Unknown"), false).len(),
            1
        );
    }

    #[test]
    fn a_storyboard_without_scenes_has_only_a_list_of_no_scenes() {
        // The first controller that it names does not count.
        let storyboard = "<document initialViewController=\"C-1\"><scenes/></document>";
        let storyboard = xml::parse(storyboard).expect("parses");
        let compiled = compile(&storyboard, "Main", None).expect("compiles");
        let names: Vec<&str> = compiled.files.iter().map(|it| it.name.as_str()).collect();
        assert_eq!(names, ["Info.plist"]);
        let list = String::from_utf8_lossy(&compiled.files[0].bytes).into_owned();
        let list: String = list.split_whitespace().collect();
        assert!(
            list.contains("<key>UIViewControllerIdentifiersToNibNames</key><dict/>")
                || list.contains("<key>UIViewControllerIdentifiersToNibNames</key><dict></dict>"),
            "{list}"
        );
    }

    #[test]
    fn a_document_in_the_format_of_xcode_4_is_refused_by_name() {
        let xib = xml::parse("<archive version=\"8.00\"><data/></archive>").expect("parses");
        let refused = compile(&xib, "Old", None).expect_err("is refused");
        assert!(refused.contains("the format of Xcode 4"), "{refused}");
    }

    #[test]
    fn a_connection_that_leads_out_of_its_scene_is_left_out_with_a_warning() {
        // Outlets, outlet collections and actions of a controller, of views, of a cell, of a bar
        // button and of a gesture recognizer.
        let storyboard = source("OtherScenes.storyboard");
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&storyboard, "", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}OtherScenes.storyboardc"));
        }
        let warnings = warnings(&storyboard, false);
        let first = "the <outlet> there of one-vc-oth is left out, because two-lb-oth is not in \
                     the same scene";
        assert_eq!((warnings.len(), warnings[0].as_str()), (12, first));
    }

    #[test]
    fn a_connection_to_an_object_that_a_xib_does_not_have_is_left_out_with_a_warning() {
        let xib = |connection: &str| {
            let text = format!(
                "<document><objects><placeholder placeholderIdentifier=\"IBFilesOwner\" \
                 id=\"-1\"><connections>{connection}</connections></placeholder>\
                 <placeholder placeholderIdentifier=\"IBFirstResponder\" id=\"-2\"/>\
                 <view id=\"V-1\"/></objects></document>"
            );
            xml::parse(&text).expect("parses")
        };
        let with = xib("<outlet property=\"panel\" destination=\"V-2\" id=\"O-1\"/>");
        let files = |document| compile(document, "Main", None).expect("compiles").files;
        assert_eq!(files(&with)[0].bytes, files(&xib(""))[0].bytes);
        assert_eq!(
            warnings(&with, false),
            ["the <outlet> panel of -1 is left out, because V-2 is not in the document"]
        );
    }

    #[test]
    fn the_cells_inside_another_cell_have_nibs_of_their_own() {
        // Collection views and tables in the cells of both, in static cells, and in the header of
        // a table, with outlets, actions and segues that go through several nibs.
        let storyboard = source("NestedCells.storyboard");
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&storyboard, "", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}NestedCells.storyboardc"));
        }
        assert_eq!(
            warnings(&storyboard, false),
            [
                "the <collectionViewCell> ce3-00-row has no reuse identifier, so it is left out",
                "the <collectionViewCell> ce1-00-hdr has no reuse identifier, so it is left out",
                "the <collectionReusableView> hd1-00-hdr has no reuse identifier, so it is left out",
            ]
        );
    }

    #[test]
    fn a_table_cell_without_an_identifier_is_left_out_with_a_warning() {
        // Headers and footers that are cells, in tables without other prototypes, and a
        // prototype with connections.
        let storyboard = source("CellIdentifiers.storyboard");
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&storyboard, "", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}CellIdentifiers.storyboardc"));
        }
        let bar = "a <tableViewCell> there counts as a prototype cell, and it has no reuse \
                   identifier";
        assert_eq!(
            warnings(&storyboard, false),
            [
                format!("the tableFooterView ftr-00-hdr is left out: {bar}"),
                "the <tableViewCell> pr1-00-prt has no reuse identifier, so it is left out"
                    .to_string(),
                format!("the tableHeaderView hd3-00-sta is left out: {bar}"),
            ]
        );

        // The list of prototypes can also be there without a cell.
        let table = "<tableView id=\"T-1\"><prototypes/><tableViewCell id=\"C-1\" \
                     key=\"tableHeaderView\"/></tableView>";
        assert_eq!(
            warnings(&scene_with(table), false),
            [format!("the tableHeaderView C-1 is left out: {bar}")]
        );

        // A cell can also be a view that is left out for another reason.
        let table = "<tableView id=\"T-1\"><tableViewCell id=\"C-1\" key=\"backgroundView\"/>\
                     </tableView>";
        assert_eq!(
            warnings(&scene_with(table), false),
            ["the backgroundView of T-1 is left out: only an outlet can set it"]
        );
    }

    #[test]
    fn the_connections_of_a_cell_that_is_left_out_are_left_out() {
        let nib = |inside: &str| {
            let text = format!(
                "<document><objects>\
                 <placeholder placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/>\
                 <collectionView id=\"C-1\">\
                 <collectionViewFlowLayout key=\"collectionViewLayout\" id=\"L-1\"/>\
                 <cells>{inside}</cells></collectionView>\
                 </objects></document>"
            );
            let document = xml::parse(&text).expect("parses");
            let mut compiled = compile(&document, "View", None).expect("compiles");
            compiled.files.remove(0).bytes
        };
        let cell = "<collectionViewCell id=\"E-1\"><connections>\
                    <outlet property=\"owner\" destination=\"-1\" id=\"O-1\"/>\
                    </connections></collectionViewCell>";
        assert_eq!(nib(cell), nib(""));
    }

    #[test]
    fn a_view_that_scrolls_fills_the_screen_of_its_xib() {
        // Before iOS 17, as `ibtool` has it: the view of the document is smaller.
        for name in ["collectionView", "scrollView", "tableView", "textView"] {
            let layout = match name {
                "collectionView" => {
                    "<collectionViewFlowLayout key=\"collectionViewLayout\" id=\"L-1\"/>"
                }
                _ => "",
            };
            let text = format!(
                "<document><device id=\"retina6_12\"/><dependencies><plugIn version=\"22504\"/>\
                 </dependencies><objects>\
                 <placeholder placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/><{name} id=\"V-1\">\
                 <rect key=\"frame\" x=\"0\" y=\"0\" width=\"200\" height=\"300\"/>{layout}</{name}>\
                 </objects></document>"
            );
            for (target, size) in [("16.4", (393.0, 852.0)), ("17.0", (200.0, 300.0))] {
                let options = Options {
                    minimum_os: Some(target),
                    ..Options::default()
                };
                let document = xml::parse(&text).expect("parses");
                let compiled = compile_for(&document, "View", options).expect("compiles");
                let nib = Nib::parse(&compiled.files[0].bytes).expect("parses back");
                let expected = rect(0.0, 0.0, size.0, size.1);
                assert!(
                    nib.values.iter().any(|value| value.value == expected),
                    "{name} for iOS {target}"
                );
            }
        }
    }

    #[test]
    fn a_long_text_of_a_text_view_can_change() {
        let is_mutable = |text: &str| {
            let text = format!(
                "<document><objects>\
                 <placeholder placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/><textView id=\"T-1\" text=\"{text}\">\
                 <rect key=\"frame\" x=\"0\" y=\"0\" width=\"9\" height=\"9\"/></textView>\
                 </objects></document>"
            );
            let document = xml::parse(&text).expect("parses");
            let compiled = compile(&document, "Text", None).expect("compiles");
            let class = b"NSMutableString";
            let nib = &compiled.files[0].bytes;
            nib.windows(class.len()).any(|bytes| bytes == class)
        };
        // One byte for each character of the old encoding of the Mac, or else two.
        for (character, most) in [("a", 512), ("é", 512), ("’", 512), ("ж", 256), ("×", 256)] {
            assert!(!is_mutable(&character.repeat(most)), "{character}");
            assert!(is_mutable(&character.repeat(most + 1)), "{character}");
        }
    }

    #[test]
    fn a_layout_guide_that_ibtool_refuses_is_an_error() {
        let compiled = |guide: &str, content: &str| {
            let text = format!(
                "<document><scenes><scene sceneID=\"S-1\"><objects><viewController id=\"C-1\" \
                 storyboardIdentifier=\"One\"><layoutGuides><viewControllerLayoutGuide \
                 type=\"{guide}\" id=\"G-1\"/></layoutGuides><view key=\"view\" id=\"V-1\">\
                 <rect key=\"frame\" x=\"0\" y=\"0\" width=\"9\" height=\"9\"/></view>{content}\
                 </viewController></objects></scene></scenes></document>"
            );
            compile(&xml::parse(&text).expect("parses"), "One", None)
        };
        compiled("top", "").expect("compiles");
        let error = compiled("left", "").expect_err("is refused");
        assert!(error.contains("'left'"), "{error}");
        let outlet = "<connections><outlet property=\"guide\" destination=\"G-1\" id=\"O-1\"/>\
                      </connections>";
        let error = compiled("top", outlet).expect_err("is refused");
        assert!(error.contains("goes to a layout guide"), "{error}");
    }

    #[test]
    fn a_compiled_xib_has_the_shape_ibtool_gives_it() {
        // The oracle again: what ibtool wrote for the same xib.
        let compiled = compile(&xib(), "View", None).expect("compiles");
        assert_same_as_ibtool(&compiled, "View.nib", "View.nib");
    }

    #[test]
    fn the_place_on_the_canvas_is_left_out_of_a_nib() {
        let nib = |place: &str| {
            let text = format!(
                "<document><objects>\
                 <placeholder placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/>\
                 <tableViewCell id=\"C-1\"><tableViewCellContentView key=\"contentView\" \
                 id=\"V-1\"/>{place}</tableViewCell></objects></document>"
            );
            let document = xml::parse(&text).expect("parses");
            let compiled = compile(&document, "Cell", None).expect("compiles");
            compiled.files[0].bytes.clone()
        };
        let place = "<point key=\"canvasLocation\" x=\"132\" y=\"154\"/>";
        assert_eq!(nib(place), nib(""));
    }

    #[test]
    fn the_objects_beside_a_view_or_a_controller_are_the_ones_ibtool_writes() {
        // Views, one with a container and two with settings for a wide window, a recognizer, a
        // button of a bar and objects of the program, with connections in every direction. Also
        // the keyboard layout guide of views and of a scroll view.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let document = source("Objects.storyboard");
            let compiled = compile_for(&document, "Objects", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Objects.storyboardc"));
            assert_eq!(
                warnings(&document, false),
                [
                    "left out, because a nib has no place for it: followsUndockedKeyboard of a \
                     <viewLayoutGuide> key-g3-aaa"
                ]
            );
            let compiled = compile_for(&source("Objects.xib"), "Objects", options);
            let compiled = compiled.expect("compiles");
            assert_same_as_ibtool(&compiled, "Objects.nib", &format!("{folder}Objects.nib"));
        }
    }

    #[test]
    fn controllers_in_a_xib_are_the_ones_ibtool_writes() {
        // One with everything a controller has, one with a typed size, one that loads another
        // nib, a table view controller, and a navigation controller that shows nothing.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&source("Controllers.xib"), "Controllers", options);
            let compiled = compiled.expect("compiles");
            let nib = "Controllers.nib";
            assert_same_as_ibtool(&compiled, nib, &format!("{folder}{nib}"));
        }
    }

    #[test]
    fn what_a_controller_in_a_xib_cannot_have_is_refused_by_name() {
        let compiled = |controller: &str| {
            let text = format!(
                "<document><objects><placeholder placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/>\
                 {controller}</objects></document>"
            );
            compile(&xml::parse(&text).expect("parses"), "Main", None)
        };
        let table = |inside: &str| {
            format!(
                "<tableViewController id=\"C-1\"><tableView key=\"view\" id=\"V-1\"/>{inside}\
                 </tableViewController>"
            )
        };
        compiled(&table("")).expect("compiles");
        let refresh = "<refreshControl key=\"refreshControl\" id=\"R-1\"/>";
        let guide = "<viewController id=\"C-1\"><layoutGuides>\
                     <viewControllerLayoutGuide type=\"top\" id=\"G-1\"/></layoutGuides>\
                     <view key=\"view\" id=\"V-1\"><constraints><constraint firstItem=\"G-1\" \
                     firstAttribute=\"top\" id=\"K-1\"/></constraints></view></viewController>";
        for (controller, reason) in [
            (
                "<collectionViewController id=\"C-1\"/>",
                "C-1 is a <collectionViewController> in a xib",
            ),
            (&table(refresh), "C-1 has a <refreshControl> in a xib"),
            (guide, "the constraint K-1 refers to G-1"),
            (
                "<tabBarController id=\"C-1\"><viewControllers/></tabBarController>",
                "<viewControllers> is not supported yet",
            ),
        ] {
            let error = compiled(controller).expect_err(controller);
            assert!(error.contains(reason), "{controller}: {error}");
        }
    }

    #[test]
    fn a_controller_without_a_view_has_the_name_of_its_nib() {
        let nib_name = |view: &str| {
            let text = format!(
                "<document initialViewController=\"C-1\"><scenes><scene><objects>\
                 <viewController id=\"C-1\" nibName=\"Other\">{view}</viewController></objects>\
                 </scene></scenes></document>"
            );
            let compiled = compile(&xml::parse(&text).expect("parses"), "Main", None);
            let compiled = compiled.expect("compiles");
            let file = |name: &str| compiled.files.iter().find(|file| file.name == name);
            let nib = file("UIViewController-C-1.nib").expect("the nib of the controller");
            nib.bytes.windows(5).any(|bytes| bytes == b"Other")
        };
        assert!(nib_name(""));
        // Its own view wins.
        assert!(!nib_name("<view key=\"view\" id=\"V-1\"/>"));
    }

    #[test]
    fn content_modes_have_the_names_that_xcode_writes() {
        // Every mode, for a view and for the image behind a button, also with a wrong name.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let xib = source("ContentModes.xib");
            let compiled = compile_for(&xib, "ContentModes", options).expect("compiles");
            let expected = format!("{folder}ContentModes.nib");
            assert_same_as_ibtool(&compiled, "ContentModes.nib", &expected);
        }
    }

    #[test]
    fn a_menu_at_the_top_of_a_xib_is_refused() {
        let text = "<document><objects>\
                    <placeholder placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/>\
                    <view id=\"V-1\"/><menu id=\"O-1\"/></objects></document>";
        let document = xml::parse(text).expect("parses");
        let error = compile(&document, "Two", None).expect_err("it would be lost");
        assert!(error.contains("<menu>"), "{error}");
    }

    #[test]
    fn a_xib_can_be_empty() {
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&source("Empty.xib"), "Empty", options).expect("compiles");
            assert_same_as_ibtool(&compiled, "Empty.nib", &format!("{folder}Empty.nib"));
        }
    }

    #[test]
    fn any_provider_of_a_module_stands_for_the_target() {
        let class = |provider: &str| {
            let view = format!(r#"<view customClass="A" customModule="Old" {provider}/>"#);
            custom_class(&xml::parse(&view).expect("parses"), Some("App"))
        };
        let of = |module: &str| Some(format!("_TtC3{module}1A"));
        assert_eq!(class(r#"customModuleProvider="target""#), of("App"));
        assert_eq!(class(r#"customModuleProvider="other""#), of("App"));
        assert_eq!(class(r#"customModuleProvider="""#), of("Old"));
        assert_eq!(class(""), of("Old"));
    }

    #[test]
    fn fonts_that_have_a_name_are_the_ones_ibtool_writes() {
        // One scene has every font of iOS. The other has fonts that iOS does not have, odd
        // sizes, and fonts in attributed text.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&source("Fonts.storyboard"), "Fonts", options);
            let catalogue = format!("{folder}Fonts.storyboardc");
            assert_same_catalogue(&compiled.expect("compiles"), &catalogue);
        }
    }

    #[test]
    fn special_texts_are_the_ones_ibtool_writes() {
        // Texts of only spaces, other line breaks, CDATA and base64, for labels, titles,
        // accessibility and runtime attributes.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&source("SpecialTexts.storyboard"), "", options);
            let catalogue = format!("{folder}SpecialTexts.storyboardc");
            assert_same_catalogue(&compiled.expect("compiles"), &catalogue);
        }

        // A part of a text with only spaces is not there, so nothing of it is lost.
        let label = "<label id=\"L-1\" usesAttributedText=\"YES\"><attributedString \
                     key=\"attributedText\"><fragment content=\"A\"/><fragment><string \
                     key=\"content\"> </string><attributes><integer key=\"NSSpellOut\" \
                     value=\"1\"/></attributes></fragment></attributedString></label>";
        let of = |label: &str| warnings(&scene_with(label), false);
        assert_eq!(of(label), [""; 0]);
        assert_eq!(of(&label.replace("> </", ">B</")).len(), 1);
    }

    #[test]
    fn a_changed_title_is_not_translated() {
        let is_translated = |title: &str| {
            let text = format!(
                "<document><objects><placeholder placeholderIdentifier=\"IBFilesOwner\" \
                 id=\"-1\"/><navigationBar id=\"B-1\"><items><navigationItem id=\"I-1\" \
                 title=\"{title}\"/></items></navigationBar></objects></document>"
            );
            let options = Options {
                is_base: true,
                ..Options::default()
            };
            let document = xml::parse(&text).expect("parses");
            let compiled = compile_for(&document, "View", options).expect("compiles");
            let nib = Nib::parse(&compiled.files[0].bytes).expect("parses");
            nib.objects
                .iter()
                .any(|object| nib.class_of(object) == Some("NSLocalizableString"))
        };
        assert!(is_translated("Title"));
        assert!(!is_translated("Title "));
        assert!(!is_translated(" "));
    }

    #[test]
    fn attributed_text_keeps_a_font_of_the_program() {
        // `ibtool` has the system font in its place if the Mac does not have the font.
        let text = "<document><objects><placeholder id=\"-1\" \
                    placeholderIdentifier=\"IBFilesOwner\"/><view id=\"V-1\"><subviews><label id=\"L-1\" usesAttributedText=\"YES\">\
                    <attributedString key=\"attributedText\"><fragment content=\"A\"><attributes>\
                    <font key=\"NSFont\" size=\"17\" name=\"Example-Bold\"/></attributes></fragment>\
                    </attributedString></label></subviews></view></objects></document>";
        let document = xml::parse(text).expect("parses");
        let compiled = compile(&document, "Main", None).expect("compiles");
        let name = b"Example-Bold";
        assert!(
            compiled.files[0]
                .bytes
                .windows(name.len())
                .any(|part| part == name)
        );
    }

    #[test]
    fn a_document_from_before_xcode_8_has_the_colours_that_ibtool_writes() {
        // It is not `colorMatched`. It also has the edges of a controller, its size in a popover,
        // and a refresh control in the tint of the storyboard.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&source("Older.storyboard"), "Older", options);
            let catalogue = format!("{folder}Older.storyboardc");
            assert_same_catalogue(&compiled.expect("compiles"), &catalogue);
            let compiled = compile_for(&source("Older.xib"), "Older", options);
            let nib = format!("{folder}Older.nib");
            assert_same_as_ibtool(&compiled.expect("compiles"), "Older.nib", &nib);
        }
    }

    #[test]
    fn cells_with_a_content_configuration_are_the_ones_ibtool_writes() {
        // A cell in each style, and what the cell itself changes. The second table has margins.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&source("Rows.storyboard"), "Rows", options);
            let catalogue = format!("{folder}Rows.storyboardc");
            assert_same_catalogue(&compiled.expect("compiles"), &catalogue);
            let compiled = compile_for(&source("Rows.xib"), "Rows", options);
            let nib = format!("{folder}Rows.nib");
            assert_same_as_ibtool(&compiled.expect("compiles"), "Rows.nib", &nib);
        }
    }

    #[test]
    fn a_cell_with_a_content_configuration_has_no_views_of_its_own() {
        let refused = |style: &str, cell: &str, owner: &str, label: &str| {
            let text = format!(
                "<document><objects><placeholder id=\"-1\" placeholderIdentifier=\"IBFilesOwner\">\
                 {owner}</placeholder><tableViewCell id=\"C-1\" {cell}><tableViewCellContentView \
                 key=\"contentView\" id=\"CV-1\"><subviews><label id=\"L-1\">{label}</label></subviews>\
                 </tableViewCellContentView><listContentConfiguration key=\"contentConfiguration\" \
                 style=\"{style}\"/></tableViewCell></objects></document>"
            );
            compile(&xml::parse(&text).expect("parses"), "Main", None).err()
        };
        assert_eq!(refused("cell", "", "", ""), None);
        for (style, cell, owner, label, reason) in [
            ("other", "", "", "", "the style 'other'"),
            ("cell", "textLabel=\"L-1\"", "", "", "textLabel=\"L-1\""),
            (
                "cell",
                "",
                "<connections><outlet property=\"a\" destination=\"CV-1\" id=\"O-1\"/>\
                 </connections>",
                "",
                "CV-1",
            ),
            (
                "cell",
                "",
                "",
                "<connections><segue destination=\"V-1\" kind=\"show\" id=\"S-1\"/></connections>",
                "the <connections> of the <label> L-1",
            ),
            (
                "cell",
                "",
                "",
                "<accessibility key=\"accessibilityConfiguration\" label=\"A\"/>",
                "the <accessibility> of the <label> L-1",
            ),
        ] {
            let error = refused(style, cell, owner, label).expect("is refused");
            assert!(error.contains(reason), "unhelpful error: {error}");
        }
    }

    #[test]
    fn a_content_configuration_that_ibtool_leaves_out_gives_a_warning() {
        const CONFIGURATION: &str =
            "<listContentConfiguration key=\"contentConfiguration\" text=\"A\"/>";
        let warned = |text: &str| warnings(&xml::parse(text).expect("parses"), false);
        let only_static = |element: &str| {
            [format!(
                "left out, because only a table cell that is not a prototype can have it: the \
                 content configuration of the {element}"
            )]
        };
        let cell = format!(
            "<tableViewCell id=\"C-1\" reuseIdentifier=\"c\">{CONFIGURATION}</tableViewCell>"
        );
        assert_eq!(
            warned(&format!(
                "<tableView><prototypes>{cell}</prototypes></tableView>"
            )),
            only_static("<tableViewCell> C-1")
        );
        assert_eq!(
            warned(&format!(
                "<cells><collectionViewCell id=\"C-2\" reuseIdentifier=\"used\">{CONFIGURATION}\
                 </collectionViewCell></cells>"
            )),
            only_static("<collectionViewCell> C-2")
        );
        let with = |parts: &str| {
            format!(
                "<cells><tableViewCell id=\"C-3\"><tableViewCellContentView id=\"CV-3\"><rect/>\
                 <autoresizingMask/>{parts}</tableViewCellContentView>{CONFIGURATION}\
                 </tableViewCell></cells>"
            )
        };
        assert_eq!(warned(&with("")), [""; 0]);
        assert_eq!(
            warned(&with("<subviews><view id=\"V-1\"/></subviews><color/>")),
            [
                "left out, because the cell C-3 has a content configuration: <subviews>, <color> of \
              its content view"
            ]
        );
        let image = CONFIGURATION.replace("text=", "image=\"star\" imageToTextPadding=\"8\" text=");
        assert_eq!(
            warned(&with("").replace(CONFIGURATION, &image)),
            [
                "left out, because `ibtool` ignores it too: image of the content configuration of the \
                 cell C-3"
            ]
        );
    }

    #[test]
    fn a_scene_with_two_controllers_is_refused() {
        let text = "<document><scenes><scene><objects><viewController id=\"A-1\"/>\
                    <viewController id=\"B-1\"/></objects></scene></scenes></document>";
        let document = xml::parse(text).expect("parses");
        let error = compile(&document, "Two", None).expect_err("one would be lost");
        assert_eq!(error, "the scene of A-1 has another controller, B-1");
    }

    #[test]
    fn an_outlet_to_the_first_responder_is_refused() {
        // `ibtool` leaves it out. One is in a cell, one in the view of a scene, and two are
        // inside objects beside a controller.
        let label = |id: &str| format!("id=\"{id}\">");
        let outlet = "<connections><outlet property=\"next\" destination=\"bes-fr-aaa\" \
                      id=\"new-o0-aaa\"/></connections>";
        let text = source_text("Objects.storyboard");
        let mut changed = vec![text.replace(
            "<outlet property=\"helper\" destination=\"bes-h2-aaa\"",
            "<outlet property=\"helper\" destination=\"bes-fr-aaa\"",
        )];
        for id in ["bes-vw-aaa", "bes-l0-aaa", "bev-l0-aaa"] {
            changed.push(text.replace(&label(id), &format!("{}{outlet}", label(id))));
        }
        for changed in changed {
            assert_ne!(changed, text);
            let document = xml::parse(&changed).expect("parses");
            let error = compile(&document, "Objects", None).expect_err("it would be lost");
            assert!(error.contains("first responder"), "{error}");
        }
    }

    #[test]
    fn only_a_view_that_scrolls_has_a_guide_for_its_content() {
        let kinds = |view: &str| {
            let text = format!(
                "<{view}><viewLayoutGuide key=\"contentLayoutGuide\" id=\"C-1\"/>\
                 <viewLayoutGuide key=\"keyboard\" id=\"K-1\"/></{view}>"
            );
            view_guides::of(&xml::parse(&text).expect("parses")).len()
        };
        assert_eq!(kinds("scrollView"), 2);
        assert_eq!(kinds("view"), 1);
    }

    #[test]
    fn an_object_with_the_stock_class_has_no_class_of_its_own() {
        // `ibtool` writes the class `NSObject` as no class.
        let classes = |settings: &str| {
            let text = format!(
                "<document><objects><placeholder placeholderIdentifier=\"IBFilesOwner\" \
                 id=\"-1\"/><customObject id=\"O-1\" {settings}/></objects></document>"
            );
            let document = xml::parse(&text).expect("parses");
            let compiled = compile(&document, "Object", None).expect("compiles");
            let nib = Nib::parse(&compiled.files[0].bytes).expect("parses");
            let has = |name| nib.classes.iter().any(|class| class.name == name);
            (has("UICustomObject"), has("UIClassSwapper"))
        };
        assert_eq!(classes(""), (true, false));
        assert_eq!(classes("customClass=\"NSObject\""), (true, false));
        assert_eq!(classes("customClass=\"Helper\""), (false, true));
    }

    #[test]
    fn an_unknown_layout_attribute_names_the_one_of_interface_builder() {
        // `ibtool` writes a constraint without an attribute for it.
        let error = layout_attribute("lastBaseline").expect_err("is refused");
        assert!(error.contains("'baseline'"), "unhelpful error: {error}");
    }

    #[test]
    fn a_scene_does_not_leave_the_folder_of_its_storyboard() {
        let text = "<document initialViewController=\"V-1\"><scenes><scene><objects>\
                    <viewController id=\"V-1\" storyboardIdentifier=\"../up\">\
                    <view key=\"view\" id=\"WV-1\"/></viewController>\
                    </objects></scene></scenes></document>";
        let document = xml::parse(text).expect("parses");
        let error = compile(&document, "Main", None).expect_err("it is outside");
        assert!(error.contains("../up.nib"), "unhelpful error: {error}");
    }

    #[test]
    fn a_storyboard_using_something_unsupported_is_refused() {
        let text = "<document initialViewController=\"V-1\"><scenes><scene><objects>\
                    <viewController id=\"V-1\"><view key=\"view\" id=\"WV-1\"><subviews>\
                    <futureView id=\"D-1\"/></subviews></view></viewController>\
                    </objects></scene></scenes></document>";
        let document = xml::parse(text).expect("parses");
        let error = compile(&document, "Main", None).expect_err("is refused");
        assert!(error.contains("futureView"), "unhelpful error: {error}");
    }

    /// Why a storyboard is refused: one scene, with these in its view and in its
    /// controller, and these scenes after it.
    fn refusal(in_view: &str, in_controller: &str, scenes: &str) -> String {
        let text = format!(
            "<document initialViewController=\"V-1\"><scenes><scene><objects>\
             <viewController id=\"V-1\"><view key=\"view\" id=\"WV-1\">{in_view}</view>\
             {in_controller}</viewController></objects></scene>{scenes}</scenes></document>"
        );
        let document = xml::parse(&text).expect("parses");
        compile(&document, "Main", None).expect_err("is refused")
    }

    #[test]
    fn what_is_not_compiled_is_refused_by_name() {
        let segue = |attributes: &str| {
            let segue = format!("<segue id=\"S-1\" destination=\"V-1\" {attributes}/>");
            refusal("", &format!("<connections>{segue}</connections>"), "")
        };
        let from = |view: &str| {
            let segue = "<segue id=\"S-1\" destination=\"V-1\" kind=\"show\"/>";
            let view = format!("<{view} id=\"T-1\"><connections>{segue}</connections></{view}>");
            refusal(&format!("<subviews>{view}</subviews>"), "", "")
        };
        let inside = |view: &str, child: &str| {
            let name = view.split(' ').next().unwrap_or(view);
            let view = format!("<{view} id=\"T-1\">{child}</{name}>");
            refusal(&format!("<subviews>{view}</subviews>"), "", "")
        };
        const CONTAINER: &str = "<containerView id=\"E-1\"><connections><segue id=\"S-1\" \
                                 kind=\"embed\" destination=\"V-1\"/></connections></containerView>";
        let prototypes = |cells: &[(&str, &str)]| {
            let cells: String = cells
                .iter()
                .enumerate()
                .map(|(index, (identifier, child))| {
                    format!(
                        "<tableViewCell id=\"C-{index}\" reuseIdentifier=\"{identifier}\">\
                         {child}<tableViewCellContentView key=\"contentView\" \
                         id=\"CV-{index}\"/></tableViewCell>"
                    )
                })
                .collect();
            let table = "tableView dataMode=\"prototypes\"";
            inside(table, &format!("<prototypes>{cells}</prototypes>"))
        };
        let collection = |children: &str| {
            let layout = "<collectionViewFlowLayout key=\"collectionViewLayout\" id=\"L-1\"/>";
            inside("collectionView", &format!("{layout}{children}"))
        };
        let colour = |attributes: &str| {
            let colour = format!("<color key=\"backgroundColor\" {attributes}/>");
            inside("view", &colour)
        };
        let menu = |children: &str| {
            let menu =
                format!("<menu key=\"menu\" id=\"M\"><children>{children}</children></menu>");
            inside("button", &menu)
        };
        let configuration = |attributes: &str, children: &str| {
            let configuration = format!(
                "<buttonConfiguration key=\"configuration\" {attributes}>{children}</buttonConfiguration>"
            );
            inside("button", &configuration)
        };
        for (error, name) in [
            (
                refusal("<variation key=\"default\" hidden=\"YES\"/>", "", ""),
                "<variation> of the hidden",
            ),
            (
                refusal(
                    "",
                    "<tabBarItem key=\"tabBarItem\"><tabBarItemAppearance/></tabBarItem>",
                    "",
                ),
                "<tabBarItemAppearance>",
            ),
            (
                refusal(
                    "",
                    "<tabBarItem key=\"tabBarItem\" systemItem=\"odd\"/>",
                    "",
                ),
                "'odd'",
            ),
            (segue("kind=\"popover\""), "'popover'"),
            (
                segue("kind=\"popoverPresentation\""),
                "S-1 has nothing to point at",
            ),
            (segue("kind=\"custom\""), "class"),
            (segue("kind=\"unwind\""), "action"),
            (from("label"), "<label>"),
            (
                inside("button", "<buttonConfiguration key=\"configuration\"/>"),
                "<buttonConfiguration> without a style",
            ),
            (configuration("style=\"glass\"", ""), "style=\"glass\""),
            (
                configuration("style=\"filled\" imagePlacement=\"middle\"", ""),
                "imagePlacement=\"middle\"",
            ),
            (
                configuration("style=\"filled\"", "<attributedString key=\"other\"/>"),
                "<attributedString>",
            ),
            (inside("label", "<menu key=\"menu\" id=\"M\"/>"), "<menu>"),
            (menu("<deferred/>"), "<deferred>"),
            (
                menu("<command id=\"K\" image=\"star\"/>"),
                "image of a <command>",
            ),
            (
                menu("<command id=\"K\" input=\"k\"/>"),
                "input of a <command>",
            ),
            (
                menu("<command id=\"K\"><alternates/></command>"),
                "<alternates>",
            ),
            (
                menu("<menu id=\"N\" isSystemItem=\"YES\"/>"),
                "isSystemItem of a <menu>",
            ),
            (
                menu(
                    "<command id=\"K\"><connections><action selector=\"a:\" \
                     destination=\"gone\"/></connections></command>",
                ),
                "\"gone\"",
            ),
            (
                menu("<command id=\"K\"><connections><segue/></connections></command>"),
                "cannot find",
            ),
            (
                menu("<menu id=\"N\" identifier=\"twice\"/><menu id=\"O\" identifier=\"twice\"/>"),
                "\"twice\"",
            ),
            (
                menu(
                    "<command id=\"K\" propertyListString=\"twice\"/>\
                     <command id=\"L\" propertyListString=\"twice\"/>",
                ),
                "\"twice\"",
            ),
            (
                inside(
                    "button showsMenuAsPrimaryAction=\"YES\" changesSelectionAsPrimaryAction=\"YES\"",
                    "<menu key=\"menu\" id=\"M\"/>",
                ),
                "pop-up button has no command",
            ),
            // `ibtool` itself ends without a message for a view in a text view.
            (
                inside("textView", "<subviews><view id=\"I-1\"/></subviews>"),
                "<subviews>",
            ),
            (
                inside("searchBar searchBarStyle=\"round\"", ""),
                "searchBarStyle=\"round\"",
            ),
            // `ibtool` itself ends without a message for this one.
            (
                inside("control", "<subviews><view id=\"I-1\"/></subviews>"),
                "<subviews>",
            ),
            (
                inside(
                    "stackView",
                    "<variation key=\"widthClass=regular\" alpha=\"0.5\"/>",
                ),
                "<variation> of the alpha",
            ),
            // An app built with `ibtool` stops when it loads this one.
            (
                inside(
                    "label",
                    "<variation key=\"widthClass=regular\"><color key=\"highlightedColor\" \
                     systemColor=\"systemRedColor\"/></variation>",
                ),
                "<variation> of the highlightedColor",
            ),
            (
                inside("view", "<variation key=\"theme=dark\" hidden=\"YES\"/>"),
                "variation 'theme=dark'",
            ),
            (
                inside(
                    "imageView",
                    "<variation key=\"widthClass=regular\"><imageReference key=\"image\" \
                     image=\"star\"/></variation>",
                ),
                "<imageReference>",
            ),
            (
                inside(
                    "view",
                    "<variation key=\"widthClass=regular\"><mask key=\"guides\"/></variation>",
                ),
                "guides",
            ),
            (
                inside(
                    "view",
                    "<variation key=\"widthClass=regular\"><mask key=\"subviews\">\
                     <toggle reference=\"X-1\"/></mask></variation>",
                ),
                "<toggle>",
            ),
            (
                inside(
                    "view",
                    "<constraints><constraint firstAttribute=\"width\" id=\"X-1\">\
                     <variation key=\"widthClass=regular\" constant=\"1\"><color/></variation>\
                     </constraint></constraints>",
                ),
                "<color>",
            ),
            (inside("stackView axis=\"depth\"", ""), "axis=\"depth\""),
            (
                inside("scrollView", "<refreshControl key=\"refreshControl\"/>"),
                "<refreshControl>",
            ),
            (
                inside("tableView", "<refreshControl key=\"refreshControl\"/>"),
                "<refreshControl>",
            ),
            (prototypes(&[("twice", ""), ("twice", "")]), "'twice'"),
            (
                refusal(
                    "",
                    "<navigationItem key=\"navigationItem\" id=\"N-1\">\
                     <tableView dataMode=\"prototypes\" key=\"titleView\" id=\"T-1\"><prototypes>\
                     <tableViewCell id=\"C-1\" reuseIdentifier=\"cell\"/></prototypes>\
                     </tableView></navigationItem>",
                    "",
                ),
                "a prototype cell in a bar",
            ),
            (
                prototypes(&[("cell", CONTAINER)]),
                "<containerView> in a cell",
            ),
            (
                prototypes(&[(
                    "cell",
                    "<view key=\"backgroundView\" id=\"B-1\"/><connections>\
                     <outlet property=\"panel\" destination=\"B-1\" id=\"O-1\"/></connections>",
                )]),
                "the cell 'cell' has a connection to B-1, and this cannot find B-1",
            ),
            (
                inside(
                    "tableView dataMode=\"static\"",
                    "<sections><tableViewSection id=\"X-1\"/></sections>",
                ),
                "static cells outside a table view controller",
            ),
            // `ibtool` itself ends without a message for this one.
            (inside("collectionView", "<cells/>"), "no layout"),
            (
                collection(
                    "<cells><collectionViewCell id=\"E-1\" reuseIdentifier=\"twice\"/>\
                     <collectionViewCell id=\"E-2\" reuseIdentifier=\"twice\"/></cells>",
                ),
                "'twice'",
            ),
            (
                collection(
                    "<cells><collectionViewCell id=\"E-1\" reuseIdentifier=\"cell\">\
                     <view key=\"contentView\" id=\"E-2\"><subviews/></view>\
                     </collectionViewCell></cells>",
                ),
                "the content view of the cell E-1",
            ),
            // The width would be a part of the space, and not what the document says.
            (
                inside(
                    "view",
                    "<subviews><view id=\"I-1\"><frame key=\"frameInset\" minX=\"9\" maxX=\"9\"/>\
                     <autoresizingMask key=\"autoresizingMask\" widthSizable=\"YES\" \
                     flexibleMaxX=\"YES\"/></view></subviews>",
                ),
                "<frame>",
            ),
            (inside("activityIndicatorView style=\"huge\"", ""), "'huge'"),
            (
                inside(
                    "label",
                    "<string key=\"text\" base64-UTF8=\"YES\">?</string>",
                ),
                "base64",
            ),
            (
                inside(
                    "label usesAttributedText=\"YES\"",
                    "<attributedString key=\"attributedText\"><fragment content=\"A\">\
                     <attributes><font key=\"NSFont\" metaFont=\"titleBar\"/></attributes>\
                     </fragment></attributedString>",
                ),
                "titleBar",
            ),
            (
                inside("label", "<color key=\"textColor\" name=\"Odd\"/>"),
                "lack the colour Odd",
            ),
            (
                inside(
                    "view",
                    "<userDefinedRuntimeAttributes><userDefinedRuntimeAttribute \
                     type=\"odd\" keyPath=\"a.b\"/></userDefinedRuntimeAttributes>",
                ),
                "'a.b'",
            ),
            (
                refusal(
                    "<subviews><textField id=\"T-1\" borderStyle=\"odd\"/></subviews>",
                    "",
                    "",
                ),
                "borderStyle=\"odd\"",
            ),
            (
                colour("cyan=\"1\" alpha=\"1\" colorSpace=\"deviceCMYK\""),
                "deviceCMYK",
            ),
            (
                colour("name=\"labelColor\" catalog=\"System\" colorSpace=\"catalog\""),
                "catalog",
            ),
            (
                colour(
                    "red=\"1.2\" green=\"0.2\" blue=\"0\" alpha=\"1\" colorSpace=\"custom\" \
                     customColorSpace=\"sRGB\"",
                ),
                "over 1",
            ),
            (colour("systemColor=\"oddColor\""), "oddColor"),
            (colour("name=\"Brand\""), "Brand"),
        ] {
            assert!(error.contains(name), "unhelpful error: {error}");
        }
    }

    #[test]
    fn a_segue_that_leads_nowhere_is_refused() {
        let error = refusal(
            "",
            "<connections><segue id=\"S-1\" kind=\"show\" destination=\"GONE\"/></connections>",
            "",
        );
        assert!(error.contains("GONE"), "unhelpful error: {error}");
    }

    #[test]
    fn controllers_are_the_ones_ibtool_writes() {
        // Every controller of UIKit and other frameworks, inside each other and alone, popovers
        // from views and buttons, scenes of other storyboards, and ones the program makes.
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let document = source("Controllers.storyboard");
            let compiled = compile_for(&document, "Controllers", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Controllers.storyboardc"));
            assert_eq!(warnings(&document, false), [""; 0]);
        }
    }

    /// A storyboard that starts with this controller, `C-1`, and has the scenes `V-1` and `V-2`.
    fn starting_with(controller: &str) -> Element {
        let scenes = ["V-1", "V-2"].map(|id| {
            format!(
                "<scene><objects><viewController id=\"{id}\"><view key=\"view\" id=\"{id}-view\"/>\
                 </viewController></objects></scene>"
            )
        });
        let text = format!(
            "<document initialViewController=\"C-1\"><scenes><scene><objects>{controller}\
             </objects></scene>{}</scenes></document>",
            scenes.concat()
        );
        xml::parse(&text).expect("parses")
    }

    #[test]
    fn a_placeholder_has_only_its_class_and_its_identifier() {
        let holding = |settings: &str| {
            starting_with(&format!(
                "<tabBarController id=\"C-1\"><tabBar key=\"tabBar\" id=\"B-1\"/><connections>\
                 <segue id=\"S-1\" kind=\"relationship\" relationship=\"viewControllers\" \
                 destination=\"P-1\"/></connections></tabBarController></objects></scene><scene>\
                 <objects><viewControllerPlaceholder storyboardName=\"Other\" id=\"P-1\" {settings}/>"
            ))
        };
        let has = |settings: &str, text: &str| {
            let compiled = compile(&holding(settings), "M", None).expect("compiles");
            let mut parts = compiled
                .files
                .iter()
                .flat_map(|file| file.bytes.windows(text.len()));
            parts.any(|part| part == text.as_bytes())
        };
        let class = "UIStoryboardViewControllerPlaceholder";
        assert!(has("", class));
        assert!(has("customClass=\"Mine\"", "Mine") && has("customClass=\"Mine\"", class));
        let presented = "modalPresentationStyle=\"fullScreen\"";
        assert!(!has(presented, "UIModalPresentationStyle"));
    }

    #[test]
    fn what_a_controller_cannot_hold_or_be_is_refused_by_name() {
        let split = |relationships: &[(&str, &str)]| {
            let segues = relationships.iter().enumerate();
            let segues = segues.map(|(index, (relationship, more))| {
                format!(
                    "<segue id=\"S-{index}\" kind=\"relationship\" destination=\"V-{}\" \
                     relationship=\"{relationship}\" {more}/>",
                    index + 1
                )
            });
            format!(
                "<splitViewController id=\"C-1\"><connections>{}</connections>\
                 </splitViewController>",
                segues.collect::<String>()
            )
        };
        let (master, detail) = ("masterViewController", "detailViewController");
        let complete = starting_with(&split(&[(master, ""), (detail, "")]));
        compile(&complete, "M", None).expect("compiles");
        let made = "destinationCreationSelector=\"make:\"";
        for (controller, reason) in [
            // `ibtool` leaves this one out without a message.
            (
                split(&[("inspectorViewController", "")]),
                "a <splitViewController> with the relationship 'inspectorViewController'",
            ),
            (
                split(&[(master, ""), (master, "")]),
                "C-1 has a second masterViewController",
            ),
            (
                split(&[(master, made), (detail, "")]),
                "a destinationCreationSelector for only some",
            ),
            (
                "<pageViewController id=\"C-1\" spineLocation=\"mid\"/>".to_string(),
                "a spine in the middle but only one side",
            ),
            (
                "<pageViewController id=\"C-1\" spineLocation=\"top\"/>".to_string(),
                "spineLocation=\"top\"",
            ),
            (
                "<splitViewController id=\"C-1\" behavior=\"push\"/>".to_string(),
                "behavior=\"push\"",
            ),
            (
                "<searchController id=\"C-1\"/>".to_string(),
                "<searchController>",
            ),
        ] {
            let error = compile(&starting_with(&controller), "M", None).expect_err(reason);
            assert!(error.contains(reason), "{error}");
        }
    }

    #[test]
    fn what_a_nib_does_not_have_of_a_controller_gives_a_warning() {
        let popover = |connection: &str| {
            starting_with(&format!(
                "<viewController id=\"C-1\"><view key=\"view\" id=\"W-1\"/><connections>\
                 <segue id=\"S-1\" kind=\"popoverPresentation\" destination=\"V-1\" \
                 popoverAnchorView=\"W-1\"><connections>{connection}</connections></segue>\
                 </connections></viewController>"
            ))
        };
        let picker = |source: &str| {
            starting_with(&format!(
                "<imagePickerController id=\"C-1\" sourceType=\"{source}\"/>"
            ))
        };
        let segue = |settings: &str| {
            starting_with(&format!(
                "<viewController id=\"C-1\"><view key=\"view\" id=\"W-1\"/><connections>\
                 <segue id=\"S-1\" destination=\"V-1\" {settings}/></connections>\
                 </viewController>"
            ))
        };
        let passthrough = "<outletCollection property=\"popoverPassthroughViews\" \
                           destination=\"W-1\" id=\"O-1\"/>";
        for (document, lost) in [
            (
                popover(passthrough),
                "popoverPassthroughViews of the <segue> S-1",
            ),
            (
                picker("camera"),
                "sourceType of the <imagePickerController> C-1",
            ),
            (
                starting_with(
                    "<viewController id=\"C-1\"><view key=\"view\" id=\"W-1\"><subviews>\
                     <containerView id=\"E-1\"><connections><segue id=\"S-1\" kind=\"embed\" \
                     destination=\"V-1\" customClass=\"Mine\"/></connections></containerView>\
                     </subviews></view></viewController>",
                ),
                "customClass of the <segue> S-1",
            ),
            (
                segue(
                    "kind=\"show\" modalPresentationStyle=\"fullScreen\" \
                     popoverAnchorView=\"W-1\" splitViewControllerTargetIndex=\"1\"",
                ),
                "modalPresentationStyle, popoverAnchorView, splitViewControllerTargetIndex of \
                 the <segue> S-1",
            ),
            (
                starting_with(
                    "<viewControllerPlaceholder storyboardName=\"Other\" id=\"C-1\" \
                     modalPresentationStyle=\"fullScreen\" title=\"A\"><toolbarItems/>\
                     </viewControllerPlaceholder>",
                ),
                "modalPresentationStyle, title, toolbarItems of the \
                 <viewControllerPlaceholder> C-1",
            ),
        ] {
            let expected = format!("left out, because a nib has no place for it: {lost}");
            assert_eq!(warnings(&document, false), [expected]);
            compile(&document, "M", None).expect("compiles");
        }
        for complete in [
            picker("photoLibrary"),
            segue("kind=\"presentation\" modalPresentationStyle=\"fullScreen\" animates=\"NO\""),
        ] {
            assert_eq!(warnings(&complete, false), [""; 0]);
        }

        let other = popover("<outlet property=\"other\" destination=\"W-1\" id=\"O-1\"/>");
        let error = compile(&other, "M", None).expect_err("is refused");
        assert!(error.contains("a <outlet> of the <segue> S-1"), "{error}");
    }

    #[test]
    fn a_controller_that_holds_itself_is_refused() {
        let lead =
            "<connections><segue id=\"S-1\" kind=\"show\" destination=\"N-1\"/></connections>";
        let bar = "<navigationBar key=\"navigationBar\" id=\"B-1\"/>";
        let navigation = |relationship: &str| {
            format!(
                "<scene><objects><navigationController id=\"N-1\">{bar}{relationship}\
                 </navigationController></objects></scene>"
            )
        };
        // One that holds itself would otherwise be compiled for ever.
        let itself = "<connections><segue id=\"S-2\" kind=\"relationship\" \
                      relationship=\"rootViewController\" destination=\"N-1\"/></connections>";
        let error = refusal("", lead, &navigation(itself));
        assert!(error.contains("holds another one"), "{error}");
        let itself = "<splitViewController id=\"C-1\"><connections><segue id=\"S-1\" \
                      kind=\"relationship\" relationship=\"masterViewController\" \
                      destination=\"C-1\"/></connections></splitViewController>";
        let error = compile(&starting_with(itself), "M", None).expect_err("is refused");
        assert!(error.contains("C-1 is held twice"), "{error}");
    }

    #[test]
    fn text_fields_are_the_ones_ibtool_writes() {
        // Four fields, which between them set every attribute that is compiled.
        let compiled = compile(&source("Fields.storyboard"), "Fields", None).expect("compiles");
        assert_same_catalogue(&compiled, "Fields.storyboardc");
    }

    #[test]
    fn attributed_text_is_the_one_ibtool_writes() {
        // Labels, text fields, a button and a button with a configuration, with text of
        // one look and of more, and every attribute that is compiled.
        let compiled = compile(&source("Text.storyboard"), "Text", None).expect("compiles");
        assert_same_catalogue(&compiled, "Text.storyboardc");
    }

    #[test]
    fn what_attributed_text_loses_gives_a_warning() {
        assert_eq!(
            warnings(&source("Text.storyboard"), false),
            [
                "the text \"One two\" loses what a compiled interface does not hold: NSLink",
                "the text \"Buy now\" loses what a compiled interface does not hold: \
                 baseWritingDirection",
            ]
        );
        assert_eq!(warnings(&source("Labels.storyboard"), false), [""; 0]);

        let text = |attributes: &str| {
            let fragment = format!("<fragment content=\"A\"><attributes>{attributes}</attributes>");
            xml::parse(&format!(
                "<label usesAttributedText=\"YES\"><attributedString key=\"attributedText\">\
                 {fragment}</fragment><fragment content=\"B\"><attributes><paragraphStyle \
                 key=\"NSParagraphStyle\" alignment=\"left\"/></attributes></fragment>\
                 </attributedString></label>"
            ))
            .expect("parses")
        };
        let style = |inside: &str| {
            format!(
                "<paragraphStyle key=\"NSParagraphStyle\" alignment=\"left\">{inside}</paragraphStyle>"
            )
        };
        assert_eq!(warnings(&text(&style("")), false), [""; 0]);
        let tabs = warnings(
            &text(&style("<tabStops><textTab location=\"28\"/></tabStops>")),
            false,
        );
        assert!(tabs[0].ends_with("every paragraph style after the first, tabStops"));

        // Only a label has one style for all of its text.
        let mut view = text(&style("<tabStops><textTab location=\"28\"/></tabStops>"));
        for name in ["textView", "textField"] {
            view.name = name.to_string();
            let lost = warnings(&view, false);
            assert!(lost[0].ends_with("does not hold: tabStops"), "{lost:?}");
        }

        let field = "<textField allowsEditingTextAttributes=\"YES\" text=\"A\"/>";
        let field = warnings(&xml::parse(field).expect("parses"), false);
        assert!(field[0].ends_with("so it loses its text"), "{field:?}");
    }

    #[test]
    fn menus_are_the_ones_ibtool_writes() {
        // Menus inside menus, their options, and commands with a state, attributes and an
        // action. A xib has the actions as connections.
        let compiled = compile(&source("Menus.storyboard"), "Menus", None).expect("compiles");
        assert_same_catalogue(&compiled, "Menus.storyboardc");
        let xib = compile(&source("Menu.xib"), "Menu", None).expect("compiles");
        assert_same_as_ibtool(&xib, "Menu.nib", "Menu.nib");
    }

    #[test]
    fn a_menu_without_an_identifier_gets_one_from_the_document() {
        // `ibtool` makes up another one each time.
        fn remove_names(element: &mut Element) {
            element.attributes.remove("identifier");
            element.attributes.remove("propertyListString");
            element.children.iter_mut().for_each(remove_names);
        }
        let mut document = source("Menu.xib");
        remove_names(&mut document);
        let compiled = compile(&document, "Menu", None).expect("compiles");
        let bytes = &compiled.files[0].bytes;
        for name in [
            "com.apple.ib.menu.dynamic.M-2",
            "com.apple.command-tag.ib.copy",
        ] {
            let mut windows = bytes.windows(name.len());
            assert!(windows.any(|text| text == name.as_bytes()), "{name}");
        }
    }

    #[test]
    fn an_action_of_a_command_that_is_lost_gives_a_warning() {
        assert_eq!(warnings(&source("Menus.storyboard"), false), [""; 0]);
        let xib = warnings(&source("Menu.xib"), false);
        assert_eq!(xib.len(), 3);
        assert!(xib[0].starts_with("the command \"Copy\" does nothing"));

        let two = "<document><scenes/><command title=\"A\"><connections><action selector=\"a:\"/>\
                   <action selector=\"b:\"/></connections></command></document>";
        let two = warnings(&xml::parse(two).expect("parses"), false);
        assert!(two[0].starts_with("the command \"A\" has more than one action"));
    }

    #[test]
    fn settings_are_the_ones_ibtool_writes() {
        // Fonts, images, the states of a button, tints, margins, accessibility and
        // runtime attributes, on the views and on the controller.
        let compiled = compile(&source("Settings.storyboard"), "Settings", None).expect("compiles");
        assert_same_catalogue(&compiled, "Settings.storyboardc");
    }

    #[test]
    fn colours_are_the_ones_ibtool_writes() {
        // Every colour space, system colour and way to name one, on a view of its own:
        // the values a conversion gives, to the last bit.
        let compiled = compile(&source("Colours.storyboard"), "Colours", None).expect("compiles");
        assert_same_catalogue(&compiled, "Colours.storyboardc");
        // In a xib, a named colour in attributed text has its own components.
        let compiled = compile(&source("Colours.xib"), "Colours", None).expect("compiles");
        assert_same_as_ibtool(&compiled, "Colours.nib", "Colours.nib");
    }

    #[test]
    fn button_configurations_are_the_ones_ibtool_writes() {
        // Each style, corner, size and placement, and the settings that decide the
        // colour behind the button.
        let compiled = compile(&source("Buttons.storyboard"), "Buttons", None).expect("compiles");
        assert_same_catalogue(&compiled, "Buttons.storyboardc");
    }

    #[test]
    fn segues_are_the_ones_ibtool_writes() {
        // A navigation controller, and a segue of each kind: performed by a button,
        // by the program, by a container view, and back through an exit.
        let compiled =
            compile(&source("Segues.storyboard"), "Segues", Some("SceneApp")).expect("compiles");
        assert_same_catalogue(&compiled, "Segues.storyboardc");
    }

    #[test]
    fn previews_of_segues_are_the_ones_ibtool_writes() {
        // Buttons and a control, one with a commit and a preview of its own, cells of a table and
        // of a collection view, buttons inside cells and headers, and the accessory of a cell.
        let storyboard = source("Previews.storyboard");
        for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&storyboard, "", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}Previews.storyboardc"));
        }
    }

    #[test]
    fn a_preview_that_ibtool_does_not_compile_is_refused_by_name() {
        let commit = "<segue key=\"commit\" inheritsFrom=\"parent\" id=\"C-1\"/>";
        let preview = "<segue key=\"preview\" inheritsFrom=\"commit\" id=\"P-1\"/>";
        let settle = |source: &str, inside: &str| {
            let segue =
                format!("<segue id=\"S-1\" kind=\"show\" destination=\"D-1\">{inside}</segue>");
            let text =
                format!("<{source} id=\"V-1\"><connections>{segue}</connections></{source}>");
            previewing::settle(&mut xml::parse(&text).expect("parses"))
        };
        let both = [commit, preview].concat();
        assert_eq!(settle("button", &both), Ok(()));
        let odd = "<segue key=\"preview\" kind=\"custom\" destination=\"D-1\" id=\"P-1\"/>";
        for (source, inside, expected) in [
            ("button", commit, "needs both a commit and a preview"),
            ("button", preview, "needs both a commit and a preview"),
            (
                "button",
                &[commit, odd].concat(),
                "a preview of kind 'custom'",
            ),
            (
                "barButtonItem",
                &both,
                "the <segue> of the <barButtonItem> V-1",
            ),
            (
                "viewController",
                &both,
                "the <segue> of the <viewController> V-1",
            ),
        ] {
            let refused = settle(source, inside).expect_err("is refused");
            assert!(refused.contains(expected), "{refused}");
        }
    }

    #[test]
    fn a_preview_in_a_list_in_a_reused_cell_is_refused_by_name() {
        // The controller, which registers the list, is not in the nib of the cell.
        let settle = |holder: &str| {
            let text = format!(
                "<tableView id=\"T-1\"><{holder}><tableViewCell id=\"C-1\"><collectionView \
                 id=\"L-1\"><cells><collectionViewCell id=\"V-1\"><connections><segue id=\"S-1\" \
                 kind=\"show\" destination=\"D-1\"><segue key=\"commit\" \
                 inheritsFrom=\"parent\" id=\"C-2\"/><segue key=\"preview\" \
                 inheritsFrom=\"commit\" id=\"P-1\"/></segue></connections>\
                 </collectionViewCell></cells></collectionView></tableViewCell></{holder}>\
                 </tableView>"
            );
            previewing::settle(&mut xml::parse(&text).expect("parses"))
        };
        assert_eq!(settle("cells"), Ok(()));
        let refused = settle("prototypes").expect_err("is refused");
        assert!(refused.contains("in the <collectionView> L-1, which is in a cell"));
    }

    #[test]
    fn a_setting_that_is_not_known_gives_a_warning() {
        let compile = |label: &str| {
            let text = format!(
                "<document type=\"com.apple.InterfaceBuilder3.CocoaTouch.XIB\" version=\"3.0\">\
                 <objects><placeholder placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/><view contentMode=\"scaleToFill\" id=\"V-1\"><rect key=\"frame\" x=\"0.0\" \
                 y=\"0.0\" width=\"100\" height=\"100\"/><subviews>{label}</subviews></view></objects>\
                 </document>"
            );
            let document = xml::parse(&text).expect("parses");
            compile_for(&document, "", Options::default()).expect("compiles");
            unused_settings(&document)
        };
        let label = |id: &str, settings: &str, parts: &str| {
            format!(
                "<label opaque=\"NO\" userLabel=\"Mine\" text=\"A\" {settings} id=\"{id}\"><rect \
                 key=\"frame\" x=\"0.0\" y=\"0.0\" width=\"10\" height=\"10\"/>{parts}</label>"
            )
        };
        assert_eq!(compile(&label("L-1", "", "")), Vec::<String>::new());
        let one = label("L-1", "sparkles=\"YES\"", "");
        assert_eq!(
            compile(&one),
            [
                "Paron does not know the setting sparkles of a <label> (L-1), so the app does not get it"
            ]
        );
        let two = label(
            "L-2",
            "sparkles=\"NO\"",
            "<size key=\"glow\" width=\"1\" height=\"1\"/>",
        );
        assert_eq!(
            compile(&[one, two].concat()),
            [
                "Paron does not know the <size> glow of a <label> (L-2), so the app does not get it",
                "Paron does not know the setting sparkles of a <label> (L-1 and 1 more), so the app \
                 does not get it",
            ]
        );
    }

    #[test]
    fn every_setting_of_the_samples_is_known() {
        let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/StoryboardSample");
        let mut count = 0;
        for entry in std::fs::read_dir(samples).expect("lists") {
            let path = entry.expect("lists").path();
            let ending = path.extension().unwrap_or_default();
            if ending != "storyboard" && ending != "xib" {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("reads");
            let document = xml::parse(&text).expect("parses");
            if compile_for(&document, "", Options::default()).is_ok() {
                assert_eq!(unused_settings(&document), Vec::<String>::new(), "{path:?}");
                count += 1;
            }
        }
        assert!(count > 50, "only {count} samples compile");
    }

    #[test]
    fn a_cell_with_two_previews_is_refused_by_name() {
        let segue = |number: u8| {
            format!(
                "<segue id=\"S-{number}\" kind=\"show\" destination=\"D-1\">\
                 <segue key=\"commit\" inheritsFrom=\"parent\" id=\"C-{number}\"/>\
                 <segue key=\"preview\" inheritsFrom=\"commit\" id=\"P-{number}\"/></segue>"
            )
        };
        let cell = format!(
            "<tableViewCell id=\"V-1\"><connections>{}{}</connections></tableViewCell>",
            segue(1),
            segue(2)
        );
        let refused = previewing::settle(&mut xml::parse(&cell).expect("parses"));
        let refused = refused.expect_err("is refused");
        assert!(refused.contains("more than one <segue> of V-1 has a preview"));
    }

    #[test]
    fn objects_and_connections_are_in_the_order_ibtool_has_them() {
        // Views three deep, each with a connection, accessibility settings or a runtime
        // attribute, more than ten segues from them, and four of the controller.
        let compiled = compile(&source("Order.storyboard"), "Order", None).expect("compiles");
        assert_same_catalogue(&compiled, "Order.storyboardc");
    }

    #[test]
    fn tab_bars_are_the_ones_ibtool_writes() {
        // Tabs that are a view controller, a navigation controller and a tab bar
        // controller, with items of each sort and without one, and segues.
        let compiled = compile(&source("Tabs.storyboard"), "Tabs", None).expect("compiles");
        assert_same_catalogue(&compiled, "Tabs.storyboardc");
    }

    #[test]
    fn table_views_are_the_ones_ibtool_writes() {
        // Prototype cells with outlets, actions and segues, sections of static cells of
        // each style, headers and footers, and a table that is not the controller's view.
        let compiled = compile(&source("Tables.storyboard"), "Tables", None).expect("compiles");
        assert_same_catalogue(&compiled, "Tables.storyboardc");
        // A xib has its connections in another order.
        let cell = compile(&source("Cell.xib"), "Cell", None).expect("compiles");
        assert_same_as_ibtool(&cell, "Cell.nib", "Cell.nib");
    }

    #[test]
    fn a_controller_with_nil_for_its_view_has_only_its_own_nib() {
        let document = "<document initialViewController=\"V-1\"><scenes><scene><objects>\
                        <viewController id=\"V-1\"><nil key=\"view\"/></viewController>\
                        </objects></scene></scenes></document>";
        let document = xml::parse(document).expect("parses");
        let compiled = compile(&document, "Main", None).expect("compiles");
        let names: Vec<&str> = compiled
            .files
            .iter()
            .map(|file| file.name.as_str())
            .collect();
        assert_eq!(names, ["UIViewController-V-1.nib", "Info.plist"]);
    }

    #[test]
    fn stack_views_are_the_ones_ibtool_writes() {
        // Every distribution and alignment, margins, one stack view in another, and stack
        // views that are the view of their controller.
        let compiled = compile(&source("Stacks.storyboard"), "Stacks", None).expect("compiles");
        assert_same_catalogue(&compiled, "Stacks.storyboardc");
    }

    #[test]
    fn controls_are_the_ones_ibtool_writes() {
        // Switches, sliders, steppers, page controls, progress views, activity indicators
        // and controls of the app, with each of their settings, actions and segues.
        let compiled = compile(&source("Controls.storyboard"), "Controls", None).expect("compiles");
        assert_same_catalogue(&compiled, "Controls.storyboardc");
    }

    #[test]
    fn scroll_views_and_controls_are_the_ones_ibtool_writes_for_each_deployment_target() {
        // A page that scrolls, with the guides of its content and its frame, each setting,
        // and views that take another size than the document gives. The xib has a switch
        // with and without a frame, which stays as large as the document says.
        for (folder, targets) in [("iOS16/", ["15.0", "16.4"]), ("", ["17.0", "27.0"])] {
            for target in targets {
                let options = Options {
                    minimum_os: Some(target),
                    ..Options::default()
                };
                let scrolls = source("Scrolls.storyboard");
                let compiled = compile_for(&scrolls, "Scrolls", options).expect("compiles");
                assert_same_catalogue(&compiled, &format!("{folder}Scrolls.storyboardc"));
                let controls = source("Controls.xib");
                let compiled = compile_for(&controls, "Controls", options).expect("compiles");
                assert_same_as_ibtool(&compiled, "Controls.nib", &format!("{folder}Controls.nib"));
            }
        }
    }

    #[test]
    fn a_controller_that_two_others_hold_is_refused() {
        let hold = |id: &str, tabs: &str| {
            let relationships: String = tabs
                .chars()
                .map(|tab| {
                    format!(
                        "<segue id=\"{id}{tab}\" kind=\"relationship\" \
                         relationship=\"viewControllers\" destination=\"{tab}\"/>"
                    )
                })
                .collect();
            format!(
                "<scene><objects><tabBarController id=\"{id}\"><connections>{relationships}\
                 </connections></tabBarController></objects></scene>"
            )
        };
        let leaf = "<scene><objects><viewController id=\"L\"/></objects></scene>";
        let lead = "<connections><segue id=\"S-1\" kind=\"show\" destination=\"T\"/></connections>";
        let twice = format!("{}{}{leaf}", hold("T", "UL"), hold("U", "L"));
        let error = refusal("", lead, &twice);
        assert!(error.contains("L is held twice"), "{error}");
        // One that holds itself would otherwise be compiled for ever.
        let error = refusal("", lead, &hold("T", "T"));
        assert!(error.contains("T is held twice"), "{error}");
    }

    /// Check every file of a storyboard against what `ibtool` wrote, and that there
    /// are no others.
    fn assert_same_catalogue(compiled: &CompiledStoryboard, oracle: &str) {
        let directory = crate::test_fixtures::fixture("StoryboardSample/compiled").join(oracle);
        let mut theirs: Vec<String> = std::fs::read_dir(&directory)
            .expect("the oracle")
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        let mut ours: Vec<String> = compiled
            .files
            .iter()
            .map(|file| file.name.clone())
            .collect();
        theirs.sort();
        ours.sort();
        assert_eq!(ours, theirs);
        for file in &compiled.files {
            if file.name.ends_with(".nib") {
                assert_same_as_ibtool(compiled, &file.name, &format!("{oracle}/{}", file.name));
                continue;
            }
            let ours = std::str::from_utf8(&file.bytes).expect("our plist is text");
            let ours = crate::formats::xmlplist::parse(ours).expect("our plist parses");
            let theirs = std::fs::read(directory.join(&file.name)).expect("the oracle");
            let theirs = crate::formats::bplist::parse(&theirs).expect("ibtool's plist parses");
            assert_eq!(sorted(&ours), sorted(&theirs), "{oracle}/{}", file.name);
        }
    }

    /// A plist with every dictionary in the order of its keys.
    fn sorted(plist: &crate::formats::plist::Plist) -> crate::formats::plist::Plist {
        use crate::formats::plist::{Plist, PlistDict};
        let Plist::Dict(dict) = plist else {
            return plist.clone();
        };
        let mut entries: Vec<(String, Plist)> = dict
            .entries()
            .iter()
            .map(|(key, value)| (key.clone(), sorted(value)))
            .collect();
        entries.sort_by(|(a, _), (b, _)| a.cmp(b));
        Plist::Dict(PlistDict::from_entries(entries))
    }

    #[test]
    fn every_scene_is_compiled_as_ibtool_does() {
        // A scene with outlets and actions, one with an identifier, one with no
        // view, and one that nothing leads to, which is left out. The first belongs
        // to the module being built, not to the one the document names.
        let compiled =
            compile(&source("Scenes.storyboard"), "Scenes", Some("SceneApp")).expect("compiles");
        assert_same_catalogue(&compiled, "Scenes.storyboardc");
    }

    #[test]
    fn views_have_the_sizes_ibtool_gives_them_for_each_deployment_target() {
        // The same scenes, without a screen and with half of an iPad. They have every
        // autoresizing mask, views without a frame, the header and the footer of a table,
        // and controllers with a size from themselves, a container and a navigation
        // controller.
        for name in ["Sizes", "SplitView"] {
            let document = source(&format!("{name}.storyboard"));
            for (folder, targets) in [("iOS16/", ["15.0", "16.4"]), ("", ["17.0", "27.0"])] {
                for target in targets {
                    let options = Options {
                        minimum_os: Some(target),
                        ..Options::default()
                    };
                    let compiled = compile_for(&document, name, options).expect("compiles");
                    assert_same_catalogue(&compiled, &format!("{folder}{name}.storyboardc"));
                }
            }
            let newest = compile(&document, name, None).expect("compiles");
            assert_same_catalogue(&newest, &format!("{name}.storyboardc"));
        }
    }

    #[test]
    fn text_views_and_search_bars_are_the_ones_ibtool_writes() {
        // Text views with every kind of text and tint, search bars with every setting, and
        // both in a table, a cell and a stack view. The storyboard has a tint of its own.
        let storyboard = source("TextInputs.storyboard");
        let xib = source("TextInputs.xib");
        for (folder, target) in [("iOS16/", "15.0"), ("iOS16/", "16.4"), ("", "17.0")] {
            let options = Options {
                module: Some("SceneApp"),
                minimum_os: Some(target),
                ..Options::default()
            };
            let compiled = compile_for(&storyboard, "TextInputs", options).expect("compiles");
            assert_same_catalogue(&compiled, &format!("{folder}TextInputs.storyboardc"));
            let compiled = compile_for(&xib, "TextInputs", options).expect("compiles");
            let nib = "TextInputs.nib";
            assert_same_as_ibtool(&compiled, nib, &format!("{folder}{nib}"));
        }

        // `ibtool` finds no text in base64 with a `=` at its end, which Xcode does not write.
        let path = crate::test_fixtures::fixture("StoryboardSample/TextInputs.storyboard");
        let text = std::fs::read_to_string(path).unwrap();
        let empty = "<string/>\n                                </scopeButtonTitles>";
        assert!(text.contains(empty));
        let encoded = empty.replace("<string/>", "<string base64-UTF8=\"YES\">QWxsIA==</string>");
        let document = xml::parse(&text.replace(empty, &encoded)).unwrap();
        let options = Options {
            module: Some("SceneApp"),
            minimum_os: Some("17.0"),
            ..Options::default()
        };
        let compiled = compile_for(&document, "TextInputs", options).expect("compiles");
        assert_same_catalogue(&compiled, "TextInputs.storyboardc");
    }

    #[test]
    fn a_document_is_compiled_for_the_xcode_that_wrote_it() {
        // Buttons without a font or a colour, attributed text fields and a switch, from
        // Xcode 27 and from a document that names no version.
        let mut document = source("Versions.storyboard");
        let compiled = compile(&document, "Versions", None).expect("compiles");
        assert_same_catalogue(&compiled, "Versions.storyboardc");
        assert_eq!(
            warnings(&document, false),
            ["a <textField> that takes attributed text has none, so it loses its attributedText"]
        );

        document
            .children
            .retain(|child| child.name != "dependencies");
        let compiled = compile(&document, "Versions", None).expect("compiles");
        assert_same_catalogue(&compiled, "Versions-old.storyboardc");
        assert_eq!(warnings(&document, false), [""; 0]);
    }

    #[test]
    fn a_target_that_is_not_a_version_is_refused() {
        let document = source("Sizes.storyboard");
        let compile_with = |target| {
            let options = Options {
                minimum_os: Some(target),
                ..Options::default()
            };
            compile_for(&document, "Sizes", options)
        };
        for target in ["abc", "", " 16", "16.", "16.x", "-5"] {
            let error = compile_with(target).expect_err("refused");
            let expected = format!("the deployment target '{target}' is not a version");
            assert_eq!(error, expected);
        }
        for target in ["16", "16.4", "16.4.1"] {
            compile_with(target).expect("compiles");
        }
    }

    #[test]
    fn a_target_older_than_the_nibs_gives_a_warning() {
        let warning = target_warning(Some("13.4")).expect("a warning");
        assert_eq!(
            warning,
            "the deployment target is 13.4, but storyboards and xibs are compiled for iOS 15 \
             and later: on an older system, a screen can look wrong or fail to load"
        );
        for target in [Some("15.0"), Some("27.0"), None] {
            assert_eq!(target_warning(target), None);
        }
    }

    #[test]
    fn texts_in_base_lproj_can_be_translated_as_with_ibtool() {
        // `Translations.storyboard` has the texts that `ibtool` does not let be translated,
        // and the states of a button. The others have every other kind of text.
        let in_base = Options {
            module: Some("SceneApp"),
            is_base: true,
            ..Options::default()
        };
        for name in [
            "Bars",
            "Buttons",
            "Controllers",
            "Controls",
            "Effects",
            "Frameworks",
            "Gestures",
            "Menus",
            "Objects",
            "Pickers",
            "Rows",
            "Scenes",
            "Settings",
            "Tables",
            "Tabs",
            "Text",
            "TextInputs",
            "Translations",
        ] {
            let document = source(&format!("{name}.storyboard"));
            let compiled = compile_for(&document, name, in_base).expect("compiles");
            assert_same_catalogue(&compiled, &format!("Base.lproj/{name}.storyboardc"));
        }
        for name in [
            "Bars",
            "Cell",
            "Controls",
            "Effects",
            "Gestures",
            "Menu",
            "Objects",
            "Pickers",
            "Rows",
            "TextInputs",
        ] {
            let document = source(&format!("{name}.xib"));
            let compiled = compile_for(&document, name, in_base).expect("compiles");
            let nib = format!("{name}.nib");
            assert_same_as_ibtool(&compiled, &nib, &format!("Base.lproj/{nib}"));
        }
    }

    #[test]
    fn empty_texts_are_the_ones_ibtool_writes() {
        let compiled = compile(&source("Translations.storyboard"), "Translations", None);
        assert_same_catalogue(&compiled.expect("compiles"), "Translations.storyboardc");
    }

    #[test]
    fn the_look_that_base_lproj_takes_from_a_text_gives_a_warning() {
        let document = source("Text.storyboard");
        let mut in_base = warnings(&document, true);
        in_base.retain(|warning| !warnings(&document, false).contains(warning));
        let lost = "of a button configuration loses its fonts and colours, because the \
                    document is in Base.lproj";
        assert_eq!(
            in_base,
            ["Go far", "Now"].map(|text| format!("the text {text:?} {lost}"))
        );

        // No nib has a link, a comment for the translator, a part without text, or a scene
        // that nothing leads to.
        let button_with = |look: &str, key: &str, text: &str| {
            format!(
                "<buttonConfiguration><attributedString key=\"{key}\"><fragment content=\"{text}\">\
                 <attributes>{look}</attributes></fragment><fragment content=\"B\"/></attributedString>\
                 </buttonConfiguration>"
            )
        };
        let looks = "<font key=\"NSFont\"/><url key=\"NSLink\"/>";
        let button = |key: &str, text: &str| button_with(looks, key, text);
        let scene = |identifier: &str| {
            let button = button("attributedTitle", "A");
            format!(
                "<document><scenes><scene><objects><viewController id=\"C\" {identifier}>{button}\
                 </viewController></objects></scene></scenes></document>"
            )
        };
        let count = |text: &str| warnings(&xml::parse(text).expect("parses"), true).len();
        assert_eq!(count(&button("attributedTitle", "A")), 2);
        let link = button_with("<url key=\"NSLink\"/>", "attributedTitle", "A");
        assert_eq!(count(&link), 1);
        let old_font = button_with("<font key=\"NSOriginalFont\"/>", "attributedTitle", "A");
        assert_eq!(count(&old_font), 0);
        assert_eq!(count(&button("userComments", "A")), 0);
        assert_eq!(count(&button("attributedTitle", "")), 0);
        assert_eq!(count(&scene("storyboardIdentifier=\"c\"")), 2);
        assert_eq!(count(&scene("")), 0);
    }

    #[test]
    fn a_document_is_translated_when_it_is_in_base_lproj() {
        let is_base = |source: &str, target: &str| is_base(Path::new(source), Path::new(target));
        assert!(is_base("App/Base.lproj/A.xib", "out/A.nib"));
        assert!(is_base("A.xib", "App.app/Base.lproj/A.nib"));
        assert!(!is_base("App/en.lproj/A.xib", "App.app/en.lproj/A.nib"));
        assert!(!is_base("Base.lproj/Old/A.xib", "App.app/A.nib"));
    }
}

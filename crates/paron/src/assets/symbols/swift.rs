//! The Swift file with the names of the assets.

use std::collections::{BTreeMap, BTreeSet};

use super::{Asset, Kind, Options, asset_problem, names};
use crate::formats::swift_text::escape_swift;

/// Write the code for all assets.
pub(super) fn write(assets: &[Asset], options: Options<'_>) -> String {
    let mut assets: Vec<&Asset> = assets.iter().collect();
    if !options.extensions {
        // The code that looks if the app has one of these is a part of the extensions.
        assets.retain(|asset| !asset.is_thinnable);
    }
    let tree = |is_wanted: fn(Kind) -> bool| {
        let mut root = BTreeMap::new();
        for asset in assets.iter().filter(|asset| is_wanted(asset.kind)) {
            insert(&mut root, &asset.path, asset);
        }
        named(&root, &[])
    };
    let colors = tree(|kind| kind == Kind::Color);
    let images = tree(|kind| kind != Kind::Color);

    let mut code = Code {
        out: String::new(),
        systems: if options.is_for_old_systems {
            &OLD_SYSTEMS
        } else {
            &NEW_SYSTEMS
        },
        warnings: options.warnings,
        frameworks: Framework::ALL
            .into_iter()
            .filter(|it| options.frameworks.contains(&it.name()))
            .collect(),
    };
    // Also when it knows none of the wanted ones, as Xcode does.
    if code.frameworks.is_empty() {
        code.frameworks = Framework::ALL.to_vec();
    }
    code.start(options);
    for (kind, items) in [(Kind::Color, &colors), (Kind::Image, &images)] {
        code.resources(kind, items);
    }
    if options.extensions {
        for (kind, items) in [(Kind::Color, &colors), (Kind::Image, &images)] {
            code.mark(&format!("{} Symbol Extensions", capital(kind)));
            code.extensions(kind, items);
        }
        code.mark("Thinnable Asset Support");
        for (kind, items) in [(Kind::Color, &colors), (Kind::Image, &images)] {
            code.thinnable(kind, !items.is_empty());
        }
    }
    if options.is_for_old_systems {
        code.old_systems();
    }
    code.out
}

/// What a folder has, by the names in the catalogue.
enum Node<'a> {
    Asset(&'a Asset),
    Namespace(BTreeMap<&'a str, Node<'a>>),
}

fn insert<'a>(folder: &mut BTreeMap<&'a str, Node<'a>>, path: &'a [String], asset: &'a Asset) {
    let Some((name, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        // A namespace hides an asset with its name.
        folder.entry(name).or_insert(Node::Asset(asset));
        return;
    }
    let node = folder
        .entry(name)
        .or_insert(Node::Namespace(BTreeMap::new()));
    if let Node::Asset(_) = node {
        *node = Node::Namespace(BTreeMap::new());
    }
    if let Node::Namespace(inner) = node {
        insert(inner, rest, asset);
    }
}

/// An asset or a namespace, with its path in the catalogue and its name in the code.
enum Item<'a> {
    Asset {
        asset: &'a Asset,
        path: String,
        symbol: String,
    },
    /// An asset without a name in the code, and why.
    Nameless(String),
    Namespace {
        path: String,
        symbol: String,
        items: Vec<Item<'a>>,
    },
    NamelessNamespace(String),
}

/// Give what is in a folder its names, in the order of the ones in the catalogue.
fn named<'a>(folder: &BTreeMap<&'a str, Node<'a>>, namespace: &[&'a str]) -> Vec<Item<'a>> {
    // As in Xcode, an asset and a namespace do not know of each other.
    let mut taken = BTreeSet::new();
    let mut items = Vec::new();
    for (name, node) in folder {
        let names = [namespace, &[*name]].concat();
        let path = names.join("/");
        let symbol = match node {
            Node::Asset(_) => names::property(name),
            Node::Namespace(_) => names::type_name(name),
        };
        let why = match &symbol {
            None => Some("an empty symbol".to_string()),
            Some(symbol) if !taken.insert((matches!(node, Node::Asset(_)), symbol.clone())) => {
                Some(format!("the symbol \"{symbol}\" which already exists"))
            }
            _ => None,
        };
        let symbol = symbol.unwrap_or_default();
        items.push(match (node, why) {
            (Node::Asset(asset), Some(why)) => {
                Item::Nameless(asset_problem(&path, asset.kind, &why))
            }
            (Node::Asset(asset), None) if symbol == "all" => {
                let why = "a disallowed symbol \"all\"";
                Item::Nameless(asset_problem(&path, asset.kind, why))
            }
            (Node::Asset(asset), None) => Item::Asset {
                asset,
                path,
                symbol,
            },
            (Node::Namespace(_), Some(why)) => Item::NamelessNamespace(format!(
                "The \"{path}\" namespace resolves to {why}. Try renaming the namespace."
            )),
            (Node::Namespace(folder), None) => Item::Namespace {
                items: named(folder, &names),
                path,
                symbol,
            },
        });
    }
    items
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Framework {
    AppKit,
    UiKit,
    SwiftUi,
}

impl Framework {
    const ALL: [Framework; 3] = [Framework::AppKit, Framework::UiKit, Framework::SwiftUi];

    fn name(self) -> &'static str {
        match self {
            Framework::AppKit => "AppKit",
            Framework::UiKit => "UIKit",
            Framework::SwiftUi => "SwiftUI",
        }
    }

    /// The type for a colour or an image. An `Image` of SwiftUI is made from the resource.
    fn type_name(self, kind: Kind) -> Option<&'static str> {
        match (self, kind) {
            (Framework::AppKit, Kind::Color) => Some("NSColor"),
            (Framework::AppKit, _) => Some("NSImage"),
            (Framework::UiKit, Kind::Color) => Some("UIColor"),
            (Framework::UiKit, _) => Some("UIImage"),
            (Framework::SwiftUi, Kind::Color) => Some("Color"),
            (Framework::SwiftUi, _) => None,
        }
    }

    /// Where the type is not there although the framework is.
    fn condition(self) -> &'static str {
        match self {
            Framework::AppKit => "!targetEnvironment(macCatalyst)",
            Framework::UiKit | Framework::SwiftUi => "!os(watchOS)",
        }
    }
}

/// The properties and functions of the types themselves, which an asset can't have as its name.
/// These are all that `actool` knew of 8,000 names in the SDKs and the words of a dictionary.
fn reserved(type_name: &str) -> &'static [&'static str] {
    match type_name {
        "NSColor" => &[
            "alternatingContentBackgroundColors",
            "black",
            "blue",
            "brown",
            "clear",
            "controlAlternatingRowBackgroundColors",
            "currentControlTint",
            "cyan",
            "darkGray",
            "gray",
            "green",
            "ignoresAlpha",
            "lightGray",
            "magenta",
            "orange",
            "purple",
            "red",
            "scrubberTexturedBackground",
            "systemBlue",
            "systemBrown",
            "systemCyan",
            "systemGray",
            "systemGreen",
            "systemIndigo",
            "systemMint",
            "systemOrange",
            "systemPink",
            "systemPurple",
            "systemRed",
            "systemTeal",
            "systemYellow",
            "white",
            "yellow",
        ],
        "UIColor" => &[
            "black",
            "blue",
            "brown",
            "buttonFontSize",
            "clear",
            "cyan",
            "darkGray",
            "darkText",
            "gray",
            "green",
            "groupTableViewBackground",
            "label",
            "labelFontSize",
            "lightGray",
            "lightText",
            "link",
            "magenta",
            "opaqueSeparator",
            "orange",
            "placeholderText",
            "purple",
            "quaternaryLabel",
            "quaternarySystemFill",
            "red",
            "secondaryLabel",
            "secondarySystemBackground",
            "secondarySystemFill",
            "secondarySystemGroupedBackground",
            "separator",
            "smallSystemFontSize",
            "systemBackground",
            "systemBlue",
            "systemBrown",
            "systemCyan",
            "systemFill",
            "systemFontSize",
            "systemGray",
            "systemGray2",
            "systemGray3",
            "systemGray4",
            "systemGray5",
            "systemGray6",
            "systemGreen",
            "systemGroupedBackground",
            "systemIndigo",
            "systemMint",
            "systemOrange",
            "systemPink",
            "systemPurple",
            "systemRed",
            "systemTeal",
            "systemYellow",
            "tertiaryLabel",
            "tertiarySystemBackground",
            "tertiarySystemFill",
            "tertiarySystemGroupedBackground",
            "white",
            "yellow",
        ],
        "Color" => &[
            "black",
            "blue",
            "brown",
            "clear",
            "cyan",
            "gray",
            "green",
            "indigo",
            "mint",
            "orange",
            "pink",
            "primary",
            "purple",
            "red",
            "secondary",
            "teal",
            "transferRepresentation",
            "white",
            "yellow",
        ],
        "NSImage" => &["imageTypes", "imageUnfilteredTypes"],
        "UIImage" => &["actions", "add", "checkmark", "remove", "strokedCheckmark"],
        _ => &[],
    }
}

/// The systems that have what the code uses.
struct Systems {
    /// The module of the resources, when it is not the code itself.
    module: &'static str,
    color: &'static str,
    image: &'static str,
    app_kit_color: &'static str,
    app_kit_image: &'static str,
    ui_kit: &'static str,
    swift_ui: &'static str,
}

const NEW_SYSTEMS: Systems = Systems {
    module: "DeveloperToolsSupport.",
    color: "iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0",
    image: "iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0",
    app_kit_color: "macOS 14.0",
    app_kit_image: "macOS 14.0",
    ui_kit: "iOS 17.0, tvOS 17.0",
    swift_ui: "iOS 17.0, macOS 14.0, tvOS 17.0, watchOS 10.0",
};

const OLD_SYSTEMS: Systems = Systems {
    module: "",
    color: "iOS 11.0, macOS 10.13, tvOS 11.0",
    image: "iOS 11.0, macOS 10.7, tvOS 11.0",
    app_kit_color: "macOS 10.13",
    app_kit_image: "macOS 10.7",
    ui_kit: "iOS 11.0, tvOS 11.0",
    swift_ui: "iOS 13.0, macOS 10.15, tvOS 13.0, watchOS 6.0",
};

fn capital(kind: Kind) -> &'static str {
    match kind {
        Kind::Color => "Color",
        Kind::Image | Kind::Symbol => "Image",
    }
}

/// Which code a list of assets is written as.
#[derive(Clone, Copy)]
enum Place {
    Resource,
    Type(Framework, &'static str),
    /// `.foregroundStyle(.brand)`. A namespace can't be in it.
    ShapeStyle,
}

struct Code {
    out: String,
    systems: &'static Systems,
    warnings: bool,
    frameworks: Vec<Framework>,
}

impl Code {
    /// The imports, and the bundle that has the assets.
    fn start(&mut self, options: Options<'_>) {
        self.out += "import Foundation\n";
        let frameworks = self.frameworks.iter().map(|it| it.name());
        let frameworks = frameworks.filter(|_| options.extensions || options.is_for_old_systems);
        for name in frameworks.chain(["DeveloperToolsSupport"]) {
            self.out += &format!("#if canImport({name})\nimport {name}\n#endif\n");
        }
        self.out += "
#if SWIFT_PACKAGE
private let resourceBundle = Foundation.Bundle.module
#else
private class ResourceBundleClass {}
private let resourceBundle = Foundation.Bundle(for: ResourceBundleClass.self)
#endif

";
    }

    fn mark(&mut self, title: &str) {
        self.out += &format!("// MARK: - {title} -\n\n");
    }

    fn resource(&self, kind: Kind) -> String {
        format!("{}{}Resource", self.systems.module, capital(kind))
    }

    fn resources(&mut self, kind: Kind, items: &[Item<'_>]) {
        self.mark(&format!("{} Symbols", capital(kind)));
        self.out += &format!(
            "@available({}, *)\nextension {} {{\n\n",
            self.systems_of(kind),
            self.resource(kind)
        );
        self.items(items, kind, Place::Resource, ".", 1);
        self.out += "}\n\n";
    }

    fn systems_of(&self, kind: Kind) -> &'static str {
        match kind {
            Kind::Color => self.systems.color,
            Kind::Image | Kind::Symbol => self.systems.image,
        }
    }

    /// The first lines of an extension of a type.
    fn open(&mut self, framework: Framework, kind: Kind, name: &str) {
        let systems = match (framework, kind) {
            (Framework::AppKit, Kind::Color) => self.systems.app_kit_color,
            (Framework::AppKit, _) => self.systems.app_kit_image,
            (Framework::UiKit, _) => self.systems.ui_kit,
            (Framework::SwiftUi, _) => self.systems.swift_ui,
        };
        self.out += &format!("@available({systems}, *)\n");
        self.out += match framework {
            Framework::AppKit => "@available(macCatalyst, unavailable)\n",
            Framework::UiKit => "@available(watchOS, unavailable)\n",
            Framework::SwiftUi => "",
        };
        self.out += &format!("extension {name} {{\n\n");
    }

    fn extensions(&mut self, kind: Kind, items: &[Item<'_>]) {
        for framework in self.frameworks.clone() {
            let Some(name) = framework.type_name(kind) else {
                continue;
            };
            let module = framework.name();
            self.out += &format!("#if canImport({module})\n");
            self.open(framework, kind, &format!("{module}.{name}"));
            self.items(items, kind, Place::Type(framework, name), ".", 1);
            self.out += "}\n";
            if framework == Framework::SwiftUi {
                self.out += "\n";
                self.open(framework, kind, SHAPE_STYLE);
                self.items(items, kind, Place::ShapeStyle, ".", 1);
                self.out += "}\n";
            }
            self.out += "#endif\n\n";
        }
    }

    /// Write the properties. `namespace` is what comes before a name, from the resource on.
    fn items(
        &mut self,
        items: &[Item<'_>],
        kind: Kind,
        place: Place,
        namespace: &str,
        depth: usize,
    ) {
        let pad = "    ".repeat(depth);
        for item in items {
            match item {
                Item::Asset {
                    asset,
                    path,
                    symbol,
                } => {
                    if let Some(name) = self.reserved_by(place, symbol, depth) {
                        if let Place::Type(..) = place {
                            let why = format!("a conflicting {name} symbol \"{symbol}\"");
                            self.warning(&pad, &asset_problem(path, kind, &why));
                        }
                        continue;
                    }
                    let path = escape_swift(path);
                    let noun = kind.noun();
                    let suffix = match place {
                        Place::Resource => " resource",
                        Place::Type(..) | Place::ShapeStyle => "",
                    };
                    self.out += &format!("{pad}/// The \"{path}\" asset catalog {noun}{suffix}.\n");
                    let symbol = (symbol.as_str(), namespace);
                    self.property(place, kind, symbol, &path, asset.is_thinnable, &pad);
                }
                Item::Nameless(why) => {
                    if let Place::Resource = place {
                        self.warning(&pad, why);
                    }
                }
                Item::Namespace { .. } | Item::NamelessNamespace(_)
                    if matches!(place, Place::ShapeStyle) => {}
                Item::Namespace {
                    path,
                    symbol,
                    items,
                } => {
                    let path = escape_swift(path);
                    self.out += &format!(
                        "{pad}/// The \"{path}\" asset catalog resource namespace.\n\
                         {pad}enum {symbol} {{\n\n"
                    );
                    let namespace = format!("{namespace}{symbol}.");
                    self.items(items, kind, place, &namespace, depth + 1);
                    self.out += &format!("{pad}}}\n\n");
                }
                Item::NamelessNamespace(why) => self.warning(&pad, why),
            }
        }
    }

    /// The type that has the name already, outside of the namespaces.
    fn reserved_by(&self, place: Place, symbol: &str, depth: usize) -> Option<&'static str> {
        let name = match place {
            Place::Resource => return None,
            Place::Type(_, name) => name,
            Place::ShapeStyle => "Color",
        };
        (depth == 1 && reserved(name).contains(&symbol)).then_some(name)
    }

    fn warning(&mut self, pad: &str, text: &str) {
        if self.warnings {
            self.out += &format!("{pad}#warning(\"{}\")\n\n", escape_swift(text));
        }
    }

    fn property(
        &mut self,
        place: Place,
        kind: Kind,
        (symbol, namespace): (&str, &str),
        path: &str,
        is_thinnable: bool,
        pad: &str,
    ) {
        let (label, optional) = if is_thinnable {
            ("thinnableResource: ", "?")
        } else {
            ("", "")
        };
        let not_on_a_watch = format!("{pad}@available(watchOS, unavailable)\n");
        match place {
            Place::Resource => {
                if is_thinnable {
                    self.out += &not_on_a_watch;
                }
                let resource = self.resource(kind);
                let label = if is_thinnable {
                    "thinnableName"
                } else {
                    "name"
                };
                self.out += &format!(
                    "{pad}static let {symbol} = {resource}({label}: \"{path}\", bundle: resourceBundle)\n\n"
                );
            }
            Place::Type(Framework::SwiftUi, _) | Place::ShapeStyle => {
                if is_thinnable {
                    self.out += &not_on_a_watch;
                }
                self.out += &format!(
                    "{pad}static var {symbol}: SwiftUI.Color{optional} {{ .init({label}{namespace}{symbol}) }}\n\n"
                );
            }
            Place::Type(framework, name) => {
                let label = if is_thinnable { label } else { "resource: " };
                let (module, condition) = (framework.name(), framework.condition());
                self.out += &format!(
                    "{pad}static var {symbol}: {module}.{name}{optional} {{
#if {condition}
{pad}    .init({label}{namespace}{symbol})
#else
{pad}    .init()
#endif
{pad}}}\n\n"
                );
            }
        }
    }

    /// The code that looks if the app on this device has an asset.
    fn thinnable(&mut self, kind: Kind, is_used: bool) {
        self.out += &format!(
            "@available({}, *)\n@available(watchOS, unavailable)\nextension {} {{\n\n    \
             private init?(thinnableName: Swift.String, bundle: Foundation.Bundle) {{\n",
            self.systems_of(kind),
            self.resource(kind)
        );
        let mut start = "#if";
        for framework in self.frameworks.clone() {
            let (condition, asset) = match (framework, kind) {
                (Framework::AppKit, Kind::Color) => (
                    "canImport(AppKit) && os(macOS)",
                    "AppKit.NSColor(named: NSColor.Name(thinnableName), bundle: bundle)",
                ),
                (Framework::AppKit, _) => (
                    "canImport(AppKit) && os(macOS)",
                    "bundle.image(forResource: NSImage.Name(thinnableName))",
                ),
                (Framework::UiKit, Kind::Color) => (
                    "canImport(UIKit) && !os(watchOS)",
                    "UIKit.UIColor(named: thinnableName, in: bundle, compatibleWith: nil)",
                ),
                (Framework::UiKit, _) => (
                    "canImport(UIKit) && !os(watchOS)",
                    "UIKit.UIImage(named: thinnableName, in: bundle, compatibleWith: nil)",
                ),
                (Framework::SwiftUi, _) => continue,
            };
            self.out += &format!(
                "{start} {condition}
        if {asset} != nil {{
            self.init(name: thinnableName, bundle: bundle)
        }} else {{
            return nil
        }}\n"
            );
            start = "#elseif";
        }
        self.out += if start == "#if" {
            "        return nil\n    }\n\n}\n\n"
        } else {
            "#else\n        return nil\n#endif\n    }\n\n}\n\n"
        };

        for framework in self.frameworks.clone() {
            let Some(name) = framework.type_name(kind) else {
                continue;
            };
            // Only this framework is left out when nothing uses it.
            if framework == Framework::AppKit && !is_used {
                continue;
            }
            let (module, resource) = (framework.name(), self.resource(kind));
            self.out += &format!("#if canImport({module})\n");
            self.open(framework, kind, &format!("{module}.{name}"));
            if framework == Framework::SwiftUi {
                let body = format!(
                    "    private init?(thinnableResource: {resource}?) {{
        if let resource = thinnableResource {{
            self.init(resource)
        }} else {{
            return nil
        }}
    }}

}}\n"
                );
                self.out += &body;
                self.out += "\n";
                self.open(framework, kind, SHAPE_STYLE);
                self.out += &body;
            } else {
                let condition = framework.condition();
                self.out += &format!(
                    "    private convenience init?(thinnableResource: {resource}?) {{
#if {condition}
        if let resource = thinnableResource {{
            self.init(resource: resource)
        }} else {{
            return nil
        }}
#else
        return nil
#endif
    }}

}}\n"
                );
            }
            self.out += "#endif\n\n";
        }
    }

    /// The resources themselves, for a system that does not have them.
    fn old_systems(&mut self) {
        self.mark("Backwards Deployment Support");
        self.out += OLD_RESOURCES;
        for framework in &self.frameworks {
            self.out += match framework {
                Framework::AppKit => OLD_APP_KIT,
                Framework::UiKit => OLD_UI_KIT,
                Framework::SwiftUi => OLD_SWIFT_UI,
            };
        }
        // There is nothing after the last line.
        self.out.truncate(self.out.trim_end().len());
    }
}

const SHAPE_STYLE: &str = "SwiftUI.ShapeStyle where Self == SwiftUI.Color";

const OLD_RESOURCES: &str = "\
/// A color resource.
struct ColorResource: Swift.Hashable, Swift.Sendable {

    /// An asset catalog color resource name.
    fileprivate let name: Swift.String

    /// An asset catalog color resource bundle.
    fileprivate let bundle: Foundation.Bundle

    /// Initialize a `ColorResource` with `name` and `bundle`.
    init(name: Swift.String, bundle: Foundation.Bundle) {
        self.name = name
        self.bundle = bundle
    }

}

/// An image resource.
struct ImageResource: Swift.Hashable, Swift.Sendable {

    /// An asset catalog image resource name.
    fileprivate let name: Swift.String

    /// An asset catalog image resource bundle.
    fileprivate let bundle: Foundation.Bundle

    /// Initialize an `ImageResource` with `name` and `bundle`.
    init(name: Swift.String, bundle: Foundation.Bundle) {
        self.name = name
        self.bundle = bundle
    }

}

";

const OLD_APP_KIT: &str = "\
#if canImport(AppKit)
@available(macOS 10.13, *)
@available(macCatalyst, unavailable)
extension AppKit.NSColor {

    /// Initialize a `NSColor` with a color resource.
    convenience init(resource: ColorResource) {
        self.init(named: NSColor.Name(resource.name), bundle: resource.bundle)!
    }

}

protocol _ACResourceInitProtocol {}
extension AppKit.NSImage: _ACResourceInitProtocol {}

@available(macOS 10.7, *)
@available(macCatalyst, unavailable)
extension _ACResourceInitProtocol {

    /// Initialize a `NSImage` with an image resource.
    init(resource: ImageResource) {
        self = resource.bundle.image(forResource: NSImage.Name(resource.name))! as! Self
    }

}
#endif

";

const OLD_UI_KIT: &str = "\
#if canImport(UIKit)
@available(iOS 11.0, tvOS 11.0, *)
@available(watchOS, unavailable)
extension UIKit.UIColor {

    /// Initialize a `UIColor` with a color resource.
    convenience init(resource: ColorResource) {
#if !os(watchOS)
        self.init(named: resource.name, in: resource.bundle, compatibleWith: nil)!
#else
        self.init()
#endif
    }

}

@available(iOS 11.0, tvOS 11.0, *)
@available(watchOS, unavailable)
extension UIKit.UIImage {

    /// Initialize a `UIImage` with an image resource.
    convenience init(resource: ImageResource) {
#if !os(watchOS)
        self.init(named: resource.name, in: resource.bundle, compatibleWith: nil)!
#else
        self.init()
#endif
    }

}
#endif

";

const OLD_SWIFT_UI: &str = "\
#if canImport(SwiftUI)
@available(iOS 13.0, macOS 10.15, tvOS 13.0, watchOS 6.0, *)
extension SwiftUI.Color {

    /// Initialize a `Color` with a color resource.
    init(_ resource: ColorResource) {
        self.init(resource.name, bundle: resource.bundle)
    }

}

@available(iOS 13.0, macOS 10.15, tvOS 13.0, watchOS 6.0, *)
extension SwiftUI.Image {

    /// Initialize an `Image` with an image resource.
    init(_ resource: ImageResource) {
        self.init(resource.name, bundle: resource.bundle)
    }

}
#endif

";

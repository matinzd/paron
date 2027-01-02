use std::collections::BTreeMap;

use super::auto_layout::layout_attribute;
use super::wires::Collected;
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
                || (changes_constraints && (entry.ends_with("TraitStorage") || class == "NSSet"))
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
            uses_auto_layout: true,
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
    let navigation = |inside: &str| format!("<navigationItem id=\"N-1\">{inside}</navigationItem>");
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
            "<document useAutolayout=\"YES\" initialViewController=\"V-1\"><scenes><scene><objects>\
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
        "<document useAutolayout=\"YES\" initialViewController=\"V-1\"><scenes><scene><objects>\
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
    let buildings = |value: &str| of(&format!("<mapView id=\"E-1\" showsBuildings=\"{value}\"/>"));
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
    let action = |id: &str| format!("<action selector=\"go:\" destination=\"V-1\" id=\"{id}\"/>");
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
fn a_storyboard_that_does_not_ask_for_auto_layout_has_none() {
    let storyboard = source("WithoutAutoLayout.storyboard");
    for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
        let options = Options {
            minimum_os: Some(target),
            ..Options::default()
        };
        let compiled = compile_for(&storyboard, "", options).expect("compiles");
        assert_same_catalogue(&compiled, &format!("{folder}WithoutAutoLayout.storyboardc"));
    }
    assert_eq!(
        warnings_after_compiling(&storyboard, false),
        [
            "Auto Layout is off, because the document does not have useAutolayout=\"YES\", so \
             constraints are left out, as with Xcode: 6",
            "the <outlet> inset of off-ce-aaa is left out, because off-c3-aaa is not in the same scene",
        ]
    );
    // Without the old cell, no constraint of the document is compiled.
    let text = source_text("WithoutAutoLayout.storyboard");
    let (before, old) = text
        .split_once(
            "<collectionViewCell opaque=\"NO\" clipsSubviews=\"YES\" \
                     multipleTouchEnabled=\"YES\" contentMode=\"center\" reuseIdentifier=\"Old\"",
        )
        .expect("the old cell");
    let (_, after) = old.split_once("</collectionViewCell>").expect("its end");
    let without_old = xml::parse(&format!("{before}{after}")).expect("parses");
    compile(&without_old, "", None).expect("compiles");
    assert_eq!(warnings_after_compiling(&without_old, false).len(), 2);
}

#[test]
fn a_xib_that_does_not_ask_for_auto_layout_has_its_constraints_and_other_masks() {
    let xib = source("WithoutAutoLayout.xib");
    for (folder, target) in [("iOS16/", "16.4"), ("", "17.0")] {
        let options = Options {
            minimum_os: Some(target),
            ..Options::default()
        };
        let compiled = compile_for(&xib, "WithoutAutoLayout", options).expect("compiles");
        let name = "WithoutAutoLayout.nib";
        assert_same_as_ibtool(&compiled, name, &format!("{folder}{name}"));
    }
    assert_eq!(warnings(&xib, false), [""; 0]);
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
    // Measured with ibtool: 0x1000 (iOS 10) has them, and 0x1100 (iOS 11) does not.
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
            "the <tableViewCell> pr1-00-prt has no reuse identifier, so it is left out".to_string(),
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
            "<document useAutolayout=\"YES\"><scenes><scene sceneID=\"S-1\"><objects><viewController \
             id=\"C-1\" storyboardIdentifier=\"One\"><layoutGuides><viewControllerLayoutGuide \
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
    let cell =
        format!("<tableViewCell id=\"C-1\" reuseIdentifier=\"c\">{CONFIGURATION}</tableViewCell>");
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
        "<document useAutolayout=\"YES\" initialViewController=\"V-1\"><scenes><scene><objects>\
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
        let menu = format!("<menu key=\"menu\" id=\"M\"><children>{children}</children></menu>");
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
    let lead = "<connections><segue id=\"S-1\" kind=\"show\" destination=\"N-1\"/></connections>";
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
        let segue = format!("<segue id=\"S-1\" kind=\"show\" destination=\"D-1\">{inside}</segue>");
        let text = format!("<{source} id=\"V-1\"><connections>{segue}</connections></{source}>");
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
        ["Paron does not know the setting sparkles of a <label> (L-1), so the app does not get it"]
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
fn true_and_false_are_the_same_as_yes_and_no() {
    // `ibtool` writes the same nibs for them too, for each of the samples.
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/StoryboardSample");
    let compiled = |text: &str| {
        let document = xml::parse(text).expect("parses");
        let compiled = compile_for(&document, "", Options::default()).ok()?;
        let files = compiled.files.into_iter().map(|it| (it.name, it.bytes));
        Some((
            files.collect::<Vec<_>>(),
            warnings_after_compiling(&document, false),
        ))
    };
    let mut count = 0;
    for entry in std::fs::read_dir(samples).expect("lists") {
        let path = entry.expect("lists").path();
        let ending = path.extension().unwrap_or_default();
        if ending != "storyboard" && ending != "xib" {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("reads");
        let other = text.replace("=\"YES\"", "=\"true\"");
        let other = other.replace("=\"NO\"", "=\"false\"");
        let result = compiled(&text);
        assert!(result == compiled(&other), "{path:?}");
        count += usize::from(result.is_some() && text != other);
    }
    assert!(
        count > 50,
        "only {count} samples compile and have a setting that is on or off"
    );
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

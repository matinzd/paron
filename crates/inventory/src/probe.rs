//! Small storyboards, each with one feature, and what a compiler made of them.
//!
//! A storyboard holds many probes, one in each scene, because starting `ibtool`
//! takes a second and compiling a scene almost nothing. Every identifier of a
//! scene ends in the scene's mark, so its files can be told from the others and
//! compared with those of another storyboard.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use paron::ib::nib::{Nib, Value};

/// What a probe writes where an identifier needs the mark of its scene.
const MARK: &str = "{n}";

/// The scene of a second controller, `VC2-{n}`.
const SECOND: &str = "<scene sceneID=\"S2-{n}\"><objects><viewController id=\"VC2-{n}\" \
     sceneMemberID=\"viewController\"><view key=\"view\" contentMode=\"scaleToFill\" \
     id=\"V2-{n}\"><rect key=\"frame\" x=\"0.0\" y=\"0.0\" width=\"393\" height=\"852\"/>\
     </view></viewController><placeholder placeholderIdentifier=\"IBFirstResponder\" \
     id=\"FR2-{n}\" sceneMemberID=\"firstResponder\"/></objects></scene>\n";

/// One scene: the feature is in one of these places.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scene {
    /// In the `<subviews>` of the controller's view.
    pub subviews: String,
    /// In the view, after its subviews.
    pub view: String,
    /// In the controller, after its view.
    pub controller: String,
    /// Beside the controller.
    pub objects: String,
    /// In place of the controller.
    pub instead: Option<String>,
}

/// Where an element goes in a storyboard.
///
/// It is written as `view`, `controller`, `object`, `in <parent> <list>` or
/// `key <parent> <key>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Among the subviews of a view.
    View,
    /// As the controller of a scene.
    Controller,
    /// Beside the controller, such as a gesture recognizer.
    Object,
    /// In a list of another element, such as the `items` of a `toolbar`.
    In(String, String),
    /// As the value of a property of another element.
    Key(String, String),
}

impl Place {
    pub fn parse(text: &str) -> Result<Place, String> {
        let words: Vec<&str> = text.split(' ').collect();
        Ok(match words[..] {
            ["view"] => Place::View,
            ["controller"] => Place::Controller,
            ["object"] => Place::Object,
            ["in", parent, list] => Place::In(parent.to_string(), list.to_string()),
            ["key", parent, key] => Place::Key(parent.to_string(), key.to_string()),
            _ => return Err(format!("`{text}` is not a place")),
        })
    }
}

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Place::View => f.write_str("view"),
            Place::Controller => f.write_str("controller"),
            Place::Object => f.write_str("object"),
            Place::In(parent, list) => write!(f, "in {parent} {list}"),
            Place::Key(parent, key) => write!(f, "key {parent} {key}"),
        }
    }
}

/// An element that `ibtool` compiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub class: String,
    pub place: Place,
    /// An attribute that Xcode always writes, such as the text of a label.
    pub always: String,
    /// What the element always holds, such as its frame.
    pub inside: String,
}

pub type Elements = BTreeMap<String, Element>;

/// The scene that holds this element, with an attribute or a child added to it.
pub fn scene(elements: &Elements, element: &Element, setting: &str) -> Result<Scene, String> {
    let (attributes, child) = if setting.starts_with('<') {
        ("", setting)
    } else {
        (setting, "")
    };
    // The setting may be another value for the attribute that is always there.
    let key = element.always.split('=').next().unwrap_or("");
    let is_replaced =
        attributes.starts_with(&format!("{key}=")) || child.contains(&format!("key=\"{key}\""));
    let always = if is_replaced { "" } else { &element.always };
    let attributes = format!("{always} {attributes}");
    let attributes = attributes.trim();
    let name = &element.name;
    let inside = &element.inside;
    // A value has no identifier, and `ibtool` stops with an assertion on one.
    let id = if name.ends_with("Configuration") || name.ends_with("Appearance") {
        String::new()
    } else {
        format!(" id=\"{name}-{MARK}\"")
    };
    let written = |more: &str| format!("<{name}{more}{id} {attributes}>{inside}{child}</{name}>");
    let holder = |parent: &str, content: &str| {
        let parent = elements
            .get(parent)
            .ok_or_else(|| format!("{name} is in {parent}, which is not an element"))?;
        scene(elements, parent, content)
    };
    Ok(match &element.place {
        Place::View => Scene {
            subviews: written(""),
            ..Scene::default()
        },
        Place::Controller => Scene {
            instead: Some(format!(
                "<{name} storyboardIdentifier=\"VC-{MARK}\" id=\"VC-{MARK}\" \
                 sceneMemberID=\"viewController\" {attributes}>{inside}{child}</{name}>"
            )),
            ..Scene::default()
        },
        Place::Object => Scene {
            objects: written(""),
            view: format!(
                "<connections><outletCollection property=\"gestureRecognizers\" \
                 destination=\"{name}-{MARK}\" appends=\"YES\" id=\"OC-{MARK}\"/></connections>"
            ),
            ..Scene::default()
        },
        Place::In(parent, list) => holder(parent, &format!("<{list}>{}</{list}>", written("")))?,
        Place::Key(parent, key) => holder(parent, &written(&format!(" key=\"{key}\"")))?,
    })
}

/// The mark of the scene at this position.
fn mark(position: usize) -> String {
    format!("q{position:04}")
}

/// The storyboard with these scenes.
pub fn storyboard(scenes: &[Scene]) -> String {
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <document type=\"com.apple.InterfaceBuilder3.CocoaTouch.Storyboard.XIB\" \
         version=\"3.0\" toolsVersion=\"22505\" targetRuntime=\"iOS.CocoaTouch\" \
         propertyAccessControl=\"none\" useAutolayout=\"YES\" useSafeAreas=\"YES\" \
         colorMatched=\"YES\"><scenes>\n",
    );
    for (position, scene) in scenes.iter().enumerate() {
        let controller = scene.instead.clone().unwrap_or_else(|| {
            format!(
                "<viewController storyboardIdentifier=\"VC-{MARK}\" id=\"VC-{MARK}\" \
                 sceneMemberID=\"viewController\"><view key=\"view\" \
                 contentMode=\"scaleToFill\" id=\"V-{MARK}\"><rect key=\"frame\" x=\"0.0\" \
                 y=\"0.0\" width=\"393\" height=\"852\"/><subviews>{}</subviews>{}</view>{}\
                 </viewController>",
                scene.subviews, scene.view, scene.controller
            )
        });
        let scene = format!(
            "<scene sceneID=\"S-{MARK}\"><objects>{controller}<placeholder \
             placeholderIdentifier=\"IBFirstResponder\" id=\"FR-{MARK}\" \
             sceneMemberID=\"firstResponder\"/>{}</objects></scene>\n",
            scene.objects
        );
        // Where a segue leads.
        let second = if scene.contains("VC2-{n}") {
            SECOND
        } else {
            ""
        };
        text += &format!("{scene}{second}").replace(MARK, &mark(position));
    }
    text += "</scenes>";
    if text.contains("\"star\"") {
        text += "<resources><image name=\"star\" catalog=\"system\" width=\"128\" \
                 height=\"121\"/></resources>";
    }
    text + "</document>\n"
}

/// What the compiled files say about the scene at this position, in a short form
/// that is the same for the same nibs.
pub fn fingerprint(files: &[(String, Vec<u8>)], position: usize) -> Result<String, String> {
    let mark = mark(position);
    let mut texts = Vec::new();
    for (name, bytes) in files.iter().filter(|(name, _)| name.contains(&mark)) {
        let nib = Nib::parse(bytes).map_err(|error| format!("{name}: {error}"))?;
        texts.push(format!("{name}\n{}", describe(&nib)?).replace(&mark, "q"));
    }
    if texts.is_empty() {
        return Err(format!("no file of scene {position} was compiled"));
    }
    texts.sort();
    // FNV-1a: short, and the same on every machine and in every release.
    let hash = texts
        .concat()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    Ok(format!("{hash:016x}"))
}

/// Everything a nib holds, with the objects numbered as they are reached from the
/// first one. How a compiler orders its tables does not matter to a reader.
pub fn describe(nib: &Nib) -> Result<String, String> {
    let mut numbers: BTreeMap<usize, usize> = BTreeMap::from([(0, 0)]);
    let mut order = vec![0];
    let mut text = String::new();
    let mut next = 0;
    while let Some(&index) = order.get(next) {
        let object = nib
            .objects
            .get(index)
            .ok_or_else(|| format!("object {index} is not there"))?;
        let _ = write!(text, "{next} {}", nib.class_of(object).unwrap_or("?"));
        for attribute in nib.attributes_of(object) {
            let key = nib.keys.get(attribute.key as usize);
            let _ = write!(text, " {}=", key.map_or("?", String::as_str));
            let _ = match &attribute.value {
                Value::Integer(target) => {
                    let target = *target as usize;
                    let number = *numbers.entry(target).or_insert_with(|| {
                        order.push(target);
                        order.len() - 1
                    });
                    write!(text, "@{number}")
                }
                // The nib of a table view cell that is made while the app runs.
                Value::Bytes(bytes) if bytes.starts_with(b"NIBArchive") => {
                    let nested = Nib::parse(bytes).map_err(|error| error.to_string())?;
                    write!(text, "{{{}}}", describe(&nested)?)
                }
                Value::Bytes(bytes) => write!(text, "{}", without_random(bytes)),
                value => write!(text, "{value:?}"),
            };
        }
        text.push('\n');
        next += 1;
    }
    Ok(text)
}

/// The text of a value. A menu without an identifier gets a random one, which would
/// make each nib another one.
fn without_random(bytes: &[u8]) -> String {
    const MENU: &str = "com.apple.ib.menu.dynamic.";
    let text = bytes.escape_ascii().to_string();
    match text.find(MENU) {
        Some(start) => text[..start + MENU.len()].to_string(),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(name: &str, place: Place, inside: &str) -> Element {
        Element {
            name: name.to_string(),
            class: String::new(),
            place,
            always: String::new(),
            inside: inside.to_string(),
        }
    }

    fn compile(scenes: &[Scene]) -> Vec<(String, Vec<u8>)> {
        let document = paron::formats::xml::parse(&storyboard(scenes)).expect("parses");
        paron::ib::storyboard::compile(&document, "Probe", None)
            .expect("compiles")
            .files
            .into_iter()
            .map(|file| (file.name, file.bytes))
            .collect()
    }

    #[test]
    fn a_place_reads_back_as_it_was_written() {
        for text in [
            "view",
            "controller",
            "object",
            "in toolbar items",
            "key a b",
        ] {
            assert_eq!(Place::parse(text).expect("a place").to_string(), text);
        }
        Place::parse("nowhere").unwrap_err();
    }

    #[test]
    fn a_nested_element_is_written_in_its_parents() {
        let bar = element("navigationBar", Place::View, "<rect/>");
        let look = element(
            "lookAppearance",
            Place::Key("navigationBar".into(), "standard".into()),
            "",
        );
        let elements = Elements::from([
            ("navigationBar".into(), bar),
            ("lookAppearance".into(), look),
        ]);
        let written = scene(&elements, &elements["lookAppearance"], "a=\"1\"").expect("a scene");
        assert_eq!(
            written.subviews,
            "<navigationBar id=\"navigationBar-{n}\" ><rect/>\
             <lookAppearance key=\"standard\" a=\"1\"></lookAppearance></navigationBar>"
        );

        let orphan = element("lost", Place::In("nobody".into(), "items".into()), "");
        scene(&elements, &orphan, "").unwrap_err();
    }

    #[test]
    fn a_setting_replaces_the_attribute_that_is_always_there() {
        let label = Element {
            always: "text=\"A\"".to_string(),
            ..element("label", Place::View, "")
        };
        let written = |setting| scene(&Elements::new(), &label, setting).expect("a scene");
        assert!(
            written("tag=\"1\"")
                .subviews
                .contains("text=\"A\" tag=\"1\">")
        );
        assert!(written("text=\"B\"").subviews.contains(" text=\"B\">"));
        let child = written("<string key=\"text\">B</string>").subviews;
        assert!(!child.contains("text=\"A\""), "{child}");
    }

    #[test]
    fn a_random_identifier_is_not_compared() {
        assert_eq!(without_random(b"Text\0"), "Text\\x00");
        assert_eq!(
            without_random(b"com.apple.ib.menu.dynamic.dhp-VE-5Bt"),
            "com.apple.ib.menu.dynamic."
        );
    }

    #[test]
    fn a_scene_has_the_same_fingerprint_wherever_it_is() {
        let label = element("label", Place::View, "<rect key=\"frame\" x=\"1\"/>");
        let elements = Elements::new();
        let scene = |setting| scene(&elements, &label, setting).expect("a scene");
        let (plain, text) = (scene(""), scene("text=\"A\""));

        let files = compile(&[plain.clone(), text.clone(), plain]);
        let prints: Vec<String> = (0..3)
            .map(|position| fingerprint(&files, position).expect("compiled"))
            .collect();
        assert_eq!(prints[0], prints[2]);
        assert_ne!(prints[0], prints[1], "the text of the label is not seen");
        assert_eq!(
            fingerprint(&compile(&[text]), 0).expect("compiled"),
            prints[1]
        );
        fingerprint(&files, 3).expect_err("there is no fourth scene");
    }
}

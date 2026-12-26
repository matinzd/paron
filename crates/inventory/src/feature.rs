//! The features of a storyboard that are not elements with settings: segues,
//! layout attributes, control events and runtime attributes.

use crate::probe::Scene;

const FRAME: &str = "<rect key=\"frame\" x=\"20\" y=\"100\" width=\"100\" height=\"40\"/>";

/// The groups, with what each is called in the report.
pub const GROUPS: [(&str, &str); 6] = [
    ("segue", "Segues"),
    ("layout", "Layout attributes of a constraint"),
    ("event", "Control events of an action"),
    ("runtime", "Runtime attribute types"),
    ("button", "Types and states of a button"),
    ("other", "Other features"),
];

/// The names to try where neither a header nor a file of Xcode lists them.
pub const SEGUES: [&str; 9] = [
    "show",
    "showDetail",
    "presentation",
    "popoverPresentation",
    "embed",
    "push",
    "modal",
    "custom",
    "unwind",
];
pub const RUNTIME_TYPES: [&str; 10] = [
    "boolean", "number", "string", "point", "size", "rect", "range", "color", "image", "nil",
];

pub const BUTTONS: [&str; 11] = [
    "system",
    "detailDisclosure",
    "infoLight",
    "infoDark",
    "contactAdd",
    "close",
    "normal",
    "highlighted",
    "disabled",
    "selected",
    "focused",
];

/// A feature, the element that has it, and the attributes and children it needs.
pub const OTHERS: [(&str, &str, &str, &str); 18] = [
    (
        "accessibility label",
        "label",
        "",
        "<accessibility key=\"accessibilityConfiguration\" label=\"Text\"/>",
    ),
    (
        "attributed text",
        "label",
        "usesAttributedText=\"YES\"",
        "<attributedString key=\"attributedText\"><fragment content=\"Text\"/></attributedString>",
    ),
    (
        "custom font",
        "label",
        "",
        "<fontDescription key=\"fontDescription\" name=\"Georgia\" family=\"Georgia\" \
         pointSize=\"17\"/>",
    ),
    (
        "font of a text style",
        "label",
        "",
        "<fontDescription key=\"fontDescription\" style=\"UICTFontTextStyleBody\"/>",
    ),
    (
        "font weight",
        "label",
        "",
        "<fontDescription key=\"fontDescription\" type=\"system\" weight=\"semibold\" \
         pointSize=\"17\"/>",
    ),
    (
        "font for a size class",
        "label",
        "",
        "<fontDescription key=\"fontDescription\" type=\"system\" pointSize=\"17\"/>\
         <variation key=\"heightClass=compact\"><fontDescription key=\"fontDescription\" \
         type=\"system\" pointSize=\"30\"/></variation>",
    ),
    (
        "system colour",
        "label",
        "",
        "<color key=\"textColor\" systemColor=\"systemRedColor\"/>",
    ),
    (
        "menu of a button",
        "button",
        "",
        // With names, because `ibtool` makes up another one each time.
        "<menu key=\"menu\" identifier=\"menu\" id=\"M-{n}\"><children><command title=\"Item\" \
         propertyListString=\"item\" id=\"CO-{n}\"/></children></menu>",
    ),
    (
        "constraint to the safe area",
        "view",
        "",
        "<viewLayoutGuide key=\"safeArea\" id=\"G-{n}\"/><constraints><constraint \
         firstItem=\"B-{n}\" firstAttribute=\"top\" secondItem=\"G-{n}\" \
         secondAttribute=\"top\" id=\"C-{n}\"/></constraints>",
    ),
    (
        "constraint to the keyboard",
        "view",
        "",
        "<viewLayoutGuide key=\"keyboard\" id=\"G-{n}\"/><constraints><constraint \
         firstItem=\"B-{n}\" firstAttribute=\"bottom\" secondItem=\"G-{n}\" \
         secondAttribute=\"top\" id=\"C-{n}\"/></constraints>",
    ),
    (
        "constraint with a multiplier and a priority",
        "view",
        "",
        "<constraints><constraint firstItem=\"B-{n}\" firstAttribute=\"width\" \
         secondItem=\"V-{n}\" secondAttribute=\"width\" multiplier=\"0.5\" constant=\"8\" \
         priority=\"700\" id=\"C-{n}\"/></constraints>",
    ),
    (
        "constraint that is an inequality",
        "view",
        "",
        "<constraints><constraint firstItem=\"B-{n}\" firstAttribute=\"top\" \
         relation=\"greaterThanOrEqual\" secondItem=\"V-{n}\" secondAttribute=\"top\" \
         id=\"C-{n}\"/></constraints>",
    ),
    (
        "outlet",
        "controller",
        "",
        "<connections><outlet property=\"probe\" destination=\"V-{n}\" id=\"O-{n}\"/>\
         </connections>",
    ),
    (
        "outlet collection",
        "controller",
        "",
        "<connections><outletCollection property=\"probe\" destination=\"V-{n}\" \
         id=\"O-{n}\"/></connections>",
    ),
    (
        "custom class of a view",
        "label",
        "customClass=\"Probe\" customModule=\"App\"",
        "",
    ),
    (
        "static table cells",
        "table",
        "",
        "<sections><tableViewSection headerTitle=\"A\" id=\"TS-{n}\"><cells>\
         <tableViewCell id=\"C-{n}\"><rect key=\"frame\" width=\"100\" height=\"40\"/>\
         <tableViewCellContentView key=\"contentView\" tableViewCell=\"C-{n}\" id=\"CV-{n}\">\
         <rect key=\"frame\" width=\"100\" height=\"40\"/></tableViewCellContentView>\
         </tableViewCell></cells></tableViewSection></sections>",
    ),
    (
        "table cell to reuse",
        "table",
        "",
        "<prototypes><tableViewCell reuseIdentifier=\"A\" id=\"C-{n}\">\
         <rect key=\"frame\" width=\"100\" height=\"40\"/>\
         <tableViewCellContentView key=\"contentView\" tableViewCell=\"C-{n}\" id=\"CV-{n}\">\
         <rect key=\"frame\" width=\"100\" height=\"40\"/></tableViewCellContentView>\
         </tableViewCell></prototypes>",
    ),
    (
        "static table cell with a content configuration",
        "table",
        "",
        "<sections><tableViewSection id=\"TS-{n}\"><cells>\
         <tableViewCell id=\"C-{n}\"><rect key=\"frame\" width=\"100\" height=\"40\"/>\
         <tableViewCellContentView key=\"contentView\" tableViewCell=\"C-{n}\" id=\"CV-{n}\">\
         <rect key=\"frame\" width=\"100\" height=\"40\"/></tableViewCellContentView>\
         <listContentConfiguration key=\"contentConfiguration\" style=\"valueCell\" text=\"A\" \
         secondaryText=\"B\"/></tableViewCell></cells></tableViewSection></sections>",
    ),
];

/// The scene that uses a feature, or the same scene without it.
pub fn scene(group: &str, name: &str, is_used: bool) -> Result<Scene, String> {
    let button =
        |inside: &str| format!("<button opaque=\"NO\" id=\"B-{{n}}\">{FRAME}{inside}</button>");
    let used = |text: String| if is_used { text } else { String::new() };
    Ok(match group {
        "segue" if name == "embed" => Scene {
            subviews: format!(
                "<containerView opaque=\"NO\" id=\"B-{{n}}\">{FRAME}{}</containerView>",
                used(connection(
                    "<segue destination=\"VC2-{n}\" kind=\"embed\" id=\"C-{n}\"/>"
                ))
            ),
            ..Scene::default()
        },
        "segue" => {
            let more = match name {
                "custom" => " customClass=\"Slide\"",
                "unwind" => " unwindAction=\"back:\"",
                "popoverPresentation" => {
                    " popoverAnchorView=\"B-{n}\"><popoverArrowDirection key=\"popoverArrowDirection\" up=\"YES\"/></segue"
                }
                _ => "",
            };
            let end = if more.ends_with("</segue") { "" } else { "/" };
            // An unwind segue leads to the exit of the scene.
            let (destination, objects) = if name == "unwind" {
                (
                    "EX-{n}",
                    "<exit id=\"EX-{n}\" userLabel=\"Exit\" sceneMemberID=\"exit\"/>",
                )
            } else {
                ("VC2-{n}", "")
            };
            Scene {
                subviews: button(&used(connection(&format!(
                    "<segue destination=\"{destination}\" kind=\"{name}\" id=\"C-{{n}}\"{more}{end}>"
                )))),
                objects: objects.to_string(),
                ..Scene::default()
            }
        }
        "layout" => Scene {
            subviews: format!(
                "<view contentMode=\"scaleToFill\" \
                 translatesAutoresizingMaskIntoConstraints=\"NO\" id=\"B-{{n}}\">{FRAME}</view>"
            ),
            view: used(format!(
                "<constraints><constraint firstItem=\"B-{{n}}\" firstAttribute=\"{name}\" \
                 secondItem=\"V-{{n}}\" secondAttribute=\"{name}\" id=\"C-{{n}}\"/></constraints>"
            )),
            ..Scene::default()
        },
        "button" => {
            let states = ["normal", "highlighted", "disabled", "selected", "focused"];
            let (attributes, state) = if states.contains(&name) {
                (
                    String::new(),
                    format!("<state key=\"{name}\" title=\"Text\"/>"),
                )
            } else {
                (format!("buttonType=\"{name}\""), String::new())
            };
            Scene {
                subviews: format!(
                    "<button opaque=\"NO\" id=\"B-{{n}}\" {}>{FRAME}{}</button>",
                    used(attributes),
                    used(state)
                ),
                ..Scene::default()
            }
        }
        "event" => Scene {
            subviews: button(&used(connection(&format!(
                "<action selector=\"go:\" destination=\"VC-{{n}}\" eventType=\"{name}\" \
                 id=\"C-{{n}}\"/>"
            )))),
            ..Scene::default()
        },
        "runtime" => {
            let value = match name {
                "boolean" => " value=\"YES\"/>",
                "number" => "><integer key=\"value\" value=\"3\"/></userDefinedRuntimeAttribute>",
                "string" => " value=\"Text\"/>",
                "point" => "><point key=\"value\" x=\"1\" y=\"2\"/></userDefinedRuntimeAttribute>",
                "size" => {
                    "><size key=\"value\" width=\"1\" height=\"2\"/></userDefinedRuntimeAttribute>"
                }
                "rect" => {
                    "><rect key=\"value\" x=\"1\" y=\"2\" width=\"3\" height=\"4\"/>\
                     </userDefinedRuntimeAttribute>"
                }
                "range" => {
                    "><range key=\"value\" location=\"1\" length=\"2\"/>\
                     </userDefinedRuntimeAttribute>"
                }
                "color" => {
                    "><color key=\"value\" red=\"0.25\" green=\"0.5\" blue=\"0.75\" alpha=\"1\" \
                     colorSpace=\"custom\" customColorSpace=\"sRGB\"/></userDefinedRuntimeAttribute>"
                }
                "image" => " value=\"star\"/>",
                _ => "/>",
            };
            Scene {
                subviews: button(&used(format!(
                    "<userDefinedRuntimeAttributes><userDefinedRuntimeAttribute \
                     type=\"{name}\" keyPath=\"probe\"{value}</userDefinedRuntimeAttributes>"
                ))),
                ..Scene::default()
            }
        }
        "other" => other(name, is_used)?,
        _ => return Err(format!("`{group}` is not a group of features")),
    })
}

fn other(name: &str, is_used: bool) -> Result<Scene, String> {
    let (_, holder, attributes, children) = OTHERS
        .iter()
        .find(|it| it.0 == name)
        .ok_or_else(|| format!("`{name}` is not a feature"))?;
    let (attributes, children) = if is_used {
        (*attributes, *children)
    } else {
        ("", "")
    };
    let subview = |tag: &str| {
        format!("<{tag} opaque=\"NO\" id=\"B-{{n}}\" {attributes}>{FRAME}{children}</{tag}>")
    };
    Ok(match *holder {
        "label" => Scene {
            // An attributed text is there instead of a plain one.
            subviews: if name == "attributed text" {
                subview("label")
            } else {
                subview("label").replace("<label", "<label text=\"Label\"")
            },
            ..Scene::default()
        },
        "button" => Scene {
            subviews: subview("button"),
            ..Scene::default()
        },
        "controller" => Scene {
            controller: children.to_string(),
            ..Scene::default()
        },
        "table" => {
            let mode = if name.starts_with("static") {
                "static"
            } else {
                "prototypes"
            };
            Scene {
                instead: Some(format!(
                    "<tableViewController storyboardIdentifier=\"VC-{{n}}\" id=\"VC-{{n}}\" \
                     sceneMemberID=\"viewController\"><tableView key=\"view\" dataMode=\"{mode}\" \
                     id=\"T-{{n}}\">{FRAME}{children}</tableView></tableViewController>"
                )),
                ..Scene::default()
            }
        }
        _ => Scene {
            subviews: format!(
                "<view contentMode=\"scaleToFill\" \
                 translatesAutoresizingMaskIntoConstraints=\"NO\" id=\"B-{{n}}\">{FRAME}</view>"
            ),
            view: children.to_string(),
            ..Scene::default()
        },
    })
}

fn connection(text: &str) -> String {
    format!("<connections>{text}</connections>")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::storyboard;

    #[test]
    fn every_feature_is_well_formed() {
        for (group, _) in GROUPS {
            let names = match group {
                "runtime" => RUNTIME_TYPES.to_vec(),
                "other" => OTHERS.iter().map(|it| it.0).collect(),
                "button" => BUTTONS.to_vec(),
                _ => SEGUES.to_vec(),
            };
            for name in names {
                let used = scene(group, name, true).expect("a scene");
                let unused = scene(group, name, false).expect("a scene");
                assert_ne!(used, unused, "{group} {name}");
                paron::formats::xml::parse(&storyboard(&[used])).expect("parses");
            }
        }
        scene("menu", "a", true).unwrap_err();
        scene("other", "a", true).unwrap_err();
    }
}

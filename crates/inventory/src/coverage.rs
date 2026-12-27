//! What `paron` does with each thing that Apple's tools accept.
//!
//! For storyboards and asset catalogues `paron` compiles the same small file, and the
//! result decides. For the files of a project and the options of `xcodebuild` there is no
//! small file to compare: `paron` knows the name, or it does not.

use std::collections::BTreeMap;
use std::path::Path;

use paron::filetype::{Rule, rule, type_of};
use paron::ib::storyboard;

use crate::feature;
use crate::probe::{self, Place, Scene};
use crate::record::Record;

/// What became of a feature, from the best to the worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// The same result as Apple's tool.
    Same,
    /// Some values give the same result, and others stop the build.
    Partly,
    /// The build stops, or prints a warning, and names the feature.
    Refused,
    /// It compiles, and the result is not that of Apple's tool.
    Differs,
    /// It compiles as if the feature were not there, without a message.
    Lost,
    /// `paron` knows the name. There is no result to compare.
    Named,
    /// `paron` does not know the name.
    Unnamed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub status: Status,
}

/// An element of a storyboard with its settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementRow {
    pub row: Row,
    pub place: Place,
    pub settings: Vec<Row>,
    /// What the inspector offers and nothing here could test.
    pub unconfirmed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    pub elements: Vec<ElementRow>,
    /// The other features of a storyboard, by group.
    pub features: Vec<(String, Vec<Row>)>,
    pub sets: Vec<Row>,
    pub options: Vec<Row>,
    pub files: Vec<Row>,
}

impl Coverage {
    /// Compare `paron` with what was recorded.
    pub fn of(record: &Record) -> Result<Coverage, String> {
        Ok(Coverage {
            elements: elements(record)?,
            features: features(record)?,
            sets: sets(record)?,
            options: record.options.iter().map(|name| option(name)).collect(),
            files: files(record),
        })
    }
}

/// The fingerprint of what `paron` makes of a scene.
fn print(scene: &Scene) -> Result<String, String> {
    let document = paron::formats::xml::parse(&probe::storyboard(std::slice::from_ref(scene)))?;
    let files: Vec<(String, Vec<u8>)> = storyboard::compile(&document, "Probe", None)?
        .files
        .into_iter()
        .map(|file| (file.name, file.bytes))
        .collect();
    probe::fingerprint(&files, 0)
}

/// Compare a scene with Apple's fingerprint of it, and with the same scene without
/// the feature.
fn compare(used: &Scene, unused: &Scene, apple: &str) -> Status {
    match print(used) {
        Err(_) => Status::Refused,
        Ok(print) if print == apple => Status::Same,
        Ok(own) if print(unused).is_ok_and(|unused| unused == own) => Status::Lost,
        Ok(_) => Status::Differs,
    }
}

fn elements(record: &Record) -> Result<Vec<ElementRow>, String> {
    let mut rows = Vec::new();
    for (name, print) in &record.prints {
        let element = &record.elements[name];
        let alone = probe::scene(&record.elements, element, "")?;
        let without = match &element.place {
            Place::In(parent, _) | Place::Key(parent, _) => {
                let parent = &record.elements[parent];
                probe::scene(&record.elements, parent, "")?
            }
            _ => Scene::default(),
        };
        let mut settings: BTreeMap<&str, Vec<Status>> = BTreeMap::new();
        for setting in record.settings.iter().filter(|it| it.element == *name) {
            let used = probe::scene(&record.elements, element, &setting.written)?;
            settings.entry(&setting.property).or_default().push(compare(
                &used,
                &alone,
                &setting.print,
            ));
        }
        let unconfirmed = record
            .unconfirmed
            .iter()
            .filter(|(element, _)| element == name)
            .map(|(_, property)| property.clone())
            .collect();
        rows.push(ElementRow {
            row: Row {
                name: name.clone(),
                status: compare(&alone, &without, print),
            },
            place: element.place.clone(),
            settings: settings
                .into_iter()
                .map(|(name, values)| Row {
                    name: name.to_string(),
                    status: together(&values),
                })
                .collect(),
            unconfirmed,
        });
    }
    rows.sort_by(|a, b| a.row.name.cmp(&b.row.name));
    Ok(rows)
}

/// One status for a property whose values were tried one by one.
fn together(values: &[Status]) -> Status {
    let worst = values.iter().copied().max().unwrap_or(Status::Same);
    if worst == Status::Refused && values.contains(&Status::Same) {
        Status::Partly
    } else {
        worst
    }
}

fn features(record: &Record) -> Result<Vec<(String, Vec<Row>)>, String> {
    let mut groups = Vec::new();
    for (group, title) in feature::GROUPS {
        let mut rows = Vec::new();
        for it in record.features.iter().filter(|it| it.group == group) {
            let used = feature::scene(group, &it.name, true)?;
            let unused = feature::scene(group, &it.name, false)?;
            rows.push(Row {
                name: it.name.clone(),
                status: compare(&used, &unused, &it.print),
            });
        }
        groups.push((title.to_string(), rows));
    }
    Ok(groups)
}

/// Compile a catalogue with one set of each kind. The set holds one that is not supported. When
/// that one gets the same warning as in a plain folder, the outer one was taken for a plain folder.
fn sets(record: &Record) -> Result<Vec<Row>, String> {
    let text = |error: std::io::Error| error.to_string();
    let scratch = std::env::temp_dir().join(format!(
        "paron-coverage-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let compile = |outer: &str| -> Result<_, String> {
        let catalog = scratch.join(format!("{outer}.xcassets"));
        let set = catalog.join(outer);
        let child = set.join("Child.modelset");
        std::fs::create_dir_all(&child).map_err(text)?;
        for folder in [&catalog, &set, &child] {
            std::fs::write(folder.join("Contents.json"), "{}").map_err(text)?;
        }
        let options = paron::assets::catalog::Options {
            minimum_os: Some("17.0"),
            ..Default::default()
        };
        Ok(paron::assets::catalog::compile(&[catalog], options).map(|compiled| compiled.warnings))
    };
    let about_child = |warnings: &[String]| -> Option<String> {
        let mut parts = warnings.iter().filter_map(|it| it.split_once("Child."));
        parts.next().map(|(_, message)| message.to_string())
    };
    let in_a_folder = about_child(&compile("A")??)
        .ok_or("a model set is supported now: try another kind here")?;
    let mut rows = Vec::new();
    for name in &record.sets {
        let status = match compile(&format!("A.{name}"))? {
            Err(_) => Status::Refused,
            Ok(warnings) if about_child(&warnings).as_ref() == Some(&in_a_folder) => Status::Lost,
            Ok(warnings)
                if warnings
                    .iter()
                    .any(|it| it.contains(&format!("a `.{name}` is not supported"))) =>
            {
                Status::Refused
            }
            Ok(_) => Status::Same,
        };
        rows.push(Row {
            name: name.clone(),
            status,
        });
    }
    std::fs::remove_dir_all(&scratch).map_err(text)?;
    Ok(rows)
}

/// Whether the front end takes an option of `xcodebuild`.
fn option(name: &str) -> Row {
    let arguments = ["-project", "A.xcodeproj", name, "value", "build"].map(String::from);
    let is_refused = paron::xcodebuild::parse(&arguments)
        .is_err_and(|failure| failure.0.contains(&format!("unsupported option '{name}'")));
    Row {
        name: name.to_string(),
        status: if is_refused {
            Status::Refused
        } else {
            Status::Named
        },
    }
}

/// What becomes of a file that a compiler of Xcode reads, by its extension.
fn files(record: &Record) -> Vec<Row> {
    let mut extensions: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (tool, extension) in &record.files {
        extensions.entry(extension).or_default().push(tool);
    }
    extensions
        .into_iter()
        .map(|(extension, tools)| {
            let name = format!("probe.{extension}");
            let rule = rule(type_of(Path::new(&name)));
            Row {
                name: format!("`.{extension}` ({})", tools.join(", ")),
                status: match rule {
                    Rule::Missing(_) => Status::Refused,
                    Rule::Unknown => Status::Unnamed,
                    _ => Status::Named,
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_property_is_as_good_as_its_worst_value() {
        use Status::{Differs, Lost, Partly, Refused, Same};
        assert_eq!(together(&[Same, Same]), Same);
        assert_eq!(together(&[Same, Refused]), Partly);
        assert_eq!(together(&[Refused, Refused]), Refused);
        assert_eq!(together(&[Same, Refused, Differs]), Differs);
        assert_eq!(together(&[Same, Lost]), Lost);
    }

    #[test]
    fn a_scene_that_compiles_is_not_yet_covered() {
        let label = |text: &str| Scene {
            subviews: format!("<label id=\"L-{{n}}\" {text}><rect key=\"frame\"/></label>"),
            ..Scene::default()
        };
        let (used, unused) = (label("text=\"A\""), label(""));
        let apple = print(&used).expect("compiles");
        assert_eq!(compare(&used, &unused, &apple), Status::Same);
        assert_eq!(compare(&used, &unused, "other"), Status::Differs);
        // An attribute that no compiler knows changes nothing.
        let ignored = label("probe=\"A\"");
        assert_eq!(compare(&ignored, &unused, "other"), Status::Lost);

        let refused = Scene {
            subviews: "<probe id=\"P-{n}\"/>".to_string(),
            ..Scene::default()
        };
        assert_eq!(compare(&refused, &unused, "other"), Status::Refused);
    }

    #[test]
    fn an_option_is_covered_when_the_front_end_takes_it() {
        assert_eq!(option("-target").status, Status::Named);
        assert_eq!(option("-probe").status, Status::Refused);
    }
}

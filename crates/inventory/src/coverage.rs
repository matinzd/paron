//! What `paron` does with each thing that Apple's tools accept.
//!
//! For storyboards and asset catalogues `paron` compiles the same small file, and the
//! result decides. For projects there is no small file to compare, so the source
//! code of `paron` decides: a build setting that nothing in it names is lost.

use std::collections::BTreeMap;
use std::path::Path;

use paron::filetype::{Rule, rule, type_of};
use paron::ib::storyboard;
use paron::settings::matches_pattern;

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
    /// It changes nothing in an app.
    Idle,
    /// The code uses the name. For a project there is no result to compare.
    Named,
    /// No code uses the name.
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
    pub products: Vec<Row>,
    pub files: Vec<Row>,
    /// The build settings, by the specification that declares them.
    pub build_settings: BTreeMap<String, Vec<Row>>,
    /// The build settings that Xcode writes into a new project.
    pub new_project: Vec<Row>,
}

impl Coverage {
    /// Compare `paron`, whose source is in this folder, with what was recorded.
    pub fn of(record: &Record, source: &Path) -> Result<Coverage, String> {
        let code = code(source)?;
        Ok(Coverage {
            elements: elements(record)?,
            features: features(record)?,
            sets: sets(record)?,
            options: record.options.iter().map(|name| option(name)).collect(),
            products: record
                .products
                .iter()
                .map(|name| Row {
                    name: name.clone(),
                    status: if paron::left_out::is_built(name) {
                        Status::Named
                    } else {
                        Status::Refused
                    },
                })
                .collect(),
            files: files(record, &code),
            new_project: record
                .new_project
                .iter()
                .map(|name| build_setting(name, &code))
                .collect(),
            build_settings: record.build_settings.iter().fold(
                BTreeMap::new(),
                |mut areas: BTreeMap<String, Vec<Row>>, (area, name)| {
                    let row = build_setting(name, &code);
                    areas.entry(area.clone()).or_default().push(row);
                    areas
                },
            ),
        })
    }
}

/// Build settings that change nothing in an app, and why.
const IDLE: &str = include_str!("../idle.txt");

fn is_idle(name: &str) -> bool {
    let mut patterns = IDLE.lines().filter(|line| !line.starts_with('#'));
    patterns.any(|pattern| matches_pattern(pattern, name))
}

fn build_setting(name: &str, code: &str) -> Row {
    let status = if paron::flags::is_not_applied(name) {
        Status::Refused
    } else if paron::flags::is_applied(name)
        || paron::infoplist::is_applied(name)
        || code.contains(&format!("\"{name}\""))
        || code.contains(&format!("$({name})"))
    {
        Status::Named
    } else if is_idle(name) {
        Status::Idle
    } else {
        Status::Unnamed
    };
    Row {
        name: name.to_string(),
        status,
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

/// Compile a catalogue with one set of each kind. The set holds another one, and a
/// warning about that one means that the outer one was taken for a plain folder.
fn sets(record: &Record) -> Result<Vec<Row>, String> {
    let text = |error: std::io::Error| error.to_string();
    let scratch = std::env::temp_dir().join(format!(
        "paron-coverage-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let mut rows = Vec::new();
    for name in &record.sets {
        let catalog = scratch.join(format!("{name}.xcassets"));
        let child = catalog.join(format!("A.{name}/Child.dataset"));
        std::fs::create_dir_all(&child).map_err(text)?;
        for folder in [catalog.as_path(), child.as_path()]
            .iter()
            .chain([&&*catalog.join(format!("A.{name}"))])
        {
            std::fs::write(folder.join("Contents.json"), "{}").map_err(text)?;
        }
        let options = paron::assets::catalog::Options {
            app_icon: None,
            accent_color: None,
            minimum_os: Some("17.0"),
            loose: false,
        };
        let compiled = paron::assets::catalog::compile(&[catalog], options);
        let status = match compiled {
            Err(_) => Status::Refused,
            Ok(compiled) if compiled.warnings.iter().any(|it| it.contains("Child.")) => {
                Status::Lost
            }
            Ok(compiled)
                if compiled
                    .warnings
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
fn files(record: &Record, code: &str) -> Vec<Row> {
    let mut extensions: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (tool, extension) in &record.files {
        extensions.entry(extension).or_default().push(tool);
    }
    extensions
        .into_iter()
        .map(|(extension, tools)| {
            let name = format!("probe.{extension}");
            let rule = rule(type_of(Path::new(&name)));
            let is_named = [format!("\"{extension}\""), format!("\".{extension}\"")]
                .iter()
                .any(|literal| code.contains(literal));
            Row {
                name: format!("`.{extension}` ({})", tools.join(", ")),
                status: if matches!(rule, Rule::Missing(_)) {
                    Status::Refused
                } else if matches!(rule, Rule::Compile(_)) || is_named {
                    Status::Named
                } else {
                    Status::Unnamed
                },
            }
        })
        .collect()
}

/// The source code in a folder, without its tests. What only passes a setting on to another
/// engine is left out too, because it does not apply it.
fn code(folder: &Path) -> Result<String, String> {
    let text = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut code = String::new();
    for entry in std::fs::read_dir(folder).map_err(text)? {
        let path = entry.map_err(text)?.path();
        if path.ends_with("paron/src/pif.rs") {
            continue;
        }
        if path.is_dir() {
            code += &self::code(&path)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let source = std::fs::read_to_string(&path).map_err(text)?;
            code += source
                .split("#[cfg(test)]\nmod tests")
                .next()
                .unwrap_or_default();
        }
    }
    Ok(code)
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

    /// A setting that `paron` neither applies nor reports must be in `idle.txt`, which says
    /// why it changes nothing.
    #[test]
    fn no_build_setting_is_ignored_without_a_reason() {
        let record = Record::read(include_str!("../apple.tsv")).unwrap();
        let code = code(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../paron/src")).unwrap();
        let names = || record.build_settings.iter().map(|(_, name)| name);
        let ignored: Vec<_> = names()
            .chain(&record.new_project)
            .filter(|name| build_setting(name, &code).status == Status::Unnamed)
            .collect();
        assert_eq!(ignored, Vec::<&String>::new());
        let patterns = IDLE.lines().filter(|line| !line.starts_with('#'));
        let unused: Vec<_> = patterns
            .filter(|pattern| !pattern.is_empty())
            .filter(|pattern| !names().any(|name| matches_pattern(pattern, name)))
            .collect();
        assert_eq!(unused, Vec::<&str>::new());
    }

    /// The recording has the arguments that Xcode gives for each setting. One that gives an
    /// argument can only be in `idle.txt` when the argument changes no code.
    #[test]
    fn a_setting_that_gives_an_argument_is_not_idle() {
        const CHANGES_NO_CODE: &[&str] = &[
            // Which files the tools read, write and keep.
            "CLANG_DEBUG_MODULES",
            "CLANG_ENABLE_MODULE_DEBUGGING",
            "CLANG_MODULES_*",
            "CLANG_MODULE_CACHE_PATH",
            "CLANG__INPUT_FILE_LIST_PATH__",
            "CPP_HEADERMAP_*",
            "LD_DEPENDENCY_INFO_FILE",
            "LD_LTO_OBJECT_FILE",
            "SWIFT_EMIT_*",
            "SWIFT_ENABLE_*",
            "SWIFT_OVERLOAD_PREBUILT_MODULE_CACHE_PATH",
            "SWIFT_VALIDATE_CLANG_MODULES_ONCE_PER_BUILD_SESSION",
            "USE_HEADER*",
            // Messages, checks and reports.
            "CLANG_COLOR_DIAGNOSTICS",
            "CLANG_MACRO_BACKTRACE_LIMIT",
            "CLANG_RETAIN_COMMENTS_FROM_SYSTEM_HEADERS",
            "ENABLE_CODESIZE_PROFILE",
            "LD_DETERMINISTIC_MODE",
            "LD_WARN_UNUSED_DYLIBS",
            "LINKER_DISPLAYS_MANGLED_NAMES",
            "SWIFT_STRICT_CONCURRENCY_DEFAULT",
            // Another architecture, or none for `arm64`.
            "*_COHORT_ARCHS",
            "*_TARGET_TRIPLE_ARCHS",
            "*_TARGET_TRIPLE_VARIANTS",
            "GCC_OBJC_ABI_VERSION",
            "GCC_OBJC_LEGACY_DISPATCH",
            "LD_OBJC_ABI_VERSION",
            // Only for a file that is not an app, or only the order of two libraries.
            "KEEP_PRIVATE_EXTERNS",
            "SWIFT_LINK_OBJC_RUNTIME",
        ];
        let code = code(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../paron/src")).unwrap();
        let recording = include_str!("../../../fixtures/BuildSettings/arguments.tsv");
        let mut wrong: Vec<_> = recording
            .lines()
            .map(|line| line.split('\t').collect::<Vec<_>>())
            .filter(|row| row[0] == "setting" && row[4..].iter().any(|it| !it.is_empty()))
            .map(|row| row[1])
            .filter(|name| build_setting(name, &code).status == Status::Idle)
            .filter(|name| !CHANGES_NO_CODE.iter().any(|it| matches_pattern(it, name)))
            .collect();
        wrong.dedup();
        assert_eq!(wrong, Vec::<&str>::new());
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

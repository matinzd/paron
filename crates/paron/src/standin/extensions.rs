//! `exutil`, for the extensions that an app lets other apps make (ExtensionKit).
//!
//! The code names an extension point with a result builder. The Swift compiler writes what is in it
//! into a `.swiftconstvalues` file, and the system needs it in a property list.

use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};
use std::fs;
use std::io::{Error, Result};
use std::path::Path;

use serde_json::Value;

use super::binaries::value;
use super::refused;
use crate::formats::plist::{Plist, PlistDict, Scalar};
use crate::formats::xmlplist::to_xml;

const MODULE: &str = "ExtensionFoundation.";

/// `exutil <command> --bundle-identifier <identifier> --output <file> … <file>.swiftconstvalues…`:
/// write the extension point that an extension is for, or the ones that an app has.
pub(super) fn run(args: &[String]) -> Result<i32> {
    let Some((command, args)) = args.split_first() else {
        return Err(refused("there is no command".to_string()));
    };
    let (mut app, mut output, mut files) = (None, None, Vec::new());
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bundle-identifier" => app = Some(value(arg, &mut args)?),
            "--output" => output = Some(value(arg, &mut args)?),
            "--deployment-target"
            | "--module-name"
            | "--platform-family"
            | "--sdk-root"
            | "--toolchain-dir"
            | "--xcode-version" => {
                value(arg, &mut args)?;
            }
            _ if arg.starts_with('-') => {
                return Err(refused(format!("the option {arg} is not supported")));
            }
            _ => files.push(arg),
        }
    }
    let missing = |option: &str| refused(format!("there is no {option}"));
    let app = app.ok_or_else(|| missing("--bundle-identifier"))?;
    let output = output.ok_or_else(|| missing("--output"))?;
    let mut types = Vec::new();
    for file in files {
        let read = |text: String| serde_json::from_str::<Vec<Value>>(&text).map_err(Error::other);
        let found = fs::read_to_string(file).and_then(read);
        types.extend(found.map_err(|error| Error::new(error.kind(), format!("{file}: {error}")))?);
    }
    let result = match command.as_str() {
        "generate-appextension-plist" => bound(&types).map(Some),
        "extract-extension-points" => defined(&types, app),
        _ => return Err(refused(format!("the command {command} is not supported"))),
    };
    match result {
        Ok(content) => {
            if let Some(content) = content {
                // An app without an extension of its own has no folder for them yet.
                if let Some(folder) = Path::new(output).parent() {
                    fs::create_dir_all(folder)?;
                }
                fs::write(output, to_xml(&dict(content)))?;
            }
            Ok(0)
        }
        Err(problem) => {
            eprintln!("{problem}");
            Ok(1)
        }
    }
}

/// The keys come in this order in the files of Apple's tool.
type Content = BTreeMap<String, Plist>;

fn dict(content: Content) -> Plist {
    Plist::Dict(PlistDict::from_entries(content.into_iter().collect()))
}

/// A mistake in the code, with its place, in the form that Xcode shows.
#[derive(Debug)]
struct Problem {
    place: String,
    message: String,
}

impl Display for Problem {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: error: {}", self.place, self.message)
    }
}

fn text<'a>(object: &'a Value, key: &str) -> &'a str {
    object[key].as_str().unwrap_or_default()
}

fn list<'a>(object: &'a Value, key: &str) -> &'a [Value] {
    object[key].as_array().map_or(&[], Vec::as_slice)
}

/// The properties with a result builder of `AppExtensionPoint`, in the types that conform to a
/// protocol.
fn built<'a>(types: &'a [Value], protocol: &str, builder: &str) -> impl Iterator<Item = &'a Value> {
    let protocol = format!("{MODULE}{protocol}");
    let builder = format!("{MODULE}AppExtensionPoint.{builder}");
    types
        .iter()
        .filter(move |it| list(it, "conformances").iter().any(|it| *it == protocol))
        .flat_map(|it| list(it, "properties"))
        .filter(move |it| {
            text(it, "valueKind") == "Builder" && text(&it["value"], "type") == builder
        })
}

const NOT_A_CALL: &str = "Build expression must be `AppExtensionPoint.Attribute` initializer \
                          expression";

/// What is in the braces of a result builder: the type that each line makes, and its arguments.
/// The type is empty when a line is something else than a call of an initializer. As in Apple's
/// tool, its name ends where the types in `<` start.
fn lines(builder: &Value) -> impl Iterator<Item = (&str, &[Value])> {
    list(&builder["value"], "members").iter().map(|it| {
        let call = &it["element"];
        match text(call, "valueKind") {
            "InitCall" => (
                text(&call["value"], "type")
                    .split('<')
                    .next()
                    .unwrap_or_default(),
                list(&call["value"], "arguments"),
            ),
            _ => ("", &[][..]),
        }
    })
}

/// The name of a type of `AppExtensionPoint`.
fn own_name(name: &str) -> Option<&str> {
    name.strip_prefix(MODULE)?
        .strip_prefix("AppExtensionPoint.")
}

/// The texts that a call has as arguments, if the code has them as literals.
fn literals(arguments: &[Value]) -> Option<Vec<&str>> {
    let literal = |it| (text(it, "valueKind") == "RawLiteral").then(|| text(it, "value"));
    arguments.iter().map(literal).collect()
}

/// Make something of a property. A mistake in it gets its place in the code.
fn read<'a, T>(
    property: &'a Value,
    make: impl FnOnce(&'a Value) -> std::result::Result<T, String>,
) -> std::result::Result<T, Problem> {
    make(property).map_err(|message| Problem {
        place: format!("{}:{}", text(property, "file"), property["line"]),
        message,
    })
}

/// The extension point that an extension is for. One of Apple's is in the `Info.plist` of the
/// project, and nothing is written for it.
fn bound(types: &[Value]) -> std::result::Result<Content, Problem> {
    let mut content = Content::new();
    for property in built(types, "AppExtension", "Bind") {
        let attributes = read(property, |it| match content.is_empty() {
            true => binding(it),
            false => Err(
                "Ambigous extension point binding. An app extension must only bind to a \
                 single extension point."
                    .to_string(),
            ),
        })?;
        content.insert("EXAppExtensionAttributes".to_string(), dict(attributes));
    }
    Ok(content)
}

fn binding(property: &Value) -> std::result::Result<Content, String> {
    let mut attributes = Content::new();
    for (made, arguments) in lines(property) {
        let (key, value) = match own_name(made) {
            // The whole name, or the identifier of the app and the name.
            Some("Identifier") => {
                let parts = literals(arguments).ok_or("Identifier - Invalid arguments")?;
                ("EXExtensionPointIdentifier", parts.join(".").into())
            }
            Some("Capabilities") => {
                let [capabilities] = arguments else {
                    return Err(format!("{made} - Invalid arguments"));
                };
                let names: Vec<_> = lines(capabilities).map(|it| it.0.to_string()).collect();
                if names.is_empty() || names.contains(&String::new()) {
                    return Err(format!("{made} - Invalid arguments"));
                }
                ("EXCapabilities", names.into())
            }
            _ => return Err(NOT_A_CALL.to_string()),
        };
        attributes.insert(key.to_string(), value);
    }
    Ok(attributes)
}

/// The extension points that an app has for other apps.
fn defined(types: &[Value], app: &str) -> std::result::Result<Option<Content>, Problem> {
    let mut content = Content::new();
    for property in built(types, "ExtensionPointDefining", "Definition") {
        let (name, attributes) = read(property, definition)?;
        // The first one with a name counts.
        content
            .entry(format!("{app}.{name}"))
            .or_insert_with(|| dict(attributes));
    }
    if content.is_empty() {
        return Ok(None);
    }
    let version = Plist::Scalar(Scalar::Integer, "2".to_string());
    content.insert("EXVersion".to_string(), version);
    Ok(Some(content))
}

/// The name of an extension point, and what it asks of an extension.
fn definition(property: &Value) -> std::result::Result<(&str, Content), String> {
    let mut name = "";
    // `UserInterface` or `EnhancedSecurity`, which don't go together.
    let mut kind = None;
    let mut attributes = Content::new();
    for (made, arguments) in lines(property) {
        match own_name(made) {
            Some("Name") => {
                let given = literals(arguments).filter(|it| it.len() == 1);
                name = given.ok_or("Name - Invalid arguments")?[0];
                attributes.insert("EXExtensionPointName".to_string(), name.into());
            }
            Some("Scope") => {
                let case = arguments.first().map(|it| text(&it["value"], "name"));
                let Some(case) = case.filter(|it| !it.is_empty()) else {
                    return Err("Scope - unexpected argument value: nil".to_string());
                };
                attributes.insert("_EXScopeRestriction".to_string(), case.into());
            }
            Some(new @ ("UserInterface" | "EnhancedSecurity")) => {
                // Each value that is not in the code counts as `true`, which is the default one.
                if literals(arguments).is_some_and(|it| it == ["false"]) {
                    continue;
                }
                let old = *kind.get_or_insert(new);
                if old != new {
                    let shown = |it| format!("{it}(name: \"{it}\", value: true)");
                    let (new, old) = (shown(new), shown(old));
                    return Err(format!("Attribute: {new} conflicts with {old}"));
                }
                for (key, kind) in [
                    ("EXPresentsUserInterface", "UserInterface"),
                    ("EXRequiresEnhancedSecurity", "EnhancedSecurity"),
                ] {
                    attributes.insert(key.to_string(), Plist::Bool(new == kind));
                }
            }
            _ if made.is_empty() => return Err(NOT_A_CALL.to_string()),
            _ => return Err(format!("Invalid Attribute type: `{made}`")),
        }
    }
    Ok((name, attributes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::plist::parse_any;
    use std::path::PathBuf;

    /// What the compiler and Apple's tool make of the files in `fixtures/ExtensionPoints`.
    fn recorded(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/ExtensionPoints")
            .join(name)
    }

    fn exutil(command: &str, values: &str, output: &str) -> Result<i32> {
        let call = [
            command,
            "--bundle-identifier",
            "com.example.app",
            "--output",
        ];
        run(&call
            .map(String::from)
            .into_iter()
            .chain([output.into(), values.into()])
            .collect::<Vec<_>>())
    }

    #[test]
    fn an_extension_point_is_what_exutil_writes() {
        let folder = std::env::temp_dir().join(format!("paron_exutil_{}", std::process::id()));
        let output = folder.join("Extensions/out");
        for name in ["Apples", "Bound", "BoundByWholeName", "Defined"] {
            let values = recorded(&format!("{name}.swiftconstvalues"));
            for (command, kind) in [
                ("generate-appextension-plist", "plist"),
                ("extract-extension-points", "appexpt"),
            ] {
                let status = exutil(command, values.to_str().unwrap(), output.to_str().unwrap());
                assert_eq!(status.unwrap(), 0);
                let expected = recorded(&format!("{name}.{kind}"));
                assert_eq!(output.exists(), expected.exists(), "{name}.{kind}");
                if expected.exists() {
                    let read = |file| parse_any(&fs::read(file).unwrap()).unwrap();
                    assert_eq!(read(&output), read(&expected), "{name}.{kind}");
                    // The next one makes the folder again.
                    fs::remove_dir_all(&folder).unwrap();
                }
            }
        }
    }

    #[test]
    fn a_mistake_in_the_code_has_the_message_of_exutil() {
        for name in ["BoundErrors", "DefinedErrors"] {
            let values = fs::read_to_string(recorded(&format!("{name}.swiftconstvalues"))).unwrap();
            let types: Vec<Value> = serde_json::from_str(&values).unwrap();
            let messages = types.iter().map(std::slice::from_ref).map(|it| {
                let problem = bound(it)
                    .err()
                    .or_else(|| defined(it, "com.example.app").err());
                format!("{}\n", problem.unwrap())
            });
            let expected = fs::read_to_string(recorded(&format!("{name}.messages"))).unwrap();
            assert_eq!(messages.collect::<String>(), expected);
        }
    }

    #[test]
    fn what_exutil_does_not_know_stops_the_build() {
        let values = recorded("Bound.swiftconstvalues");
        for (command, values) in [
            ("generate", values.to_str().unwrap()),
            ("extract-extension-points", "missing.swiftconstvalues"),
            ("extract-extension-points", "--other"),
        ] {
            exutil(command, values, "out").unwrap_err();
        }
    }
}

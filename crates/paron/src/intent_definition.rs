//! Intent definitions: what Xcode's `intentbuilderc` makes of a `.intentdefinition`.
//!
//! They describe the intents of Siri, Shortcuts and widgets from before App Intents. The app gets
//! the definition with a hash for each intent, and the build gets the code of the classes.

mod code;
mod model;
#[cfg(test)]
mod tests;

use std::fs;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

use crate::formats::bplist;
use crate::formats::plist::{Plist, PlistDict, Scalar, parse_any};
use crate::formats::xmlplist::to_xml;

/// How the code is written.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options<'a> {
    /// What the name of each class starts with, unless the definition has a name for the class.
    pub class_prefix: &'a str,
    /// Only for the target itself, not for targets that import it.
    pub is_internal: bool,
}

fn invalid(source: &Path, message: impl std::fmt::Display) -> Error {
    let message = format!("{}: {message}", source.display());
    Error::new(ErrorKind::InvalidData, message)
}

fn read(source: &Path) -> Result<PlistDict> {
    let bytes = fs::read(source).map_err(|error| invalid(source, error))?;
    match parse_any(&bytes) {
        Ok(Plist::Dict(definition)) => Ok(definition),
        Ok(_) => Err(invalid(source, "it is not a dictionary")),
        Err(error) => Err(invalid(source, error)),
    }
}

/// Write the definition as the app has it into `folder`. The names of its classes start with
/// `class_prefix`.
pub fn compile(source: &Path, folder: &Path, class_prefix: &str) -> Result<()> {
    let mut definition = read(source)?;
    for (key, value) in definition.entries_mut() {
        let Plist::Array(items) = value else {
            continue;
        };
        for item in items {
            let Plist::Dict(item) = item else { continue };
            let (prefix_key, prefix) = match key.as_str() {
                "INIntents" if !model::is_custom(item) => ("INIntentClassPrefix", "IN"),
                "INIntents" => ("INIntentClassPrefix", class_prefix),
                "INTypes" => ("INTypeClassPrefix", class_prefix),
                // As with Apple's tool, an enum keeps the one of the definition.
                _ => continue,
            };
            // The one of the editor counts no more.
            item.entries_mut().retain(|(key, _)| key != prefix_key);
            if !prefix.is_empty() {
                insert(item, prefix_key, Plist::String(prefix.to_string()));
            }
        }
    }
    add_hashes(&mut definition)?;
    let name = source.file_name().unwrap_or_default();
    fs::create_dir_all(folder)?;
    fs::write(folder.join(name), to_xml(&Plist::Dict(definition)))
}

/// Add the number of each intent. As with Apple's tool, it changes with the intent and with the types
/// and enums that the intent names, and not with the build. It is not the number of that tool.
fn add_hashes(definition: &mut PlistDict) -> Result<()> {
    // The binary form has only one way to write a value.
    let bytes_of = |item: &Plist| {
        let bytes = bplist::write(item);
        bytes.map_err(|error| Error::new(ErrorKind::InvalidData, error.to_string()))
    };
    let mut kinds = Vec::new();
    for (list, name) in [("INTypes", "INTypeName"), ("INEnums", "INEnumName")] {
        let Some(Plist::Array(items)) = definition.get(list) else {
            continue;
        };
        for item in items {
            if let Plist::Dict(kind) = item
                && let Some(name) = model::text(kind, name)
            {
                kinds.push((name.to_string(), bytes_of(item)?));
            }
        }
    }
    let lists = definition.entries_mut().iter_mut();
    for (_, intents) in lists.filter(|(key, _)| key == "INIntents") {
        let Plist::Array(intents) = intents else {
            continue;
        };
        for intent in intents {
            let mut names = Vec::new();
            add_names_of_kinds(intent, &mut names);
            let mut bytes = bytes_of(intent)?;
            for (name, kind) in &kinds {
                if names.contains(name) {
                    bytes.extend(kind);
                }
            }
            let digest = crate::sign::sha256(&bytes);
            let hash = digest[..8]
                .iter()
                .fold(0, |hash, byte| hash << 8 | u64::from(*byte));
            let hash = Plist::Scalar(Scalar::Integer, hash.to_string());
            if let Plist::Dict(intent) = intent {
                insert(intent, "INIntentHash", hash);
            }
        }
    }
    Ok(())
}

/// Add the names of the types and enums that the parameters and the answer of an intent have.
fn add_names_of_kinds(value: &Plist, names: &mut Vec<String>) {
    match value {
        Plist::Array(items) => items.iter().for_each(|it| add_names_of_kinds(it, names)),
        Plist::Dict(dict) => {
            for (key, value) in dict.entries() {
                match value {
                    Plist::String(name)
                        if key.ends_with("ObjectType") || key.ends_with("EnumType") =>
                    {
                        names.push(name.clone());
                    }
                    _ => add_names_of_kinds(value, names),
                }
            }
        }
        _ => {}
    }
}

/// Add a key in its place in the alphabet.
fn insert(dict: &mut PlistDict, key: &str, value: Plist) {
    let entries = dict.entries_mut();
    let place = entries.partition_point(|(other, _)| other.as_str() < key);
    entries.insert(place, (key.to_string(), value));
}

/// The files with the Swift code of the classes, by name.
pub fn generate(source: &Path, options: Options<'_>) -> Result<Vec<(String, String)>> {
    let definition = read(source)?;
    let name = source.file_name().unwrap_or_default().to_string_lossy();
    model::Definition::new(&definition, options.class_prefix)
        .and_then(|definition| code::generate(&definition, options, &name))
        .map_err(|error| invalid(source, error))
}

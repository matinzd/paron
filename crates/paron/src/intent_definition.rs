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

/// Write the definition as the app has it into `folder`.
pub fn compile(source: &Path, folder: &Path) -> Result<()> {
    let mut definition = read(source)?;
    for (key, value) in definition.entries_mut() {
        let Plist::Array(items) = value else {
            continue;
        };
        for item in items {
            let Plist::Dict(item) = item else { continue };
            // Only the editor reads them. As with Apple's tool, the one of an enum stays.
            let prefixes = ["INIntentClassPrefix", "INTypeClassPrefix"];
            item.entries_mut()
                .retain(|(key, _)| !prefixes.contains(&key.as_str()));
            if key == "INIntents" && model::is_custom(item) {
                add_hash(item);
            }
        }
    }
    let name = source.file_name().unwrap_or_default();
    fs::create_dir_all(folder)?;
    fs::write(folder.join(name), to_xml(&Plist::Dict(definition)))
}

/// Xcode's tool gives each intent another number at each run, so it only has to differ between
/// intents. Here it is made from the intent, and two builds of an app are the same.
fn add_hash(intent: &mut PlistDict) {
    let digest = crate::sign::sha256(to_xml(&Plist::Dict(intent.clone())).as_bytes());
    let hash = digest[..8]
        .iter()
        .fold(0, |hash, byte| hash << 8 | u64::from(*byte));
    let hash = Plist::Scalar(Scalar::Integer, hash.to_string());
    let entries = intent.entries_mut();
    let place = entries.partition_point(|(key, _)| key.as_str() < "INIntentHash");
    entries.insert(place, ("INIntentHash".to_string(), hash));
}

/// The files with the Swift code of the classes, by name.
pub fn generate(source: &Path, options: Options<'_>) -> Result<Vec<(String, String)>> {
    let definition = read(source)?;
    let name = source.file_name().unwrap_or_default().to_string_lossy();
    model::Definition::new(&definition, options.class_prefix)
        .and_then(|definition| code::generate(&definition, options, &name))
        .map_err(|error| invalid(source, error))
}

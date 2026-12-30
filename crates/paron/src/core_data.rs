//! Core Data models: what Xcode's `momc` makes of a `.xcdatamodeld`, and `mapc` of a `.xcmappingmodel`.
//!
//! The app gets a `.momd`, which has each version of the model as a keyed archive, and a list
//! of the hashes by which Core Data finds the version of a store. The build also gets the code
//! of the classes that Xcode writes for the model.

mod archive;
mod code;
mod embedded;
mod hash;
mod mapping;
mod model;

use std::fs;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

use unicode_normalization::UnicodeNormalization;

use crate::formats::bplist;
use crate::formats::plist::{Plist, PlistDict, Scalar, parse_any};
use crate::sign::base64;
use model::{Model, as_in_finder};

/// Which warnings a build asks for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Quiet {
    pub all: bool,
    pub inverse_relationships: bool,
    pub delete_rules: bool,
}

/// One version of a model, which is a `.xcdatamodel`.
struct Version {
    name: String,
    folder: PathBuf,
    model: Model,
}

/// The versions of a model, and the file name of the current one when the model says it.
struct Versions {
    all: Vec<Version>,
    current: Option<String>,
}

fn invalid(path: &Path, message: impl std::fmt::Display) -> Error {
    let message = format!("{}: {message}", path.display());
    Error::new(ErrorKind::InvalidData, message)
}

fn is_model_with_versions(source: &Path) -> bool {
    source.extension().is_some_and(|it| it == "xcdatamodeld")
}

impl Version {
    fn read(folder: &Path, module: &str) -> Result<Self> {
        let file = folder.join("contents");
        let text = fs::read_to_string(&file).map_err(|error| invalid(&file, error))?;
        let model = Model::read(&text, module).map_err(|error| invalid(folder, error))?;
        Ok(Self {
            name: name_of(folder),
            folder: folder.to_path_buf(),
            model,
        })
    }

    fn archive(&self) -> Result<Vec<u8>> {
        archive::write(&self.model).map_err(|error| invalid(&self.folder, error))
    }

    /// Each with the place of it, as `momc` writes them.
    fn warnings(&self, quiet: Quiet) -> impl Iterator<Item = String> {
        let warnings = self.model.warnings.iter();
        let warnings = warnings.filter(move |it| !it.is_quiet(quiet));
        warnings.map(|it| {
            let (folder, place, message) = (self.folder.display(), &it.place, &it.message);
            format!("{folder}:{place}: warning: {message}")
        })
    }
}

fn name_of(path: &Path) -> String {
    let name = path.file_stem().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

impl Versions {
    fn read(source: &Path, module: &str) -> Result<Self> {
        if !is_model_with_versions(source) {
            return Ok(Self {
                all: vec![Version::read(source, module)?],
                current: None,
            });
        }
        let entries = fs::read_dir(source).map_err(|error| invalid(source, error))?;
        let mut folders = Vec::new();
        for entry in entries {
            let path = entry?.path();
            if path.extension().is_some_and(|it| it == "xcdatamodel") {
                folders.push(path);
            }
        }
        folders.sort_by_cached_key(|it| {
            as_in_finder(&it.file_name().unwrap_or_default().to_string_lossy())
        });
        if folders.is_empty() {
            return Err(invalid(source, "the model has no version"));
        }
        let all = folders.iter().map(|folder| Version::read(folder, module));
        let all = all.collect::<Result<Vec<_>>>()?;
        let current = current_version(source)?;
        Ok(Self { all, current })
    }

    fn warnings(&self, source: &Path, quiet: Quiet) -> Vec<String> {
        let warnings = self.all.iter().flat_map(|it| it.warnings(quiet));
        let mut warnings: Vec<String> = warnings.collect();
        let message = match &self.current {
            None if self.all.len() > 1 => "Missing current version declaration".to_string(),
            Some(name) if self.named_current().is_none() => {
                format!("there is no version {name}, which should be the current one")
            }
            _ => return warnings,
        };
        if !quiet.all {
            warnings.push(format!("{}:: warning: {message}", source.display()));
        }
        warnings
    }

    /// The names of files can have their accents as letters of their own. Capital letters are the
    /// same as small ones for Xcode, because they are for a Mac.
    fn named_current(&self) -> Option<&Version> {
        let current: String = self.current.as_ref()?.nfc().collect();
        let find = |is_it: &dyn Fn(&str) -> bool| {
            self.all.iter().find(|version| {
                let file = version.folder.file_name().unwrap_or_default();
                is_it(&file.to_string_lossy().nfc().collect::<String>())
            })
        };
        let in_small = current.to_lowercase();
        find(&|it| it == current).or_else(|| find(&|it| it.to_lowercase() == in_small))
    }

    /// Without a name, it is the last one in the order of the Finder, as for Xcode.
    fn current(&self) -> &Version {
        let last = &self.all[self.all.len() - 1];
        self.named_current().unwrap_or(last)
    }
}

/// The version that `.xccurrentversion` names. Xcode writes the file with the second version.
fn current_version(source: &Path) -> Result<Option<String>> {
    let file = source.join(".xccurrentversion");
    if !file.is_file() {
        return Ok(None);
    }
    let list = parse_any(&fs::read(&file)?).map_err(|error| invalid(&file, error))?;
    let Plist::Dict(list) = list else {
        return Err(invalid(&file, "it is not a dictionary"));
    };
    let name = list.get("_XCCurrentVersionName").map(|it| {
        it.as_str_value()
            .map(str::to_string)
            .ok_or_else(|| invalid(&file, "the name of the version is not a text"))
    });
    name.transpose()
}

/// Compile `source` into `output`: a `.momd`, or a `.mom` for a single `.xcdatamodel`. A folder
/// gets a file with the name of the model. Returns the warnings.
pub fn compile(source: &Path, output: &Path, module: &str, quiet: Quiet) -> Result<Vec<String>> {
    let versions = Versions::read(source, module)?;
    let warnings = versions.warnings(source, quiet);
    let has_versions = is_model_with_versions(source);
    let extension = if has_versions { "momd" } else { "mom" };
    let output = if output.extension().is_some_and(|it| it == extension) {
        output.to_path_buf()
    } else {
        output.join(format!("{}.{extension}", name_of(source)))
    };
    if !has_versions {
        fs::create_dir_all(output.parent().unwrap_or(Path::new("")))?;
        fs::write(output, versions.all[0].archive()?)?;
        return Ok(warnings);
    }
    // A version that is not there any more must not stay.
    if output.is_dir() {
        fs::remove_dir_all(&output)?;
    }
    fs::create_dir_all(&output)?;
    for version in &versions.all {
        // Core Data finds only this form of accents, which is the one of file names on a Mac.
        let name: String = version.name.nfd().collect();
        let file = output.join(format!("{name}.mom"));
        fs::write(file, version.archive()?)?;
    }
    let info = bplist::write(&version_info(&versions)).map_err(|error| invalid(source, error))?;
    fs::write(output.join("VersionInfo.plist"), info)?;
    Ok(warnings)
}

/// Compile a mapping model, a `.xcmappingmodel`, into the `.cdm` at `output`.
pub fn compile_mapping(source: &Path, output: &Path) -> Result<()> {
    let mapping = mapping_at(source)?;
    fs::create_dir_all(output.parent().unwrap_or(Path::new("")))?;
    fs::write(output, mapping)
}

/// The reason why a build stops at a mapping model.
pub fn check_mapping(source: &Path) -> Result<()> {
    mapping_at(source).map(drop)
}

fn mapping_at(source: &Path) -> Result<Vec<u8>> {
    let file = source.join("xcmapping.xml");
    let text = fs::read_to_string(&file).map_err(|error| invalid(&file, error))?;
    mapping::compile(&text).map_err(|error| invalid(source, error))
}

/// The warnings of a build, or the reason why it stops.
pub fn check(source: &Path, module: &str, quiet: Quiet) -> Result<Vec<String>> {
    Ok(Versions::read(source, module)?.warnings(source, quiet))
}

/// The list by which Core Data finds the version that a store was written with.
fn version_info(versions: &Versions) -> Plist {
    let mut checksums = Vec::new();
    let mut hashes = Vec::new();
    for version in &versions.all {
        let model = &version.model;
        let entities = model.entities.iter().enumerate().map(|(index, entity)| {
            let hash = hash::entity(model, index);
            let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
            let hash = Plist::Scalar(Scalar::Data, format!("<{hash}>"));
            (entity.name.clone(), hash)
        });
        let entities = PlistDict::from_entries(entities.collect());
        hashes.push((version.name.clone(), Plist::Dict(entities)));
        let checksum = Plist::String(base64(&hash::checksum(model)));
        checksums.push((version.name.clone(), checksum));
    }
    let mut info = PlistDict::from_entries(Vec::new());
    if let Some(current) = &versions.current {
        let current = Plist::String(name_of(Path::new(current)));
        info.insert("NSManagedObjectModel_CurrentVersionName", current);
    }
    for (key, entries) in [
        ("NSManagedObjectModel_VersionChecksums", checksums),
        ("NSManagedObjectModel_VersionHashes", hashes),
    ] {
        info.insert(key, Plist::Dict(PlistDict::from_entries(entries)));
    }
    Plist::Dict(info)
}

/// The code that Xcode writes for the current version of a model, by the names of the files.
///
/// There is none when each entity has its class in the project. `has_identifiable` says whether
/// the systems of the app have the protocol `Identifiable`.
pub fn generate(
    source: &Path,
    module: &str,
    has_identifiable: bool,
) -> Result<Vec<(String, String)>> {
    let versions = Versions::read(source, module)?;
    let model = &versions.current().model;
    Ok(code::generate(model, &name_of(source), has_identifiable))
}

#[cfg(test)]
mod tests;

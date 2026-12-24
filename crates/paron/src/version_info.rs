//! The version of a product as constants in its code, which `VERSIONING_SYSTEM` asks for.

use std::io;
use std::path::{Path, PathBuf};

use crate::pbxproj::SourceFile;
use crate::settings::ResolvedSettings;

/// Write the source file with the constants, when the target wants one.
pub fn source(settings: &ResolvedSettings) -> io::Result<Option<SourceFile>> {
    let Some(text) = text(settings) else {
        return Ok(None);
    };
    let path = path(settings);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // A file with a new date compiles again.
    if std::fs::read_to_string(&path).ok().as_ref() != Some(&text) {
        std::fs::write(&path, text)?;
    }
    Ok(Some(SourceFile {
        path,
        file_type: "sourcecode.c.c".to_string(),
        flags: String::new(),
    }))
}

/// Whether `file` is the one that [`source`] writes.
pub fn is_source(file: &Path, settings: &ResolvedSettings) -> bool {
    text(settings).is_some() && file == path(settings)
}

fn path(settings: &ResolvedSettings) -> PathBuf {
    let name = settings
        .non_empty("VERSION_INFO_FILE")
        .map_or_else(|| settings.expand("$(PRODUCT_NAME)_vers.c"), String::from);
    Path::new(settings.text("DERIVED_FILE_DIR")).join(name)
}

/// The same text as Xcode writes.
fn text(settings: &ResolvedSettings) -> Option<String> {
    let hidden = match settings.text("VERSIONING_SYSTEM") {
        "apple-generic" => "",
        "apple-generic-hidden" => "__attribute__ ((__visibility__(\"hidden\"))) ",
        _ => return None,
    };
    let name = settings.expand(
        "$(VERSION_INFO_PREFIX)$(PRODUCT_NAME:c99extidentifier)Version%$(VERSION_INFO_SUFFIX)",
    );
    let (string, number) = (name.replace('%', "String"), name.replace('%', "Number"));
    let export = settings.text("VERSION_INFO_EXPORT_DECL");
    let version = settings
        .non_empty("VERSION_INFO_STRING")
        .map_or_else(
            || {
                settings.expand(
                    "\"@(#)PROGRAM:$(PRODUCT_NAME)  PROJECT:$(PROJECT_NAME)-$(CURRENT_PROJECT_VERSION)\"",
                )
            },
            String::from,
        );
    let value = number_of(settings.text("CURRENT_PROJECT_VERSION"));
    let mut text = String::new();
    if export != "static" {
        text = format!(
            "{hidden}{export} extern const unsigned char {string}[];\n\
             {hidden}{export} extern const double {number};\n\n"
        );
    }
    text += &format!(
        "{hidden}{export} const unsigned char {string}[] __attribute__ ((used)) = {version} \"\\n\";\n\
         {hidden}{export} const double {number} __attribute__ ((used)) = (double){value};\n"
    );
    Some(text)
}

/// The first two numbers of a version, as a number of C. The second is a whole number to
/// Xcode, so that of `1.05` is `1.5`.
fn number_of(version: &str) -> String {
    let mut parts = version.split('.').filter(|part| !part.is_empty());
    let major = parts.next().unwrap_or("0");
    let minor = parts.next().and_then(|part| part.parse::<u64>().ok());
    format!(
        "{major}.{}",
        minor.map_or_else(String::new, |it| it.to_string())
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(extra: &[(&str, &str)]) -> ResolvedSettings {
        let common = [("PRODUCT_NAME", "My-App"), ("PROJECT_NAME", "Project")];
        let all = common.iter().chain(extra);
        ResolvedSettings {
            settings: all.map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            ..ResolvedSettings::default()
        }
    }

    #[test]
    fn a_target_without_a_versioning_system_has_no_constants() {
        assert_eq!(text(&settings(&[("CURRENT_PROJECT_VERSION", "3")])), None);
    }

    #[test]
    fn the_file_is_only_written_when_it_changes() {
        let folder = std::env::temp_dir().join("paron_version_info");
        let generic = ("VERSIONING_SYSTEM", "apple-generic");
        let write = |version| {
            let folder = ("DERIVED_FILE_DIR", folder.to_str().expect("a text"));
            let settings = settings(&[generic, folder, ("CURRENT_PROJECT_VERSION", version)]);
            source(&settings).expect("writes").expect("a file").path
        };
        let path = write("1");
        let old = std::time::SystemTime::UNIX_EPOCH;
        let file = std::fs::File::options().write(true).open(&path);
        file.and_then(|file| file.set_modified(old))
            .expect("sets the date");
        let date = |path| {
            std::fs::metadata(path)
                .and_then(|it| it.modified())
                .expect("a date")
        };
        assert_eq!(date(write("1")), old);
        assert_ne!(date(write("2")), old);
    }

    /// The texts are from Xcode 27.2.
    #[test]
    fn the_constants_are_written_as_xcode_writes_them() {
        let generic = ("VERSIONING_SYSTEM", "apple-generic");
        assert_eq!(
            text(&settings(&[generic, ("CURRENT_PROJECT_VERSION", "3")])).unwrap(),
            " extern const unsigned char My_AppVersionString[];\n \
             extern const double My_AppVersionNumber;\n\n \
             const unsigned char My_AppVersionString[] __attribute__ ((used)) = \
             \"@(#)PROGRAM:My-App  PROJECT:Project-3\" \"\\n\";\n \
             const double My_AppVersionNumber __attribute__ ((used)) = (double)3.;\n"
        );
        let own = settings(&[
            generic,
            ("VERSION_INFO_PREFIX", "p_"),
            ("VERSION_INFO_SUFFIX", "_s"),
            ("VERSION_INFO_EXPORT_DECL", "static"),
        ]);
        assert_eq!(
            text(&own).unwrap(),
            "static const unsigned char p_My_AppVersionString_s[] __attribute__ ((used)) = \
             \"@(#)PROGRAM:My-App  PROJECT:Project-\" \"\\n\";\n\
             static const double p_My_AppVersionNumber_s __attribute__ ((used)) = (double)0.;\n"
        );
        let exported = settings(&[generic, ("VERSION_INFO_EXPORT_DECL", "EXPORT")]);
        let exported = text(&exported).unwrap();
        assert!(exported.starts_with(
            "EXPORT extern const unsigned char My_AppVersionString[];\n\
             EXPORT extern const double My_AppVersionNumber;\n\n\
             EXPORT const unsigned char"
        ));
        let hidden = settings(&[("VERSIONING_SYSTEM", "apple-generic-hidden")]);
        let hidden = text(&hidden).unwrap();
        for line in hidden.lines().filter(|line| !line.is_empty()) {
            let start = "__attribute__ ((__visibility__(\"hidden\")))  ";
            assert!(line.starts_with(start), "{line}");
        }
    }

    #[test]
    fn the_number_of_a_version_has_its_first_two_parts() {
        for (version, number) in [
            ("", "0."),
            ("3", "3."),
            ("1.10", "1.10"),
            ("12.345.6", "12.345"),
            ("1.2b3", "1."),
            // No number of C: the build stops in Xcode too.
            ("v2", "v2."),
            ("1.05", "1.5"),
            ("01.007.3", "01.7"),
            ("1.99999999999999999999", "1."),
            (".5", "5."),
        ] {
            assert_eq!(number_of(version), number, "{version}");
        }
    }
}

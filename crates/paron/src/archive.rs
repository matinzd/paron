//! `.xcarchive` and `.ipa`: the shapes a build is handed over in.
//!
//! An archive is a directory — the built app under `Products/Applications`,
//! symbols under `dSYMs`, and an `Info.plist` recording what was built and
//! signed. An `.ipa` is that app, zipped under `Payload/`. Neither needs a
//! compiler: they are what a build produces, packaged.
//!
//! The zip is written store-only. Compressing would save a little space and
//! cost a dependency; every unarchiver reads stored entries.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::formats::plist::{Plist, PlistDict, Scalar};
use crate::package::{copy_tree, named};

/// What an archive's `Info.plist` says about the app inside it.
#[derive(Debug, Clone, Default)]
pub struct ArchiveProperties {
    pub identifier: Option<String>,
    pub short_version: Option<String>,
    pub version: Option<String>,
    pub signing_identity: Option<String>,
    pub team: Option<String>,
    pub name: Option<String>,
    pub scheme: Option<String>,
    /// The processors that the app is for.
    pub architectures: Vec<&'static str>,
    /// Every `.dSYM` that the build made.
    pub debug_symbols: Vec<PathBuf>,
}

/// Copy a built app into an `.xcarchive`, with the plist that describes it.
///
/// The app keeps its own bundle identifier and signature: an archive is a
/// record of a build, not a new one. An error has the path that it is about.
pub fn write_archive(
    app: &Path,
    archive_path: &Path,
    properties: &ArchiveProperties,
) -> io::Result<PathBuf> {
    let app_name = app
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the app has no name"))?;
    // Replacing an earlier archive is what a rebuild asks for. Anything else at
    // that path, such as a mistyped `-archivePath`, is not ours to delete.
    if archive_path.exists() {
        let is_archive = archive_path.join("Products").is_dir();
        let is_empty = archive_path.is_dir()
            && fs::read_dir(archive_path)
                .map_err(|it| named(archive_path, &it))?
                .next()
                .is_none();
        if !is_archive && !is_empty {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{} exists and is not an archive", archive_path.display()),
            ));
        }
        fs::remove_dir_all(archive_path).map_err(|it| named(archive_path, &it))?;
    }
    let products = archive_path.join("Products/Applications");
    fs::create_dir_all(&products).map_err(|it| named(&products, &it))?;

    // dSYMs is part of the shape even when the build produced none: tooling
    // looks for it rather than for its absence.
    let symbols = archive_path.join("dSYMs");
    fs::create_dir_all(&symbols).map_err(|it| named(&symbols, &it))?;
    for folder in &properties.debug_symbols {
        let name = folder.file_name().unwrap_or_default();
        copy_tree(folder, &symbols.join(name))?;
    }
    // The signature is of every file, so nothing is left out.
    copy_tree(app, &products.join(app_name))?;

    let info = archive_path.join("Info.plist");
    fs::write(&info, archive_info(app_name, properties)).map_err(|it| named(&info, &it))?;
    Ok(archive_path.to_path_buf())
}

/// The archive's own `Info.plist`, with the keys that Xcode writes.
fn archive_info(app_name: &std::ffi::OsStr, properties: &ArchiveProperties) -> String {
    let text = |key: &str, value: &Option<String>| {
        let value = value.clone().unwrap_or_default();
        (key.to_string(), Plist::String(value))
    };
    let app_path = format!("Applications/{}", app_name.to_string_lossy());
    let architectures = properties.architectures.iter();
    let architectures = architectures.map(|it| Plist::String((*it).to_string()));
    let application = vec![
        text("ApplicationPath", &Some(app_path)),
        (
            "Architectures".to_string(),
            Plist::Array(architectures.collect()),
        ),
        text("CFBundleIdentifier", &properties.identifier),
        text("CFBundleShortVersionString", &properties.short_version),
        text("CFBundleVersion", &properties.version),
        text("SigningIdentity", &properties.signing_identity),
        text("Team", &properties.team),
    ];
    let name = properties.name.as_deref().unwrap_or("Application");
    let mut entries = vec![
        (
            "ApplicationProperties".to_string(),
            Plist::Dict(PlistDict::from_entries(application)),
        ),
        (
            "ArchiveVersion".to_string(),
            Plist::Scalar(Scalar::Integer, "2".to_string()),
        ),
        (
            "CreationDate".to_string(),
            Plist::Scalar(Scalar::Date, crate::cms::now()),
        ),
        text("Name", &Some(name.to_string())),
    ];
    if properties.scheme.is_some() {
        entries.push(text("SchemeName", &properties.scheme));
    }
    crate::formats::xmlplist::to_xml(&Plist::Dict(PlistDict::from_entries(entries)))
}

/// Zip the app inside an archive as `Payload/<name>.app`, the layout an `.ipa`
/// has.
pub fn write_ipa(app: &Path, ipa_path: &Path) -> io::Result<()> {
    let app_name = app
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the app has no name"))?;
    let mut entries = Vec::new();
    collect(app, &format!("Payload/{app_name}"), &mut entries)?;
    if entries.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the app is empty",
        ));
    }
    write_zip(ipa_path, &entries)
}

/// Every file under `root`, named relative to it, in a stable order.
fn collect(root: &Path, prefix: &str, out: &mut Vec<ZipEntry>) -> io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(root)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let name = format!("{prefix}/{}", entry.file_name().to_string_lossy());
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_dir() {
            collect(&path, &name, out)?;
        } else if meta.is_symlink() {
            out.push(ZipEntry {
                name,
                data: fs::read_link(&path)?
                    .to_string_lossy()
                    .into_owned()
                    .into_bytes(),
                mode: SYMLINK,
            });
        } else {
            out.push(ZipEntry {
                name,
                data: fs::read(&path)?,
                mode: if is_executable(&meta) {
                    EXECUTABLE_FILE
                } else {
                    REGULAR_FILE
                },
            });
        }
    }
    Ok(())
}

#[cfg(unix)]
pub(crate) fn is_executable(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
pub(crate) fn is_executable(_meta: &fs::Metadata) -> bool {
    false
}

// ---- Zip, store only ----

/// One file of a zip archive.
#[derive(Debug, Clone)]
pub struct ZipEntry {
    /// The path inside the archive, with `/` between its parts.
    pub name: String,
    /// The file's contents, or what a symbolic link points at.
    pub data: Vec<u8>,
    /// The Unix file type and permissions.
    pub mode: u32,
}

/// The modes an entry gets. The permissions on disk are reduced to these, so
/// that an archive does not depend on the umask of who built it.
const REGULAR_FILE: u32 = 0o100_644;
const EXECUTABLE_FILE: u32 = 0o100_755;
const SYMLINK: u32 = 0o120_777;

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_CENTRAL: u32 = 0x0605_4b50;
/// "Version made by": 3 = Unix, so the file mode in the external attributes is
/// honoured and executables stay executable.
const MADE_BY_UNIX: u16 = 3 << 8;
const VERSION_NEEDED: u16 = 20;
/// General purpose flag 11: the name is UTF-8.
const UTF8_NAME: u16 = 1 << 11;

/// A length or a count as the header stores it. A larger one needs the zip64
/// extension, which is not written.
fn field<T: TryFrom<usize>>(value: usize) -> io::Result<T> {
    T::try_from(value).ok().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("too large for a zip without zip64: {value}"),
        )
    })
}

/// Write a zip archive holding `entries` uncompressed.
pub fn write_zip(path: &Path, entries: &[ZipEntry]) -> io::Result<()> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for ZipEntry { name, data, mode } in entries {
        let size: u32 = field(data.len())?;
        let name_length: u16 = field(name.len())?;
        let crc = crc32(data);
        let offset: u32 = field(out.len())?;
        // Local header.
        push_u32(&mut out, LOCAL_HEADER);
        push_u16(&mut out, VERSION_NEEDED);
        push_u16(&mut out, UTF8_NAME);
        push_u16(&mut out, 0); // method: stored
        push_u16(&mut out, 0); // time
        push_u16(&mut out, 0x21); // date: 1980-01-01, so archives are reproducible
        push_u32(&mut out, crc);
        push_u32(&mut out, size);
        push_u32(&mut out, size);
        push_u16(&mut out, name_length);
        push_u16(&mut out, 0); // extra length
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        // Central directory entry.
        push_u32(&mut central, CENTRAL_HEADER);
        push_u16(&mut central, MADE_BY_UNIX);
        push_u16(&mut central, VERSION_NEEDED);
        push_u16(&mut central, UTF8_NAME);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0x21);
        push_u32(&mut central, crc);
        push_u32(&mut central, size);
        push_u32(&mut central, size);
        push_u16(&mut central, name_length);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u32(&mut central, mode << 16);
        push_u32(&mut central, offset);
        central.extend_from_slice(name.as_bytes());
    }

    let central_offset: u32 = field(out.len())?;
    let central_size: u32 = field(central.len())?;
    let count: u16 = field(entries.len())?;
    out.extend_from_slice(&central);
    push_u32(&mut out, END_OF_CENTRAL);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_u16(&mut out, count);
    push_u16(&mut out, count);
    push_u32(&mut out, central_size);
    push_u32(&mut out, central_offset);
    push_u16(&mut out, 0);

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::File::create(path)?.write_all(&out)
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// CRC-32, as a zip needs to describe its entries.
pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (index, entry) in table.iter_mut().enumerate() {
        let mut value = index as u32;
        for _ in 0..8 {
            value = if value & 1 != 0 {
                0xedb8_8320 ^ (value >> 1)
            } else {
                value >> 1
            };
        }
        *entry = value;
    }
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc = table[((crc ^ *byte as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    crc ^ 0xffff_ffff
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paron_archive_{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_app(dir: &Path) -> PathBuf {
        let app = dir.join("Sample.app");
        fs::create_dir_all(app.join("_CodeSignature")).unwrap();
        fs::write(app.join("Sample"), b"\xcf\xfa\xed\xfe an arm64 executable").unwrap();
        fs::write(app.join("Info.plist"), b"<plist><dict/></plist>").unwrap();
        fs::write(app.join("_CodeSignature/CodeResources"), b"<plist/>").unwrap();
        app
    }

    #[test]
    fn crc32_matches_the_reference_value() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn an_archive_holds_the_app_and_says_what_it_is() {
        let dir = temp_dir("layout");
        let app = fake_app(&dir);
        // The signature has it, so the copy needs it too.
        fs::write(app.join("CVS"), "x").unwrap();
        let archive = dir.join("Sample.xcarchive");
        let symbols = dir.join("Part.framework.dSYM");
        fs::create_dir_all(symbols.join("Contents")).unwrap();
        write_archive(
            &app,
            &archive,
            &ArchiveProperties {
                identifier: Some("com.example.sample".to_string()),
                short_version: Some("1.0".to_string()),
                version: Some("42".to_string()),
                signing_identity: Some("Apple Development: someone".to_string()),
                team: Some("TEAM123456".to_string()),
                name: Some("Sample".to_string()),
                scheme: Some("Sample scheme".to_string()),
                architectures: vec!["arm64", "x86_64"],
                debug_symbols: vec![symbols],
            },
        )
        .expect("writes an archive");

        let archived = archive.join("Products/Applications/Sample.app");
        assert!(
            archived.join("Sample").is_file(),
            "the executable is missing"
        );
        assert!(archived.join("_CodeSignature/CodeResources").is_file());
        assert!(archived.join("CVS").is_file());
        assert!(archive.join("dSYMs/Part.framework.dSYM/Contents").is_dir());

        let info = fs::read_to_string(archive.join("Info.plist")).unwrap();
        for expected in [
            "com.example.sample",
            "Applications/Sample.app",
            "1.0",
            "42",
            "Apple Development: someone",
            "TEAM123456",
            "Sample scheme",
            "<string>arm64</string>",
            "<string>x86_64</string>",
            "<date>20",
        ] {
            assert!(
                info.contains(expected),
                "archive plist lacks {expected}: {info}"
            );
        }
    }

    #[test]
    fn an_ipa_is_a_zip_with_the_app_under_payload() {
        let dir = temp_dir("ipa");
        let app = fake_app(&dir);
        let ipa = dir.join("Sample.ipa");
        write_ipa(&app, &ipa).expect("writes an ipa");

        let data = fs::read(&ipa).unwrap();
        // The end of central directory points at the entries.
        let end = data.len() - 22;
        assert_eq!(&data[end..end + 4], &END_OF_CENTRAL.to_le_bytes());
        let count = u16::from_le_bytes([data[end + 10], data[end + 11]]);
        assert_eq!(count, 3, "the app has three files");

        let text = String::from_utf8_lossy(&data);
        for expected in [
            "Payload/Sample.app/Sample",
            "Payload/Sample.app/Info.plist",
            "Payload/Sample.app/_CodeSignature/CodeResources",
        ] {
            assert!(text.contains(expected), "ipa lacks {expected}");
        }
    }

    /// The name, flags and mode of each entry in a zip's central directory.
    fn central_directory(data: &[u8]) -> Vec<(String, u16, u32)> {
        let u16_at = |at: usize| u16::from_le_bytes(data[at..at + 2].try_into().unwrap());
        let u32_at = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
        let end = data.len() - 22;
        let mut at = u32_at(end + 16) as usize;
        (0..u16_at(end + 10))
            .map(|_| {
                assert_eq!(u32_at(at), CENTRAL_HEADER);
                let length = usize::from(u16_at(at + 28));
                let name = String::from_utf8(data[at + 46..at + 46 + length].to_vec()).unwrap();
                let entry = (name, u16_at(at + 8), u32_at(at + 38) >> 16);
                at += 46 + length;
                entry
            })
            .collect()
    }

    #[cfg(unix)]
    #[test]
    fn an_ipa_keeps_execute_bits_links_and_names() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = temp_dir("modes");
        let app = fake_app(&dir);
        fs::set_permissions(app.join("Sample"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(app.join("één.txt"), b"1").unwrap();
        // A link to a directory cannot be read as a file.
        symlink("_CodeSignature", app.join("Link")).unwrap();

        let ipa = dir.join("Sample.ipa");
        write_ipa(&app, &ipa).expect("writes an ipa");
        let entries = central_directory(&fs::read(&ipa).unwrap());
        let mode = |name: &str| {
            let name = format!("Payload/Sample.app/{name}");
            let entry = entries.iter().find(|entry| entry.0 == name);
            entry.unwrap_or_else(|| panic!("no {name}")).2
        };
        assert_eq!(mode("Sample"), 0o100_755);
        assert_eq!(mode("Info.plist"), 0o100_644);
        assert_eq!(mode("één.txt"), 0o100_644);
        assert_eq!(mode("Link"), 0o120_777);
        assert!(
            entries.iter().all(|entry| entry.1 == UTF8_NAME),
            "a name is not marked as UTF-8"
        );
    }

    #[test]
    fn a_zip_with_more_entries_than_it_can_count_is_refused() {
        let entry = ZipEntry {
            name: "a".to_string(),
            data: Vec::new(),
            mode: REGULAR_FILE,
        };
        let path = temp_dir("count").join("many.zip");
        let error = write_zip(&path, &vec![entry; 65_536]).unwrap_err();
        assert!(error.to_string().contains("65536"), "got {error}");
        assert!(!path.exists());
    }

    #[test]
    fn an_archive_replaces_an_archive_and_nothing_else() {
        let dir = temp_dir("replace");
        let app = fake_app(&dir);
        let properties = ArchiveProperties::default();
        let archive = dir.join("Sample.xcarchive");
        write_archive(&app, &archive, &properties).expect("the first");
        write_archive(&app, &archive, &properties).expect("the second");

        // `-archivePath .` would otherwise delete the project, and the app.
        let error = write_archive(&app, &dir, &properties).unwrap_err();
        assert!(app.join("Sample").is_file(), "the app was deleted");
        let expected = format!("{} exists and is not an archive", dir.display());
        assert_eq!(error.to_string(), expected);

        let below = app.join("Sample/Sample.xcarchive");
        let error = write_archive(&app, &below, &properties).unwrap_err();
        let expected = below.join("Products/Applications").display().to_string();
        assert!(error.to_string().starts_with(&expected), "{error}");
    }

    #[test]
    fn a_zip_entry_describes_its_data() {
        let dir = temp_dir("entry");
        let path = dir.join("one.zip");
        write_zip(
            &path,
            &[ZipEntry {
                name: "hello.txt".to_string(),
                data: b"hello".to_vec(),
                mode: REGULAR_FILE,
            }],
        )
        .unwrap();
        let data = fs::read(&path).unwrap();

        // Local header: signature, then the CRC, sizes and name length.
        assert_eq!(&data[..4], &LOCAL_HEADER.to_le_bytes());
        let crc = u32::from_le_bytes(data[14..18].try_into().unwrap());
        assert_eq!(crc, crc32(b"hello"));
        let size = u32::from_le_bytes(data[18..22].try_into().unwrap());
        assert_eq!(size, 5);
        let name_length = u16::from_le_bytes(data[26..28].try_into().unwrap());
        assert_eq!(&data[30..30 + name_length as usize], b"hello.txt");
        assert_eq!(
            &data[30 + name_length as usize..30 + name_length as usize + 5],
            b"hello"
        );
    }
}

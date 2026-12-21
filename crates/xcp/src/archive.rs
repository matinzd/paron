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

use crate::plist::{Plist, PlistDict};

/// What an archive's `Info.plist` says about the app inside it.
#[derive(Debug, Clone, Default)]
pub struct ArchiveProperties {
    pub identifier: Option<String>,
    pub short_version: Option<String>,
    pub version: Option<String>,
    pub signing_identity: Option<String>,
    pub name: Option<String>,
}

/// Copy a built app into an `.xcarchive`, with the plist that describes it.
///
/// The app keeps its own bundle identifier and signature: an archive is a
/// record of a build, not a new one.
pub fn write_archive(
    app: &Path,
    archive_path: &Path,
    properties: &ArchiveProperties,
) -> io::Result<PathBuf> {
    let app_name = app
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the app has no name"))?;
    if archive_path.exists() {
        fs::remove_dir_all(archive_path)?;
    }
    let products = archive_path.join("Products/Applications");
    fs::create_dir_all(&products)?;

    // dSYMs is part of the shape even when the build produced none: tooling
    // looks for it rather than for its absence.
    fs::create_dir_all(archive_path.join("dSYMs"))?;
    copy_tree(app, &products.join(app_name))?;

    let info = archive_info(app_name, properties);
    fs::write(archive_path.join("Info.plist"), info)?;
    Ok(archive_path.to_path_buf())
}

/// The archive's own `Info.plist`.
fn archive_info(app_name: &std::ffi::OsStr, properties: &ArchiveProperties) -> String {
    let empty = || "".to_string();
    let app_path = format!("Applications/{}", app_name.to_string_lossy());
    let mut application = vec![
        (
            "ApplicationPath".to_string(),
            Plist::String(app_path.clone()),
        ),
        (
            "CFBundleIdentifier".to_string(),
            Plist::String(properties.identifier.clone().unwrap_or_else(empty)),
        ),
        (
            "CFBundleShortVersionString".to_string(),
            Plist::String(properties.short_version.clone().unwrap_or_else(empty)),
        ),
        (
            "CFBundleVersion".to_string(),
            Plist::String(properties.version.clone().unwrap_or_else(empty)),
        ),
    ];
    if let Some(identity) = &properties.signing_identity {
        application.push((
            "SigningIdentity".to_string(),
            Plist::String(identity.clone()),
        ));
    }

    let dict = PlistDict::from_entries(vec![
        ("ArchiveVersion".to_string(), Plist::String("2".to_string())),
        (
            "Name".to_string(),
            Plist::String(
                properties
                    .name
                    .clone()
                    .unwrap_or_else(|| "Application".to_string()),
            ),
        ),
        (
            "ApplicationProperties".to_string(),
            Plist::Dict(PlistDict::from_entries(application)),
        ),
    ]);
    crate::package::to_xml(&Plist::Dict(dict))
}

/// Zip the app inside an archive as `Payload/<name>.app`, the layout an `.ipa`
/// has.
pub fn write_ipa(app: &Path, ipa_path: &Path) -> io::Result<()> {
    let app_name = app
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the app has no name"))?;
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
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
fn collect(root: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) -> io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(root)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let name = format!("{prefix}/{}", entry.file_name().to_string_lossy());
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_dir() {
            collect(&path, &name, out)?;
        } else {
            out.push((name, fs::read(&path)?));
        }
    }
    Ok(())
}

// ---- Zip, store only ----

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_CENTRAL: u32 = 0x0605_4b50;
/// "Version made by": 3 = Unix, so the file mode in the external attributes is
/// honoured and executables stay executable.
const MADE_BY_UNIX: u16 = 3 << 8;
const VERSION_NEEDED: u16 = 20;

/// Write a zip archive holding `entries` uncompressed.
pub fn write_zip(path: &Path, entries: &[(String, Vec<u8>)]) -> io::Result<()> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for (name, data) in entries {
        let crc = crc32(data);
        let offset = out.len() as u32;
        // Local header.
        push_u32(&mut out, LOCAL_HEADER);
        push_u16(&mut out, VERSION_NEEDED);
        push_u16(&mut out, 0); // flags
        push_u16(&mut out, 0); // method: stored
        push_u16(&mut out, 0); // time
        push_u16(&mut out, 0x21); // date: 1980-01-01, so archives are reproducible
        push_u32(&mut out, crc);
        push_u32(&mut out, data.len() as u32);
        push_u32(&mut out, data.len() as u32);
        push_u16(&mut out, name.len() as u16);
        push_u16(&mut out, 0); // extra length
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        // Central directory entry.
        push_u32(&mut central, CENTRAL_HEADER);
        push_u16(&mut central, MADE_BY_UNIX);
        push_u16(&mut central, VERSION_NEEDED);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0x21);
        push_u32(&mut central, crc);
        push_u32(&mut central, data.len() as u32);
        push_u32(&mut central, data.len() as u32);
        push_u16(&mut central, name.len() as u16);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u32(&mut central, 0o100644 << 16); // regular file, rw-r--r--
        push_u32(&mut central, offset);
        central.extend_from_slice(name.as_bytes());
    }

    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    push_u32(&mut out, END_OF_CENTRAL);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_u16(&mut out, entries.len() as u16);
    push_u16(&mut out, entries.len() as u16);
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

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let target = to.join(entry.file_name());
        let meta = fs::symlink_metadata(&source)?;
        if meta.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xcp_archive_{name}"));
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
        let archive = dir.join("Sample.xcarchive");
        write_archive(
            &app,
            &archive,
            &ArchiveProperties {
                identifier: Some("com.example.sample".to_string()),
                short_version: Some("1.0".to_string()),
                version: Some("42".to_string()),
                signing_identity: Some("Apple Development: someone".to_string()),
                name: Some("Sample".to_string()),
            },
        )
        .expect("writes an archive");

        let archived = archive.join("Products/Applications/Sample.app");
        assert!(
            archived.join("Sample").is_file(),
            "the executable is missing"
        );
        assert!(archived.join("_CodeSignature/CodeResources").is_file());
        assert!(archive.join("dSYMs").is_dir());

        let info = fs::read_to_string(archive.join("Info.plist")).unwrap();
        for expected in [
            "com.example.sample",
            "Applications/Sample.app",
            "1.0",
            "42",
            "Apple Development: someone",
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

    #[test]
    fn a_zip_entry_describes_its_data() {
        let dir = temp_dir("entry");
        let path = dir.join("one.zip");
        write_zip(&path, &[("hello.txt".to_string(), b"hello".to_vec())]).unwrap();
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

//! `codesign` and `derq`, as Swift Build calls them.
//!
//! Swift Build decides what is signed, in which order and with which entitlements. What it signs
//! with is in a [`PrivateFile`], because Swift Build writes each command and its environment into
//! files that stay.

use std::fs;
use std::io::{Error, ErrorKind, Result, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::refused;
use crate::formats::plist::{Plist, parse_any};
use crate::package::{code_in, sign_code};
use crate::sign::{self, SignOptions, SigningIdentity};

/// The environment variable with the name of the file with the identity and the profile.
pub const VARIABLE: &str = "PARON_SIGNING";

/// A file that only this user can read, and that is there as long as this value.
#[derive(Debug)]
pub struct PrivateFile(pub PathBuf);

impl PrivateFile {
    pub fn write(path: PathBuf, text: &str) -> Result<Self> {
        // The permissions are only for a new file. This one is of a build that was stopped.
        match fs::remove_file(&path) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut options = fs::OpenOptions::new();
        let mut file = options
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        let file_and_name = Self(path);
        file.write_all(text.as_bytes())?;
        Ok(file_and_name)
    }
}

impl Drop for PrivateFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// What `codesign` signs with, for the file that [`VARIABLE`] names.
pub fn to_text(options: &SignOptions) -> String {
    // Swift Build starts the tool in the folder of the project.
    let absolute = |path: &PathBuf| std::path::absolute(path).unwrap_or_else(|_| path.clone());
    json!({
        "p12": options.identity.as_ref().map(|it| absolute(&it.p12)),
        "password": options.identity.as_ref().map(|it| &it.password),
        "profile": options.profile.as_ref().map(absolute),
        "chain": options.certificate_chain.as_ref().map(absolute),
        "team": options.team,
        "platform": options.platform,
    })
    .to_string()
}

fn from_text(text: &str) -> Result<SignOptions> {
    let value: Value = serde_json::from_str(text)?;
    let text = |name: &str| value[name].as_str().map(str::to_string);
    let path = |name: &str| text(name).map(PathBuf::from);
    Ok(SignOptions {
        identity: path("p12").map(|p12| SigningIdentity {
            p12,
            password: text("password").unwrap_or_default(),
        }),
        profile: path("profile"),
        certificate_chain: path("chain"),
        entitlements_file: None,
        team: text("team"),
        platform: text("platform"),
    })
}

/// `derq query -f xml -i <entitlements> -o <file> --raw`: write entitlements in the DER form.
pub(super) fn derq(args: &[String]) -> Result<i32> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ["query", "-f", "xml", "-i", from, "-o", to, "--raw"] = args[..] else {
        return Err(refused(format!("this call is not supported: {args:?}")));
    };
    let der = crate::cms::der_entitlements(&fs::read(from)?);
    let der = der.ok_or_else(|| invalid(format!("{from} has no entitlements")))?;
    fs::write(to, der).map(|()| 0)
}

/// `codesign --force --sign - <options> <product>`.
pub(super) fn codesign(args: &[String]) -> Result<i32> {
    if let [requirements, display, file] = args
        && requirements == "-r-"
        && display == "--display"
    {
        return display_requirement(Path::new(file));
    }
    let options = match std::env::var_os(VARIABLE) {
        Some(file) => from_text(&fs::read_to_string(file)?)?,
        None => SignOptions::default(),
    };
    sign_product(args, options)
}

/// `codesign -r- --display <file>`. Swift Build asks this before and after it signs a library of
/// Swift, and keeps the old file when the answer is the same.
fn display_requirement(file: &Path) -> Result<i32> {
    let Some(requirement) = requirement(&fs::read(file)?) else {
        eprintln!("{}: code object is not signed at all", file.display());
        return Ok(1);
    };
    println!("{requirement}");
    Ok(0)
}

/// The answer of Apple's `codesign` for a signature without a requirement of its own. For one that has
/// a requirement, Apple prints that. Here it is the hash on purpose: it changes with the program, and
/// Swift Build only asks whether the program is another one.
fn requirement(program: &[u8]) -> Option<String> {
    let hashes = sign::code_hashes(program)?.into_iter();
    let hashes: Vec<_> = hashes.map(|it| format!("cdhash H\"{it}\"")).collect();
    Some(format!("# designated => {}", hashes.join(" or ")))
}

fn sign_product(args: &[String], mut options: SignOptions) -> Result<i32> {
    let mut product = None;
    let mut is_signed_again = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| refused(format!("{arg} has no value")))
        };
        match arg.as_str() {
            "--sign" | "-s" => {
                value()?;
            }
            "--entitlements" => options.entitlements_file = Some(PathBuf::from(value()?)),
            // An iPhone enforces what these ask for in any case.
            "-o" | "--options" => {
                value()?;
            }
            "--force" | "-f" | "--generate-entitlement-der" | "--generate-pre-encrypt-hashes" => {}
            _ if arg.starts_with(IDENTITY_OPTION) || arg == "--timestamp=none" => {}
            _ if arg.starts_with("--preserve-metadata") => is_signed_again = true,
            // Swift Build asks for it on a Mac. The attributes are the ones of the Finder, which no
            // tool of `paron` writes.
            "--strip-disallowed-xattrs" => {}
            // Apple's server signs the time. An app for a device does not need it.
            "--timestamp" => {}
            // There is nothing more to say.
            "--verbose" => {}
            _ if arg.starts_with('-') || product.is_some() => {
                return Err(refused(format!("the option {arg} is not supported")));
            }
            _ => product = Some(Path::new(arg)),
        }
    }
    let product = product.ok_or_else(|| refused("there is nothing to sign".to_string()))?;
    if is_signed_again {
        println!("{}: replacing existing signature", product.display());
    }

    if let Some(code) = code_in(product)? {
        // Nothing loads a static library, so nothing checks a signature of it.
        if !sign::is_static_library(&code)? {
            sign_code(product, &code, &options)?;
        }
        return Ok(0);
    }
    if product.is_file() {
        // A program of a Swift package. As for an app, the signature for the simulator has no
        // entitlements.
        let entitlements = options.entitlements_file.as_ref();
        let entitlements = entitlements.filter(|_| !options.is_for_simulator());
        let entitlements = entitlements.map(fs::read).transpose()?;
        sign::sign_file(product, entitlements.as_deref(), &options)?;
        return Ok(0);
    }
    let info = fs::read(product.join("Info.plist"))?;
    let info = parse_any(&info).map_err(|error| invalid(format!("Info.plist: {error:?}")))?;
    let text = |key: &str| match &info {
        Plist::Dict(info) => info.get(key).and_then(Plist::as_str_value),
        _ => None,
    };
    // The files of a bundle without code are in the signature of the app that has it.
    let Some(program) = text("CFBundleExecutable").filter(|it| product.join(it).is_file()) else {
        return Ok(0);
    };
    let identifier = text("CFBundleIdentifier")
        .ok_or_else(|| invalid("Info.plist has no CFBundleIdentifier".to_string()))?;
    let file = product.join(program);
    let entitlements = match &options.entitlements_file {
        Some(file) => Some(fs::read(file)?),
        None if is_signed_again => sign::entitlements_of(&fs::read(&file)?),
        None => None,
    };
    sign::sign_app(product, program, identifier, entitlements, &options)?;
    Ok(0)
}

/// An option that only this `codesign` has, for `OTHER_CODE_SIGN_FLAGS`. Swift Build compares
/// commands, and not the environment, to see what it has to do again.
const IDENTITY_OPTION: &str = "--paron-identity=";

/// The option that changes when an app is signed with something else.
pub fn identity_option(options: &SignOptions) -> String {
    let mut all = to_text(options).into_bytes();
    let identity = options.identity.as_ref().map(|it| &it.p12);
    for file in [
        identity,
        options.profile.as_ref(),
        options.certificate_chain.as_ref(),
    ] {
        all.extend(file.and_then(|it| fs::read(it).ok()).unwrap_or_default());
    }
    let hash = sign::sha256(&all);
    let hash: String = hash[..8].iter().map(|it| format!("{it:02x}")).collect();
    format!("{IDENTITY_OPTION}{hash}")
}

fn invalid(message: String) -> Error {
    Error::new(ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("paron_signing_{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_file_with_the_password_is_private_and_goes_away() {
        use std::os::unix::fs::PermissionsExt;
        let folder = folder("private");
        let path = folder.join("signing.json");
        // Of a build that was stopped.
        fs::write(&path, "old").unwrap();
        let options = SignOptions {
            identity: Some(SigningIdentity {
                p12: "/a/me.p12".into(),
                password: "se\"cret".into(),
            }),
            team: Some("TEAM".into()),
            ..SignOptions::default()
        };
        let file = PrivateFile::write(path.clone(), &to_text(&options)).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let read = from_text(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(read.identity.unwrap().password, "se\"cret");
        assert_eq!(read.team.as_deref(), Some("TEAM"));
        assert_eq!(read.profile, None);
        drop(file);
        assert!(!path.exists());
    }

    #[test]
    fn another_certificate_in_the_same_file_signs_again() {
        let p12 = folder("identity").join("me.p12");
        fs::write(&p12, "one").unwrap();
        let options = SignOptions {
            identity: Some(SigningIdentity {
                p12: p12.clone(),
                password: "secret".into(),
            }),
            ..SignOptions::default()
        };
        let first = identity_option(&options);
        assert_eq!(first, identity_option(&options));
        assert!(!first.contains("secret"));
        fs::write(&p12, "two").unwrap();
        assert_ne!(first, identity_option(&options));
    }

    #[test]
    fn codesign_names_a_program_by_its_hash() {
        let library = std::env::temp_dir().join("paron_codesign_display.dylib");
        let ask = || codesign(&["-r-", "--display", library.to_str().unwrap()].map(String::from));
        fs::write(&library, "no program").unwrap();
        assert_eq!(ask().unwrap(), 1);
        fs::write(&library, sign::tests::code(0x0100_000c)).unwrap();
        sign::sign_library(&library, &SignOptions::default()).unwrap();
        // What Apple's `codesign -d -vvv` prints for this file after `CDHash=`.
        let expected = "# designated => cdhash H\"ed1b5c643dc8fe61407a9b4d3a525a688d0d2428\"";
        let signed = fs::read(&library).unwrap();
        assert_eq!(requirement(&signed).as_deref(), Some(expected));
        assert_eq!(ask().unwrap(), 0);
    }

    #[test]
    fn codesign_stops_at_an_option_that_it_does_not_know() {
        let sign = |args: &[&str]| {
            let args: Vec<_> = args.iter().map(|it| it.to_string()).collect();
            sign_product(&args, SignOptions::default()).map_err(|it| it.to_string())
        };
        let error = sign(&["--force", "--sign", "-", "--requirements", "=x", "a"]).unwrap_err();
        assert!(error.contains("--requirements"), "{error}");
        sign(&["--sign", "-"]).unwrap_err();
    }

    #[test]
    fn a_bundle_without_a_program_needs_no_signature() {
        let bundle = folder("resources").join("Texts.bundle");
        fs::create_dir_all(&bundle).unwrap();
        fs::write(
            bundle.join("Info.plist"),
            "<plist version=\"1.0\"><dict/></plist>",
        )
        .unwrap();
        // The last option is one that Swift Build adds on a Mac.
        let args = ["--sign", "-", "--strip-disallowed-xattrs"].map(str::to_string);
        let args = [&args[..], &[bundle.display().to_string()]].concat();
        assert_eq!(sign_product(&args, SignOptions::default()).unwrap(), 0);
        assert!(!bundle.join("_CodeSignature").exists());
    }
}

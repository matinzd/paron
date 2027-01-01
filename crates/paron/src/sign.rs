//! Sealing an app bundle: `_CodeSignature/CodeResources` and the code
//! directory's special slots.
//!
//! A Mach-O linker can write an ad-hoc signature, but a *bundle* signature also
//! covers the bundle: `Info.plist` is sealed in special slot -1, the designated
//! requirement in -2 and the resource directory in -3, and every other file is
//! listed with its hash in `_CodeSignature/CodeResources`. Without those, the
//! app is reported as damaged before it ever runs.
//!
//! Two halves, both here:
//!
//! 1. [`write_code_resources`] hashes every file in the bundle and writes the
//!    plist a device compares against.
//! 2. [`sign_executable`] rebuilds the Mach-O's signature as a SuperBlob holding
//!    a code directory (with the special slots and freshly computed page hashes)
//!    and a designated requirement.
//!
//! Ad-hoc is enough for `codesign --verify` and the simulator; a device wants a
//! real identity and a profile. That adds a CMS `SignedData` rather than a
//! placeholder, which [`crate::cms`] assembles.

use std::fs;
use std::io;
use std::ops::Range;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

// ---- SHA-256 ----
//
// Self-contained: signing must not depend on a crate being reachable from the
// build host, and this is the whole algorithm.

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 of `data`.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let mut message = data.to_vec();
    let bit_length = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());

    for block in message.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let (mut a, mut b, mut c, mut d) = (h[0], h[1], h[2], h[3]);
        let (mut e, mut f, mut g, mut hh) = (h[4], h[5], h[6], h[7]);

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

// ---- SHA-1 ----
//
// The resource envelope carries two seals: `files`, the original SHA-1 form, and
// `files2`, the SHA-256 one. Both are written, because a verifier may consult
// either.

/// SHA-1 of `data`.
pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut message = data.to_vec();
    let bit_length = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());

    for block in message.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

// ---- CodeResources ----

/// A signing identity: a PKCS#12 bundle holding the certificate and its key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SigningIdentity {
    /// The `.p12` file.
    pub p12: PathBuf,
    /// Its password.
    pub password: String,
}

impl SigningIdentity {
    /// `path[:password]`, as a command line would carry it.
    pub fn parse(text: &str) -> SigningIdentity {
        match text.split_once(':') {
            Some((path, password)) => SigningIdentity {
                p12: PathBuf::from(path),
                password: password.to_string(),
            },
            None => SigningIdentity {
                p12: PathBuf::from(text),
                password: String::new(),
            },
        }
    }
}

/// What to sign *with*. Without an identity the signature is ad-hoc, which a
/// development machine accepts but a device does not.
#[derive(Debug, Clone, Default)]
pub struct SignOptions {
    pub identity: Option<SigningIdentity>,
    /// A `.mobileprovision` to embed (and to take the entitlements from).
    pub profile: Option<PathBuf>,
    /// PEM certificates to include in the signature (Apple's intermediate).
    pub certificate_chain: Option<PathBuf>,
    /// The project's `CODE_SIGN_ENTITLEMENTS` file, when it has one. Its contents
    /// are what the app asks for; the profile only says what it may have.
    pub entitlements_file: Option<PathBuf>,
    /// The team to sign for, used to pick a profile when none is given.
    pub team: Option<String>,
    /// The platform being signed for. The simulator does not enforce
    /// entitlements, and refuses a signature that carries restricted ones
    /// without a profile to back them.
    pub platform: Option<String>,
}

impl SignOptions {
    pub(crate) fn is_for_simulator(&self) -> bool {
        let platform = self.platform.as_deref();
        platform.is_some_and(|it| it.contains("Simulator"))
    }
}

/// A file sealed by the bundle signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedFile {
    /// Path relative to the bundle root, with `/` separators.
    pub path: String,
    /// SHA-256 of the file's contents (the `files2` seal).
    pub hash: [u8; 32],
    /// SHA-1 of the file's contents (the `files` seal).
    pub hash1: [u8; 20],
}

/// Every file the signature covers: all regular files under `bundle`, excluding
/// the executable, `Info.plist` (sealed in a special slot) and
/// `_CodeSignature/` itself.
pub fn sealed_files(bundle: &Path, executable_name: &str) -> io::Result<Vec<SealedFile>> {
    let mut files = Vec::new();
    collect(bundle, bundle, executable_name, &mut files)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn collect(
    bundle: &Path,
    dir: &Path,
    executable_name: &str,
    out: &mut Vec<SealedFile>,
) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let relative = path
            .strip_prefix(bundle)
            .map_err(|error| io::Error::other(format!("path escaped the bundle: {error}")))?
            .to_string_lossy()
            .replace('\\', "/");

        if entry.file_type()?.is_dir() {
            if relative == "_CodeSignature" {
                continue;
            }
            collect(bundle, &path, executable_name, out)?;
            continue;
        }
        if relative == executable_name || relative == "Info.plist" {
            continue; // sealed by the code directory instead
        }
        let data = fs::read(&path)?;
        out.push(SealedFile {
            path: relative,
            hash: sha256(&data),
            hash1: sha1(&data),
        });
    }
    Ok(())
}

/// Write `_CodeSignature/CodeResources` for `files`, returning its bytes (they
/// are also sealed in the code directory).
///
/// Both seals are written, matching what a native signature contains: `files` /
/// `rules` (SHA-1, and the original rule set) and `files2` / `rules2` (SHA-256).
/// The v1 seal lists `Info.plist` too; the v2 seal leaves it to special slot -1.
pub fn write_code_resources(
    bundle: &Path,
    files: &[SealedFile],
    info_plist: &[u8],
) -> io::Result<Vec<u8>> {
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n",
    );

    // v1: `files` — SHA-1 digests, including Info.plist.
    text.push_str("  <key>files</key>\n  <dict>\n");
    text.push_str(&format!(
        "    <key>Info.plist</key>\n    <data>{}</data>\n",
        base64(&sha1(info_plist))
    ));
    for file in files {
        let hash = format!("<data>{}</data>", base64(&file.hash1));
        let value = if is_optional(&file.path) {
            format!("<dict>\n      <key>hash</key>\n      {hash}\n{OPTIONAL}    </dict>")
        } else {
            hash
        };
        text.push_str(&format!(
            "    <key>{}</key>\n    {value}\n",
            escape(&file.path)
        ));
    }
    text.push_str("  </dict>\n");

    // v2: `files2` — SHA-256 digests, nested and weighted.
    text.push_str("  <key>files2</key>\n  <dict>\n");
    // `RULES_V2` omits this one, and a verifier misses a file that is listed all the same.
    for file in files.iter().filter(|file| file.path != "PkgInfo") {
        let optional = if is_optional(&file.path) {
            OPTIONAL
        } else {
            ""
        };
        text.push_str(&format!(
            "    <key>{}</key>\n    <dict>\n      <key>hash2</key>\n      <data>{}</data>\n{optional}    </dict>\n",
            escape(&file.path),
            base64(&file.hash)
        ));
    }
    text.push_str("  </dict>\n");

    text.push_str("  <key>rules</key>\n  <dict>\n");
    text.push_str(RULES_V1);
    text.push_str("  </dict>\n  <key>rules2</key>\n  <dict>\n");
    text.push_str(RULES_V2);
    text.push_str("  </dict>\n</dict>\n</plist>\n");

    let dir = bundle.join("_CodeSignature");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("CodeResources"), text.as_bytes())?;
    Ok(text.into_bytes())
}

const OPTIONAL: &str = "      <key>optional</key>\n      <true/>\n";

/// Whether the rules let a file be missing: the files of a language, which can be removed
/// from an app, but not those of the base language.
fn is_optional(path: &str) -> bool {
    path.contains(".lproj/") && !path.starts_with("Base.lproj/")
}

/// The original rule set: what a v1 verifier understands. Raw strings, so the
/// regular expressions keep the single backslashes a key needs.
const RULES_V1: &str = r#"
    <key>^.*</key>
    <true/>
    <key>^.*\.lproj/</key>
    <dict>
      <key>optional</key>
      <true/>
      <key>weight</key>
      <real>1000</real>
    </dict>
    <key>^.*\.lproj/locversion.plist$</key>
    <dict>
      <key>omit</key>
      <true/>
      <key>weight</key>
      <real>1100</real>
    </dict>
    <key>^Base\.lproj/</key>
    <dict>
      <key>weight</key>
      <real>1010</real>
    </dict>
    <key>^version.plist$</key>
    <true/>
"#;

/// The v2 rule set: the same, plus what to omit and what is nested.
const RULES_V2: &str = r#"
    <key>.*\.dSYM($|/)</key>
    <dict>
      <key>weight</key>
      <real>11</real>
    </dict>
    <key>^(.*/)?\.DS_Store$</key>
    <dict>
      <key>omit</key>
      <true/>
      <key>weight</key>
      <real>2000</real>
    </dict>
    <key>^.*</key>
    <true/>
    <key>^.*\.lproj/</key>
    <dict>
      <key>optional</key>
      <true/>
      <key>weight</key>
      <real>1000</real>
    </dict>
    <key>^.*\.lproj/locversion.plist$</key>
    <dict>
      <key>omit</key>
      <true/>
      <key>weight</key>
      <real>1100</real>
    </dict>
    <key>^Base\.lproj/</key>
    <dict>
      <key>weight</key>
      <real>1010</real>
    </dict>
    <key>^Info\.plist$</key>
    <dict>
      <key>omit</key>
      <true/>
      <key>weight</key>
      <real>20</real>
    </dict>
    <key>^PkgInfo$</key>
    <dict>
      <key>omit</key>
      <true/>
      <key>weight</key>
      <real>20</real>
    </dict>
    <key>^embedded\.provisionprofile$</key>
    <dict>
      <key>weight</key>
      <real>20</real>
    </dict>
    <key>^version\.plist$</key>
    <dict>
      <key>weight</key>
      <real>20</real>
    </dict>
"#;

pub fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

// ---- Mach-O code signature ----

const LC_CODE_SIGNATURE: u32 = 0x1d;
const LC_UUID: u32 = 0x1b;
const LC_SEGMENT: u32 = 0x1;
const LC_SEGMENT_64: u32 = 0x19;
const CSMAGIC_EMBEDDED_SIGNATURE: u32 = 0xfade_0cc0;
const CSMAGIC_CODEDIRECTORY: u32 = 0xfade_0c02;
const CSMAGIC_REQUIREMENTS: u32 = 0xfade_0c01;
const CSMAGIC_REQUIREMENT: u32 = 0xfade_0c00;
/// Requirement types, as the security framework numbers them: host 1, guest 2,
/// designated 3, library 4, plugin 5.
const CS_DESIGNATED_REQUIREMENT: u32 = 3;
const CS_HASHTYPE_SHA256: u8 = 2;
/// The linker marks its placeholder with this; anything inspecting the binary
/// treats such a signature as absent until the flag is cleared.
const CS_LINKER_SIGNED: u32 = 0x20000;
const CS_ADHOC: u32 = 0x2;
/// SuperBlob slot types.
const CSSLOT_REQUIREMENTS: u32 = 2;
const CSSLOT_ENTITLEMENTS: u32 = 5;
const CSSLOT_SIGNATURESLOT: u32 = 0x10000;
const CSMAGIC_BLOBWRAPPER: u32 = 0xfade_0b01;
/// Entitlements travel as a blob with this magic, not as bare plist text: every
/// SuperBlob entry is a blob, and a verifier reads the length from its header.
const CSMAGIC_EMBEDDED_ENTITLEMENTS: u32 = 0xfade_7171;
/// The DER form of the same entitlements, which newer systems read instead.
const CSMAGIC_EMBEDDED_DER_ENTITLEMENTS: u32 = 0xfade_7172;
const CSSLOT_DER_ENTITLEMENTS: u32 = 7;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

/// Where the signature lives in a Mach-O file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureLocation {
    /// File offset of the `LC_CODE_SIGNATURE` load command.
    pub command_offset: usize,
    /// File offset of the signature blob.
    pub data_offset: usize,
    /// Size of the blob.
    pub data_size: usize,
}

/// What a signing pass did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignResult {
    /// Identifier written into the code directory (the bundle id).
    pub identifier: String,
    /// Number of special slots (CodeResources, requirements, Info.plist).
    pub special_slots: u32,
    /// Number of pages hashed.
    pub code_slots: u32,
    /// Size of the new signature blob.
    pub size: usize,
}

/// The fixed fields of an existing code directory, kept so the rebuilt one says
/// everything the linker's did.
// Laid out exactly as the file has it, so the offsets below `code_limit` are
// visible; the parser fills every field even where nothing reads it back.
#[expect(
    dead_code,
    reason = "the header is kept field by field so its layout stays legible"
)]
#[derive(Debug, Clone, Copy)]
struct CodeDirectoryHeader {
    version: u32,
    flags: u32,
    hash_size: u8,
    hash_type: u8,
    platform: u8,
    page_shift: u8,
    code_limit: u32,
    exec_seg_base: u64,
    exec_seg_limit: u64,
    exec_seg_flags: u64,
    /// The version of the hardened runtime.
    runtime: u32,
}

fn be32(data: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn le32(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn be64(data: &[u8], offset: usize) -> u64 {
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&data[offset..offset + 8]);
    u64::from_be_bytes(bytes)
}

/// Bytes of a code directory header for a given version.
fn header_size(version: u32) -> usize {
    match version {
        v if v >= 0x20500 => 96,
        v if v >= 0x20400 => 88,
        v if v >= 0x20300 => 64,
        v if v >= 0x20200 => 52,
        _ => 48,
    }
}

/// Opcodes of the requirement language, from Apple's `Requirement.h`.
mod op {
    pub const IDENT: u32 = 2;
    pub const AND: u32 = 6;
    pub const CERT_FIELD: u32 = 11;
    pub const CERT_GENERIC: u32 = 14;
    pub const APPLE_GENERIC_ANCHOR: u32 = 15;
    /// Comparison operators used by certificate fields. `matchExists` comes
    /// first in Apple's enumeration, so `matchEqual` is 1 — the opposite of what
    /// a `/* exists */` print suggests at first reading.
    pub const EXISTS: u32 = 0;
    pub const EQUAL: u32 = 1;
}

/// A length-prefixed, word-aligned byte string, as the requirement language
/// encodes data operands.
fn enc_data(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 8);
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out
}

/// `identifier "<id>"`
fn expr_ident(identifier: &str) -> Vec<u8> {
    let mut out = op::IDENT.to_be_bytes().to_vec();
    out.extend_from_slice(&enc_data(identifier.as_bytes()));
    out
}

/// `anchor apple generic` — the anchor a development signature is rooted in.
fn expr_anchor_apple_generic() -> Vec<u8> {
    op::APPLE_GENERIC_ANCHOR.to_be_bytes().to_vec()
}

/// `certificate <slot>[<field>] <operator> "<value>"`, e.g.
/// `certificate leaf[subject.CN] = "Apple Development: …"`.
fn expr_cert_field(slot: u32, field: &str, operator: u32, value: &str) -> Vec<u8> {
    let mut out = op::CERT_FIELD.to_be_bytes().to_vec();
    out.extend_from_slice(&slot.to_be_bytes());
    out.extend_from_slice(&enc_data(field.as_bytes()));
    out.extend_from_slice(&operator.to_be_bytes());
    out.extend_from_slice(&enc_data(value.as_bytes()));
    out
}

/// `certificate <slot>[field.<oid>] exists` — the "this is a development
/// certificate" marker Apple puts in its designated requirements.
fn expr_cert_generic(slot: u32, oid: &[u8], operator: u32) -> Vec<u8> {
    let mut out = op::CERT_GENERIC.to_be_bytes().to_vec();
    out.extend_from_slice(&slot.to_be_bytes());
    out.extend_from_slice(&enc_data(oid));
    out.extend_from_slice(&operator.to_be_bytes());
    out
}

/// `a and b`
fn expr_and(a: Vec<u8>, b: Vec<u8>) -> Vec<u8> {
    let mut out = op::AND.to_be_bytes().to_vec();
    out.extend_from_slice(&a);
    out.extend_from_slice(&b);
    out
}

/// The OID Apple uses to mark development certificates
/// (`1.2.840.113635.100.6.2.1`), as its *content* octets: the requirement
/// language stores the object identifier itself, not a DER encoding of it.
const DEVELOPMENT_OID: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x63, 0x64, 0x06, 0x02, 0x01];

/// The certificate and key to sign with, chosen from a PKCS#12 that may hold
/// several.
///
/// A keychain accumulates certificates over the years, and the first one is
/// usually the oldest. Signing with an expired one produces a bundle a device
/// refuses with "the identity used to sign the executable is no longer valid".
#[derive(Debug)]
struct IdentityMaterial {
    certificate: PathBuf,
    key: PathBuf,
    /// When the certificate expires (seconds since the epoch), if known.
    expires: Option<i64>,
}

/// A folder for keys and certificates that only this user can open, and that is there as
/// long as this value.
#[derive(Debug)]
struct PrivateFolder(PathBuf);

impl PrivateFolder {
    fn new(name: &str) -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("paron-{name}-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        // One of a process that was stopped and had the same number.
        let _ = fs::remove_dir_all(&path);
        // This fails when there is a folder of somebody else.
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for PrivateFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl SigningIdentity {
    /// The part of the file that `parts` asks `openssl pkcs12` for, in PEM.
    ///
    /// The password goes through the standard input, because every user of the computer can read
    /// the arguments of a program.
    fn read(&self, parts: &[&str]) -> io::Result<String> {
        if self.password.len() > 1023 || self.password.contains('\n') {
            let limit = "the password must be one line of at most 1023 bytes, for openssl";
            return Err(self.problem(limit));
        }
        let file = self.p12.to_string_lossy();
        let read = |more: &[&str]| {
            let args = [&["pkcs12", "-in", &file, "-passin", "stdin"], parts, more].concat();
            openssl(&args, Some(format!("{}\n", self.password).as_bytes()))
        };
        // Apple's exports have an old encryption. The `openssl` of macOS reads it without the
        // option, which it does not know.
        let pem = read(&["-legacy"]).or_else(|_| read(&[]));
        pem.map(|pem| String::from_utf8_lossy(&pem).into_owned())
            .map_err(|error| match error.to_string() {
                text if text.contains("invalid password") => self.problem("the password is wrong"),
                _ => self.problem(error),
            })
    }

    fn problem(&self, what: impl std::fmt::Display) -> io::Error {
        let file = self.p12.display();
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("cannot sign with {file}: {what}"),
        )
    }

    /// Pick the newest certificate, together with the key that belongs to it.
    /// The files are in `folder`.
    fn choose(&self, folder: &PrivateFolder) -> io::Result<IdentityMaterial> {
        let workdir = &folder.0;
        let certificates = split_pem(&self.read(&["-clcerts", "-nokeys"])?, "CERTIFICATE");
        let keys = split_pem(&self.read(&["-nocerts", "-nodes"])?, "PRIVATE KEY");
        let Some((expires, certificate)) = newest(&certificates, workdir)? else {
            return Err(self.problem("the file has no certificate with a key"));
        };

        let public = openssl(
            &[
                "x509",
                "-in",
                &certificate.to_string_lossy(),
                "-noout",
                "-pubkey",
            ],
            None,
        )?;
        for (index, pem) in keys.iter().enumerate() {
            let key = workdir.join(format!("key{index}.pem"));
            fs::write(&key, pem)?;
            let out = openssl(&["pkey", "-in", &key.to_string_lossy(), "-pubout"], None)?;
            if out.trim_ascii() == public.trim_ascii() {
                return Ok(IdentityMaterial {
                    certificate,
                    key,
                    expires: Some(expires),
                });
            }
        }
        Err(self.problem("the file does not have the key of its certificate"))
    }
}

/// The certificate that is valid for the longest time, as a file in `folder`, and when it expires.
fn newest(certificates: &[String], folder: &Path) -> io::Result<Option<(i64, PathBuf)>> {
    let mut found = Vec::new();
    for (index, pem) in certificates.iter().enumerate() {
        let path = folder.join(format!("cert{index}.pem"));
        fs::write(&path, pem)?;
        let out = openssl(
            &["x509", "-in", &path.to_string_lossy(), "-noout", "-enddate"],
            None,
        )?;
        // "notAfter=Nov  9 13:41:29 2026 GMT"
        let text = String::from_utf8_lossy(&out);
        let expires = text.trim().strip_prefix("notAfter=");
        found.push((expires.and_then(parse_asn1_time).unwrap_or(0), path));
    }
    Ok(found.into_iter().max_by_key(|(expires, _)| *expires))
}

/// Split a PEM file into its blocks of `kind` (`CERTIFICATE`, `PRIVATE KEY`). `openssl` reads no
/// block with an empty line in it.
fn split_pem(text: &str, kind: &str) -> Vec<String> {
    let begin = format!("-----BEGIN {kind}-----");
    let end = format!("-----END {kind}-----");
    text.split(&begin)
        .skip(1)
        .filter_map(|chunk| {
            let lines = chunk.split(&end).next()?.lines().map(str::trim);
            let lines: Vec<_> = lines.filter(|line| !line.is_empty()).collect();
            (!lines.is_empty()).then(|| format!("{begin}\n{}\n{end}\n", lines.join("\n")))
        })
        .collect()
}

/// `Nov  9 13:41:29 2026 GMT` → seconds since the epoch.
fn parse_asn1_time(text: &str) -> Option<i64> {
    let mut parts = text.split_whitespace();
    let month = match parts.next()? {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let day: i64 = parts.next()?.parse().ok()?;
    let mut clock = parts.next()?.split(':');
    let hour: i64 = clock.next()?.parse().ok()?;
    let minute: i64 = clock.next()?.parse().ok()?;
    let second: i64 = clock.next()?.parse().ok()?;
    let year: i64 = parts.next()?.parse().ok()?;
    Some(days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second)
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A requirement set whose designated requirement names the app, anchors to
/// Apple, and pins the certificate that signed it:
///
/// ```text
/// designated => identifier "<id>" and anchor apple generic
///               and certificate leaf[subject.CN] = "<CN>"
///               and certificate 1[field.1.2.840.113635.100.6.2.1] exists
/// ```
///
/// The encoding, checked against the bytes `codesign` writes for the same
/// requirement, is:
///
/// ```text
/// set:   magic (0xfade0c01) length count=1 | type=3 designated, offset=20
/// req:   magic (0xfade0c00) length
/// expr:  expressions=1 | <expression bytecode>
/// ```
fn requirements_blob(identifier: &str, signer: Option<(&str, &str)>) -> Vec<u8> {
    let mut expression = expr_ident(identifier);
    if let Some((common_name, _team)) = signer {
        // certificate slot 0 is the leaf; slot 1 the first intermediate.
        expression = expr_and(expression, expr_anchor_apple_generic());
        expression = expr_and(
            expression,
            expr_cert_field(0, "subject.CN", op::EQUAL, common_name),
        );
        expression = expr_and(
            expression,
            expr_cert_generic(1, DEVELOPMENT_OID, op::EXISTS),
        );
    }

    let mut requirement = Vec::new();
    requirement.extend_from_slice(&CSMAGIC_REQUIREMENT.to_be_bytes());
    requirement.extend_from_slice(&0u32.to_be_bytes()); // length, patched below
    requirement.extend_from_slice(&1u32.to_be_bytes()); // one expression
    requirement.extend_from_slice(&expression);
    let requirement_len = requirement.len() as u32;
    requirement[4..8].copy_from_slice(&requirement_len.to_be_bytes());

    let mut set = Vec::new();
    set.extend_from_slice(&CSMAGIC_REQUIREMENTS.to_be_bytes());
    set.extend_from_slice(&0u32.to_be_bytes()); // length, patched below
    set.extend_from_slice(&1u32.to_be_bytes()); // one requirement
    set.extend_from_slice(&CS_DESIGNATED_REQUIREMENT.to_be_bytes());
    // The requirement starts after the header (12 bytes) and this one index
    // entry (8 bytes).
    set.extend_from_slice(&20u32.to_be_bytes());
    set.extend_from_slice(&requirement);
    let set_len = set.len() as u32;
    set[4..8].copy_from_slice(&set_len.to_be_bytes());
    set
}

/// The offsets of the load commands in a little-endian Mach-O binary, each with its number.
fn load_commands(data: &[u8]) -> Vec<(u32, usize)> {
    start_of_commands(data).map_or_else(Vec::new, |it| load_commands_at(data, it))
}

/// The load commands of code whose header ends at `offset`.
fn load_commands_at(data: &[u8], mut offset: usize) -> Vec<(u32, usize)> {
    let mut all = Vec::new();
    for _ in 0..le32(data, 16) {
        if offset + 8 > data.len() {
            break;
        }
        let size = le32(data, offset + 4) as usize;
        if size < 8 || offset + size > data.len() {
            break;
        }
        all.push((le32(data, offset), offset));
        offset += size;
    }
    all
}

/// Locate the code signature in a little-endian Mach-O binary.
pub fn find_signature(data: &[u8]) -> Option<SignatureLocation> {
    let mut commands = load_commands(data).into_iter();
    let (_, offset) = commands.find(|(command, _)| *command == LC_CODE_SIGNATURE)?;
    if le32(data, offset + 4) < 16 {
        return None;
    }
    let data_offset = le32(data, offset + 8) as usize;
    let data_size = le32(data, offset + 12) as usize;
    data.get(data_offset..data_offset + data_size)?;
    Some(SignatureLocation {
        command_offset: offset,
        data_offset,
        data_size,
    })
}

const CPU_TYPE_ARM64: u32 = 0x0100_000c;
const CPU_TYPE_X86_64: u32 = 0x0100_0007;
/// The 64-bit processor of an Apple Watch, with addresses of 32 bits.
const CPU_TYPE_ARM64_32: u32 = 0x0200_000c;

/// The number that the linker gives to each binary that it makes. All the parts of a
/// universal one are known by the number of the part for Apple's own processors.
fn uuid(data: &[u8]) -> Option<[u8; 16]> {
    let slices = slices(data).ok()?.unwrap_or_default();
    let mut own = slices.iter();
    let own = own.find(|it| be32(it.processor, 0) == CPU_TYPE_ARM64);
    let data = own.or(slices.first()).map_or(data, |it| it.image);
    let mut commands = load_commands(data).into_iter();
    let (_, offset) = commands.find(|(command, _)| *command == LC_UUID)?;
    data.get(offset + 8..offset + 24)?.try_into().ok()
}

/// Read the code directory's fixed fields out of a SuperBlob.
fn read_code_directory(blob: &[u8]) -> io::Result<CodeDirectoryHeader> {
    if blob.len() < 12 || be32(blob, 0) != CSMAGIC_EMBEDDED_SIGNATURE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "signature is not a SuperBlob",
        ));
    }
    let count = be32(blob, 8) as usize;
    for i in 0..count {
        let entry = 12 + i * 8;
        if entry + 8 > blob.len() {
            break;
        }
        let offset = be32(blob, entry + 4) as usize;
        if offset + 48 > blob.len() || be32(blob, offset) != CSMAGIC_CODEDIRECTORY {
            continue;
        }
        let version = be32(blob, offset + 8);
        if offset + header_size(version) > blob.len() {
            continue;
        }
        return Ok(CodeDirectoryHeader {
            version,
            flags: be32(blob, offset + 12),
            hash_size: blob[offset + 36],
            hash_type: blob[offset + 37],
            platform: blob[offset + 38],
            page_shift: blob[offset + 39],
            code_limit: be32(blob, offset + 32),
            exec_seg_base: if version >= 0x20400 {
                be64(blob, offset + 64)
            } else {
                0
            },
            exec_seg_limit: if version >= 0x20400 {
                be64(blob, offset + 72)
            } else {
                0
            },
            exec_seg_flags: if version >= 0x20400 {
                be64(blob, offset + 80)
            } else {
                0
            },
            runtime: if version >= 0x20500 {
                be32(blob, offset + 88)
            } else {
                0
            },
        });
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "no code directory in the signature",
    ))
}

/// Sign `binary`, sealing the `Info.plist` of its bundle in slot -1 and the
/// `CodeResources` in slot -3.
///
/// The linker-written directory supplies the page geometry, version and flags;
/// the page hashes are recomputed over the *final* bytes and the special slots
/// added, so the result seals the binary and the bundle together.
pub fn sign_executable(
    binary: &Path,
    identifier: &str,
    bundle: Option<Seal<'_>>,
    entitlements: Option<&[u8]>,
    identity: Option<&SigningIdentity>,
    certificate_chain: Option<&Path>,
) -> io::Result<SignResult> {
    let data = fs::read(binary)?;
    let sign = |image: &[u8]| {
        sign_image(
            image,
            identifier,
            bundle,
            entitlements,
            identity,
            certificate_chain,
        )
    };
    let Some(slices) = slices(&data)? else {
        let (signed, result) = sign(&data)?;
        replace(binary, &signed)?;
        return Ok(result);
    };
    let mut signed = Vec::with_capacity(slices.len());
    let mut last = None;
    for slice in slices {
        let (image, result) = sign(slice.image)?;
        signed.push((slice, image));
        last = Some(result);
    }
    replace(binary, &universal(&signed))?;
    last.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no code in the file"))
}

/// Write a file again, also one that is read-only, and keep its permissions.
fn replace(file: &Path, data: &[u8]) -> io::Result<()> {
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(".paron");
    let new = file.with_file_name(name);
    fs::write(&new, data)?;
    fs::set_permissions(&new, fs::metadata(file)?.permissions())?;
    fs::rename(&new, file)
}

/// The files of a bundle that the signature of its executable covers.
#[derive(Debug, Clone, Copy)]
pub struct Seal<'a> {
    pub info_plist: &'a [u8],
    pub code_resources: &'a [u8],
}

/// The code for one architecture in a universal binary.
#[derive(Debug, Clone, Copy)]
struct FatSlice<'a> {
    /// The type and the subtype of the processor, as the file has them.
    processor: &'a [u8],
    /// The slice starts at a multiple of two to this power.
    alignment: u32,
    start: usize,
    image: &'a [u8],
}

const FAT_MAGIC: u32 = 0xcafe_babe;

/// The slices of a universal binary, or nothing for another file.
fn slices(data: &[u8]) -> io::Result<Option<Vec<FatSlice<'_>>>> {
    if data.len() < 8 || be32(data, 0) != FAT_MAGIC {
        return Ok(None);
    }
    let entries = data[8..]
        .as_chunks::<20>()
        .0
        .iter()
        .take(be32(data, 4) as usize);
    let slices = entries.map(|entry| {
        let start = be32(entry, 8) as usize;
        let image = data.get(start..start + be32(entry, 12) as usize);
        Some(FatSlice {
            processor: &entry[..8],
            alignment: be32(entry, 16).min(20),
            start,
            image: image?,
        })
    });
    let slices: Option<Vec<_>> = slices.collect();
    let slices = slices.filter(|it| !it.is_empty() && it.len() == be32(data, 4) as usize);
    let damaged = || io::Error::new(io::ErrorKind::InvalidData, "a damaged universal binary");
    slices.ok_or_else(damaged).map(Some)
}

/// Where the slices of a universal binary are, or the whole of another file.
pub(crate) fn places_of_slices(data: &[u8]) -> io::Result<Vec<Range<usize>>> {
    const WITH_64_BIT_HEADER: u32 = 0xcafe_babf;
    if data.len() >= 4 && be32(data, 0) == WITH_64_BIT_HEADER {
        let message = "a universal binary with a 64-bit header is not supported";
        return Err(io::Error::new(io::ErrorKind::InvalidData, message));
    }
    let place = |it: &FatSlice<'_>| it.start..it.start + it.image.len();
    Ok(match slices(data)? {
        Some(slices) => slices.iter().map(place).collect(),
        None => std::iter::once(0..data.len()).collect(),
    })
}

/// Put slices together again, each with its new image.
fn universal(slices: &[(FatSlice<'_>, Vec<u8>)]) -> Vec<u8> {
    let mut header = FAT_MAGIC.to_be_bytes().to_vec();
    header.extend((slices.len() as u32).to_be_bytes());
    let mut end = 8 + 20 * slices.len();
    let mut body = vec![0; end];
    for (slice, image) in slices {
        let start = end.next_multiple_of(1 << slice.alignment);
        header.extend(slice.processor);
        for number in [start as u32, image.len() as u32, slice.alignment] {
            header.extend(number.to_be_bytes());
        }
        body.resize(start, 0);
        body.extend(image);
        end = body.len();
    }
    body[..header.len()].copy_from_slice(&header);
    body
}

/// The names that `lipo` has for processors, with the numbers of `mach/machine.h`. The upper 8 bits
/// of the second number are something else.
const PROCESSORS: [(&str, u32, u32); 10] = [
    ("arm64", CPU_TYPE_ARM64, 0),
    ("arm64e", CPU_TYPE_ARM64, 2),
    ("arm64_32", 0x0200_000c, 1),
    ("armv6", 12, 6),
    ("armv7", 12, 9),
    ("armv7k", 12, 12),
    ("armv7s", 12, 11),
    ("i386", 7, 3),
    ("x86_64", CPU_TYPE_X86_64, 3),
    ("x86_64h", CPU_TYPE_X86_64, 8),
];

/// A universal binary without some of its architectures, which have the names that `lipo` uses. As
/// with Apple's `lipo`, one that is left alone still has the header of a universal binary.
pub(crate) fn without_architectures(data: &[u8], names: &[&str]) -> io::Result<Vec<u8>> {
    let invalid = |message: String| io::Error::new(io::ErrorKind::InvalidData, message);
    let mut left = slices(data)?.unwrap_or_default();
    for (index, name) in names.iter().enumerate() {
        if names[..index].contains(name) {
            continue;
        }
        let known = PROCESSORS.iter().find(|(known, ..)| known == name);
        let (_, kind, subkind) =
            known.ok_or_else(|| invalid(format!("the architecture {name} is not known")))?;
        let count = left.len();
        left.retain(|it| {
            let found = (be32(it.processor, 0), be32(it.processor, 4) & 0x00ff_ffff);
            found != (*kind, *subkind)
        });
        if left.len() == count {
            let message = format!("this is not a universal binary with the architecture {name}");
            return Err(invalid(message));
        }
    }
    if left.is_empty() {
        return Err(invalid("no architecture would be left".to_string()));
    }
    let left = left.into_iter().map(|it| {
        let image = it.image.to_vec();
        (it, image)
    });
    Ok(universal(&left.collect::<Vec<_>>()))
}

/// What compiled code is made for, in the words of an XCFramework.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Built {
    pub(crate) platform: &'static str,
    pub(crate) variant: Option<&'static str>,
    /// In the order of the alphabet.
    pub(crate) architectures: Vec<&'static str>,
}

/// Read what a dynamic or a static library is made for.
pub(crate) fn built_for(data: &[u8]) -> io::Result<Built> {
    let invalid = |message: &str| io::Error::new(io::ErrorKind::InvalidData, message);
    let mut found: Option<Built> = None;
    for place in places_of_slices(data)? {
        let image = &data[place];
        let all: Vec<&[u8]> = match is_archive(image) {
            true => objects(image).collect(),
            false => vec![image],
        };
        let no_code = || invalid("there is no code in it");
        let first = all.first().ok_or_else(no_code)?;
        let mut systems = Vec::new();
        for code in &all {
            let header = start_of_commands(code).ok_or_else(no_code)?;
            // Some objects do not say it, which is fine when another one does.
            systems.extend(system_of(code, header));
        }
        let system = systems.first();
        let system = *system.ok_or_else(|| invalid("it does not say its system"))?;
        let built = found.get_or_insert_with(|| Built {
            platform: system.0,
            variant: system.1,
            architectures: Vec::new(),
        });
        if systems
            .iter()
            .any(|it| *it != (built.platform, built.variant))
        {
            // The words of Apple's tool.
            let message = "binaries with multiple platforms are not supported";
            return Err(invalid(message));
        }
        let kind = (le32(first, 4), le32(first, 8) & 0x00ff_ffff);
        let name = PROCESSORS.iter().find(|it| (it.1, it.2) == kind);
        let (name, ..) = name.ok_or_else(|| invalid("its processor is not known"))?;
        built.architectures.push(name);
    }
    let mut built = found.ok_or_else(|| invalid("there is no code in it"))?;
    built.architectures.sort_unstable();
    Ok(built)
}

/// The start of code for a 64-bit processor, and for a 32-bit one as in an iPhone 5.
const MACH_O: u32 = 0xfeed_facf;
const MACH_O_32: u32 = 0xfeed_face;

/// The size of the header of code, in front of the load commands.
fn start_of_commands(code: &[u8]) -> Option<usize> {
    let kind = u32::from_le_bytes(*code.first_chunk()?);
    let size = match kind {
        MACH_O => 32,
        MACH_O_32 => 28,
        _ => return None,
    };
    (code.len() >= size).then_some(size)
}

/// A file in a static library.
pub(crate) struct Member<'a> {
    /// The first one is 1, and a list of symbols counts too.
    pub index: usize,
    pub name: &'a [u8],
    /// Where its header starts in the library.
    pub header: usize,
    /// Where its content is in the library.
    pub place: Range<usize>,
}

/// The files in a static library, without its lists of symbols and names.
fn objects(archive: &[u8]) -> impl Iterator<Item = &[u8]> {
    members(archive).map(|it| &archive[it.place])
}

/// The names of the lists of symbols, in the libraries of Apple and in those of GNU.
const SYMBOL_LISTS: [&[u8]; 3] = [b"__.SYMDEF", b"/ ", b"/SYM64/ "];

/// Whether a library starts with a list of its symbols.
pub(crate) fn has_symbol_list(archive: &[u8]) -> bool {
    let first = archive.get(8..).unwrap_or_default();
    let name = match first.starts_with(b"#1/") {
        true => first.get(60..).unwrap_or_default(),
        false => first,
    };
    SYMBOL_LISTS.iter().any(|it| name.starts_with(it))
}

pub(crate) fn members(archive: &[u8]) -> impl Iterator<Item = Member<'_>> {
    const HEADER: usize = 60;
    let mut start = 8;
    let mut long_names: &[u8] = &[];
    let files = std::iter::from_fn(move || {
        let (header, files) = archive.get(start..)?.split_at_checked(HEADER)?;
        let number = |bytes: &[u8]| str::from_utf8(bytes).ok()?.trim().parse::<usize>().ok();
        let size = number(&header[48..58])?;
        let file = files.get(..size)?;
        let (at, end) = (start, start + HEADER + size);
        // The next one starts at an even place.
        start = end.next_multiple_of(2);
        // A long name is in front of the content.
        let long = header.strip_prefix(b"#1/").and_then(|it| number(&it[..13]));
        let (mut name, content) = match long {
            Some(size) => file.split_at_checked(size)?,
            None => (&header[..16], file),
        };
        // In a library of GNU, one file has all long names, and each name is a place in it.
        if name.starts_with(b"//") {
            long_names = file;
        } else if let Some(place) = name.strip_prefix(b"/").and_then(number) {
            name = long_names.get(place..)?.split(|it| *it == b'\n').next()?;
        }
        Some((name, at, end - content.len()..end))
    });
    let is_list =
        |name: &[u8]| name.starts_with(b"//") || SYMBOL_LISTS.iter().any(|it| name.starts_with(it));
    let files = files.enumerate();
    let files = files.filter(move |(_, (name, ..))| !is_list(name));
    files.map(|(index, (name, header, place))| {
        // A name has empty bytes or spaces after it, and in a library of GNU a `/`.
        let name = name.split(|it| *it == 0).next().unwrap_or_default();
        let name = name.trim_ascii_end();
        Member {
            index: index + 1,
            name: name.strip_suffix(b"/").unwrap_or(name),
            header,
            place,
        }
    })
}

/// The system and its variant that code says it is for.
fn system_of(code: &[u8], header: usize) -> Option<(&'static str, Option<&'static str>)> {
    let simulator = Some("simulator");
    let mut commands = load_commands_at(code, header).into_iter();
    commands.find_map(|(command, at)| {
        // The one with 32 bits has the same number, without the bit for 64.
        let is_intel = [CPU_TYPE_X86_64, 7].contains(&le32(code, 4));
        Some(match command {
            // `LC_BUILD_VERSION`, and the names of `mach-o/loader.h`.
            0x32 => match u32::from_le_bytes(*code.get(at + 8..)?.first_chunk()?) {
                1 => ("macos", None),
                2 => ("ios", None),
                3 => ("tvos", None),
                4 => ("watchos", None),
                6 => ("ios", Some("maccatalyst")),
                7 => ("ios", simulator),
                8 => ("tvos", simulator),
                9 => ("watchos", simulator),
                11 => ("xros", None),
                12 => ("xros", simulator),
                _ => return None,
            },
            // The `LC_VERSION_MIN_…` of older files, where only a simulator has the processor of a Mac.
            0x24 => ("macos", None),
            0x25 => ("ios", simulator.filter(|_| is_intel)),
            0x2f => ("tvos", simulator.filter(|_| is_intel)),
            0x30 => ("watchos", simulator.filter(|_| is_intel)),
            _ => return None,
        })
    })
}

/// Whether a file is a static library, also when it has several architectures.
pub fn is_static_library(binary: &Path) -> io::Result<bool> {
    let data = fs::read(binary)?;
    Ok(match slices(&data) {
        Ok(Some(slices)) => is_archive(slices[0].image),
        Ok(None) => is_archive(&data),
        // Something else says what is wrong with it.
        Err(_) => false,
    })
}

pub(crate) fn is_archive(data: &[u8]) -> bool {
    data.starts_with(b"!<arch>\n")
}

/// Make a place for a signature in code that a linker did not sign, as the frameworks for a device
/// in many XCFrameworks. The signature gets the values that `codesign` chooses for iOS.
fn add_signature_place(
    data: &[u8],
) -> io::Result<(Vec<u8>, SignatureLocation, CodeDirectoryHeader)> {
    let refused = |reason: &str| {
        let message = format!("this code has no signature, and cannot get one: {reason}");
        io::Error::new(io::ErrorKind::InvalidData, message)
    };
    const COMMAND_SIZE: usize = 16;
    let commands = load_commands(data);
    let (Some(start), Some((_, last))) = (start_of_commands(data), commands.last()) else {
        return Err(refused("it is not a program or a library"));
    };
    if le32(data, 4) == CPU_TYPE_ARM64_32 {
        return Err(refused("it has a part for an Apple Watch"));
    }
    let command_offset = last + le32(data, last + 4) as usize;
    if commands.len() != le32(data, 16) as usize
        || command_offset != start + le32(data, 20) as usize
    {
        return Err(refused("its load commands are damaged"));
    }
    if commands.iter().any(|(it, _)| *it == LC_CODE_SIGNATURE) {
        return Err(refused("the place of its signature is damaged"));
    }
    let segments: Vec<Segment> = commands
        .iter()
        .filter_map(|(_, offset)| Segment::read(data, *offset))
        .collect();
    let segment = |name: &[u8]| segments.iter().find(|it| it.name == name);
    let text = segment(b"__TEXT").ok_or_else(|| refused("it has no segment __TEXT"))?;
    let is_last =
        |it: &&Segment| it.file_offset.checked_add(it.file_size) == Some(data.len() as u64);
    segment(b"__LINKEDIT")
        .filter(is_last)
        .ok_or_else(|| refused("the segment __LINKEDIT is not at its end"))?;

    let first_section = segments.iter().filter_map(|it| it.first_section).min();
    if first_section.is_none_or(|it| (it as usize) < command_offset + COMMAND_SIZE) {
        return Err(refused("there is no room for one more load command"));
    }
    let mut image = data.to_vec();
    image.resize(data.len().next_multiple_of(16), 0);
    let location = SignatureLocation {
        command_offset,
        data_offset: image.len(),
        data_size: 0,
    };
    write_le32(&mut image, 16, commands.len() as u32 + 1);
    write_le32(&mut image, 20, le32(data, 20) + COMMAND_SIZE as u32);
    let command = [
        LC_CODE_SIGNATURE,
        COMMAND_SIZE as u32,
        image.len() as u32,
        0,
    ];
    for (index, value) in command.into_iter().enumerate() {
        write_le32(&mut image, command_offset + 4 * index, value);
    }
    grow_linkedit(&mut image, (location.data_offset - data.len()) as i64);

    const PROGRAM: u32 = 2;
    let header = CodeDirectoryHeader {
        version: 0x20400,
        flags: CS_ADHOC,
        hash_size: 32,
        hash_type: CS_HASHTYPE_SHA256,
        platform: 0,
        page_shift: if has_large_pages(data, &commands) {
            14
        } else {
            12
        },
        code_limit: location.data_offset as u32,
        exec_seg_base: text.file_offset,
        exec_seg_limit: text.file_size,
        exec_seg_flags: u64::from(le32(data, 12) == PROGRAM),
        runtime: 0,
    };
    Ok((image, location, header))
}

/// Whether `codesign` hashes 16 KB at a time, and not 4 KB: for the processors of Apple, but not for
/// an iPhone with a system before iOS 16.
fn has_large_pages(data: &[u8], commands: &[(u32, usize)]) -> bool {
    const LC_VERSION_MIN_IPHONEOS: u32 = 0x25;
    const LC_BUILD_VERSION: u32 = 0x32;
    const IPHONE: u32 = 2;
    let oldest_iphone = commands.iter().find_map(|(command, offset)| {
        let value = |at: usize| Some(u32::from_le_bytes(*data.get(offset + at..)?.first_chunk()?));
        match *command {
            LC_VERSION_MIN_IPHONEOS => value(8),
            LC_BUILD_VERSION if value(8)? == IPHONE => value(12),
            _ => None,
        }
    });
    le32(data, 4) == CPU_TYPE_ARM64 && oldest_iphone.is_none_or(|it| it >= 16 << 16)
}

/// What a `LC_SEGMENT_64` says, or a `LC_SEGMENT`, whose numbers have 4 bytes and not 8.
#[derive(Debug)]
struct Segment<'a> {
    name: &'a [u8],
    file_offset: u64,
    file_size: u64,
    /// Where the first section with something in the file starts.
    first_section: Option<u32>,
}

impl<'a> Segment<'a> {
    fn read(data: &'a [u8], offset: usize) -> Option<Segment<'a>> {
        let command = data.get(offset..offset + le32(data, offset + 4) as usize)?;
        let short = |at: usize| Some(u32::from_le_bytes(*command.get(at..)?.first_chunk()?));
        let long = |at: usize| Some(u64::from_le_bytes(*command.get(at..)?.first_chunk()?));
        // Then the places of the sections, their size, and what each has the place of its content at.
        let (file_offset, file_size, start, size, place) = match short(0)? {
            LC_SEGMENT_64 => (long(40)?, long(48)?, 72, 80, 48),
            LC_SEGMENT => (short(32)?.into(), short(36)?.into(), 56, 68, 40),
            _ => return None,
        };
        let sections = command.get(start..)?.chunks_exact(size);
        Some(Segment {
            name: command[8..24].split(|it| *it == 0).next()?,
            file_offset,
            file_size,
            first_section: sections
                .map(|it| le32(it, place))
                .filter(|it| *it != 0)
                .min(),
        })
    }
}

/// Sign the code for one architecture, and give the new file.
fn sign_image(
    data: &[u8],
    identifier: &str,
    bundle: Option<Seal<'_>>,
    entitlements: Option<&[u8]>,
    identity: Option<&SigningIdentity>,
    certificate_chain: Option<&Path>,
) -> io::Result<(Vec<u8>, SignResult)> {
    let with_place;
    let (data, location, header) = if let Some(location) = find_signature(data) {
        let blob = &data[location.data_offset..location.data_offset + location.data_size];
        // The first one of a framework for an old system has SHA-1. The new one has SHA-256.
        let header = CodeDirectoryHeader {
            hash_size: 32,
            hash_type: CS_HASHTYPE_SHA256,
            ..read_code_directory(blob)?
        };
        (data, location, header)
    } else {
        let (image, location, header) = add_signature_place(data)?;
        with_place = image;
        (with_place.as_slice(), location, header)
    };
    let code_limit = location.data_offset;

    // With an identity the signature is a real one, not ad-hoc; flagging it
    // ad-hoc makes every consumer treat the CMS as decoration.
    let flags = match identity {
        Some(_) => header.flags & !(CS_LINKER_SIGNED | CS_ADHOC),
        None => (header.flags & !CS_LINKER_SIGNED) | CS_ADHOC,
    };
    let page_size = 1usize << header.page_shift;
    let code_slots = code_limit.div_ceil(page_size) as u32;
    let hash_size = header.hash_size as usize;
    // A real signature names the certificate that made it, and records the team
    // it belongs to; an ad-hoc one has neither.
    let signer_subjects = identity.map(identity_subjects).transpose()?;
    let signer_names = signer_subjects
        .as_ref()
        .map(|(common_name, team)| (common_name.as_str(), team.as_str()));
    let team_id = signer_subjects
        .as_ref()
        .map(|(_, team)| team.clone())
        .unwrap_or_default();
    let requirements = requirements_blob(identifier, signer_names);
    // Older versions have no place for the team, and newer ones have more than is written
    // here.
    let oldest = if team_id.is_empty() { 0 } else { 0x20200 };
    let version = header.version.clamp(oldest, 0x20500);

    // Special slots sit immediately before the code hashes, nearest slot first:
    // -4 entitlements, -3 CodeResources, -2 requirements, -1 Info.plist.
    // The entitlements are sealed as the blob they are stored as — magic and
    // length included — because that is the bytes a verifier hashes.
    let entitlements_blob: Option<Vec<u8>> = match entitlements {
        Some(bytes) if !bytes.is_empty() => {
            let mut wrapper = Vec::with_capacity(bytes.len() + 8);
            wrapper.extend_from_slice(&CSMAGIC_EMBEDDED_ENTITLEMENTS.to_be_bytes());
            wrapper.extend_from_slice(&((bytes.len() + 8) as u32).to_be_bytes());
            wrapper.extend_from_slice(bytes);
            Some(wrapper)
        }
        _ => None,
    };
    // The DER form of the entitlements, which a modern system requires in
    // addition to the XML one: a signature carrying only the XML form is
    // rejected as an unsupported code signature version.
    let der_entitlements_blob: Option<Vec<u8>> = entitlements
        .filter(|bytes| !bytes.is_empty())
        .and_then(crate::cms::der_entitlements)
        .map(|der| {
            let mut wrapper = Vec::with_capacity(der.len() + 8);
            wrapper.extend_from_slice(&CSMAGIC_EMBEDDED_DER_ENTITLEMENTS.to_be_bytes());
            wrapper.extend_from_slice(&((der.len() + 8) as u32).to_be_bytes());
            wrapper.extend_from_slice(&der);
            wrapper
        });

    // Slots are numbered from -1 downwards: Info.plist, requirements, the
    // resource directory, the (unused) application slot, entitlements at -5,
    // then another unused slot and the DER entitlements at -7. They are stored
    // nearest-first, so the lowest slots come first in this vector.
    let mut special_hashes: Vec<[u8; 32]> = Vec::new();
    if let Some(blob) = &der_entitlements_blob {
        special_hashes.push(sha256(blob)); // -7
        special_hashes.push([0u8; 32]); //    -6 unused
        special_hashes.push(sha256(entitlements_blob.as_deref().unwrap_or(&[]))); // -5
        special_hashes.push([0u8; 32]); //    -4 application: unused
    } else if let Some(blob) = &entitlements_blob {
        special_hashes.push(sha256(blob)); // -5
        special_hashes.push([0u8; 32]); //    -4 application: unused
    }
    // Code that is not in a bundle has no resources, and an empty slot for `Info.plist`.
    match bundle {
        Some(it) => special_hashes.push(sha256(it.code_resources)), // -3
        // The hashes have no numbers, so one that is missing moves the ones before it.
        None if !special_hashes.is_empty() => special_hashes.push([0; 32]),
        None => {}
    }
    special_hashes.push(sha256(&requirements));
    special_hashes.push(bundle.map_or([0; 32], |it| sha256(it.info_plist)));
    let n_special = special_hashes.len() as u32;

    let ident = identifier.as_bytes();
    let team = team_id.as_bytes();
    let ident_offset = header_size(version);
    // An ad-hoc signature has no team at all: the field is zero and no string is
    // written. A non-zero offset pointing at an empty string still reads as "this
    // code has a team", which a simulator rejects as a failed validation.
    let team_offset = if team.is_empty() {
        0
    } else {
        ident_offset + ident.len() + 1
    };
    let hash_offset = ident_offset
        + ident.len()
        + 1
        + if team.is_empty() { 0 } else { team.len() + 1 }
        + n_special as usize * hash_size;
    let cd_length = hash_offset + code_slots as usize * hash_size;

    // The blob's size depends on the CMS signature, which covers the code
    // directory, which covers page hashes, which cover the load command that
    // records the blob's size. The loop breaks the circle: patch, hash, sign,
    // and repeat until the size stops changing (the CMS length is stable for a
    // given key, so this converges immediately after the first pass).
    let mut size_guess = location.data_size;
    let mut superblob = Vec::new();
    let mut output = Vec::new();
    // The code directory is rebuilt each pass, since the size it records changes.
    let mut cd;

    for _ in 0..4 {
        output = data[..code_limit].to_vec();
        write_le32(&mut output, location.command_offset + 12, size_guess as u32);
        grow_linkedit(&mut output, size_guess as i64 - location.data_size as i64);

        cd = Vec::with_capacity(cd_length);
        cd.extend_from_slice(&CSMAGIC_CODEDIRECTORY.to_be_bytes());
        cd.extend_from_slice(&(cd_length as u32).to_be_bytes());
        cd.extend_from_slice(&version.to_be_bytes());
        cd.extend_from_slice(&flags.to_be_bytes());
        cd.extend_from_slice(&(hash_offset as u32).to_be_bytes());
        cd.extend_from_slice(&(ident_offset as u32).to_be_bytes());
        cd.extend_from_slice(&n_special.to_be_bytes());
        cd.extend_from_slice(&code_slots.to_be_bytes());
        cd.extend_from_slice(&(code_limit as u32).to_be_bytes());
        cd.push(header.hash_size);
        cd.push(header.hash_type);
        cd.push(header.platform);
        cd.push(header.page_shift);
        cd.extend_from_slice(&0u32.to_be_bytes()); // spare2
        cd.extend_from_slice(&0u32.to_be_bytes()); // scatterOffset
        if version >= 0x20200 {
            // Team identifier: zero for an ad-hoc signature.
            cd.extend_from_slice(&(team_offset as u32).to_be_bytes());
        }
        if version >= 0x20300 {
            cd.extend_from_slice(&0u32.to_be_bytes()); // spare3
            cd.extend_from_slice(&0u64.to_be_bytes()); // codeLimit64
        }
        if version >= 0x20400 {
            cd.extend_from_slice(&header.exec_seg_base.to_be_bytes());
            cd.extend_from_slice(&header.exec_seg_limit.to_be_bytes());
            cd.extend_from_slice(&header.exec_seg_flags.to_be_bytes());
        }
        if version >= 0x20500 {
            cd.extend_from_slice(&header.runtime.to_be_bytes());
            cd.extend_from_slice(&0u32.to_be_bytes()); // preEncryptOffset
        }
        cd.extend_from_slice(ident);
        cd.push(0);
        if !team.is_empty() {
            cd.extend_from_slice(team);
            cd.push(0);
        }
        for hash in &special_hashes {
            cd.extend_from_slice(hash);
        }
        for page in output.chunks(page_size) {
            cd.extend_from_slice(&sha256(page));
        }

        // SuperBlob: code directory, requirements, entitlements, then the CMS
        // signature over the code directory when an identity was given.
        let mut entries: Vec<(u32, Vec<u8>)> = Vec::new();
        entries.push((0, cd.clone()));
        entries.push((CSSLOT_REQUIREMENTS, requirements.clone()));
        if let Some(blob) = &entitlements_blob {
            entries.push((CSSLOT_ENTITLEMENTS, blob.clone()));
        }
        if let Some(blob) = &der_entitlements_blob {
            entries.push((CSSLOT_DER_ENTITLEMENTS, blob.clone()));
        }
        if let Some(identity) = identity {
            let cms_bytes = cms_sign(&cd, identity, certificate_chain)?;
            let mut wrapper = Vec::with_capacity(cms_bytes.len() + 8);
            wrapper.extend_from_slice(&CSMAGIC_BLOBWRAPPER.to_be_bytes());
            wrapper.extend_from_slice(&((cms_bytes.len() + 8) as u32).to_be_bytes());
            wrapper.extend_from_slice(&cms_bytes);
            entries.push((CSSLOT_SIGNATURESLOT, wrapper));
        }

        let super_header = 12 + 8 * entries.len();
        let total: usize = super_header + entries.iter().map(|(_, b)| b.len()).sum::<usize>();
        superblob = Vec::with_capacity(total);
        superblob.extend_from_slice(&CSMAGIC_EMBEDDED_SIGNATURE.to_be_bytes());
        superblob.extend_from_slice(&(total as u32).to_be_bytes());
        superblob.extend_from_slice(&(entries.len() as u32).to_be_bytes());
        let mut offset = super_header;
        for (kind, blob) in &entries {
            superblob.extend_from_slice(&kind.to_be_bytes());
            superblob.extend_from_slice(&(offset as u32).to_be_bytes());
            offset += blob.len();
        }
        for (_, blob) in &entries {
            superblob.extend_from_slice(blob);
        }

        // The segment that holds the signature ends on a 16-byte boundary, as
        // the linker lays it out; leaving it unaligned makes verifiers see the
        // image as modified.
        while superblob.len() % 16 != 0 {
            superblob.push(0);
        }
        let padded = superblob.len();
        if padded == size_guess {
            break;
        }
        size_guess = padded;
    }
    let new_size = superblob.len();

    output.extend_from_slice(&superblob);
    let result = SignResult {
        identifier: identifier.to_string(),
        special_slots: n_special,
        code_slots,
        size: new_size,
    };
    Ok((output, result))
}

fn write_le32(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Update the `__LINKEDIT` segment's `filesize`/`vmsize` by `delta` bytes, so the
/// loader and any verifier agree on where the image ends.
fn grow_linkedit(data: &mut [u8], delta: i64) {
    let linked = load_commands(data).into_iter().find_map(|(command, at)| {
        let segment = Segment::read(data, at)?;
        (segment.name == b"__LINKEDIT").then_some((command, at, segment.file_size))
    });
    let Some((command, at, file_size)) = linked.filter(|_| delta != 0) else {
        return;
    };
    let file_size = file_size.saturating_add_signed(delta);
    // Whole pages of the largest size, as `codesign` does.
    let memory_size = file_size.next_multiple_of(0x4000);
    if command == LC_SEGMENT_64 {
        data[at + 32..at + 40].copy_from_slice(&memory_size.to_le_bytes());
        data[at + 48..at + 56].copy_from_slice(&file_size.to_le_bytes());
    } else {
        write_le32(data, at + 28, memory_size as u32);
        write_le32(data, at + 36, file_size as u32);
    }
}

/// What to say when it is missing.
pub(crate) const NO_OPENSSL: &str =
    "there is no openssl on the PATH; install it (Ubuntu: `apt install openssl`)";

/// Run `openssl`, which does what the Rust here does not: PKCS#12, X.509
/// conversion, RSA, and reading a profile's CMS envelope.
fn openssl(args: &[&str], stdin: Option<&[u8]>) -> io::Result<Vec<u8>> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut command = Command::new("openssl");
    command
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => io::Error::new(error.kind(), NO_OPENSSL),
        _ => io::Error::other(format!("openssl: {error}")),
    })?;
    if let Some(bytes) = stdin {
        let mut stdin = child.stdin.take().expect("stdin is piped");
        match stdin.write_all(bytes) {
            // It stopped before it read them, and says why.
            Err(error) if error.kind() != io::ErrorKind::BrokenPipe => return Err(error),
            _ => {}
        }
    }
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "openssl {} failed: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output.stdout)
}

/// The entitlements a provisioning profile grants, as the XML plist a signature
/// carries. The profile itself is CMS-signed, so it is unwrapped first.
pub fn profile_entitlements(profile: &Path) -> io::Result<Vec<u8>> {
    let plist = openssl(
        &[
            "cms",
            "-verify",
            "-inform",
            "DER",
            "-in",
            &profile.to_string_lossy(),
            "-noverify",
            "-outform",
            "DER",
        ],
        None,
    )?;
    let parsed = if crate::formats::bplist::parse(&plist).is_ok() {
        crate::formats::bplist::parse(&plist)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{e:?}")))?
    } else {
        let text = String::from_utf8_lossy(&plist).into_owned();
        crate::formats::xmlplist::parse(&text)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{e:?}")))?
    };
    let crate::formats::plist::Plist::Dict(dict) = parsed else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "profile is not a dictionary",
        ));
    };
    let Some(entitlements) = dict.get("Entitlements") else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "profile has no entitlements",
        ));
    };
    Ok(crate::formats::xmlplist::to_xml(entitlements).into_bytes())
}

/// Find a provisioning profile for `identifier` on this machine: the newest one
/// that has not expired and grants the app identifier, searching Xcode's
/// per-user profiles and the older system location.
pub fn find_profile(identifier: &str, team: Option<&str>) -> Option<PathBuf> {
    let mut directories: Vec<PathBuf> = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        directories.push(home.join("Library/Developer/Xcode/UserData/Provisioning Profiles"));
        directories.push(home.join("Library/MobileDevice/Provisioning Profiles"));
    }
    find_profile_in(&directories, identifier, team)
}

fn find_profile_in(
    directories: &[PathBuf],
    identifier: &str,
    team: Option<&str>,
) -> Option<PathBuf> {
    let mut candidates: Vec<(i64, PathBuf)> = Vec::new();
    for directory in directories {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("mobileprovision") {
                continue;
            }
            let Ok(granted) = profile_entitlements(&path) else {
                continue;
            };
            if !profile_covers(&granted, identifier) {
                continue;
            }
            if team.is_some_and(|team| team_of(&granted).as_deref() != Some(team)) {
                continue;
            }
            // Prefer the one that lasts longest: a profile that expires soon is
            // the wrong choice for a build that will be installed later.
            let expiry = profile_expiry(&path).unwrap_or(0);
            candidates.push((expiry, path));
        }
    }
    candidates.sort_by_key(|(expiry, _)| *expiry);
    candidates.pop().map(|(_, path)| path)
}

/// The team that a profile with these entitlements is for.
fn team_of(entitlements: &[u8]) -> Option<String> {
    let entitlements = entitlements_dict(entitlements)?;
    let team = entitlements.get("com.apple.developer.team-identifier")?;
    team.as_str_value().map(str::to_string)
}

/// A profile's expiry, from its `ExpirationDate`.
fn profile_expiry(path: &Path) -> Option<i64> {
    let plist = openssl(
        &[
            "cms",
            "-verify",
            "-inform",
            "DER",
            "-in",
            &path.to_string_lossy(),
            "-noverify",
            "-outform",
            "DER",
        ],
        None,
    )
    .ok()?;
    let parsed = if crate::formats::bplist::parse(&plist).is_ok() {
        crate::formats::bplist::parse(&plist).ok()?
    } else {
        crate::formats::xmlplist::parse(&String::from_utf8_lossy(&plist)).ok()?
    };
    let crate::formats::plist::Plist::Dict(dict) = parsed else {
        return None;
    };
    let text = dict.get("ExpirationDate")?.as_str_value()?;
    // 2027-11-22T16:16:20Z
    let (date, time) = text.split_once('T')?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: i64 = date_parts.next()?.parse().ok()?;
    let day: i64 = date_parts.next()?.parse().ok()?;
    let mut time_parts = time.trim_end_matches('Z').split(':');
    let hour: i64 = time_parts.next()?.parse().ok()?;
    let minute: i64 = time_parts.next()?.parse().ok()?;
    let second: i64 = time_parts.next()?.parse().ok()?;
    Some(days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second)
}

/// The entitlements a signature carries for a target without an entitlements
/// file.
///
/// The profile grants a set, but only these describe what the app *asks* for.
/// Copying the profile's whole grant verbatim embeds capabilities the app never
/// requested — and a wildcard `keychain-access-groups` among them makes a
/// device reject the bundle for invalid entitlements.
pub fn resolve_entitlements(plist: &[u8], identifier: &str) -> Vec<u8> {
    let Ok(crate::formats::plist::Plist::Dict(granted)) =
        crate::formats::xmlplist::parse(&String::from_utf8_lossy(plist))
    else {
        return plist.to_vec();
    };

    let mut selected = crate::formats::plist::PlistDict::from_entries(Vec::new());
    for key in [
        "application-identifier",
        "com.apple.developer.team-identifier",
        "get-task-allow",
        // Only a profile for the App Store has it, and TestFlight takes no app without it.
        "beta-reports-active",
    ] {
        let Some(value) = granted.get(key) else {
            continue;
        };
        let value = match (key, value) {
            // A team profile grants `<team>.*`; the signature must name the app.
            ("application-identifier", crate::formats::plist::Plist::String(text)) => {
                match text.split_once('.') {
                    Some((team, "*")) => {
                        crate::formats::plist::Plist::String(format!("{team}.{identifier}"))
                    }
                    _ => value.clone(),
                }
            }
            _ => value.clone(),
        };
        selected.insert(key, value);
    }
    if selected.is_empty() {
        return plist.to_vec();
    }
    crate::formats::xmlplist::to_xml(&crate::formats::plist::Plist::Dict(selected)).into_bytes()
}

fn entitlements_dict(xml: &[u8]) -> Option<crate::formats::plist::PlistDict> {
    match crate::formats::plist::parse_any(xml).ok()? {
        crate::formats::plist::Plist::Dict(dict) => Some(dict),
        _ => None,
    }
}

/// The entitlements of an app, with what the profile says about who it is. As in Xcode, a
/// project does not have to name the team.
fn with_identity(own: &[u8], granted: &[u8]) -> Vec<u8> {
    let (Some(mut own), Some(granted)) = (entitlements_dict(own), entitlements_dict(granted))
    else {
        return own.to_vec();
    };
    for (key, value) in granted.entries() {
        if key != "get-task-allow" || own.get(key).is_none() {
            own.insert(key, value.clone());
        }
    }
    crate::formats::xmlplist::to_xml(&crate::formats::plist::Plist::Dict(own)).into_bytes()
}

/// Whether an entitlement is only for a Mac: one of its sandbox or of its hardened runtime. An app
/// for both systems often has one file with all of them. No profile for iOS has these, so a device
/// refuses an app that asks for one. Xcode 27.2 leaves them out. It has a list of what it keeps, which
/// nobody describes, so a name that is not here stays and gets the warning about the profile.
fn is_for_a_mac(key: &str) -> bool {
    const NAMES: [&str; 15] = [
        "app-sandbox",
        "automation.apple-events",
        "cs.allow-dyld-environment-variables",
        "cs.allow-jit",
        "cs.allow-unsigned-executable-memory",
        "cs.debugger",
        "cs.disable-executable-page-protection",
        "cs.disable-library-validation",
        "get-task-allow",
        "hypervisor",
        "inherit",
        "print",
        "scripting-targets",
        "smartcard",
        "virtualization",
    ];
    const GROUPS: [&str; 6] = [
        "assets.",
        "device.",
        "files.",
        "network.",
        "personal-information.",
        "temporary-exception.",
    ];
    key.strip_prefix("com.apple.security.")
        .is_some_and(|name| NAMES.contains(&name) || GROUPS.iter().any(|it| name.starts_with(it)))
}

/// The entitlements that Xcode gives an app for iOS, of the ones that the project names.
fn for_ios(own: Vec<u8>) -> Vec<u8> {
    let Some(mut all) = entitlements_dict(&own) else {
        return own;
    };
    all.entries_mut().retain(|(key, _)| !is_for_a_mac(key));
    crate::formats::xmlplist::to_xml(&crate::formats::plist::Plist::Dict(all)).into_bytes()
}

/// The entitlements of an app that its profile does not have.
fn not_granted(own: &[u8], profile: &[u8]) -> Vec<String> {
    let (Some(own), Some(profile)) = (entitlements_dict(own), entitlements_dict(profile)) else {
        return Vec::new();
    };
    let missing = own
        .entries()
        .iter()
        .filter(|(key, _)| profile.get(key).is_none());
    missing.map(|(key, _)| key.to_string()).collect()
}

/// The entitlements in the signature of a program.
pub fn entitlements_of(program: &[u8]) -> Option<Vec<u8>> {
    let slices = slices(program).ok()?;
    let image = slices.map_or(program, |it| it[0].image);
    let location = find_signature(image)?;
    let blob = image.get(location.data_offset..location.data_offset + location.data_size)?;
    let (entries, _) = blob.get(12..)?.as_chunks::<8>();
    let entry = entries
        .iter()
        .take(be32(blob, 8) as usize)
        .find(|it| be32(*it, 0) == CSSLOT_ENTITLEMENTS)?;
    let part = blob.get(be32(entry, 4) as usize..)?;
    let length = be32(part.get(..8)?, 4) as usize;
    part.get(8..length).map(<[u8]>::to_vec)
}

/// The hash that names the signature of each architecture of a program. Nothing for a program
/// without a signature.
pub(crate) fn code_hashes(program: &[u8]) -> Option<Vec<String>> {
    let hash = |image: &[u8]| {
        let location = find_signature(image)?;
        let blob = image.get(location.data_offset..location.data_offset + location.data_size)?;
        let (entries, _) = blob.get(12..)?.as_chunks::<8>();
        let entry = entries.first()?;
        let directory = blob.get(be32(entry, 4) as usize..)?;
        let directory = directory.get(..be32(directory.get(..8)?, 4) as usize)?;
        // The system keeps 20 bytes of each hash.
        let hash = &sha256(directory)[..20];
        Some(hash.iter().map(|it| format!("{it:02x}")).collect())
    };
    match slices(program).ok()? {
        Some(mut slices) => {
            // `codesign` begins with the processor of the Mac.
            slices.sort_by_key(|it| be32(it.processor, 0) != CPU_TYPE_ARM64);
            slices.iter().map(|it| hash(it.image)).collect()
        }
        None => Some(vec![hash(program)?]),
    }
}

/// The processors that a program is for, as `ARCHS` names them. Nothing for a file that is not
/// for an Apple system.
pub fn architectures_of(program: &[u8]) -> Vec<&'static str> {
    let types: Vec<u32> = match slices(program) {
        Ok(Some(slices)) => slices.iter().map(|it| be32(it.processor, 0)).collect(),
        _ if program.len() >= 8 && le32(program, 0) == 0xfeed_facf => vec![le32(program, 4)],
        _ => Vec::new(),
    };
    let named = types.into_iter().filter_map(|it| match it {
        CPU_TYPE_ARM64 => Some("arm64"),
        CPU_TYPE_X86_64 => Some("x86_64"),
        _ => None,
    });
    named.collect()
}

/// Whether a profile may be installed on `udid`, and whether it carries the app
/// identifier the bundle uses.
pub fn profile_covers(entitlements_plist: &[u8], identifier: &str) -> bool {
    let text = String::from_utf8_lossy(entitlements_plist);
    // application-identifier is "<team>.<bundle id>", possibly with a wildcard.
    let Some(start) = text.find("<key>application-identifier</key>") else {
        return false;
    };
    let rest = &text[start..];
    let Some(value_start) = rest.find("<string>") else {
        return false;
    };
    let after = &rest[value_start + "<string>".len()..];
    let Some(value_end) = after.find("</string>") else {
        return false;
    };
    let app_id = &after[..value_end];
    let bundle = app_id.split_once('.').map(|(_, b)| b).unwrap_or(app_id);
    bundle == "*" || bundle == identifier
}

/// The subject fields of the identity's certificate that a signature records:
/// the leaf's common name (named in the designated requirement) and its
/// organisational unit, which is the team identifier.
pub fn identity_subjects(identity: &SigningIdentity) -> io::Result<(String, String)> {
    let folder = PrivateFolder::new("cert")?;
    let material = identity.choose(&folder)?;
    let out = openssl(
        &[
            "x509",
            "-in",
            &material.certificate.to_string_lossy(),
            "-noout",
            "-subject",
            // One field on each line, because a name can have a comma.
            "-nameopt",
            "sep_multiline,sname,utf8",
        ],
        None,
    )?;
    let text = String::from_utf8_lossy(&out).into_owned();
    let field = |name: &str| -> Option<String> {
        let mut lines = text.lines().map(str::trim);
        lines.find_map(|line| line.strip_prefix(&format!("{name}=")).map(str::to_string))
    };
    let name = field("CN").ok_or_else(|| identity.problem("its certificate has no name"))?;
    Ok((name, field("OU").unwrap_or_default()))
}

/// Sign `code_directory` with `identity`, producing the detached CMS blob a
/// device checks.
///
/// The signature structure is assembled here rather than by `openssl cms`,
/// whose output Apple's verifier does not accept ([`crate::cms`] says which
/// attributes it does). openssl still does the two things it is good at: reading
/// the PKCS#12 (Apple's exports are RC2, hence `-legacy`) and the RSA operation
/// over the attributes.
pub fn cms_sign(
    code_directory: &[u8],
    identity: &SigningIdentity,
    certificate_chain: Option<&Path>,
) -> io::Result<Vec<u8>> {
    let folder = PrivateFolder::new("cms")?;
    let dir = &folder.0;
    let leaf_der = dir.join("leaf.der");
    let attributes = dir.join("attrs.der");
    let signature = dir.join("sig.bin");

    // The bundle may hold years of certificates; take the one that is still
    // valid, with its own key.
    let material = identity.choose(&folder)?;

    let leaf_pem_text = material.certificate.to_string_lossy().into_owned();
    let leaf_der_text = leaf_der.to_string_lossy().into_owned();
    openssl(
        &[
            "x509",
            "-in",
            &leaf_pem_text,
            "-outform",
            "DER",
            "-out",
            &leaf_der_text,
        ],
        None,
    )?;
    let leaf_bytes = fs::read(&leaf_der)?;

    // Intermediates travel with the signature; the root is already trusted by
    // the verifier, but Apple's own signatures carry it too. Only certificates
    // that can actually be an issuer of the leaf are kept: a keychain can hold
    // several generations of the same intermediate, and signing with the wrong
    // one produces a bundle that fails verification for reasons nothing prints.
    let mut chain_der: Vec<Vec<u8>> = Vec::new();
    if let Some(chain_path) = certificate_chain {
        let pem = fs::read_to_string(chain_path)?;
        chain_der = certificates(&pem)?;
        let issuers = issuing_chain(&leaf_bytes, &chain_der);
        if !issuers.is_empty() {
            chain_der = issuers;
        }
    }

    let cd_hash = sha256(code_directory);
    let signing_time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let params = crate::cms::SignedDataParams {
        code_directory_hash: &cd_hash,
        leaf_der: &leaf_bytes,
        chain_der: &chain_der,
        signature: &[], // filled in after signing the attributes
        signing_time,
    };
    let attrs = crate::cms::signed_attributes(&params);
    fs::write(&attributes, &attrs)?;

    // RSA PKCS#1 v1.5 over the attributes, SHA-256.
    let attrs_text = attributes.to_string_lossy().into_owned();
    let sig_text = signature.to_string_lossy().into_owned();
    let key_text = material.key.to_string_lossy().into_owned();
    openssl(
        &[
            "dgst",
            "-sha256",
            "-sign",
            &key_text,
            "-out",
            &sig_text,
            &attrs_text,
        ],
        None,
    )?;
    let signature_bytes = fs::read(&signature)?;

    let params = crate::cms::SignedDataParams {
        signature: &signature_bytes,
        ..params
    };
    let signed_data = crate::cms::build_signed_data(&params)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "could not build SignedData"))?;
    Ok(signed_data)
}

/// The certificates of a PEM file, in DER.
fn certificates(pem: &str) -> io::Result<Vec<Vec<u8>>> {
    let one = |pem: &String| openssl(&["x509", "-outform", "DER"], Some(pem.as_bytes()));
    split_pem(pem, "CERTIFICATE").iter().map(one).collect()
}

/// Whether another certificate issued this one, and it is not in the chain.
fn lacks_its_issuer(leaf: &[u8], chain: &[Vec<u8>]) -> bool {
    crate::cms::issuer_name(leaf) != crate::cms::subject_name(leaf)
        && issuing_chain(leaf, chain).is_empty()
}

/// The certificates among `candidates` that issued `leaf`: its issuer, that
/// one's issuer, and so on up to the root.
fn issuing_chain(leaf: &[u8], candidates: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut chain: Vec<Vec<u8>> = Vec::new();
    let mut issuer = crate::cms::issuer_name(leaf);
    while let Some(name) = issuer {
        let Some(next) = candidates.iter().find(|cert| {
            !chain.contains(cert) && crate::cms::subject_name(cert).as_ref() == Some(&name)
        }) else {
            break;
        };
        issuer = crate::cms::issuer_name(next);
        chain.push(next.clone());
    }
    chain
}

/// Sign an app or an extension that asks for these entitlements.
pub(crate) fn sign_app(
    bundle: &Path,
    executable_name: &str,
    identifier: &str,
    entitlements: Option<Vec<u8>>,
    options: &SignOptions,
) -> io::Result<SignResult> {
    let simulator = options.is_for_simulator();
    // A simulator build has no profile, and its signature has an empty list of entitlements: a
    // restricted entitlement without a profile behind it is exactly what the simulator refuses
    // to launch. The program has a section with the real ones.
    const NONE: &[u8] = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
        \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
        <plist version=\"1.0\">\n<dict/>\n</plist>\n";
    let mut entitlements = entitlements.map(|own| {
        if simulator {
            NONE.to_vec()
        } else {
            for_ios(own)
        }
    });

    // With no profile given, find one that grants this bundle identifier.
    let profile = match &options.profile {
        _ if simulator => None,
        Some(path) => Some(path.clone()),
        None => find_profile(identifier, options.team.as_deref()),
    };
    // A development profile travels inside the bundle, so it is copied in (and
    // sealed) before the resource envelope is computed.
    if let Some(profile) = profile {
        let embedded = bundle.join("embedded.mobileprovision");
        fs::copy(&profile, &embedded)?;
        let all = profile_entitlements(&profile)?;
        let granted = resolve_entitlements(&all, identifier);
        if !profile_covers(&granted, identifier) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "profile {} does not grant {}",
                    profile.display(),
                    identifier
                ),
            ));
        }
        entitlements = Some(match entitlements {
            Some(own) => {
                for key in not_granted(&own, &all) {
                    eprintln!(
                        "warning: the profile {} does not have the entitlement {key}: a device \
                         does not install the app",
                        profile.display()
                    );
                }
                with_identity(&own, &granted)
            }
            None => granted,
        });
    }

    if let Some(identity) = &options.identity {
        let folder = PrivateFolder::new("expiry")?;
        let material = identity.choose(&folder)?;
        let leaf = certificates(&fs::read_to_string(&material.certificate)?)?;
        let chain = match &options.certificate_chain {
            Some(chain) => certificates(&fs::read_to_string(chain)?)?,
            None => Vec::new(),
        };
        if leaf.iter().any(|leaf| lacks_its_issuer(leaf, &chain)) {
            eprintln!(
                "paron: warning: the certificate of Apple that issued yours is not in \
                 --certificate-chain; a device or the App Store can refuse the app"
            );
        }
        if let Some(expiry) = material.expires {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            if now > expiry {
                eprintln!(
                    "paron: warning: the signing certificate expired {} day(s) ago; \
                     a device will refuse the app with \"the identity used to sign \
                     the executable is no longer valid\"",
                    (now - expiry) / 86_400
                );
            }
        }
    }

    seal_bundle(
        bundle,
        executable_name,
        identifier,
        entitlements.as_deref(),
        options,
    )
}

/// Sign a framework. It has no entitlements and no profile: those are for the app that
/// loads it.
pub fn sign_framework(
    bundle: &Path,
    executable_name: &str,
    identifier: &str,
    options: &SignOptions,
) -> io::Result<SignResult> {
    seal_bundle(bundle, executable_name, identifier, None, options)
}

/// Sign a dynamic library that is not in a framework.
pub fn sign_library(library: &Path, options: &SignOptions) -> io::Result<SignResult> {
    sign_file(library, None, options)
}

/// Sign a library or a program that is a file on its own.
pub(crate) fn sign_file(
    file: &Path,
    entitlements: Option<&[u8]>,
    options: &SignOptions,
) -> io::Result<SignResult> {
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    // `codesign` makes a name that is not one of a bundle different for each file, when
    // there is no certificate to tell them apart.
    let unique = match uuid(&fs::read(file)?) {
        Some(uuid) if options.identity.is_none() && !name.contains('.') => {
            let bytes = b"UUID".iter().chain(&uuid);
            format!(
                "-{}",
                bytes.map(|it| format!("{it:02x}")).collect::<String>()
            )
        }
        _ => String::new(),
    };
    sign_executable(
        file,
        &format!("{name}{unique}"),
        None,
        entitlements,
        options.identity.as_ref(),
        options.certificate_chain.as_deref(),
    )
}

/// Write the list of the files in a bundle, and sign its executable.
fn seal_bundle(
    bundle: &Path,
    executable_name: &str,
    identifier: &str,
    entitlements: Option<&[u8]>,
    options: &SignOptions,
) -> io::Result<SignResult> {
    let files = sealed_files(bundle, executable_name)?;
    let info_plist = fs::read(bundle.join("Info.plist"))?;
    let code_resources = write_code_resources(bundle, &files, &info_plist)?;
    let executable: PathBuf = bundle.join(executable_name);
    sign_executable(
        &executable,
        identifier,
        Some(Seal {
            info_plist: &info_plist,
            code_resources: &code_resources,
        }),
        entitlements,
        options.identity.as_ref(),
        options.certificate_chain.as_deref(),
    )
}

/// The `CFBundleIdentifier` in a bundle's `Info.plist`, if it has one.
pub fn bundle_identifier(info_plist: &Path) -> Option<String> {
    let bytes = fs::read(info_plist).ok()?;
    match crate::formats::plist::parse_any(&bytes).ok()? {
        crate::formats::plist::Plist::Dict(dict) => match dict.get("CFBundleIdentifier")? {
            crate::formats::plist::Plist::String(value) => Some(value.clone()),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn the_profile_says_who_an_app_with_its_own_entitlements_is() {
        let xml = |keys: &str| format!("<plist version=\"1.0\"><dict>{keys}</dict></plist>");
        let own = xml("<key>application-identifier</key><string>com.a</string>\
             <key>get-task-allow</key><false/><key>aps-environment</key><string>x</string>");
        let granted = xml("<key>application-identifier</key><string>T.com.a</string>\
             <key>get-task-allow</key><true/>");
        let all = with_identity(own.as_bytes(), granted.as_bytes());
        let all = entitlements_dict(&all).unwrap();
        let text = |key: &str| all.get(key).and_then(|it| it.as_str_value());
        assert_eq!(text("application-identifier"), Some("T.com.a"));
        assert_eq!(text("aps-environment"), Some("x"));
        assert_eq!(
            all.get("get-task-allow"),
            Some(&crate::formats::plist::Plist::Bool(false))
        );
        assert_eq!(
            not_granted(own.as_bytes(), granted.as_bytes()),
            ["aps-environment"]
        );
    }

    #[test]
    fn an_app_for_ios_asks_for_nothing_of_a_mac() {
        // What an app for a device has in its signature, after Xcode 27.2 built and signed it.
        let kept = [
            "application-identifier",
            "aps-environment",
            "com.apple.developer.healthkit",
            "com.apple.security.application-groups",
            "com.apple.security.cs.jit-write-allowlist",
            "com.apple.security.exception.files.absolute-path.read-only",
            "com.apple.security.hardened-process",
            "com.apple.security.hardened-process.hardened-heap",
            "com.apple.security.system-groups",
        ];
        let left_out = [
            "com.apple.security.app-sandbox",
            "com.apple.security.assets.pictures.read-write",
            "com.apple.security.cs.allow-jit",
            "com.apple.security.device.camera",
            "com.apple.security.files.user-selected.read-only",
            "com.apple.security.get-task-allow",
            "com.apple.security.network.client",
            "com.apple.security.personal-information.location",
            "com.apple.security.print",
            "com.apple.security.temporary-exception.mach-lookup.global-name",
        ];
        let keys = kept.iter().chain(&left_out);
        let keys: String = keys.map(|it| format!("<key>{it}</key><true/>")).collect();
        let own = format!("<plist version=\"1.0\"><dict>{keys}</dict></plist>");
        let found = entitlements_dict(&for_ios(own.into_bytes())).unwrap();
        assert_eq!(found.keys(), kept);
    }

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn sha1_matches_known_vectors() {
        assert_eq!(hex(&sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(
            hex(&sha1(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex(&sha1(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
    }

    #[test]
    fn base64_matches_the_usual_encoding() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    fn temp_bundle(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paron_sign_{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sealed_files_skip_the_executable_info_plist_and_signature() {
        let bundle = temp_bundle("sealed");
        fs::write(bundle.join("App"), b"binary").unwrap();
        fs::write(bundle.join("Info.plist"), b"plist").unwrap();
        fs::write(bundle.join("data.txt"), b"hello").unwrap();
        fs::create_dir_all(bundle.join("nested")).unwrap();
        fs::write(bundle.join("nested/deep.bin"), b"x").unwrap();
        fs::create_dir_all(bundle.join("_CodeSignature")).unwrap();
        fs::write(bundle.join("_CodeSignature/CodeResources"), b"old").unwrap();

        let files = sealed_files(&bundle, "App").unwrap();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, vec!["data.txt", "nested/deep.bin"]);
        assert_eq!(hex(&files[0].hash), hex(&sha256(b"hello")));
    }

    #[test]
    fn code_resources_lists_hashes_of_bundle_files() {
        let bundle = temp_bundle("resources");
        fs::write(bundle.join("App"), b"binary").unwrap();
        fs::write(bundle.join("Info.plist"), b"plist").unwrap();
        fs::write(
            bundle.join("greeting.txt"),
            b"hello from a bundle resource\n",
        )
        .unwrap();
        fs::write(bundle.join("PkgInfo"), b"APPL????").unwrap();
        for language in ["nl", "Base"] {
            let folder = bundle.join(format!("{language}.lproj"));
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("a.strings"), b"x").unwrap();
        }

        let files = sealed_files(&bundle, "App").unwrap();
        let plist = fs::read(bundle.join("Info.plist")).unwrap();
        let bytes = write_code_resources(&bundle, &files, &plist).unwrap();
        let text = String::from_utf8(bytes).unwrap();

        assert!(text.contains("<key>files</key>"));
        assert!(text.contains("<key>files2</key>"));
        assert!(text.contains("<key>rules</key>"));
        assert!(text.contains("<key>rules2</key>"));
        assert!(text.contains("<key>greeting.txt</key>"));
        assert!(text.contains("<key>hash2</key>"));
        assert!(!text.contains("<key>App</key>"));
        // Info.plist appears only in the v1 seal; the v2 seal leaves it to the
        // code directory's special slot, which is why it is omitted from files2.
        assert_eq!(text.matches("<key>Info.plist</key>").count(), 1);
        // The file PkgInfo too, and here the rules of the v2 seal say so.
        assert_eq!(text.matches("<key>PkgInfo</key>").count(), 1);
        // Only the language that is not the base can be removed: once in each seal.
        assert_eq!(text.matches("<key>nl.lproj/a.strings</key>").count(), 2);
        assert_eq!(text.matches("<key>Base.lproj/a.strings</key>").count(), 2);
        let (seals, _) = text.split_once("<key>rules</key>").unwrap();
        assert_eq!(seals.matches("<key>optional</key>").count(), 2);
        assert!(bundle.join("_CodeSignature/CodeResources").exists());
    }

    #[test]
    fn bundle_identifier_is_read_from_the_plist() {
        let dir = temp_bundle("identifier");
        let plist = dir.join("Info.plist");
        fs::write(
            &plist,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n<key>CFBundleIdentifier</key>\n<string>com.acme.app</string>\n</dict>\n</plist>\n",
        )
        .unwrap();
        assert_eq!(bundle_identifier(&plist).as_deref(), Some("com.acme.app"));
    }

    /// Code for a processor with this number: a header, a `LC_UUID`, and a
    /// `LC_CODE_SIGNATURE` whose data is at the end.
    pub(crate) fn code(processor: u32) -> Vec<u8> {
        code_with_directory(processor, 0x20100, &[])
    }

    /// The code with a code directory of this version, which has `more` after the fields
    /// that all versions have.
    fn code_with_directory(processor: u32, version: u32, more: &[u32]) -> Vec<u8> {
        let directory_size = 48 + 4 * more.len() as u32;
        let segment = 72;
        let commands = segment + 24 + 16;
        let end = 32 + commands + 64;
        let mut words = vec![0xfeed_facf, processor, 0, 6, 3, commands, 0, 0];
        words.extend([0x19, segment]);
        words.extend([u32::from_le_bytes(*b"__LI"), u32::from_le_bytes(*b"NKED")]);
        words.extend([u32::from_le_bytes(*b"IT\0\0"), 0]);
        words.extend([0, 0, 0, 0, 0, 0, end, 0, 0, 0, 0, 0]);
        words.extend([LC_UUID, 24, processor, 2, 3, 4]);
        words.extend([LC_CODE_SIGNATURE, 16, end, 20 + directory_size]);
        let mut data: Vec<u8> = words.iter().flat_map(|it| it.to_le_bytes()).collect();
        assert_eq!(data.len(), (32 + commands) as usize);
        data.resize(end as usize, 0x90);
        // A signature as a linker leaves it, with pages of 4096 bytes.
        let signature = [CSMAGIC_EMBEDDED_SIGNATURE, 20 + directory_size, 1, 0, 20];
        let directory = [CSMAGIC_CODEDIRECTORY, directory_size, version, CS_ADHOC];
        let rest = [0, 0, 0, 0, end, 0x2002_000c, 0, 0];
        let words = signature.iter().chain(&directory).chain(&rest).chain(more);
        data.extend(words.flat_map(|it| it.to_be_bytes()));
        data
    }

    #[test]
    fn only_this_user_can_open_the_folder_of_a_key() {
        use std::os::unix::fs::PermissionsExt;

        let folder = PrivateFolder::new("test").unwrap();
        let path = folder.0.clone();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        fs::write(path.join("key.pem"), "a key").unwrap();
        assert_ne!(PrivateFolder::new("test").unwrap().0, path);
        drop(folder);
        assert!(!path.exists());
    }

    #[test]
    fn a_damaged_signature_has_no_entitlements() {
        // One entry, whose place is the last byte of the signature.
        let numbers = [
            CSMAGIC_EMBEDDED_SIGNATURE,
            24,
            1,
            CSSLOT_ENTITLEMENTS,
            23,
            0,
        ];
        let blob: Vec<u8> = numbers.iter().flat_map(|it| it.to_be_bytes()).collect();
        let mut program = vec![0; 48];
        let command = [LC_CODE_SIGNATURE, 16, 48, blob.len() as u32];
        for (at, number) in [(0, 0xfeed_facf), (16, 1)]
            .into_iter()
            .chain((32..).step_by(4).zip(command))
        {
            program[at..at + 4].copy_from_slice(&u32::to_le_bytes(number));
        }
        program.extend(blob);
        assert!(find_signature(&program).is_some());
        assert_eq!(entitlements_of(&program), None);
    }

    #[test]
    fn each_part_of_a_universal_library_is_signed() {
        let dir = temp_bundle("universal");
        let library = dir.join("Kit.dylib");
        // The type of the processor, and a subtype.
        let slices = [0x0100_0007, CPU_TYPE_ARM64].map(|it| {
            let processor = u64::from(it) << 32;
            (processor.to_be_bytes(), code(it))
        });
        let parts: Vec<(FatSlice<'_>, Vec<u8>)> = slices
            .iter()
            .map(|(processor, image)| {
                let slice = FatSlice {
                    processor,
                    alignment: 14,
                    start: 0,
                    image,
                };
                (slice, image.clone())
            })
            .collect();
        fs::write(&library, universal(&parts)).unwrap();
        assert!(!is_static_library(&library).unwrap());

        let program = fs::read(&library).unwrap();
        assert_eq!(architectures_of(&program), ["x86_64", "arm64"]);
        assert_eq!(places_of_slices(&program).unwrap().len(), 2);
        places_of_slices(&0xcafe_babf_u32.to_be_bytes()).unwrap_err();
        assert_eq!(architectures_of(&code(CPU_TYPE_ARM64)), ["arm64"]);
        assert!(architectures_of(b"\x7fELF and more").is_empty());

        let result = sign_library(&library, &SignOptions::default()).unwrap();
        // `UUID` and the number of the binary, as `codesign` does.
        assert_eq!(
            result.identifier,
            "Kit-555549440c000001020000000300000004000000"
        );
        // The requirements, and nothing for an `Info.plist`.
        assert_eq!(result.special_slots, 2);
        let signed = fs::read(&library).unwrap();
        let after = super::slices(&signed).unwrap().expect("two parts");
        assert_eq!(after.len(), 2);
        // The same in each run, with Apple's processor first.
        let hashes = code_hashes(&signed).unwrap();
        assert_eq!(hashes.len(), 2);
        assert_eq!(hashes[..1], code_hashes(after[1].image).unwrap());
        // `CDHash` of `codesign -d -vvv --architecture arm64`, and of the same for `x86_64`.
        assert_eq!(
            hashes,
            [
                "0d7eecfda3a3e9f178c193719880145e4c964274",
                "ed78d9ae911427e4c07e6d4e54e37dce7bee1b46",
            ]
        );
        sign_library(&library, &SignOptions::default()).unwrap();
        assert_eq!(code_hashes(&fs::read(&library).unwrap()).unwrap(), hashes);
        assert_eq!(code_hashes(b"no program"), None);
        for slice in after {
            let start = slice.image.as_ptr() as usize - signed.as_ptr() as usize;
            assert_eq!(start % (1 << 14), 0);
            let place = find_signature(slice.image).expect("a signature");
            assert_eq!(be32(slice.image, place.data_offset), 0xfade_0cc0);
        }
    }

    #[test]
    fn a_program_without_an_app_keeps_its_entitlements() {
        let dir = temp_bundle("program");
        let program = dir.join("greet");
        fs::write(&program, code(CPU_TYPE_ARM64)).unwrap();
        let own = b"<plist version=\"1.0\"><dict><key>get-task-allow</key><true/></dict></plist>";
        let result = sign_file(&program, Some(own), &SignOptions::default()).unwrap();
        assert_eq!(entitlements_of(&fs::read(&program).unwrap()).unwrap(), own);
        // As the `codesign` of Apple has them. It does not take another number.
        assert_eq!(result.special_slots, 7);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_static_library_is_known_by_its_first_bytes() {
        let dir = temp_bundle("archive");
        let library = dir.join("Part");
        fs::write(&library, b"!<arch>\nrest of it").unwrap();
        assert!(is_static_library(&library).unwrap());
        // A damaged universal binary is neither.
        fs::write(&library, [0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 1]).unwrap();
        assert!(!is_static_library(&library).unwrap());
    }

    #[test]
    fn a_signature_past_the_end_of_the_file_is_none() {
        let library = temp_bundle("cut_off").join("Kit.dylib");
        let mut data = code(CPU_TYPE_ARM64);
        data.pop();
        fs::write(&library, data).unwrap();
        sign_library(&library, &SignOptions::default()).unwrap_err();
        // A command at the end of the file without the place of the signature.
        let words = [
            0xfeed_facf,
            CPU_TYPE_ARM64,
            0,
            6,
            1,
            8,
            0,
            0,
            LC_CODE_SIGNATURE,
            8,
        ];
        let data: Vec<u8> = words.iter().flat_map(|it| it.to_le_bytes()).collect();
        fs::write(&library, data).unwrap();
    }

    #[test]
    fn a_signature_keeps_the_version_of_the_hardened_runtime() {
        let library = temp_bundle("runtime").join("Kit.dylib");
        let mut more = [0; 12];
        more[10] = 0x1b_0200;
        // The version after the one with the runtime has more fields, which are left out.
        for version in [0x20500, 0x20600] {
            let data = code_with_directory(CPU_TYPE_ARM64, version, &more);
            fs::write(&library, data).unwrap();
            sign_library(&library, &SignOptions::default()).unwrap();
            let signed = fs::read(&library).unwrap();
            let place = find_signature(&signed).expect("a signature");
            let blob = &signed[place.data_offset..];
            let directory = &blob[be32(blob, 16) as usize..];
            assert_eq!(be32(directory, 8), 0x20500);
            assert_eq!(be32(directory, 88), 0x1b_0200);
            assert_eq!(be32(directory, 20), 96);
            assert!(directory[96..].starts_with(b"Kit-"));
        }
    }

    /// Make `key.pem` and a certificate that is valid for some days, and return the certificate.
    fn certificate(dir: &Path, name: &str, days: &str) -> String {
        let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
        let (key, out, subject) = (path("key.pem"), path("cert.pem"), format!("/CN={name}"));
        let kind = ["req", "-x509", "-newkey", "rsa:2048", "-nodes"];
        let options = ["-days", days, "-subj", &subject];
        let files = ["-keyout", &key, "-out", &out];
        openssl(&[&kind[..], &options, &files].concat(), None).unwrap();
        fs::read_to_string(out).unwrap()
    }

    #[test]
    fn the_certificate_that_lasts_longest_signs() {
        let dir = temp_bundle("newest");
        let mut all = ["2", "9", "4"].map(|days| certificate(&dir, days, days));
        let longest = all[1].clone();
        for _ in 0..all.len() {
            all.rotate_left(1);
            let (_, path) = newest(&all, &dir).unwrap().unwrap();
            assert_eq!(fs::read_to_string(path).unwrap(), longest);
        }
        assert_eq!(newest(&[], &dir).unwrap(), None);
    }

    /// Another team can be in a profile too, such as in the groups for a keychain.
    #[test]
    fn a_profile_is_for_exactly_the_team() {
        let dir = temp_bundle("profiles");
        certificate(&dir, "Test", "2");
        let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
        let text = "<plist version=\"1.0\"><dict><key>Entitlements</key><dict>\
             <key>application-identifier</key><string>VWXYZ67890.*</string>\
             <key>com.apple.developer.team-identifier</key><string>VWXYZ67890</string>\
             <key>keychain-access-groups</key><array><string>ABCDE12345.*</string></array>\
             </dict></dict></plist>";
        fs::write(dir.join("profile.plist"), text).unwrap();
        let (source, profile) = (path("profile.plist"), path("me.mobileprovision"));
        let (signer, key) = (path("cert.pem"), path("key.pem"));
        let kind = ["cms", "-sign", "-binary", "-nodetach", "-outform", "DER"];
        let files = ["-in", &source, "-out", &profile];
        let signer = ["-signer", &signer, "-inkey", &key];
        openssl(&[&kind[..], &files, &signer].concat(), None).unwrap();

        let folders = [dir];
        let find = |team| find_profile_in(&folders, "com.example.app", team);
        let found = Some(PathBuf::from(profile));
        assert_eq!(find(Some("VWXYZ67890")), found);
        assert_eq!(find(None), found);
        assert_eq!(find(Some("ABCDE12345")), None);
        assert_eq!(find(Some("VWXYZ")), None);
    }

    /// `openssl` reads only the first line of its input, and at most 1023 bytes of it.
    #[test]
    fn a_password_that_openssl_cannot_read_has_its_own_message() {
        for password in ["a\nb".to_string(), "x".repeat(1024)] {
            let identity = SigningIdentity::parse(&format!("me.p12:{password}"));
            let error = identity_subjects(&identity).unwrap_err().to_string();
            assert!(error.contains("one line of at most 1023 bytes"), "{error}");
        }
    }

    /// The code directory of `code` is of a version that has no place for a team.
    #[test]
    fn an_old_signature_gets_a_place_for_the_team() {
        let dir = temp_bundle("team");
        let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
        let (key, certificate, p12) = (path("key.pem"), path("cert.pem"), path("id.p12"));
        let request = [
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "2",
            "-subj",
            "/CN=Test, Signer/OU=ABCDE12345",
            "-keyout",
            &key,
            "-out",
            &certificate,
        ];
        openssl(&request, None).unwrap();
        let export = [
            "pkcs12",
            "-export",
            "-inkey",
            &key,
            "-in",
            &certificate,
            "-out",
            &p12,
            "-passout",
            "pass:x",
        ];
        openssl(&export, None).unwrap();
        let library = dir.join("Kit.dylib");
        fs::write(&library, code(CPU_TYPE_ARM64)).unwrap();
        let options = SignOptions {
            identity: Some(SigningIdentity::parse(&format!("{p12}:x"))),
            ..SignOptions::default()
        };
        // Also with the `openssl` of macOS, which writes its answer in another way.
        assert_eq!(
            identity_subjects(options.identity.as_ref().unwrap()).unwrap(),
            ("Test, Signer".to_string(), "ABCDE12345".to_string())
        );
        sign_library(&library, &options).unwrap();

        let signed = fs::read(&library).unwrap();
        let place = find_signature(&signed).expect("a signature");
        let blob = &signed[place.data_offset..];
        let directory = &blob[be32(blob, 16) as usize..];
        assert_eq!(be32(directory, 8), 0x20200);
        let team = &directory[be32(directory, 48) as usize..];
        assert!(team.starts_with(b"ABCDE12345\0"));
    }

    /// The processor of a 32-bit iPhone.
    const ARM: u32 = 12;

    /// Code without a signature: `__TEXT` with two sections, of which the second one is first in the
    /// file, at `start`; `__LINKEDIT`; and the oldest system.
    fn unsigned(processor: u32, platform: u32, major: u32, start: u32) -> Vec<u8> {
        const LINKED: u32 = 0x1000;
        /// The address of the first byte of the file.
        const ADDRESS: u32 = 0x4000;
        let is_long = processor & 0x0100_0000 != 0;
        // A number of an address or of a size.
        let number = |value: u32| [value, 0].into_iter().take(if is_long { 2 } else { 1 });
        let name = |name: &str| {
            let mut name = name.as_bytes().to_vec();
            name.resize(16, 0);
            let (words, _) = name.as_chunks::<4>();
            words
                .iter()
                .map(|it| u32::from_le_bytes(*it))
                .collect::<Vec<_>>()
        };
        let segment = |title: &str, at: u32, size: u32, more: [u32; 4]| {
            let mut words = name(title);
            words.extend(number(ADDRESS + at));
            words.extend(number(0x1000));
            words.extend(number(at));
            words.extend(number(size));
            words.extend(more);
            words
        };
        let mut text = segment("__TEXT", 0, LINKED, [5, 5, 2, 0]);
        for (title, at) in [("__text", start + 8), ("__const", start)] {
            text.extend([name(title), name("__TEXT")].concat());
            text.extend(number(ADDRESS + at).chain(number(4)));
            text.extend([at, 2, 0, 0, 0, 0, 0]);
            text.extend(is_long.then_some(0));
        }
        let linked = segment("__LINKEDIT", LINKED, 20, [1, 1, 0, 0]);
        let system = vec![platform, major << 16, 27 << 16, 0];
        let kind = if is_long { LC_SEGMENT_64 } else { LC_SEGMENT };
        let commands: Vec<u32> = [(kind, text), (kind, linked), (0x32, system)]
            .into_iter()
            .flat_map(|(kind, words)| {
                let size = 8 + 4 * words.len() as u32;
                [vec![kind, size], words].concat()
            })
            .collect();
        let magic = if is_long { MACH_O } else { MACH_O_32 };
        let mut words = vec![magic, processor, 0, 6, 3, 4 * commands.len() as u32, 0];
        words.extend(is_long.then_some(0));
        words.extend(commands);
        let mut data: Vec<u8> = words.iter().flat_map(|it| it.to_le_bytes()).collect();
        data.resize(LINKED as usize + 20, 0x90);
        data
    }

    /// The values are the ones that `codesign` of Xcode 27.2 writes for such code.
    #[test]
    fn code_without_a_signature_gets_one() {
        use std::os::unix::fs::PermissionsExt;
        const IPHONE: u32 = 2;
        const SIMULATOR: u32 = 7;
        const INTEL: u32 = 7;
        let library = temp_bundle("unsigned").join("Kit.dylib");
        for (processor, platform, major, page_shift) in [
            (CPU_TYPE_ARM64, IPHONE, 15, 12),
            (CPU_TYPE_ARM64, IPHONE, 16, 14),
            (CPU_TYPE_ARM64, SIMULATOR, 15, 14),
            (CPU_TYPE_X86_64, SIMULATOR, 17, 12),
            (ARM, IPHONE, 9, 12),
            (INTEL, SIMULATOR, 9, 12),
        ] {
            let code = unsigned(processor, platform, major, 0x800);
            let _ = fs::remove_file(&library);
            fs::write(&library, &code).unwrap();
            // Some frameworks have such a file, and it stays so.
            let read_only = fs::Permissions::from_mode(0o555);
            fs::set_permissions(&library, read_only).unwrap();
            sign_library(&library, &SignOptions::default()).unwrap();

            let signed = fs::read(&library).unwrap();
            let place = find_signature(&signed).expect("a signature");
            // The command is after the other ones, and the signature starts at a multiple of 16.
            let is_long = processor & 0x0100_0000 != 0;
            let (start, end) = if is_long { (32, 360) } else { (28, 300) };
            assert_eq!((place.command_offset, place.data_offset), (end, 0x1020));
            assert_eq!(place.data_offset + place.data_size, signed.len());
            let size = (end + 16 - start) as u32;
            assert_eq!((le32(&signed, 16), le32(&signed, 20)), (4, size));
            assert_eq!(signed[end + 16..code.len()], code[end + 16..]);
            let commands = load_commands(&signed);
            let linked = Segment::read(&signed, commands[1].1).unwrap();
            assert_eq!(linked.file_offset + linked.file_size, signed.len() as u64);
            let memory_size = commands[1].1 + if is_long { 32 } else { 28 };
            assert_eq!(le32(&signed, memory_size), 0x4000);

            let header = read_code_directory(&signed[place.data_offset..]).unwrap();
            assert_eq!((header.version, header.flags), (0x20400, CS_ADHOC));
            assert_eq!(
                header.page_shift, page_shift,
                "{processor:x} {platform} {major}"
            );
            assert_eq!((header.exec_seg_limit, header.exec_seg_flags), (0x1000, 0));
            let directory = place.data_offset + be32(&signed, place.data_offset + 16) as usize;
            assert_eq!(be32(&signed, directory + 32) as usize, place.data_offset);
            let hashes = directory + be32(&signed, directory + 16) as usize;
            let pages = signed[..place.data_offset].chunks(1 << page_shift);
            for (index, page) in pages.enumerate() {
                assert_eq!(signed[hashes + 32 * index..][..32], sha256(page));
            }

            assert_eq!(
                fs::metadata(&library).unwrap().permissions().mode() & 0o777,
                0o555
            );

            // It is there now, and another one takes its place.
            sign_library(&library, &SignOptions::default()).unwrap();
            assert_eq!(fs::read(&library).unwrap(), signed);
        }
    }

    #[test]
    fn code_without_a_place_for_a_signature_is_refused() {
        let file = temp_bundle("refused").join("Kit.dylib");
        let error = |code: &[u8]| {
            fs::write(&file, code).unwrap();
            let error = sign_library(&file, &SignOptions::default()).unwrap_err();
            assert_eq!(fs::read(&file).unwrap(), code);
            error.to_string()
        };
        let text = error(&[0; 64]);
        assert!(text.contains("not a program or a library"), "{text}");
        let text = error(&unsigned(CPU_TYPE_ARM64_32, 4, 9, 0x800));
        assert!(text.contains("an Apple Watch"), "{text}");
        for size in [320, 336] {
            let mut code = unsigned(CPU_TYPE_ARM64, 2, 16, 0x800);
            write_le32(&mut code, 20, size);
            let text = error(&code);
            assert!(text.contains("load commands are damaged"), "{text}");
        }
        for (processor, start) in [(CPU_TYPE_ARM64, 370), (ARM, 310)] {
            let text = error(&unsigned(processor, 2, 9, start));
            assert!(text.contains("no room for one more load command"), "{text}");
        }
        let mut code = unsigned(CPU_TYPE_ARM64, 2, 16, 0x800);
        code.push(0);
        let text = error(&code);
        assert!(text.contains("__LINKEDIT is not at its end"), "{text}");
    }

    #[test]
    fn rule_keys_use_the_canonical_spellings() {
        // Apple's rules leave the dot of `locversion.plist` unescaped, and the one of
        // `version.plist` in the first table only. They match nothing in a normal bundle, but a rule
        // table that differs from the canonical one is treated as *custom*,
        // and `codesign` then rejects the envelope as obsolete — the difference
        // between "valid on disk" and a sealed bundle nothing will install.
        for rules in [RULES_V1, RULES_V2] {
            assert!(rules.contains(r"<key>^.*\.lproj/locversion.plist$</key>"));
            assert!(!rules.contains(r"locversion\.plist"));
        }
        assert!(RULES_V1.contains(r"<key>^version.plist$</key>"));
        assert!(RULES_V2.contains(r"<key>^version\.plist$</key>"));
    }

    #[test]
    fn only_the_certificates_that_issued_the_leaf_stay_in_the_chain() {
        // `TBSCertificate`: serial, algorithm, issuer, validity, subject.
        fn certificate(issuer: u8, subject: u8) -> Vec<u8> {
            let fields = [2, 1, 1, 48, 0, 48, 1, issuer, 48, 0, 48, 1, subject];
            let mut tbs = vec![48, fields.len() as u8];
            tbs.extend(fields);
            let mut out = vec![48, tbs.len() as u8];
            out.extend(tbs);
            out
        }
        let root = certificate(b'R', b'R');
        let issuer = certificate(b'R', b'3');
        let other_generation = certificate(b'R', b'6');
        let leaf = certificate(b'3', b'L');
        let given = [root.clone(), other_generation, issuer.clone()];
        assert_eq!(issuing_chain(&leaf, &given), vec![issuer, root.clone()]);
        assert!(!lacks_its_issuer(&leaf, &given));
        // One that issued itself, as in a test, needs no other.
        assert!(!lacks_its_issuer(&root, &[]));
        assert!(lacks_its_issuer(&leaf, &[]));
        assert!(lacks_its_issuer(&leaf, &given[..2]));
    }

    #[test]
    fn a_pem_file_can_have_empty_lines_and_empty_blocks() {
        let (begin, end) = ("-----BEGIN CERTIFICATE-----", "-----END CERTIFICATE-----");
        let file = format!("{begin}\n\n{end}\n{begin}{end}\nname\n{begin}\nMII\n\n  AB\n{end}\n");
        let expected = format!("{begin}\nMII\nAB\n{end}\n");
        assert_eq!(split_pem(&file, "CERTIFICATE"), [expected]);
    }

    #[test]
    fn an_adhoc_requirement_is_just_the_identifier() {
        // Ground truth from `codesign --requirements '=designated => identifier
        // "com.example.hello-ios-objc"'`:
        //   fade0c01 00000044 00000001 00000003 00000014
        //   fade0c00 00000030 00000001 00000002 0000001a <ident 26> 0000
        let blob = requirements_blob("com.example.hello-ios-objc", None);
        assert_eq!(be32(&blob, 0), CSMAGIC_REQUIREMENTS);
        assert_eq!(be32(&blob, 4) as usize, blob.len());
        assert_eq!(be32(&blob, 8), 1); // one requirement
        assert_eq!(be32(&blob, 12), CS_DESIGNATED_REQUIREMENT);
        assert_eq!(be32(&blob, 16), 20); // requirement offset
        assert_eq!(be32(&blob, 20), CSMAGIC_REQUIREMENT);
        assert_eq!(be32(&blob, 28), 1); // one expression
        assert_eq!(be32(&blob, 32), 2); // opIdent
        assert_eq!(be32(&blob, 36), 26);
        assert_eq!(&blob[40..66], b"com.example.hello-ios-objc");
        assert_eq!(&blob[66..], &[0, 0]); // word alignment
        assert_eq!(blob.len(), 68);
    }

    #[test]
    fn a_signed_requirement_names_the_certificate_and_the_anchor() {
        let blob = requirements_blob("com.acme.app", Some(("Apple Development: X", "TEAM")));
        // Long enough to hold the whole expression, and it parses as an AND tree
        // whose first operand is the identifier.
        assert!(blob.len() > 100);
        let expression = &blob[32..];
        // The expression is a left-associative chain of `and`s; the identifier
        // sits at the bottom of it.
        assert_eq!(be32(expression, 0), op::AND);
        assert_eq!(be32(expression, 4), op::AND);
        assert_eq!(be32(expression, 8), op::AND);
        assert_eq!(be32(expression, 12), op::IDENT);
        // The Apple anchor and the development-certificate OID are both present.
        assert!(
            expression
                .windows(4)
                .any(|w| w == op::APPLE_GENERIC_ANCHOR.to_be_bytes())
        );
        let oid = DEVELOPMENT_OID;
        assert!(expression.windows(oid.len()).any(|w| w == oid));
        assert!(
            expression
                .windows(4)
                .any(|w| w == op::CERT_GENERIC.to_be_bytes())
        );
        assert!(String::from_utf8_lossy(expression).contains("Apple Development: X"));
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    /// A minimal 64-bit Mach-O header with the given load commands.
    fn macho(commands: &[(u32, u32, u32)]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&0xfeed_facfu32.to_le_bytes());
        data.extend_from_slice(&0x0100_000cu32.to_le_bytes()); // arm64
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&2u32.to_le_bytes()); // MH_EXECUTE
        data.extend_from_slice(&(commands.len() as u32).to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        for (command, size, offset) in commands {
            data.extend_from_slice(&command.to_le_bytes());
            data.extend_from_slice(&size.to_le_bytes());
            data.extend_from_slice(&offset.to_le_bytes());
            data.extend_from_slice(&0u32.to_le_bytes());
        }
        data.resize(1024, 0);
        data
    }

    #[test]
    fn a_signature_load_command_is_found() {
        // LC_CODE_SIGNATURE, 16 bytes, data at 900.
        let data = macho(&[(0x1d, 16, 900)]);
        let location = find_signature(&data).expect("a signature command");
        assert_eq!(location.data_offset, 900);
    }

    #[test]
    fn a_binary_without_a_signature_command_has_none() {
        // LC_SEGMENT_64 then nothing: the linker wrote no signature.
        let data = macho(&[(0x19, 72, 0)]);
        assert!(find_signature(&data).is_none());
    }

    #[test]
    fn something_that_is_not_a_mach_o_has_no_signature() {
        assert!(find_signature(b"not a mach-o at all, but long enough").is_none());
        assert!(find_signature(&[]).is_none());
    }

    #[test]
    fn a_team_profile_grants_the_app_its_own_identifier() {
        // A profile grants `<team>.*`; the signature has to name the app, or the
        // device refuses it, and the keychain wildcard must not be copied across.
        let profile = br#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>application-identifier</key><string>ABCDE12345.*</string>
<key>com.apple.developer.team-identifier</key><string>ABCDE12345</string>
<key>get-task-allow</key><true/>
<key>keychain-access-groups</key><array><string>ABCDE12345.*</string></array>
</dict></plist>"#;
        let resolved = resolve_entitlements(profile, "com.example.app");
        let text = String::from_utf8(resolved).expect("utf-8");
        assert!(
            text.contains("ABCDE12345.com.example.app"),
            "the wildcard was not resolved: {text}"
        );
        assert!(
            !text.contains("keychain-access-groups"),
            "the wildcard keychain group was copied: {text}"
        );
        assert!(text.contains("get-task-allow"));
    }

    #[test]
    fn an_app_for_the_store_can_be_tested_with_testflight() {
        let profile = b"<plist version=\"1.0\"><dict>\
            <key>application-identifier</key><string>ABCDE12345.com.example.app</string>\
            <key>beta-reports-active</key><true/><key>get-task-allow</key><false/>\
            <key>keychain-access-groups</key><array><string>ABCDE12345.*</string></array>\
            </dict></plist>";
        let resolved = resolve_entitlements(profile, "com.example.app");
        // An app with entitlements of its own gets it too.
        let own = b"<plist version=\"1.0\"><dict><key>aps-environment</key>\
            <string>production</string></dict></plist>";
        for all in [with_identity(own, &resolved), resolved] {
            let all = entitlements_dict(&all).unwrap();
            let value = |key| all.get(key).cloned();
            assert_eq!(
                value("beta-reports-active"),
                Some(crate::formats::plist::Plist::Bool(true))
            );
            assert_eq!(
                value("get-task-allow"),
                Some(crate::formats::plist::Plist::Bool(false))
            );
            assert_eq!(value("keychain-access-groups"), None);
        }
    }

    #[test]
    fn a_profile_without_the_keys_it_needs_is_passed_through() {
        let profile = b"<plist version=\"1.0\"><dict><key>something-else</key><string>x</string></dict></plist>";
        assert_eq!(
            resolve_entitlements(profile, "com.example.app"),
            profile.to_vec()
        );
    }

    #[test]
    fn the_der_form_of_entitlements_is_what_the_platform_expects() {
        // The DER form is an APPLICATION 16 wrapper holding a version and the
        // dictionary, and a signature without it is refused by a current device.
        let xml = br#"<plist version="1.0"><dict>
<key>application-identifier</key><string>ABCDE12345.com.example.app</string>
<key>get-task-allow</key><true/>
</dict></plist>"#;
        let der = crate::cms::der_entitlements(xml).expect("encodes");
        assert_eq!(der[0], 0x70, "outer tag is not APPLICATION 16");
        // The wrapper's length covers what follows, and the key names appear in
        // the order the plist had them.
        let text = String::from_utf8_lossy(&der).into_owned();
        let identifier = text.find("application-identifier").expect("the key");
        let task = text.find("get-task-allow").expect("the key");
        assert!(identifier < task, "the keys were reordered");
    }
}

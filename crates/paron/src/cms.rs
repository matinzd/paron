//! A minimal CMS `SignedData` builder, because Apple's verifier does not accept
//! what `openssl cms` emits.
//!
//! The signed attributes are the three standard ones: content type, the hash of
//! the code directory, and the signing time. Apple's own signatures also carry
//! `1.2.840.113635.100.9.1` and `…9.2`; [`signed_attributes`] says why they are
//! left out here.

/// DER tag numbers used here.
const TAG_INTEGER: u8 = 0x02;
const TAG_OCTET_STRING: u8 = 0x04;
const TAG_NULL: u8 = 0x05;
const TAG_OID: u8 = 0x06;
const TAG_UTC_TIME: u8 = 0x17;
const TAG_SEQUENCE: u8 = 0x30;
const TAG_SET: u8 = 0x31;
const TAG_CONTEXT_0: u8 = 0xa0;

/// `SEQUENCE`/`SET`/... wrapper with a definite length.
fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let len = content.len();
    if len < 0x80 {
        out.push(len as u8);
    } else {
        let bytes = len.to_be_bytes();
        let first = bytes
            .iter()
            .position(|b| *b != 0)
            .unwrap_or(bytes.len() - 1);
        let significant = &bytes[first..];
        out.push(0x80 | significant.len() as u8);
        out.extend_from_slice(significant);
    }
    out.extend_from_slice(content);
    out
}

fn sequence(parts: &[&[u8]]) -> Vec<u8> {
    tlv(TAG_SEQUENCE, &parts.concat())
}

/// `SET OF` in DER requires its members in ascending order of encoding.
fn sorted_set(items: Vec<Vec<u8>>) -> Vec<u8> {
    let mut items = items;
    items.sort();
    tlv(TAG_SET, &items.concat())
}

fn oid(der: &[u8]) -> Vec<u8> {
    tlv(TAG_OID, der)
}

fn octet_string(bytes: &[u8]) -> Vec<u8> {
    tlv(TAG_OCTET_STRING, bytes)
}

fn utc_time(seconds_since_epoch: u64) -> Vec<u8> {
    // YYMMDDHHMMSSZ
    let t = seconds_since_epoch;
    let days = t / 86_400;
    let secs = t % 86_400;
    let (year, month, day) = civil_from_days(days as i64);
    let text = format!(
        "{:02}{:02}{:02}{:02}{:02}{:02}Z",
        year % 100,
        month,
        day,
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    );
    tlv(TAG_UTC_TIME, text.as_bytes())
}

/// This moment, as a date in a property list.
pub(crate) fn now() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let seconds = now.map_or(0, |it| it.as_secs());
    let (year, month, day) = civil_from_days((seconds / 86_400) as i64);
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Split a DER element into `(tag, content, total length)`.
pub fn der_element(data: &[u8]) -> Option<(u8, &[u8], usize)> {
    if data.len() < 2 {
        return None;
    }
    let tag = data[0];
    let first = data[1];
    let (len, header) = if first < 0x80 {
        (first as usize, 2)
    } else {
        let count = (first & 0x7f) as usize;
        if data.len() < 2 + count {
            return None;
        }
        let mut len = 0usize;
        for byte in &data[2..2 + count] {
            len = (len << 8) | *byte as usize;
        }
        (len, 2 + count)
    };
    if data.len() < header + len {
        return None;
    }
    Some((tag, &data[header..header + len], header + len))
}

/// The issuer `Name` and `serialNumber` of a certificate, in DER — the
/// `IssuerAndSerialNumber` a signer identifier is made of.
pub fn issuer_and_serial(certificate_der: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let fields = tbs_fields(certificate_der)?;
    let serial = fields.first()?.clone();
    let issuer = fields.get(2)?.clone();
    Some((issuer, serial))
}

/// The certificate's `TBSCertificate` fields, in order, as DER slices: serial,
/// signature algorithm, issuer, validity, subject, public key, extensions.
fn tbs_fields(certificate_der: &[u8]) -> Option<Vec<Vec<u8>>> {
    let (tag, cert, _) = der_element(certificate_der)?;
    if tag != TAG_SEQUENCE {
        return None;
    }
    let (_, tbs, _) = der_element(cert)?;
    let mut rest = tbs;
    let mut fields = Vec::new();
    let mut first = true;
    while !rest.is_empty() {
        let (tag, _, total) = der_element(rest)?;
        // An optional `[0] version` comes before the serial number.
        if first && tag == TAG_CONTEXT_0 {
            first = false;
            rest = &rest[total..];
            continue;
        }
        first = false;
        fields.push(rest[..total].to_vec());
        rest = &rest[total..];
    }
    Some(fields)
}

/// The `issuer` field of a certificate, in DER.
pub fn issuer_name(certificate_der: &[u8]) -> Option<Vec<u8>> {
    tbs_fields(certificate_der)?.get(2).cloned()
}

/// The `subject` field of a certificate, in DER.
pub fn subject_name(certificate_der: &[u8]) -> Option<Vec<u8>> {
    tbs_fields(certificate_der)?.get(4).cloned()
}

/// Everything needed to build a signature.
#[derive(Debug)]
pub struct SignedDataParams<'a> {
    /// SHA-256 of the code directory.
    pub code_directory_hash: &'a [u8; 32],
    /// The signing certificate, DER.
    pub leaf_der: &'a [u8],
    /// Intermediate certificates, DER.
    pub chain_der: &'a [Vec<u8>],
    /// The signature over the signed attributes, made with the private key.
    pub signature: &'a [u8],
    /// When the signature was made (seconds since the epoch).
    pub signing_time: u64,
}

// DER of the object identifiers used below.
const OID_SIGNED_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02];
const OID_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x01];
const OID_SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const OID_SHA256_WITH_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b];
const OID_CONTENT_TYPE: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x03];
const OID_MESSAGE_DIGEST: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x04];
const OID_SIGNING_TIME: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x05];

fn attribute(oid_der: &[u8], values: Vec<Vec<u8>>) -> Vec<u8> {
    let set = sorted_set(values);
    sequence(&[&oid(oid_der), &set])
}

/// The signed attributes, in DER, as they are signed and carried.
///
/// Three, and no more: content type, the hash of the code directory, and when the
/// signature was made. Apple's own signatures also carry two attributes of their
/// own (`1.2.840.113635.100.9.1` and `…9.2`, both holding the code-directory
/// hash); adding them here makes a verifier report the signature as modified,
/// and leaving them out changes nothing, so they are left out.
pub fn signed_attributes(params: &SignedDataParams<'_>) -> Vec<u8> {
    let attributes = vec![
        attribute(OID_CONTENT_TYPE, vec![oid(OID_DATA)]),
        attribute(
            OID_MESSAGE_DIGEST,
            vec![octet_string(params.code_directory_hash)],
        ),
        attribute(OID_SIGNING_TIME, vec![utc_time(params.signing_time)]),
    ];
    sorted_set(attributes)
}

/// Assemble the `ContentInfo` a device reads.
pub fn build_signed_data(params: &SignedDataParams<'_>) -> Option<Vec<u8>> {
    let (issuer, serial) = issuer_and_serial(params.leaf_der)?;
    let attributes = signed_attributes(params);

    let digest_algorithm = sequence(&[&oid(OID_SHA256), &tlv(TAG_NULL, &[])]);
    let signature_algorithm = sequence(&[&oid(OID_SHA256_WITH_RSA), &tlv(TAG_NULL, &[])]);

    let signer_identifier = sequence(&[&issuer, &serial]);

    // signedAttrs travel as [0] IMPLICIT over the SET's *contents*; the header
    // length varies, so it is parsed rather than assumed.
    let (_, attributes_content, _) = der_element(&attributes)?;
    let signed_attrs_implicit = tlv(TAG_CONTEXT_0, attributes_content);

    let signer_info = sequence(&[
        &tlv(TAG_INTEGER, &[1]), // version
        &signer_identifier,
        &digest_algorithm,
        &signed_attrs_implicit,
        &signature_algorithm,
        &octet_string(params.signature),
    ]);

    // `certificates [0] IMPLICIT` is a SET OF Certificate, so its members are in
    // DER order as well — not insertion order.
    let mut certificates: Vec<Vec<u8>> = vec![params.leaf_der.to_vec()];
    certificates.extend(params.chain_der.iter().cloned());
    certificates.sort();
    let certificate_set = tlv(TAG_CONTEXT_0, &certificates.concat());

    let encap_content = sequence(&[&oid(OID_DATA)]); // detached: no content
    let signed_data = sequence(&[
        &tlv(TAG_INTEGER, &[1]),                     // version
        &sorted_set(vec![digest_algorithm.clone()]), // digestAlgorithms
        &encap_content,
        &certificate_set,
        &sorted_set(vec![signer_info]),
    ]);

    Some(sequence(&[
        &oid(OID_SIGNED_DATA),
        &tlv(TAG_CONTEXT_0, &signed_data),
    ]))
}

// ---- DER entitlements ----
//
// Newer systems read the entitlements a second time, as DER:
//
//   SEQUENCE { INTEGER 1, [16] { SEQUENCE { UTF8String key, value } ... } }
//
// with strings as UTF8String and booleans as BOOLEAN. The XML form is still
// carried as well; a signature that has only one of the two is rejected as an
// unsupported code signature version.

const TAG_UTF8_STRING: u8 = 0x0c;
const TAG_BOOLEAN: u8 = 0x01;
const TAG_CONTEXT_16: u8 = 0xb0;
/// The outer element is not a plain SEQUENCE but APPLICATION 16 — that is what
/// Apple's DER entitlements start with, and a system checks it.
const TAG_APPLICATION_16: u8 = 0x70;

/// The shortest two's complement form of a number.
fn der_integer(text: &str) -> Vec<u8> {
    let bytes = text.parse::<i64>().unwrap_or_default().to_be_bytes();
    let is_extra =
        |pair: &[u8]| (pair[0] == 0 && pair[1] < 0x80) || (pair[0] == 0xff && pair[1] >= 0x80);
    let extra = bytes.windows(2).take_while(|pair| is_extra(pair)).count();
    bytes[extra..].to_vec()
}

fn der_entitlement_value(value: &crate::formats::plist::Plist) -> Vec<u8> {
    use crate::formats::plist::{Plist, Scalar};
    match value {
        Plist::String(text) => tlv(TAG_UTF8_STRING, text.as_bytes()),
        Plist::Scalar(Scalar::Integer, text) => tlv(TAG_INTEGER, &der_integer(text)),
        Plist::Scalar(_, text) => tlv(TAG_UTF8_STRING, text.as_bytes()),
        Plist::Bool(flag) => tlv(TAG_BOOLEAN, &[if *flag { 0xff } else { 0x00 }]),
        Plist::Array(items) => {
            let encoded: Vec<Vec<u8>> = items.iter().map(der_entitlement_value).collect();
            sequence(&encoded.iter().map(|v| v.as_slice()).collect::<Vec<_>>())
        }
        Plist::Dict(dict) => {
            // As Apple's `derq`. `codesign` can't read keys in another order.
            let mut entries: Vec<_> = dict.entries().iter().collect();
            entries.sort_by(|one, two| one.0.cmp(&two.0));
            let entries: Vec<Vec<u8>> = entries
                .iter()
                .map(|(key, value)| {
                    sequence(&[
                        &tlv(TAG_UTF8_STRING, key.as_bytes()),
                        &der_entitlement_value(value),
                    ])
                })
                .collect();
            tlv(TAG_CONTEXT_16, &entries.concat())
        }
    }
}

/// Encode an entitlements plist as the DER form a modern signature carries.
pub fn der_entitlements(entitlements_xml: &[u8]) -> Option<Vec<u8>> {
    let text = String::from_utf8_lossy(entitlements_xml).into_owned();
    let plist = crate::formats::xmlplist::parse(&text).ok()?;
    let crate::formats::plist::Plist::Dict(_) = &plist else {
        return None;
    };
    let version = tlv(TAG_INTEGER, &[1]);
    let dictionary = der_entitlement_value(&plist);
    Some(tlv(TAG_APPLICATION_16, &[version, dictionary].concat()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_as_short_as_possible_in_der() {
        for (text, bytes) in [
            ("0", &[0][..]),
            ("127", &[0x7f]),
            ("128", &[0, 0x80]),
            ("256", &[1, 0]),
            ("-1", &[0xff]),
            ("-129", &[0xff, 0x7f]),
        ] {
            assert_eq!(der_integer(text), bytes, "{text}");
        }
    }

    #[test]
    fn der_lengths_encode_short_and_long_forms() {
        assert_eq!(tlv(TAG_OCTET_STRING, &[1, 2, 3]), vec![0x04, 0x03, 1, 2, 3]);
        let long = tlv(TAG_OCTET_STRING, &[0u8; 200]);
        assert_eq!(&long[..3], &[0x04, 0x81, 200]);
        let longer = tlv(TAG_OCTET_STRING, &[0u8; 300]);
        assert_eq!(&longer[..4], &[0x04, 0x82, 0x01, 0x2c]);
    }

    #[test]
    fn elements_parse_back() {
        let encoded = tlv(TAG_SEQUENCE, &tlv(TAG_INTEGER, &[7]));
        let (tag, content, total) = der_element(&encoded).unwrap();
        assert_eq!(tag, TAG_SEQUENCE);
        assert_eq!(total, encoded.len());
        let (inner_tag, inner, _) = der_element(content).unwrap();
        assert_eq!(inner_tag, TAG_INTEGER);
        assert_eq!(inner, &[7]);
    }

    #[test]
    fn utc_time_formats_as_asn1_expects() {
        // 2021-01-01T00:00:00Z
        assert_eq!(
            utc_time(1_609_459_200),
            vec![
                0x17, 13, b'2', b'1', b'0', b'1', b'0', b'1', b'0', b'0', b'0', b'0', b'0', b'0',
                b'Z'
            ]
        );
    }

    #[test]
    fn der_entitlements_have_the_keys_in_order_as_with_derq() {
        let xml = "<plist version=\"1.0\"><dict><key>z</key><dict><key>b</key><true/><key>a</key>\
                   <false/></dict><key>B</key><true/><key>ab</key><true/></dict></plist>";
        // What `derq query -f xml -i <file> -o <file> --raw` of Xcode 27.2 writes.
        let expected = b"p-\x02\x01\x01\xb0(0\x06\x0c\x01B\x01\x01\xff0\x07\x0c\x02ab\x01\x01\xff\
                         0\x15\x0c\x01z\xb0\x100\x06\x0c\x01a\x01\x01\x000\x06\x0c\x01b\x01\x01\xff";
        assert_eq!(der_entitlements(xml.as_bytes()).unwrap(), expected);
    }

    #[test]
    fn der_entitlements_encode_key_value_pairs() {
        let xml = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n<key>application-identifier</key>\n<string>TEAM.com.acme.app</string>\n<key>get-task-allow</key>\n<true/>\n</dict>\n</plist>\n";
        let der = der_entitlements(xml).expect("encodes");
        // APPLICATION 16 { INTEGER 1, [16] { … } }
        assert_eq!(der[0], TAG_APPLICATION_16);
        let text = String::from_utf8_lossy(&der).into_owned();
        assert!(text.contains("application-identifier"));
        assert!(text.contains("TEAM.com.acme.app"));
        assert!(text.contains("get-task-allow"));
        assert!(der.windows(3).any(|w| w == [TAG_BOOLEAN, 1, 0xff]));
    }

    #[test]
    fn the_signed_attributes_are_the_three_a_verifier_expects() {
        let hash = [0xabu8; 32];
        let params = SignedDataParams {
            code_directory_hash: &hash,
            leaf_der: &[],
            chain_der: &[],
            signature: &[],
            signing_time: 0,
        };
        let attributes = signed_attributes(&params);
        assert_eq!(attributes[0], TAG_SET);
        // contentType, messageDigest, signingTime — and nothing of Apple's own.
        for oid_der in [OID_CONTENT_TYPE, OID_MESSAGE_DIGEST, OID_SIGNING_TIME] {
            assert!(attributes.windows(oid_der.len()).any(|w| w == oid_der));
        }
        assert_eq!(
            attributes
                .windows(9)
                .filter(|w| *w == OID_SIGNING_TIME)
                .count(),
            1
        );
    }
}

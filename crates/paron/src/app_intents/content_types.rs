//! The kinds of files that a parameter or an entity takes, such as `[.image, .pdf]`.

use serde_json::{Value, json};

use super::constants::Constant;
use super::{Problem, wrong};

/// The content types with a name in Swift, made by `scripts/record-app-intents.sh`. Each line has
/// the name, the identifier, and the number that Apple's tool gives it.
const CONTENT_TYPES: &str = include_str!("content_types.txt");

/// The parts of the line of a content type.
fn find(is_it: impl Fn(&[&str; 3]) -> bool) -> Option<[&'static str; 3]> {
    let lines = CONTENT_TYPES.lines().filter(|it| !it.starts_with('#'));
    let mut lines = lines.filter_map(|it| it.split(' ').collect::<Vec<_>>().try_into().ok());
    lines.find(is_it)
}

/// The identifiers in a list of content types.
pub(super) fn identifiers(value: Constant<'_>) -> Result<Vec<&str>, Problem> {
    value
        .elements()
        .into_iter()
        .flatten()
        .map(identifier)
        .collect()
}

/// The identifier in `.image`, or in `UTType("com.example.note")!`. Apple's tool takes the first text
/// of any initializer, also the one of a file extension.
fn identifier(value: Constant<'_>) -> Result<&str, Problem> {
    const FRAMEWORK: &str = "please use a UTType defined by UniformTypeIdentifiers.framework";
    if let Some(("UniformTypeIdentifiers.UTType", name)) = value.reference() {
        return match find(|it| it[0] == name) {
            Some([_, identifier, _]) => Ok(identifier),
            None => wrong(format!(
                "Could not determine the identifier of '.{name}', {FRAMEWORK}"
            )),
        };
    }
    let made = value.made_type().and_then(|_| value.arguments().next());
    match made.and_then(|it| it.1.literal()) {
        Some(identifier) => Ok(identifier),
        None => wrong(format!(
            "Unexpected value, {FRAMEWORK} or initialized with a string identifier"
        )),
    }
}

/// The content types of an entity that is a file.
pub(super) fn describe(value: Constant<'_>) -> Result<Value, Problem> {
    let all = identifiers(value.known("supportedContentTypes")?)?.into_iter();
    let all = all.map(|identifier| match find(|it| it[1] == identifier) {
        Some([_, _, number]) => json!({
            "constantIndex": number.parse::<u32>().ok(),
            "identifier": identifier,
        }),
        None => json!(identifier),
    });
    Ok(all.collect())
}

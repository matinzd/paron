//! The description of App Intents, `Metadata.appintents`, from which Siri, Shortcuts and Spotlight
//! know what an app can do.
//!
//! The Swift compiler writes the values of each intent that are fixed in the code into
//! `.swiftconstvalues` files. This makes the description of them, with the content that Apple's
//! `appintentsmetadataprocessor` gives it. What is not supported here is left out with a warning.

mod constants;
mod intents;
mod names;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use constants::Type;

/// What the build says about the target of the intents.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Target<'a> {
    /// The oldest iOS that the app runs on, such as `17.0`.
    pub(crate) minimum_os: &'a str,
    /// The build of Xcode, such as `27B52`.
    pub(crate) xcode: &'a str,
}

/// What came out for a target.
#[derive(Debug, Default)]
pub(crate) struct Description {
    /// The content of `extract.actionsdata`. It is `None` when the target has no intents.
    pub(crate) actions: Option<Value>,
    /// What is left out, each with its place in the code.
    pub(crate) warnings: Vec<String>,
    /// What Apple's tool refuses too. There is no description then.
    pub(crate) errors: Vec<String>,
}

/// Why there is no description of a type.
#[derive(Debug)]
struct Problem {
    /// Apple's tool gives this error too. If not, only `paron` does not know what to write.
    is_error: bool,
    message: String,
    /// The line in the code, if it is not the one of the type.
    place: Option<String>,
}

fn problem<T>(is_error: bool, message: impl Into<String>) -> Result<T, Problem> {
    Err(Problem {
        is_error,
        message: message.into(),
        place: None,
    })
}

/// Apple's tool stops with this message.
fn wrong<T>(message: impl Into<String>) -> Result<T, Problem> {
    problem(true, message)
}

/// Apple's tool knows this, and `paron` does not yet.
fn unsupported<T>(what: impl Into<String>) -> Result<T, Problem> {
    problem(false, what)
}

/// Apple's tool only takes a property whose value it can read in the code.
fn not_constant<T>(property: &str) -> Result<T, Problem> {
    wrong(format!(
        "The property '{property}' must be static, have a compile-time constant value, and cannot \
         be computed or dynamic"
    ))
}

/// The content of `version.json`, as Apple's tool writes it.
pub(crate) fn version(target: Target<'_>) -> String {
    let xcode = json!(target.xcode);
    format!("{{\n  \"toolsVersion\" : {xcode},\n  \"version\" : \"3.0\"\n}}")
}

/// Describe the types in the `.swiftconstvalues` files of a target.
pub(crate) fn describe(files: &[Value], target: Target<'_>) -> Description {
    let mut out = Description::default();
    let mut actions = Map::new();
    let mut known: BTreeMap<String, &str> = BTreeMap::new();
    let types = files.iter().filter_map(Value::as_array).flatten().map(Type);
    for it in types.filter(|it| it.is_for_app_intents()) {
        let done = if it.conforms_to("AppIntent") {
            intents::describe(it, target)
        } else {
            unsupported("only intents are supported yet")
        };
        match done {
            Ok((identifier, intent)) => {
                if let Some(warning) = intents::left_out(it) {
                    out.warnings
                        .push(format!("{}: warning: {warning}", it.place()));
                }
                if let Some(other) = known.insert(identifier.clone(), it.name()) {
                    out.errors.push(format!(
                        "{}: error: Duplicate AppIntent identifier '{identifier}' already exists in \
                         '{other}', add a unique persistentIdentifier to avoid this conflict",
                        it.place()
                    ));
                }
                actions.insert(identifier, intent);
            }
            Err(problem) => {
                let place = problem.place.unwrap_or_else(|| it.place());
                let what = problem.message;
                if problem.is_error {
                    out.errors.push(format!("{place}: error: {what}"));
                } else {
                    out.warnings.push(format!(
                        "{place}: warning: '{}' is not in the description of App Intents, so the \
                         system does not find it: {what}",
                        it.name()
                    ));
                }
            }
        }
    }
    if out.errors.is_empty() && !actions.is_empty() {
        out.actions = Some(json!({
            "actions": actions,
            "assistantEntities": [],
            "assistantIntentNegativePhrases": [],
            "assistantIntents": [],
            "autoShortcuts": [],
            "entities": {},
            "enums": [],
            "generator": { "name": "xcode-tools", "version": target.xcode },
            "negativePhrases": [],
            "queries": {},
            // The colour of the tile of App Shortcuts when the app names none.
            "shortcutTileColor": 14,
            "version": 1,
        }));
    }
    out
}

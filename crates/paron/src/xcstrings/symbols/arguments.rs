//! The arguments of a text, from its format specifiers such as `%lld` and `%(name)@`.

use std::collections::BTreeMap;

use super::names::{self, Problem};
use crate::formats::json::Json;
use crate::xcstrings::specifiers::{Piece, SUBSTITUTION, Specifier, VALUE, pieces, specifier};

/// One argument of the function for a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Argument {
    /// Its name in the text, and the one in the code.
    label: Option<(String, String)>,
    specifier: Specifier,
}

impl Argument {
    /// How the function declares it, when it is the one at `index`.
    pub(super) fn parameter(&self, index: usize) -> String {
        let kind = swift_type(&self.specifier).unwrap_or_default();
        match &self.label {
            Some((_, label)) => format!("{label}: {kind}"),
            None => format!("_ {}: {kind}", self.name(index)),
        }
    }

    /// How the default text has its value.
    pub(super) fn interpolation(&self, index: usize) -> String {
        let name = self.name(index);
        match self.specifier.conversion.as_str() {
            "@" => format!("\\({name})"),
            conversion => {
                let flags = &self.specifier.flags;
                format!("\\({name}, specifier: \"%{flags}{conversion}\")")
            }
        }
    }

    fn name(&self, index: usize) -> String {
        match &self.label {
            Some((_, label)) => label.clone(),
            None => format!("arg{}", index + 1),
        }
    }
}

/// The type in Swift, when there is one.
fn swift_type(specifier: &Specifier) -> Option<&'static str> {
    Some(match specifier.conversion.as_str() {
        "@" => "String",
        "d" => "Int32",
        "ld" | "lld" => "Int",
        "u" => "UInt32",
        "lu" | "llu" => "UInt",
        "f" => "Float",
        "lf" | "g" => "Double",
        _ => return None,
    })
}

/// The text without its specifiers. A substitution leaves its position and its name.
pub(super) fn without_specifiers(text: &str) -> String {
    let mut out = String::new();
    let mut count = 0;
    for piece in pieces(text) {
        match piece {
            Piece::Text(text) => out += text,
            Piece::Specifier(specifier) => {
                if specifier.position.is_none() {
                    count += 1;
                }
                out.push('%');
                if let (SUBSTITUTION, Some(name)) = (specifier.conversion.as_str(), specifier.name)
                {
                    let position = specifier.position.unwrap_or(count);
                    out += &format!("{position}$#@{name}@");
                }
            }
        }
    }
    out
}

const INCONSISTENT: &str =
    "A symbol cannot be generated for this string because format specifiers are inconsistent.";
const SKIPPED: &str = "Some argument numbers were skipped. Make sure that each argument number is \
                       referenced in the translation of at least one language.";

/// The specifiers of one language by their positions, which start at 1.
type Positions = BTreeMap<usize, Specifier>;

/// The arguments of a text in all its languages, and warnings.
pub(super) fn read(
    key: &str,
    entry: &Json,
    source: &str,
) -> Result<(Vec<Argument>, Vec<String>), String> {
    let mut warnings = Vec::new();
    let mut languages = Vec::new();
    if let Some(Json::Object(localizations)) = entry.get("localizations") {
        for (language, localization) in localizations {
            let positions = positions(localization)?;
            languages.push((language.as_str(), positions));
        }
    }
    if !languages.iter().any(|(language, _)| *language == source) {
        // The key is the text.
        let mut positions = Positions::new();
        add_text(&mut positions, key, &BTreeMap::new())?;
        languages.push((source, positions));
    }
    // The last language has the word, and the source before all others.
    languages.sort_by_key(|(language, _)| (*language == source, *language));
    let mut all: BTreeMap<usize, Argument> = BTreeMap::new();
    for (language, positions) in languages {
        for (position, specifier) in positions {
            let label = match specifier.name.as_deref() {
                None => None,
                Some(name) => match names::of_argument(name) {
                    Ok(label) => Some((name.to_string(), label)),
                    Err(problem) => {
                        let mut place = format!("{language}: {key}");
                        if specifier.is_substitution {
                            place += &format!("|==|substitutions.{name}");
                        }
                        warnings.push(format!("{} ({place})", warning(name, problem)));
                        None
                    }
                },
            };
            all.insert(position, Argument { label, specifier });
        }
    }

    if all
        .last_key_value()
        .is_some_and(|(last, _)| *last != all.len())
    {
        return Err(SKIPPED.to_string());
    }
    let mut labels: BTreeMap<&str, &str> = BTreeMap::new();
    for argument in all.values() {
        if swift_type(&argument.specifier).is_none() {
            return Err(format!(
                "Unable to create a Swift type from the format specifier “{}”.",
                argument.specifier.text()
            ));
        }
        if !argument.specifier.is_substitution
            && let Some((name, label)) = &argument.label
            && let Some(other) = labels.insert(label, name)
            && other != name
        {
            return Err(format!(
                "The format specifier name “{other}” and “{name}” use names that are too similar \
                 and both produce the same argument label “{label}”. Please use names that are \
                 unique."
            ));
        }
    }
    Ok((all.into_values().collect(), warnings))
}

fn warning(name: &str, problem: Problem) -> String {
    match problem {
        Problem::Empty => format!(
            "Unable to derive a function argument label for the format specifier label “{name}”. \
             It only contains characters that are invalid in Swift."
        ),
        Problem::Reserved => format!(
            "The format specifier label “{name}” is too close to a reserved keyword in Swift. \
             Please rename it."
        ),
    }
}

/// The specifiers in the texts of one language, with those of its substitutions.
fn positions(localization: &Json) -> Result<Positions, String> {
    let mut found = Positions::new();
    let mut substitutions = BTreeMap::new();
    if let Some(Json::Object(all)) = localization.get("substitutions") {
        for (name, substitution) in all {
            let number = substitution.get("argNum").and_then(Json::as_str);
            let number = number.and_then(|it| it.parse::<usize>().ok());
            substitutions.insert(name.as_str(), number);
        }
    }
    let mut referenced = BTreeMap::new();
    for text in texts(localization) {
        referenced.extend(add_text(&mut found, text, &substitutions)?);
    }
    let Some(Json::Object(all)) = localization.get("substitutions") else {
        return Ok(found);
    };
    for (name, substitution) in all {
        let format = substitution.get("formatSpecifier").and_then(Json::as_str);
        let format = format.unwrap_or(VALUE);
        let position = substitutions[name.as_str()].or(referenced.get(name.as_str()).copied());
        let mut specifier = match specifier(format) {
            Some((specifier, length)) if length == format.len() => specifier,
            // It has no type, which is an error later.
            _ => Specifier {
                conversion: format.to_string(),
                ..Specifier::default()
            },
        };
        // One that no text has, and that says no position, has no label.
        if position.is_some() && specifier.conversion != VALUE {
            specifier.name = Some(name.clone());
            specifier.is_substitution = true;
        }
        add(&mut found, position.unwrap_or(1), specifier)?;
        for text in texts(substitution) {
            // `%arg` is the argument itself.
            add_text_of_substitution(&mut found, text)?;
        }
    }
    Ok(found)
}

/// Add the specifiers of a text. The answer is where it has which substitution.
fn add_text(
    found: &mut Positions,
    text: &str,
    substitutions: &BTreeMap<&str, Option<usize>>,
) -> Result<BTreeMap<String, usize>, String> {
    let mut referenced = BTreeMap::new();
    let mut names = BTreeMap::new();
    let mut count = 0;
    for piece in pieces(text) {
        let Piece::Specifier(specifier) = piece else {
            continue;
        };
        if specifier.conversion == SUBSTITUTION {
            let name = specifier.name.unwrap_or_default();
            // One with a number of its own is not counted, and neither is a second one.
            let has_number = substitutions
                .get(name.as_str())
                .is_some_and(Option::is_some);
            if !has_number && !referenced.contains_key(&name) {
                let position = specifier.position.unwrap_or_else(|| {
                    count += 1;
                    count
                });
                referenced.insert(name, position);
            }
            continue;
        }
        let position = specifier.position.unwrap_or_else(|| {
            count += usize::from(specifier.conversion != VALUE);
            count.max(1)
        });
        // Two arguments can't have one name. The value of a substitution has its name once.
        if let Some(name) = &specifier.name
            && let Some(other) = names.insert(name.clone(), position)
            && (other != position || specifier.conversion == VALUE)
        {
            return Err(INCONSISTENT.to_string());
        }
        add(found, position, specifier)?;
    }
    Ok(referenced)
}

fn add_text_of_substitution(found: &mut Positions, text: &str) -> Result<(), String> {
    let text: String = pieces(text)
        .into_iter()
        .map(|piece| match piece {
            Piece::Text(text) => text.to_string(),
            Piece::Specifier(specifier) if specifier.conversion == VALUE => String::new(),
            Piece::Specifier(specifier) => specifier.source(),
        })
        .collect();
    add_text(found, &text, &BTreeMap::new()).map(|_| ())
}

/// Add a specifier. A second one at its position must be for the same argument.
fn add(found: &mut Positions, position: usize, specifier: Specifier) -> Result<(), String> {
    if let Some(other) = found.get(&position)
        && (&other.name, &other.conversion) != (&specifier.name, &specifier.conversion)
    {
        return Err(INCONSISTENT.to_string());
    }
    found.insert(position, specifier);
    Ok(())
}

/// The texts of a localisation or a substitution: the only one, or one for each case.
fn texts(json: &Json) -> Vec<&str> {
    let mut texts = Vec::new();
    let unit = json.get("stringUnit").and_then(|unit| unit.get("value"));
    texts.extend(unit.and_then(Json::as_str));
    if let Some(Json::Object(variations)) = json.get("variations") {
        for cases in variations.values() {
            if let Json::Object(cases) = cases {
                texts.extend(cases.values().flat_map(self::texts));
            }
        }
    }
    texts
}

//! The arguments of a text, from its format specifiers such as `%lld` and `%(name)@`.

use std::collections::{BTreeMap, BTreeSet};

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
        add_text(&mut positions, pieces(key), &BTreeMap::new(), 0)?;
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
        referenced.extend(add_text(&mut found, pieces(text), &substitutions, 0)?);
    }
    let Some(Json::Object(all)) = localization.get("substitutions") else {
        return Ok(found);
    };
    let mut own = Vec::new();
    for (name, substitution) in all {
        let format = substitution.get("formatSpecifier").and_then(Json::as_str);
        let format = format.unwrap_or(VALUE);
        let number = substitutions[name.as_str()];
        let position = referenced.get(name.as_str()).copied().or(number);
        // `%arg` is the argument itself, and has its number only when the substitution says one.
        let value = match number {
            Some(number) => format!("%{number}${format}"),
            None => format!("%{format}"),
        };
        // The specifiers without a number count from the position of the substitution.
        let before = position.unwrap_or(1).saturating_sub(1);
        for text in texts(substitution) {
            add_text(
                &mut found,
                with_value(text, &value),
                &BTreeMap::new(),
                before,
            )?;
        }
        let Some(position) = position else {
            continue;
        };
        let mut specifier = match specifier(format) {
            Some((specifier, length)) if length == format.len() => specifier,
            // It has no type, which is an error later.
            _ => Specifier {
                conversion: format.to_string(),
                ..Specifier::default()
            },
        };
        if specifier.conversion != VALUE {
            specifier.name = Some(name.clone());
            specifier.is_substitution = true;
        }
        own.push((position, specifier));
    }
    let mut names = BTreeSet::new();
    let mut named = found.values().filter_map(|it| it.name.as_ref());
    if !named.all(|it| names.insert(it)) {
        return Err(INCONSISTENT.to_string());
    }
    // All texts have to agree, but a substitution takes its position whatever is there.
    found.extend(own);
    Ok(found)
}

/// Add the specifiers of a text. The ones without a number come after the first `count`. The
/// answer is where it has which substitution.
fn add_text(
    found: &mut Positions,
    text: Vec<Piece<'_>>,
    substitutions: &BTreeMap<&str, Option<usize>>,
    mut count: usize,
) -> Result<BTreeMap<String, usize>, String> {
    let mut referenced = BTreeMap::new();
    let mut names = BTreeMap::new();
    for piece in text {
        let Piece::Specifier(specifier) = piece else {
            continue;
        };
        if specifier.conversion == SUBSTITUTION {
            let name = specifier.name.unwrap_or_default();
            // One with a number of its own is not counted, and neither is a second one.
            let number = substitutions.get(name.as_str()).copied().flatten();
            referenced.entry(name).or_insert_with(|| {
                specifier.position.or(number).unwrap_or_else(|| {
                    count += 1;
                    count
                })
            });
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

/// The text of a substitution with a specifier in place of each `%arg`. As in Xcode, `%(name)arg`
/// is `%(name)a` there.
fn with_value<'a>(text: &'a str, value: &'a str) -> Vec<Piece<'a>> {
    let with_value = |piece| match piece {
        Piece::Specifier(it) if it.source() == "%arg" => pieces(value),
        Piece::Specifier(mut it) if it.conversion == VALUE && it.name.is_some() => {
            it.conversion = "a".to_string();
            vec![Piece::Specifier(it)]
        }
        piece => vec![piece],
    };
    pieces(text).into_iter().flat_map(with_value).collect()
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

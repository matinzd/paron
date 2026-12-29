//! The plurals that a text has by name, such as `%#@files@ in %#@folders@`.
//!
//! A `.stringsdict` has a rule for each one. The rules and most messages are those of
//! `xcstringstool` of Xcode 27.2.

use std::collections::{BTreeMap, BTreeSet};

use super::plural;
use super::specifiers::{Piece, SUBSTITUTION, Specifier, VALUE, pieces, specifier};
use super::variations::{Kind, Text};
use crate::formats::json::Json;
use crate::formats::plist::{Plist, PlistDict};

/// A plural with a name.
struct Substitution {
    /// The position of its number.
    position: Option<usize>,
    /// What `%arg` stands for.
    format: Option<Specifier>,
    /// The text for each case, such as `one` and `other`.
    cases: Vec<(String, String)>,
}

/// The substitutions of a text.
struct Substitutions<'a> {
    all: BTreeMap<&'a str, Substitution>,
    /// The language and the key of the text, as they are in a message.
    place: &'a str,
}

/// Whether a text has any.
pub(super) fn has_any(localization: &Json) -> bool {
    match localization.get("substitutions") {
        None => false,
        Some(Json::Object(list)) => !list.is_empty(),
        Some(_) => true,
    }
}

/// The entry of a `.stringsdict` for a text with substitutions, and its warnings. There is none for
/// a text without them.
///
/// `place` is the language and the key, as they are in a message.
pub(super) fn entry(
    localization: &Json,
    place: &str,
) -> Result<Option<(Plist, Vec<String>)>, String> {
    if !has_any(localization) {
        return Ok(None);
    }
    let Some(Json::Object(list)) = localization.get("substitutions") else {
        return Err(format!("The substitutions are damaged ({place})"));
    };
    let all = list.iter().map(|(name, node)| {
        let substitution = Substitution::read(name, node);
        let place = format!("{place}|==|substitutions.{name}");
        let substitution = substitution.map_err(|error| format!("{error} ({place})"))?;
        Ok((name.as_str(), substitution))
    });
    let substitutions = Substitutions {
        all: all.collect::<Result<_, String>>()?,
        place,
    };

    let text = Text::read(localization).map_err(|error| format!("{error} ({place})"))?;
    let Text::One(text) = text else {
        let message = "A text with substitutions that also varies itself is not supported";
        return Err(format!("{message} ({place})"));
    };
    let mut used = BTreeSet::new();
    substitutions.find(&text, "", &[], &mut used)?;

    let unused = substitutions.all.keys().filter(|it| !used.contains(*it));
    let warnings = unused.map(|name| {
        format!(
            "Substitution '{name}' was never referenced. To reference, use %#@{name}@ in some \
             other string ({place}|==|substitutions.{name})"
        )
    });
    let warnings = warnings.collect();
    let text = substitutions.written(&text, None);
    if used.is_empty() {
        return Ok(Some((Plist::String(text), warnings)));
    }
    let mut entry = vec![(
        "NSStringLocalizedFormatKey".to_string(),
        Plist::String(text),
    )];
    for name in used {
        let rule = substitutions.rule(name);
        let rule = rule.map_err(|error| format!("{error} ({place}|==|substitutions.{name})"))?;
        entry.push((name.to_string(), rule));
    }
    Ok(Some((
        Plist::Dict(PlistDict::from_entries(entry)),
        warnings,
    )))
}

impl Substitution {
    fn read(name: &str, node: &Json) -> Result<Self, String> {
        // Xcode changes such a name, and two of them can become the same.
        if !name
            .bytes()
            .all(|it| it.is_ascii_alphanumeric() || it == b'_')
        {
            return Err("A name with other signs than letters and digits is not supported".into());
        }
        let position = match node.get("argNum") {
            None => None,
            Some(number) => {
                let number = match number {
                    Json::Number(number) => number.parse().ok().filter(|it| *it > 0),
                    _ => None,
                };
                Some(number.ok_or("`argNum` is no position")?)
            }
        };
        let format = match node.get("formatSpecifier") {
            None => None,
            Some(Json::String(text)) => {
                let format = specifier(text).filter(|(it, length)| {
                    let is_plain = it.position.is_none() && it.name.is_none();
                    is_plain && it.conversion != VALUE && *length == text.len()
                });
                let format = format.ok_or_else(|| format!("'{text}' is no format specifier"))?;
                Some(format.0)
            }
            Some(_) => return Err("`formatSpecifier` is no text".into()),
        };
        let only_plurals = "A substitution that is no plural is not supported";
        let Text::Varied(kinds) = Text::read(node)? else {
            return Err(only_plurals.into());
        };
        let [(Kind::Plural, cases)] = kinds.as_slice() else {
            return Err(only_plurals.into());
        };
        if cases.is_empty() {
            return Err("No variations specified".into());
        }
        let cases = cases.iter().map(|(case, text)| match text {
            Text::One(text) => Ok((case.clone(), text.clone())),
            Text::Varied(_) => Err("Plural case cannot be further varied".to_string()),
        });
        Ok(Self {
            position,
            format,
            cases: cases.collect::<Result<_, _>>()?,
        })
    }
}

impl<'a> Substitutions<'a> {
    /// Find the ones that a text needs, and the ones that those need. `outer` has the ones that the
    /// text is in, and `inside` is its place there.
    fn find(
        &self,
        text: &str,
        inside: &str,
        outer: &[&str],
        used: &mut BTreeSet<&'a str>,
    ) -> Result<(), String> {
        let place = self.place;
        for piece in pieces(text) {
            let name = match piece {
                Piece::Specifier(it) if it.conversion == SUBSTITUTION => it.name,
                _ => continue,
            };
            let name = name.unwrap_or_default();
            let Some((&name, substitution)) = self.all.get_key_value(name.as_str()) else {
                return Err(format!(
                    "Referencing undefined substitution '{name}' ({place}{inside})"
                ));
            };
            if outer.contains(&name) {
                return Err(format!(
                    "Substitution '{name}' references itself ({place}{inside})"
                ));
            }
            if used.insert(name) {
                let outer = [outer, &[name]].concat();
                for (case, text) in &substitution.cases {
                    let inside = format!("|==|substitutions.{name}.plural.{case}");
                    self.find(text, &inside, &outer, used)?;
                }
            }
        }
        Ok(())
    }

    /// The rule for one of them.
    fn rule(&self, name: &str) -> Result<Plist, String> {
        let substitution = &self.all[name];
        let texts = substitution.cases.iter().map(|(_, text)| text.as_str());
        let conversion = match &substitution.format {
            Some(format) => format.conversion.clone(),
            None => plural::conversion(texts)?,
        };
        let cases = substitution
            .cases
            .iter()
            .map(|(case, text)| (case, self.written(text, Some(substitution))));
        Ok(plural::rule(&conversion, cases))
    }

    /// A text as the system reads it. `%arg` is the number of the substitution that has the text.
    fn written(&self, text: &str, number: Option<&Substitution>) -> String {
        let written = pieces(text).into_iter().map(|piece| {
            let specifier = match piece {
                Piece::Text(text) => return text.to_string(),
                Piece::Specifier(specifier) => specifier,
            };
            let format = number.and_then(|it| Some((it.position, it.format.clone()?)));
            match (specifier.conversion.as_str(), format) {
                (SUBSTITUTION, _) => {
                    let name = specifier.name.as_deref().unwrap_or_default();
                    let position = specifier.position.or(self.all[name].position);
                    let specifier = Specifier {
                        position,
                        ..specifier
                    };
                    specifier.source()
                }
                (VALUE, Some((position, format))) if specifier.position.is_none() => {
                    let number = Specifier { position, ..format };
                    number.source()
                }
                _ => specifier.source(),
            }
        });
        written.collect()
    }
}

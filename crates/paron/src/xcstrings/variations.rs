//! The texts that a catalogue has more than once for one key: by device, by width or by a number.
//!
//! A `.stringsdict` has them. The rules and most messages are those of `xcstringstool` of
//! Xcode 27.2.

use super::plural;
use super::specifiers::{Piece, SUBSTITUTION, pieces, without_names};
use crate::formats::json::Json;
use crate::formats::plist::{Plist, PlistDict};

/// A text of a catalogue, or the ones that it has in its place.
pub(super) enum Text {
    One {
        text: String,
        /// Whether Xcode found it in the code and nobody has looked at it.
        is_new: bool,
    },
    Varied(Vec<(Kind, Vec<(String, Text)>)>),
}

/// What a text varies by.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Device,
    Plural,
    Width,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Device => "device",
            Self::Plural => "plural",
            Self::Width => "width",
        }
    }
}

impl Text {
    /// Read a text. As in Xcode, a damaged one is an error wherever it is.
    pub(super) fn read(node: &Json) -> Result<Self, String> {
        // Xcode reads no other text of an entry that has variations.
        if let Some(variations) = node.get("variations") {
            let Json::Object(kinds) = variations else {
                return Err("the variations are damaged".to_string());
            };
            let kinds = kinds.iter().map(|(name, cases)| {
                let all = [Kind::Device, Kind::Plural, Kind::Width];
                let kind = all.into_iter().find(|it| it.name() == name);
                let kind = kind.ok_or_else(|| format!("a text cannot vary by {name}"))?;
                let Json::Object(cases) = cases else {
                    return Err(format!("the variations by {name} are damaged"));
                };
                let cases = cases.iter().map(|(case, node)| {
                    if kind == Kind::Width && case.parse::<i64>().is_err() {
                        return Err(format!("'{case}' is no width"));
                    }
                    let text = Self::read(node);
                    let text = text.map_err(|error| format!("{name}.{case}: {error}"))?;
                    Ok((case.clone(), text))
                });
                Ok((kind, cases.collect::<Result<_, String>>()?))
            });
            return kinds.collect::<Result<_, String>>().map(Self::Varied);
        }
        let unit = node.get("stringUnit").ok_or("there is no text")?;
        let value = |name| match unit.get(name) {
            Some(Json::String(value)) => Ok(value.as_str()),
            _ => Err(format!("the text has no {name}")),
        };
        Ok(Self::One {
            text: without_names(value("value")?),
            is_new: value("state")? == "new",
        })
    }

    /// Whether no case has a text.
    fn is_empty(&self) -> bool {
        match self {
            Self::One { .. } => false,
            Self::Varied(kinds) => {
                let mut cases = kinds.iter().flat_map(|(_, cases)| cases);
                cases.all(|(_, text)| text.is_empty())
            }
        }
    }
}

/// What the texts of one key become in one language.
pub(super) struct Variations<'a> {
    language: &'a str,
    key: &'a str,
    /// Whether the catalogue has this key in the language.
    is_key: &'a dyn Fn(&str) -> bool,
    /// The entries of the `.stringsdict`.
    pub(super) entries: Vec<(String, Plist)>,
    /// The text for all other devices, which belongs in the `.strings`.
    pub(super) fallback: Option<String>,
    pub(super) warnings: Vec<String>,
}

impl<'a> Variations<'a> {
    pub(super) fn compile(
        language: &'a str,
        key: &'a str,
        text: &Text,
        is_key: &'a dyn Fn(&str) -> bool,
    ) -> Result<Self, String> {
        let mut made = Self {
            language,
            key,
            is_key,
            entries: Vec::new(),
            fallback: None,
            warnings: Vec::new(),
        };
        // Xcode says nothing about an entry without any text.
        if !text.is_empty()
            && let Some(entry) = made.value(text, "", &[])?
        {
            made.entries.push((key.to_string(), entry));
        }
        Ok(made)
    }

    /// A text or the rule for its variations, or nothing when it has no variations.
    ///
    /// `path` says where it is, such as `device.iphone.width.20`, and `outer` what it varies by up
    /// to there.
    fn value(&mut self, text: &Text, path: &str, outer: &[Kind]) -> Result<Option<Plist>, String> {
        let kinds = match text {
            Text::One { text, .. } => {
                return self
                    .text(text, path)
                    .map(|()| Some(Plist::String(text.clone())));
            }
            Text::Varied(kinds) => kinds,
        };
        let (kind, values) = match kinds.as_slice() {
            [] => return Ok(None),
            [(kind, values)] => (*kind, values),
            // Xcode keeps one of them, without a message.
            [(one, _), (other, _), ..] => {
                let (one, other) = (one.name(), other.name());
                let message = format!("The text varies by {one} and by {other} at once");
                return Err(self.error(&message, path));
            }
        };
        if values.is_empty() {
            return Ok(None);
        }
        let rule = match kind {
            Kind::Plural => return self.plural(values, path).map(Some),
            Kind::Device => "NSStringDeviceSpecificRuleType",
            Kind::Width => "NSStringVariableWidthRuleType",
        };
        let kind_name = kind.name();
        if outer.contains(&kind) {
            let message = format!("String cannot be varied by {kind_name} more than once");
            return Err(self.error(&message, ""));
        }
        let outer = [outer, &[kind]].concat();

        let mut cases = Vec::new();
        for (case, value) in values {
            let path = match path {
                "" => format!("{kind_name}.{case}"),
                _ => format!("{path}.{kind_name}.{case}"),
            };
            let Some(made) = self.value(value, &path, &outer)? else {
                let warning = self.error("No variations specified", &path);
                self.warnings.push(warning);
                continue;
            };
            if (kind, case.as_str()) == (Kind::Device, "other") {
                let Plist::String(text) = made else {
                    return Err(self.error("Fallback value cannot be further varied", &path));
                };
                if self.fallback.replace(text).is_some() {
                    let message = "String has multiple fallback values that need to be written to \
                                   .strings file, but only one can be written";
                    return Err(self.error(message, ""));
                }
                continue;
            }
            // A rule for the width has only texts, so another rule is an entry of its own.
            let made = match made {
                Plist::Dict(_) if kind == Kind::Width => {
                    let name = format!("{}|==|{path}", self.key);
                    let others = (2..).map(|number| format!("{name}_{number}"));
                    let mut names = std::iter::once(name.clone()).chain(others);
                    let name = names.find(|it| !(self.is_key)(it)).unwrap_or_default();
                    self.entries.push((name.clone(), made));
                    Plist::String(name)
                }
                _ => made,
            };
            cases.push((case.clone(), made));
        }
        let cases = Plist::Dict(PlistDict::from_entries(cases));
        Ok(Some(Plist::Dict(PlistDict::from_entries(vec![(
            rule.to_string(),
            cases,
        )]))))
    }

    fn plural(&mut self, values: &[(String, Text)], path: &str) -> Result<Plist, String> {
        let mut cases = Vec::new();
        for (case, value) in values {
            let Text::One { text, .. } = value else {
                let message = format!("The plural case {case} cannot be further varied");
                return Err(self.error(&message, path));
            };
            cases.push((case.clone(), text.clone()));
        }
        let (entry, warning) = plural::entry(&cases).map_err(|error| self.error(&error, path))?;
        self.warnings
            .extend(warning.map(|warning| self.error(&warning, path)));
        Ok(entry)
    }

    /// Look whether a text needs something that the catalogue does not have.
    fn text(&self, text: &str, path: &str) -> Result<(), String> {
        let undefined = pieces(text).into_iter().find_map(|piece| match piece {
            Piece::Specifier(it) if it.conversion == SUBSTITUTION => it.name,
            _ => None,
        });
        match undefined {
            Some(name) => Err(self.error(
                &format!("Referencing undefined substitution '{name}'"),
                path,
            )),
            None => Ok(()),
        }
    }

    /// The message with its place, as Xcode writes it.
    fn error(&self, message: &str, path: &str) -> String {
        let Self { language, key, .. } = self;
        match path {
            "" => format!("{message} ({language}: {key})"),
            _ => format!("{message} ({language}: {key}|==|{path})"),
        }
    }
}

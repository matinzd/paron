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
    One(String),
    Varied(Vec<(Kind, Vec<(String, Text)>)>),
}

/// What a text varies by.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Device,
    Plural,
    Width,
}

/// The devices of a text, with the one first that Xcode takes for a device without a text.
const DEVICES: [&str; 8] = [
    "other",
    "iphone",
    "ipad",
    "ipod",
    "applewatch",
    "appletv",
    "applevision",
    "mac",
];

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
        value("state")?;
        Ok(Self::One(without_names(value("value")?)))
    }

    /// The texts that belong to a place of the same key in another language. `path` is the place:
    /// the device, the width or both. The order of the devices is the one of Xcode.
    fn at(&self, path: &[(Kind, &str)]) -> Vec<&str> {
        let Self::Varied(kinds) = self else {
            return match self {
                Self::One(text) => vec![text],
                Self::Varied(_) => Vec::new(),
            };
        };
        let Some((kind, cases)) = kinds.first() else {
            return Vec::new();
        };
        let cases = || cases.iter().filter(|(_, text)| !text.is_empty());
        let wanted = path
            .iter()
            .find(|(it, _)| it == kind)
            .map(|(_, case)| *case);
        let found = match kind {
            Kind::Plural => return cases().flat_map(|(_, text)| text.at(path)).collect(),
            Kind::Device => {
                let similar = match wanted {
                    Some("ipad" | "ipod") => Some("iphone"),
                    Some("mac" | "applevision") => Some("ipad"),
                    _ => None,
                };
                let mut devices = wanted.into_iter().chain(similar).chain(DEVICES);
                devices.find_map(|device| cases().find(|(case, _)| case == device))
            }
            Kind::Width => {
                let width = |case: &str| case.parse::<i64>().unwrap_or_default();
                let wanted = wanted.map(width);
                let narrower = cases().filter(|(case, _)| Some(width(case)) <= wanted);
                narrower
                    .max_by_key(|(case, _)| width(case))
                    .or_else(|| cases().min_by_key(|(case, _)| width(case)))
            }
        };
        found.map_or_else(Vec::new, |(_, text)| text.at(path))
    }

    /// Whether no case has a text.
    fn is_empty(&self) -> bool {
        match self {
            Self::One(_) => false,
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
    /// The text of the key in the source language.
    source: Option<&'a Text>,
    /// Whether the files of the language have this name already.
    is_taken: &'a dyn Fn(&str) -> bool,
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
        source: Option<&'a Text>,
        is_taken: &'a dyn Fn(&str) -> bool,
    ) -> Result<Self, String> {
        let mut made = Self {
            language,
            key,
            source,
            is_taken,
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
    /// `path` says where it is, such as `device.iphone.width.20`, and `outer` has its parts.
    fn value(
        &mut self,
        text: &Text,
        path: &str,
        outer: &[(Kind, &str)],
    ) -> Result<Option<Plist>, String> {
        let kinds = match text {
            Text::One(text) => {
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
            Kind::Plural => return self.plural(values, path, outer).map(Some),
            Kind::Device => "NSStringDeviceSpecificRuleType",
            Kind::Width => "NSStringVariableWidthRuleType",
        };
        let kind_name = kind.name();
        if outer.iter().any(|(it, _)| *it == kind) {
            let message = format!("String cannot be varied by {kind_name} more than once");
            return Err(self.error(&message, ""));
        }

        let mut cases = Vec::new();
        for (case, value) in values {
            let path = match path {
                "" => format!("{kind_name}.{case}"),
                _ => format!("{path}.{kind_name}.{case}"),
            };
            let outer = [outer, &[(kind, case.as_str())]].concat();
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
                    let name = names.find(|it| !(self.is_taken)(it)).unwrap_or_default();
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

    fn plural(
        &mut self,
        values: &[(String, Text)],
        path: &str,
        outer: &[(Kind, &str)],
    ) -> Result<Plist, String> {
        let mut cases = Vec::new();
        for (case, value) in values {
            let Text::One(text) = value else {
                let place = match path {
                    "" => format!("plural.{case}"),
                    _ => format!("{path}.plural.{case}"),
                };
                return Err(self.error("Plural case cannot be further varied", &place));
            };
            cases.push((case.clone(), text.clone()));
        }
        let source_texts = self.source.map_or_else(Vec::new, |it| it.at(outer));
        let (entry, warning) =
            plural::entry(&cases, &source_texts).map_err(|error| self.error(&error, path))?;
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

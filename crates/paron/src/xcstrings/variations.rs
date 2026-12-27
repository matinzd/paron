//! The texts that a catalogue has more than once for one key: by device, by width or by a number.
//!
//! A `.stringsdict` has them. The rules and most messages are those of `xcstringstool` of
//! Xcode 27.2.

use super::specifiers::{Piece, SUBSTITUTION, pieces};
use super::{plural, string_unit};
use crate::formats::json::Json;
use crate::formats::plist::{Plist, PlistDict};

/// What the texts of one key become in one language.
pub(super) struct Variations<'a> {
    language: &'a str,
    key: &'a str,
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
        localization: &Json,
    ) -> Result<Self, String> {
        let mut made = Self {
            language,
            key,
            entries: Vec::new(),
            fallback: None,
            warnings: Vec::new(),
        };
        if let Some(entry) = made.value(localization, "")? {
            made.entries.push((key.to_string(), entry));
        }
        Ok(made)
    }

    /// A text or the rule for its variations, or nothing when it has no variations.
    ///
    /// `path` says where it is, such as `device.iphone.width.20`. Xcode reads no other text of an
    /// entry that has variations.
    fn value(&mut self, node: &Json, path: &str) -> Result<Option<Plist>, String> {
        let Some(variations) = node.get("variations") else {
            return self.text(node, path).map(|text| Some(Plist::String(text)));
        };
        let Json::Object(kinds) = variations else {
            return Err(self.error("The variations are damaged", path));
        };
        let mut all = kinds.iter();
        let (kind, values) = match (all.next(), all.next()) {
            (None, _) => return Ok(None),
            (Some((kind, Json::Object(values))), None) => (kind.as_str(), values),
            (Some(_), None) => return Err(self.error("The variations are damaged", path)),
            // Xcode keeps one of them, without a message.
            (Some((one, _)), Some((other, _))) => {
                let message = format!("The text varies by {one} and by {other} at once");
                return Err(self.error(&message, path));
            }
        };
        if values.is_empty() {
            return Ok(None);
        }
        let rule = match kind {
            "plural" => return self.plural(values, path).map(Some),
            "device" => "NSStringDeviceSpecificRuleType",
            "width" => "NSStringVariableWidthRuleType",
            _ => return Err(self.error(&format!("Cannot vary a text by {kind}"), path)),
        };
        if path.split('.').any(|it| it == kind) {
            let message = format!("String cannot be varied by {kind} more than once");
            return Err(self.error(&message, ""));
        }

        let mut cases = Vec::new();
        let mut has_fallback = false;
        for (case, value) in values {
            let path = match path {
                "" => format!("{kind}.{case}"),
                _ => format!("{path}.{kind}.{case}"),
            };
            if kind == "width" && case.parse::<i64>().is_err() {
                return Err(self.error(&format!("'{case}' is no width"), &path));
            }
            let Some(made) = self.value(value, &path)? else {
                let warning = self.error("No variations specified", &path);
                self.warnings.push(warning);
                continue;
            };
            if (kind, case.as_str()) == ("device", "other") {
                let Plist::String(text) = made else {
                    return Err(self.error("Fallback value cannot be further varied", &path));
                };
                if self.fallback.replace(text).is_some() {
                    let message = "String has multiple fallback values that need to be written to \
                                   .strings file, but only one can be written";
                    return Err(self.error(message, ""));
                }
                has_fallback = true;
                continue;
            }
            // A rule for the width has only texts, so another rule is an entry of its own.
            let made = match made {
                Plist::Dict(_) if kind == "width" => {
                    let name = format!("{}|==|{path}", self.key);
                    self.entries.push((name.clone(), made));
                    Plist::String(name)
                }
                _ => made,
            };
            cases.push((case.clone(), made));
        }
        if cases.is_empty() && !has_fallback {
            return Ok(None);
        }
        let cases = Plist::Dict(PlistDict::from_entries(cases));
        Ok(Some(Plist::Dict(PlistDict::from_entries(vec![(
            rule.to_string(),
            cases,
        )]))))
    }

    fn plural(
        &mut self,
        values: &std::collections::BTreeMap<String, Json>,
        path: &str,
    ) -> Result<Plist, String> {
        let mut cases = Vec::new();
        for (case, value) in values {
            if value.get("variations").is_some() {
                let message = format!("The plural case {case} cannot be further varied");
                return Err(self.error(&message, path));
            }
            let text = value
                .get("stringUnit")
                .and_then(|unit| unit.get("value"))
                .and_then(Json::as_str)
                .ok_or_else(|| self.error(&format!("The plural case {case} has no text"), path))?;
            cases.push((case.clone(), text.to_string()));
        }
        let (entry, warning) = plural::entry(&cases).map_err(|error| self.error(&error, path))?;
        self.warnings
            .extend(warning.map(|warning| self.error(&warning, path)));
        Ok(entry)
    }

    fn text(&self, node: &Json, path: &str) -> Result<String, String> {
        let text = string_unit(node).ok_or_else(|| self.error("There is no text", path))?;
        let undefined = pieces(&text).into_iter().find_map(|piece| match piece {
            Piece::Specifier(it) if it.conversion == SUBSTITUTION => it.name,
            _ => None,
        });
        match undefined {
            Some(name) => Err(self.error(
                &format!("Referencing undefined substitution '{name}'"),
                path,
            )),
            None => Ok(text),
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

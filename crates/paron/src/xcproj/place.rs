//! The values of a `project.xcproj`. Each one knows where it is, so that an error can say it.

use std::collections::BTreeMap;

use crate::formats::json::Json;

/// A value, and its place in the file, such as `targets[0].build-phases[2]`.
#[derive(Debug, Clone)]
pub(super) struct Place<'a> {
    at: String,
    value: &'a Json,
}

impl<'a> Place<'a> {
    pub(super) fn root(value: &'a Json) -> Self {
        let at = String::new();
        Self { at, value }
    }

    fn inside(&self, key: &str, value: &'a Json) -> Self {
        let dot = if self.at.is_empty() { "" } else { "." };
        let at = format!("{}{dot}{key}", self.at);
        Self { at, value }
    }

    /// The text of an error about this value.
    pub(super) fn error(&self, message: &str) -> String {
        if self.at.is_empty() {
            message.to_string()
        } else {
            format!("{}: {message}", self.at)
        }
    }

    pub(super) fn is_object(&self) -> bool {
        matches!(self.value, Json::Object(_))
    }

    pub(super) fn is_list(&self) -> bool {
        matches!(self.value, Json::Array(_))
    }

    /// The text of a number, as the file has it.
    pub(super) fn number(&self) -> Option<&'a str> {
        match self.value {
            Json::Number(text) => Some(text),
            _ => None,
        }
    }

    pub(super) fn text(&self) -> Result<&'a str, String> {
        match self.value {
            Json::String(text) => Ok(text),
            _ => Err(self.error("this has to be text")),
        }
    }

    pub(super) fn flag(&self) -> Result<bool, String> {
        match self.value {
            Json::Bool(flag) => Ok(*flag),
            _ => Err(self.error("this has to be true or false")),
        }
    }

    pub(super) fn list(&self) -> Result<Vec<Place<'a>>, String> {
        let Json::Array(items) = self.value else {
            return Err(self.error("this has to be a list"));
        };
        let items = items.iter().enumerate().map(|(index, value)| {
            let at = format!("{}[{index}]", self.at);
            Place { at, value }
        });
        Ok(items.collect())
    }

    pub(super) fn texts(&self) -> Result<Vec<String>, String> {
        let items = self.list()?.into_iter();
        items.map(|it| it.text().map(str::to_string)).collect()
    }

    /// The text of a script, which can be a list of lines.
    pub(super) fn lines(&self) -> Result<String, String> {
        if self.is_list() {
            Ok(self.texts()?.join("\n"))
        } else {
            self.text().map(str::to_string)
        }
    }

    /// The entries of a table whose keys the user chooses, such as the paths of files.
    pub(super) fn entries(&self) -> Result<Vec<(&'a str, Place<'a>)>, String> {
        let Json::Object(map) = self.value else {
            return Err(self.error("this has to be an object"));
        };
        let entries = map.iter();
        let entries = entries.map(|(key, value)| (key.as_str(), self.inside(key, value)));
        Ok(entries.collect())
    }

    /// What `choices` has for this word.
    pub(super) fn choice<T: Copy>(&self, choices: &[(&str, T)]) -> Result<T, String> {
        let word = self.text()?;
        let choice = choices.iter().find(|(name, _)| *name == word);
        let choice = choice.ok_or_else(|| self.error(&format!("\"{word}\" is not known here")))?;
        Ok(choice.1)
    }

    /// Read an object with `read`. A key that is left after that is an error: it can be from
    /// a newer Xcode, and the app would be wrong without it.
    pub(super) fn read<T>(
        &self,
        read: impl FnOnce(&mut Keys<'a>) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut keys = Keys {
            place: self.clone(),
            left: self.entries()?.into_iter().collect(),
        };
        let result = read(&mut keys)?;
        match keys.left.keys().next() {
            Some(key) => Err(self.error(&format!("the key \"{key}\" is not known here"))),
            None => Ok(result),
        }
    }
}

/// The keys of an object that nobody has read yet.
#[derive(Debug)]
pub(super) struct Keys<'a> {
    place: Place<'a>,
    left: BTreeMap<&'a str, Place<'a>>,
}

impl<'a> Keys<'a> {
    pub(super) fn has(&self, key: &str) -> bool {
        self.left.contains_key(key)
    }

    pub(super) fn error(&self, message: &str) -> String {
        self.place.error(message)
    }

    /// The value of a key. `null` is the same as no value.
    pub(super) fn take(&mut self, key: &str) -> Option<Place<'a>> {
        let value = self.left.remove(key);
        value.filter(|it| *it.value != Json::Null)
    }

    pub(super) fn need(&mut self, key: &str) -> Result<Place<'a>, String> {
        let value = self.take(key);
        value.ok_or_else(|| self.error(&format!("there is no \"{key}\"")))
    }

    pub(super) fn text(&mut self, key: &str) -> Result<Option<String>, String> {
        let value = self.take(key);
        value.map(|it| it.text().map(str::to_string)).transpose()
    }

    pub(super) fn flag(&mut self, key: &str) -> Result<bool, String> {
        self.take(key).map_or(Ok(false), |it| it.flag())
    }

    pub(super) fn list(&mut self, key: &str) -> Result<Vec<Place<'a>>, String> {
        self.take(key).map_or(Ok(Vec::new()), |it| it.list())
    }

    pub(super) fn texts(&mut self, key: &str) -> Result<Vec<String>, String> {
        self.take(key).map_or(Ok(Vec::new()), |it| it.texts())
    }

    pub(super) fn entries(&mut self, key: &str) -> Result<Vec<(&'a str, Place<'a>)>, String> {
        self.take(key).map_or(Ok(Vec::new()), |it| it.entries())
    }

    /// Leave out keys that say nothing about a build.
    pub(super) fn ignore(&mut self, keys: &[&str]) {
        self.left.retain(|key, _| !keys.contains(key));
    }
}

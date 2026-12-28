//! The rules for the phrases of App Shortcuts, in the code and in their translations.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::NameRule;

/// What a phrase has in the place of the name of the app.
const APP_NAME: &str = "applicationName";

/// The names in `${…}`, without the one of the app.
fn parameters(phrase: &str) -> impl Iterator<Item = &str> {
    let parts = phrase.split("${").skip(1);
    let names = parts.filter_map(|it| Some(it.split_once('}')?.0));
    names.filter(|it| *it != APP_NAME)
}

/// What is wrong with a phrase for an intent, which is one of the description.
pub(super) fn mistake(phrase: &str, intent: &Value, rule: NameRule) -> Option<String> {
    let app_name = format!("${{{APP_NAME}}}");
    if rule == NameRule::Needed && !phrase.contains(&app_name) {
        return Some(format!(
            "Every App Shortcut utterance should contain '{app_name}'"
        ));
    }
    let mut names = parameters(phrase);
    let name = names.next()?;
    if names.next().is_some() {
        return Some("A single phrase can only use a single parameter".into());
    }
    let mut all = intent["parameters"].as_array().into_iter().flatten();
    let Some(parameter) = all.find(|it| it["name"] == name) else {
        let intent = intent["identifier"].as_str().unwrap_or_default();
        return Some(format!("Parameter named {name} not found in {intent}"));
    };
    let kind = &parameter["valueType"];
    let has_known_values = kind.get("entity").or(kind.get("linkEnumeration")).is_some();
    (!has_known_values)
        .then(|| format!("'AppEntity' and 'AppEnum' are the only allowed types for '{name}'"))
}

/// The translations of one phrase, or of all phrases of one App Shortcut.
#[derive(Debug)]
pub(crate) struct Translation {
    /// The phrase in the code. For all phrases it is the first one.
    pub(crate) key: String,
    /// Only a string catalogue says it.
    pub(crate) language: Option<String>,
    pub(crate) texts: Vec<String>,
}

/// What Apple's `appshortcutstringsprocessor` says about translations, for the description of the
/// app that they are in.
pub(crate) fn check_translations(
    translations: &[Translation],
    description: &Value,
    rule: NameRule,
) -> Vec<Value> {
    let list = |key: &str| description[key].as_array().into_iter().flatten();
    let mut out = Vec::new();
    for Translation {
        key,
        language,
        texts,
    } in translations
    {
        let has_phrase = |it: &&Value| {
            let mut phrases = it["phraseTemplates"].as_array().into_iter().flatten();
            phrases.any(|it| it["key"] == **key)
        };
        let intents = list("autoShortcuts").filter(has_phrase);
        let intents = intents.filter_map(|it| it["actionIdentifier"].as_str());
        let intents: BTreeSet<_> = intents.collect();
        let is_negative = list("negativePhrases").any(|it| it["phrase"]["key"] == **key);
        let mut say = |status: &str, language: Option<&String>, message: String| {
            let mut one = json!({ "key": key, "message": message, "status": status });
            if let Some(language) = language {
                one["languageCode"] = json!(language);
            }
            // The same phrase can be in the code and in the translation.
            if !out.contains(&one) {
                out.push(one);
            }
        };
        if intents.is_empty() && !is_negative {
            let message = "This phrase is not used in any App Shortcut or as a Negative Phrase";
            say("warning", language.as_ref(), message.into());
        }
        let own = [(key, None)].into_iter();
        for (text, language) in own.chain(texts.iter().map(|it| (it, language.as_ref()))) {
            for intent in &intents {
                let intent = &description["actions"][intent];
                if let Some(message) = mistake(text, intent, rule) {
                    say("error", language, message);
                }
            }
            if intents.is_empty()
                && is_negative
                && let Some(name) = parameters(text).next()
            {
                let message = format!("Invalid negative phrase, found parameter named '{name}'");
                say("error", language, message);
            }
        }
    }
    out
}

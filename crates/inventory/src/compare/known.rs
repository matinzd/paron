//! The differences that are accepted, each with a reason.

use super::{App, Difference};

/// A line of `known-differences.tsv`. Each part but the reason can have `*` for any text.
#[derive(Debug)]
pub struct Rule {
    app: String,
    file: String,
    text: String,
    pub reason: String,
}

#[derive(Debug)]
pub struct Known(Vec<Rule>);

/// What the list says about one app.
#[derive(Default)]
pub struct CheckedApp<'a> {
    pub new: Vec<&'a Difference>,
    /// The differences of each rule that the app needed.
    pub known: Vec<(&'a Rule, Vec<&'a Difference>)>,
}

/// What the list says about all apps.
pub struct Checked<'a> {
    pub apps: Vec<CheckedApp<'a>>,
    /// The rules that nothing needed.
    pub gone: Vec<&'a Rule>,
}

impl Checked<'_> {
    pub fn is_as_expected(&self) -> bool {
        self.gone.is_empty() && self.apps.iter().all(|app| app.new.is_empty())
    }
}

impl Rule {
    pub fn line(&self) -> String {
        format!("{} {}: {}", self.app, self.file, self.text)
    }

    fn matches(&self, app: &str, difference: &Difference) -> bool {
        matches(&self.app, app)
            && matches(&self.file, &difference.file)
            && matches(&self.text, &difference.text)
    }
}

impl Known {
    pub fn read(text: &str) -> Result<Self, String> {
        let lines = text.lines().enumerate();
        let lines = lines.filter(|(_, line)| !line.is_empty() && !line.starts_with('#'));
        let rules = lines.map(|(index, line)| {
            let parts: Vec<&str> = line.split('\t').collect();
            let [app, file, text, reason] = parts[..] else {
                return Err(format!(
                    "known-differences.tsv, line {}: it has {} parts and not 4",
                    index + 1,
                    parts.len()
                ));
            };
            let [app, file, text, reason] = [app, file, text, reason].map(str::to_string);
            Ok(Rule {
                app,
                file,
                text,
                reason,
            })
        });
        rules.collect::<Result<_, _>>().map(Self)
    }

    /// Look for the rule of each difference. With only some of the apps, a rule is gone when it is for
    /// one of them. With all the examples, it is gone too when it is for all apps, or for one that is
    /// not in `others`, the apps that are compared by themselves.
    pub fn check<'a>(&'a self, apps: &'a [App], others: Option<&[String]>) -> Checked<'a> {
        let mut used = vec![false; self.0.len()];
        let apps_checked = apps.iter().map(|app| {
            let mut checked = CheckedApp::default();
            for difference in &app.differences {
                let rule = self
                    .0
                    .iter()
                    .position(|it| it.matches(&app.name, difference));
                let Some(index) = rule else {
                    checked.new.push(difference);
                    continue;
                };
                used[index] = true;
                let rule = &self.0[index];
                match checked
                    .known
                    .iter_mut()
                    .find(|(it, _)| std::ptr::eq(*it, rule))
                {
                    Some((_, all)) => all.push(difference),
                    None => checked.known.push((rule, vec![difference])),
                }
            }
            checked
        });
        let checked = apps_checked.collect();
        let rules = self.0.iter().zip(used);
        let gone = rules.filter(|(_, used)| !used).map(|(rule, _)| rule);
        let gone = gone.filter(|rule| {
            apps.iter().any(|app| app.name == rule.app)
                || others.is_some_and(|others| !others.contains(&rule.app))
        });
        Checked {
            apps: checked,
            gone: gone.collect(),
        }
    }
}

/// Whether `text` is `pattern`, where each `*` stands for any text.
pub fn matches(pattern: &str, text: &str) -> bool {
    let Some((start, mut rest)) = pattern.split_once('*') else {
        return pattern == text;
    };
    let Some(mut text) = text.strip_prefix(start) else {
        return false;
    };
    while let Some((part, after)) = rest.split_once('*') {
        let Some(at) = text.find(part) else {
            return false;
        };
        text = &text[at + part.len()..];
        rest = after;
    }
    text.ends_with(rest)
}

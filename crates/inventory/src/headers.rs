//! What the headers of an SDK declare: each class with its superclass and its
//! settable properties, and the cases of each enumeration.
//!
//! Interface Builder names a setting after the property and a choice after the
//! enumeration's case, so these are the names to try.

use std::collections::BTreeMap;
use std::path::Path;

/// A class, or a protocol, which has no superclass.
#[derive(Debug, Default)]
pub struct Class {
    pub superclass: Option<String>,
    /// Name and type, without the pointer.
    pub properties: Vec<(String, String)>,
}

#[derive(Debug, Default)]
pub struct Enumeration {
    /// The cases as a storyboard would write them: `scaleToFill`.
    pub cases: Vec<String>,
    /// Whether several cases can be combined.
    pub is_mask: bool,
}

#[derive(Debug, Default)]
pub struct Headers {
    pub classes: BTreeMap<String, Class>,
    pub enumerations: BTreeMap<String, Enumeration>,
}

impl Headers {
    /// Read the headers of these frameworks.
    pub fn read(sdk: &Path, frameworks: &[&str]) -> Result<Headers, String> {
        let mut headers = Headers::default();
        for framework in frameworks {
            let folder = sdk.join(format!(
                "System/Library/Frameworks/{framework}.framework/Headers"
            ));
            let entries = std::fs::read_dir(&folder)
                .map_err(|error| format!("{}: {error}", folder.display()))?;
            for entry in entries {
                let path = entry.map_err(|error| error.to_string())?.path();
                let bytes =
                    std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
                headers.scan(&String::from_utf8_lossy(&bytes));
            }
        }
        Ok(headers)
    }

    /// Add what the text of one header declares.
    pub fn scan(&mut self, text: &str) {
        let text = without_comments(text);
        let mut current: Option<String> = None;
        let mut lines = text.lines().map(str::trim);
        while let Some(line) = lines.next() {
            if let Some(rest) = line
                .strip_prefix("@interface ")
                .or_else(|| line.strip_prefix("@protocol "))
            {
                // A line that ends in `;` only announces a protocol.
                if rest.ends_with(';') {
                    continue;
                }
                let name = identifier(rest);
                let class = self.classes.entry(name.to_string()).or_default();
                let after = rest[name.len()..].trim_start();
                // `MKMapView` is declared for iOS first, and then for macOS.
                let superclass = after.strip_prefix(':');
                if let Some(superclass) = superclass.filter(|_| class.superclass.is_none()) {
                    class.superclass = Some(identifier(superclass.trim_start()).to_string());
                }
                current = Some(name.to_string());
            } else if line.starts_with("@end") {
                current = None;
            } else if line.starts_with("@property") {
                let owner = current.as_ref().and_then(|name| self.classes.get_mut(name));
                if let (Some(class), Some(property)) = (owner, property(line)) {
                    class.properties.push(property);
                }
            } else if let Some((is_mask, name)) = enumeration(line) {
                let mut body = line.to_string();
                while !body.contains('}') {
                    let Some(next) = lines.next() else { break };
                    body.push('\n');
                    body.push_str(next);
                }
                let cases = cases(&body, &name);
                self.enumerations
                    .insert(name, Enumeration { cases, is_mask });
            }
        }
    }

    /// A class and what it inherits from, nearest first.
    pub fn ancestry<'a>(&'a self, class: &'a str) -> Vec<&'a str> {
        let mut chain = vec![class];
        while let Some(superclass) = chain
            .last()
            .and_then(|name| self.classes.get(*name))
            .and_then(|class| class.superclass.as_deref())
        {
            if chain.contains(&superclass) {
                break;
            }
            chain.push(superclass);
        }
        chain
    }
}

fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start..]
            .find("*/")
            .map_or("", |end| &rest[start + end + 2..]);
    }
    out.push_str(rest);
    out.lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

fn identifier(text: &str) -> &str {
    let end = text
        .find(|c: char| !c.is_alphanumeric() && c != '_')
        .unwrap_or(text.len());
    &text[..end]
}

/// The name and the type of a property that can be set.
fn property(line: &str) -> Option<(String, String)> {
    let mut rest = line.strip_prefix("@property")?.trim_start();
    if rest.starts_with('(') {
        let (attributes, after) = rest.split_once(')')?;
        if attributes.contains("readonly") || attributes.contains("class") {
            return None;
        }
        rest = after.trim_start();
    }
    let declaration = rest.split(';').next()?;
    let mut words: Vec<&str> = declaration
        .split(|c: char| c.is_whitespace() || c == '*')
        .filter(|word| !word.is_empty())
        .filter(|word| !["nullable", "nonnull", "IBOutlet", "__kindof", "unsigned"].contains(word))
        .collect();
    // What follows the name is the availability, in capitals or with arguments.
    let kind = words.first().map(|word| identifier(word).to_string())?;
    words.remove(0);
    let name = words.iter().find(|word| {
        word.starts_with(|c: char| c.is_ascii_lowercase()) && identifier(word) == **word
    })?;
    Some(((*name).to_string(), kind))
}

/// The name of the enumeration that a line starts, and whether it is a mask.
fn enumeration(line: &str) -> Option<(bool, String)> {
    let rest = line.strip_prefix("typedef ")?;
    let (kind, arguments) = rest.split_once('(')?;
    let is_mask = match kind.trim() {
        "NS_OPTIONS" => true,
        "NS_ENUM" | "NS_CLOSED_ENUM" => false,
        _ => return None,
    };
    let name = identifier(arguments.split_once(',')?.1.trim_start());
    (!name.is_empty()).then(|| (is_mask, name.to_string()))
}

/// The cases between the braces, without the words they all start with.
fn cases(body: &str, name: &str) -> Vec<String> {
    let inside = body.split_once('{').map_or("", |(_, rest)| rest);
    let inside = inside.split('}').next().unwrap_or("");
    let names: Vec<&str> = inside
        .split(['\n', ','])
        .map(|case| identifier(case.trim()))
        .filter(|case| case.starts_with(|c: char| c.is_ascii_uppercase()))
        .collect();
    // `UIControlEvents` has cases that start with `UIControlEvent`.
    let prefix = [name, name.trim_end_matches('s')]
        .into_iter()
        .find(|start| names.iter().all(|case| case.starts_with(start)))
        .unwrap_or_else(|| common_start(&names));
    let mut cases = Vec::new();
    for case in names.iter().filter_map(|case| case.strip_prefix(prefix)) {
        let case = lower_first(case);
        // A line such as `Baseline = LastBaseline,` can name a case again.
        if !case.is_empty() && !cases.contains(&case) {
            cases.push(case);
        }
    }
    cases
}

/// The longest start that every name has, up to the last capital after it.
fn common_start<'a>(names: &[&'a str]) -> &'a str {
    let Some(first) = names.first() else {
        return "";
    };
    let shared = names.iter().fold(first.len(), |length, name| {
        first
            .bytes()
            .zip(name.bytes())
            .take(length)
            .take_while(|(a, b)| a == b)
            .count()
    });
    let is_start = |at: &usize| {
        names
            .iter()
            .all(|name| name[*at..].starts_with(|c: char| c.is_ascii_uppercase()))
    };
    let end = (1..=shared).rev().find(is_start).unwrap_or(0);
    &first[..end]
}

/// The way Interface Builder writes a name: `StackView` becomes `stackView`.
pub fn lower_first(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map(|first| first.to_ascii_lowercase().to_string() + letters.as_str())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "
        /* @interface Hidden : NSObject */
        typedef NS_ENUM(NSInteger, UIThingStyle) {
            UIThingStylePlain,      // the default
            UIThingStyleRoundedRect = 3,
        } API_AVAILABLE(ios(9.0));
        typedef NS_ENUM(NSInteger, NSLineBreakMode) {
            NSLineBreakByWordWrapping = 0, NSLineBreakByClipping };
        typedef NS_ENUM(NSInteger, UIThingAxis) {
            UIThingAxisHorizontal = 0,
            UIThingAxisVertical, UIThingAxisVertical
        };
        typedef NS_OPTIONS(NSUInteger, UIThingEvents) {
            UIThingEventTouch = 1 << 0,
        };
        @protocol Later;
        UIKIT_EXTERN API_AVAILABLE(ios(9.0))
        @interface UIThing : UIView <NSCoding>
        @property(nonatomic) UIThingStyle style API_AVAILABLE(ios(9.0));
        @property(nonatomic,getter=isOn) BOOL on;
        @property(nullable, nonatomic, strong) UIColor *tintColor UI_APPEARANCE_SELECTOR;
        @property(nonatomic, readonly) CGFloat width;
        @end
        @interface UIThing : NSView
        @end
        @interface UIThing (More)
        @property(nonatomic, copy) NSArray<UIView *> *parts;
        @end";

    #[test]
    fn a_header_gives_classes_properties_and_cases() {
        let mut headers = Headers::default();
        headers.scan(HEADER);

        let thing = &headers.classes["UIThing"];
        assert_eq!(thing.superclass.as_deref(), Some("UIView"));
        let names: Vec<(&str, &str)> = thing
            .properties
            .iter()
            .map(|(name, kind)| (name.as_str(), kind.as_str()))
            .collect();
        // What is read-only cannot be set in a storyboard.
        assert_eq!(
            names,
            [
                ("style", "UIThingStyle"),
                ("on", "BOOL"),
                ("tintColor", "UIColor"),
                ("parts", "NSArray"),
            ]
        );
        assert!(!headers.classes.contains_key("Hidden"));
        assert!(!headers.classes.contains_key("Later"));

        assert_eq!(
            headers.enumerations["UIThingStyle"].cases,
            ["plain", "roundedRect"]
        );
        assert_eq!(
            headers.enumerations["NSLineBreakMode"].cases,
            ["wordWrapping", "clipping"]
        );
        assert_eq!(
            headers.enumerations["UIThingAxis"].cases,
            ["horizontal", "vertical"]
        );
        let events = &headers.enumerations["UIThingEvents"];
        assert!(events.is_mask);
        assert_eq!(events.cases, ["touch"]);
    }

    #[test]
    fn a_class_knows_what_it_inherits_from() {
        let mut headers = Headers::default();
        headers.scan("@interface A : B\n@end\n@interface B : C\n@end\n@interface D : D\n@end");
        assert_eq!(headers.ancestry("A"), ["A", "B", "C"]);
        assert_eq!(headers.ancestry("D"), ["D"]);
    }
}

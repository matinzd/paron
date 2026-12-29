//! The Swift code of the classes in a definition.

use std::fmt::Write as _;

use super::Options;
use super::model::{
    Definition, Item, Limits, Since, Type, Value, checked, dicts, flag, needed, text,
};
use crate::formats::plist::{Plist, PlistDict};

const INTENTS: &str = "@available(iOS 12.0, macOS 11.0, watchOS 5.0, *) \
                       @available(tvOS, unavailable)";
const LATER: &str = "@available(iOS 13.0, macOS 11.0, watchOS 6.0, *)";
const COLLECTIONS: &str = "@available(iOS 14.0, macOS 11.0, watchOS 7.0, *)";
const BEFORE_COLLECTIONS: &str = "@available(iOS, introduced: 13.0, deprecated: 14.0, message: \"\")\n\
     @available(watchOS, introduced: 6.0, deprecated: 7.0, message: \"\")";

/// The codes that each response has. Those of the definition start at 100.
const CODES: &[&str] = &[
    "ready",
    "continueInApp",
    "inProgress",
    "success",
    "failure",
    "failureRequiringAppLaunch",
];

pub(super) fn generate(
    definition: &Definition<'_>,
    options: Options<'_>,
    source: &str,
) -> Result<Vec<(String, String)>, String> {
    let writer = Writer {
        definition,
        prefix: options.class_prefix,
        access: if options.is_internal {
            "internal"
        } else {
            "public"
        },
    };
    let mut files = Vec::new();
    let mut add = |class: &str, code: Result<Code, String>| {
        let code = code.map_err(|error| format!("{class}: {error}"))?;
        files.push((format!("{class}.swift"), code.file(source)));
        Ok::<_, String>(())
    };
    for intent in &definition.intents {
        add(&intent.class, writer.intent(intent))?;
    }
    for class in &definition.types {
        add(&class.class, writer.object(class))?;
    }
    for class in definition.enums.iter().filter(|it| it.has_file()) {
        add(&class.class, writer.enumeration(class))?;
    }
    Ok(files)
}

/// The declarations of one file.
struct Code {
    parts: Vec<String>,
    needs_core_location: bool,
}

impl Code {
    fn file(&self, source: &str) -> String {
        let imports = match self.needs_core_location {
            true => "import Intents\nimport CoreLocation",
            false => "import Intents",
        };
        let parts = self.parts.join("\n\n");
        format!(
            "// Made from {source}. Each build writes this file again.\n\n\
             #if canImport(Intents)\n\n{imports}\n\n{parts}\n\n#endif\n"
        )
    }
}

fn needs_core_location(values: &[Value<'_>]) -> bool {
    values.iter().any(Value::needs_core_location)
}

/// Everything between the braces of a declaration, one step to the right.
fn block(head: &str, members: &[String]) -> String {
    let mut code = format!("{head} {{\n");
    for line in members.join("\n\n").lines() {
        if !line.is_empty() {
            code.push_str("    ");
            code.push_str(line);
        }
        code.push('\n');
    }
    code.push('}');
    code
}

pub(super) fn capitalised(text: &str) -> String {
    let mut characters = text.chars();
    let first = characters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(characters).collect()
}

impl Since {
    fn line(self) -> &'static str {
        match self {
            Self::Always => "",
            Self::Later => "@available(iOS 13.0, macOS 10.16, watchOS 6.0, *)\n",
            Self::CurrencyAmount => "@available(iOS 12.0, macOS 12.0, watchOS 5.0, *)\n",
        }
    }
}

/// A method that the app has, once with a closure and once as an `async` one.
struct Method<'a> {
    /// The class of the intent, and the name that the methods of Objective-C have for it.
    intent: (&'a str, &'a str),
    /// What the method is called, and the parameter of the intent that it is about.
    verb: &'a str,
    parameter: String,
    ending: &'a str,
    since: &'a str,
    is_optional: bool,
    has_search: bool,
    can_fail: bool,
    answer: String,
}

impl Method<'_> {
    fn both(&self) -> String {
        let Self {
            intent: (class, intent),
            verb,
            parameter,
            ending,
            since,
            answer,
            ..
        } = self;
        let optional = if self.is_optional { "optional " } else { "" };
        let name = format!("{verb}{parameter}{ending}");
        let is_about_intent = parameter.is_empty();
        let (label, with) = match is_about_intent {
            true => ("intent", "completion"),
            false => ("for intent", "with completion"),
        };
        let (mut labels, mut arguments) = (
            label.replace(" intent", "") + ":",
            format!("{label}: {class}"),
        );
        let mut selector = match is_about_intent {
            true => format!("{name}{intent}:completion:"),
            false => format!("{name}For{intent}:withCompletion:"),
        };
        if self.has_search {
            labels.push_str("searchTerm:");
            arguments.push_str(", searchTerm: String?");
            selector = selector.replace(":with", ":searchTerm:with");
        }
        let (closure, throws) = match self.can_fail {
            true => (format!("({answer}?, Error?)"), " throws"),
            false => (format!("({answer})"), ""),
        };
        // The form with a closure is as old as intents.
        let first = match is_about_intent {
            true => String::new(),
            false => format!("{since}\n"),
        };
        format!(
            "{first}@available(*, renamed: \"{name}({labels})\")\n\
             @objc({selector})\n\
             {optional}func {name}({arguments}, {with}: @escaping {closure} -> Swift.Void)\n\n\
             {since}\n\
             @objc({selector})\n\
             {optional}func {name}({arguments}) async{throws} -> {answer}"
        )
    }
}

struct Writer<'a> {
    definition: &'a Definition<'a>,
    prefix: &'a str,
    access: &'static str,
}

impl Writer<'_> {
    fn intent(&self, intent: &Item<'_>) -> Result<Code, String> {
        let Item { name, class, dict } = intent;
        let owner = format!("{}{}", self.prefix, capitalised(name));
        let values =
            self.definition
                .values(dict, "INIntentParameters", "INIntentParameter", &owner)?;
        let empty = PlistDict::from_entries(Vec::new());
        let response = match dict.get("INIntentResponse") {
            Some(Plist::Dict(response)) => response,
            _ => &empty,
        };
        let answers = self.definition.values(
            response,
            "INIntentResponseParameters",
            "INIntentResponseParameter",
            &owner,
        )?;
        let access = self.access;
        let mut parts = self.own_enums(&owner, &[&values, &answers])?;
        parts.push(format!(
            "{INTENTS}\n@objc({class})\n{}",
            block(
                &format!("{access} class {class}: INIntent"),
                &[self.properties(&values, "")]
            )
        ));
        parts.push(self.handling(intent, &owner, &values)?);
        parts.extend(self.response(class, response, &answers)?);
        for value in values.iter().filter(|it| it.is_resolved()) {
            parts.extend(self.own_result(&owner, value)?);
        }
        Ok(Code {
            parts,
            needs_core_location: needs_core_location(&values) || needs_core_location(&answers),
        })
    }

    /// The enums that an older Xcode wrote into the code of the intent.
    fn own_enums(&self, owner: &str, values: &[&[Value<'_>]]) -> Result<Vec<String>, String> {
        let enums = self.definition.enums.iter().filter(|it| !it.has_file());
        let enums = enums.map(|it| (format!("{owner}{}", it.name), it));
        let enums = enums.filter(|(class, _)| {
            let mut values = values.iter().copied().flatten();
            values.any(|it| matches!(&it.class, Type::Enum(used) if used == class))
        });
        let enums = enums.map(|(class, it)| {
            let deprecated = |system: &str, version: &str| {
                format!(
                    "@available({system}, introduced: {version}, deprecated: {version}, \
                     message: \"Give {name} its own file in the definition\", \
                     renamed: \"{name}\")",
                    name = it.class
                )
            };
            Ok(format!(
                "{}\n{}\n{}",
                deprecated("iOS", "12.0"),
                deprecated("watchOS", "5.0"),
                self.cases(&class, it)?
            ))
        });
        enums.collect()
    }

    /// `since` is a line that each property has when it has none of its own.
    fn properties(&self, values: &[Value<'_>], since: &str) -> String {
        let access = self.access;
        let mut code = String::new();
        for value in values {
            let since = match value.since().line() {
                "" => since,
                own => own,
            };
            let (name, declared) = (value.name, value.declared());
            _ = writeln!(code, "{since}@NSManaged {access} var {name}: {declared}");
        }
        code
    }

    /// The protocol for the class that answers.
    fn handling(
        &self,
        intent: &Item<'_>,
        owner: &str,
        values: &[Value<'_>],
    ) -> Result<String, String> {
        let class = intent.class.as_str();
        let whole = |verb, is_optional| Method {
            intent: (class, intent.name),
            verb,
            parameter: String::new(),
            ending: "",
            since: LATER,
            is_optional,
            has_search: false,
            can_fail: false,
            answer: format!("{class}Response"),
        };
        let mut methods = Vec::new();
        // A widget shows the values that a user has chosen, and nothing is carried out.
        let is_for_widgets = flag(intent.dict, "INIntentEligibleForWidgets");
        if !is_for_widgets {
            methods.push(whole("handle", false).both());
        }
        for value in values.iter().filter(|it| it.is_resolved()) {
            let result = match value.has_own_result()? {
                true => format!("{owner}{}ResolutionResult", capitalised(value.name)),
                false => value.result()?,
            };
            let method = Method {
                verb: "resolve",
                parameter: capitalised(value.name),
                answer: value.answers(&result),
                ..whole("", false)
            };
            methods.push(method.both());
        }
        let with_options = || values.iter().filter(|it| it.has_options());
        let (with_search, others): (Vec<_>, Vec<_>) =
            with_options().partition(|it| it.has_search());
        for value in with_search.into_iter().chain(others) {
            let method = Method {
                verb: "provide",
                parameter: capitalised(value.name),
                ending: "OptionsCollection",
                since: COLLECTIONS,
                has_search: value.has_search(),
                can_fail: true,
                answer: format!("INObjectCollection<{}>", value.offered()),
                ..whole("", false)
            };
            methods.push(method.both());
        }
        methods.push(whole("confirm", true).both());
        if is_for_widgets {
            methods.push(whole("handle", true).both());
        }
        let name = intent.name;
        for value in with_options() {
            let (parameter, answer) = (capitalised(value.name), value.optional());
            methods.push(format!(
                "{COLLECTIONS}\n\
                 @objc(default{parameter}For{name}:)\n\
                 optional func default{parameter}(for intent: {class}) -> {answer}"
            ));
        }
        for value in with_options() {
            let (parameter, item) = (capitalised(value.name), value.in_list());
            methods.push(format!(
                "{BEFORE_COLLECTIONS}\n\
                 @objc(provide{parameter}OptionsFor{name}:withCompletion:)\n\
                 optional func provide{parameter}Options(for intent: {class}, \
                 with completion: @escaping ([{item}]?, Error?) -> Swift.Void)"
            ));
        }
        let access = self.access;
        Ok(format!(
            "{INTENTS}\n@objc({class}Handling)\n{}",
            block(
                &format!("{access} protocol {class}Handling: NSObjectProtocol"),
                &methods
            )
        ))
    }

    /// The codes and the class of the response.
    fn response(
        &self,
        class: &str,
        response: &PlistDict,
        values: &[Value<'_>],
    ) -> Result<[String; 2], String> {
        let access = self.access;
        let mut codes = Vec::new();
        for code in dicts(response, "INIntentResponseCodes")? {
            let name = checked(needed(code, "INIntentResponseCodeName")?)?;
            codes.push((name, Used::new(code, values)));
        }
        let place = |name: &str| CODES.iter().position(|it| *it == name);
        // Each response has these, and they come first.
        codes.sort_by_key(|(name, _)| place(name).unwrap_or(CODES.len()));
        let mut cases = "case unspecified = 0".to_string();
        let own = codes.iter().map(|(name, _)| *name);
        let own = own.filter(|it| place(it).is_none());
        let mut number = " = 100";
        for name in CODES.iter().copied().chain(own) {
            let used = codes.iter().find(|(it, _)| *it == name);
            if used.is_some_and(|(_, used)| used.has_property) {
                _ = write!(cases, "\n{LATER}");
            }
            _ = write!(cases, "\ncase {name}");
            if place(name).is_none() {
                cases += number;
                number = "";
            }
        }
        let mut members = vec![
            self.properties(values, ""),
            format!(
                "@objc {access} fileprivate(set) var code: {class}ResponseCode = .unspecified\n\n\
                 @objc(initWithCode:userActivity:)\n\
                 {access} convenience init(code: {class}ResponseCode, \
                 userActivity: NSUserActivity?) {{\n    \
                 self.init()\n    \
                 self.code = code\n    \
                 self.userActivity = userActivity\n}}"
            ),
        ];
        members.retain(|it| !it.is_empty());
        for (name, used) in &codes {
            if !used.values.is_empty() {
                members.push(self.with_values(class, name, used));
            }
        }
        Ok([
            format!(
                "{INTENTS}\n{}",
                block(
                    &format!("@objc {access} enum {class}ResponseCode: Int"),
                    &[cases]
                )
            ),
            format!(
                "{INTENTS}\n@objc({class}Response)\n{}",
                block(
                    &format!("{access} class {class}Response: INIntentResponse"),
                    &members
                )
            ),
        ])
    }

    /// The function that makes a response with the values in the text of its code.
    fn with_values(&self, class: &str, name: &str, used: &Used<'_, '_>) -> String {
        let access = self.access;
        let mut arguments: Vec<&Value<'_>> = Vec::new();
        for value in &used.values {
            if !arguments.iter().any(|it| it.name == value.name) {
                arguments.push(value);
            }
        }
        let labels = arguments.iter().map(|it| format!("{}:", it.name));
        let labels = capitalised(&labels.collect::<String>());
        let has = |since| arguments.iter().any(|it| it.since() == since);
        let since = if used.has_property {
            format!("{LATER}\n")
        } else if has(Since::Later) {
            Since::Later.line().to_string()
        } else if has(Since::CurrencyAmount) {
            Since::CurrencyAmount.line().to_string()
        } else {
            String::new()
        };
        let arguments = arguments.iter().enumerate().map(|(index, it)| {
            let is_in_name = index == 0 && name.ends_with(&capitalised(it.name));
            let label = if is_in_name { "_ " } else { "" };
            format!("{label}{}: {}", it.name, it.given())
        });
        let arguments: Vec<String> = arguments.collect();
        let set = used.values.iter().map(|it| it.name);
        let set = set.map(|it| format!("intentResponse.{it} = {it}"));
        let mut lines = vec![format!(
            "let intentResponse = {class}Response(code: .{name}, userActivity: nil)"
        )];
        lines.extend(set);
        lines.push("return intentResponse".to_string());
        let arguments = arguments.join(", ");
        let head = format!("{access} static func {name}({arguments}) -> {class}Response");
        format!(
            "{since}@objc({name}IntentResponseWith{labels})\n{}",
            block(&head, &[lines.join("\n")])
        )
    }

    /// The class of the answers with the reasons for which the app or the system refuses a value.
    fn own_result(&self, owner: &str, value: &Value<'_>) -> Result<Vec<String>, String> {
        if !value.has_own_result()? {
            return Ok(Vec::new());
        }
        let access = self.access;
        let class = format!("{owner}{}", capitalised(value.name));
        let limits: &[&str] = match value.limits() {
            Limits::Nothing => &[],
            Limits::Sign => &["negativeNumbersNotSupported"],
            Limits::Range => &[
                "negativeNumbersNotSupported",
                "greaterThanMaximumValue",
                "lessThanMinimumValue",
            ],
        };
        let reasons = value.reasons()?;
        let reasons = limits.iter().copied().chain(reasons).enumerate();
        let reasons = reasons.map(|(index, reason)| {
            let number = if index == 0 { " = 1" } else { "" };
            format!("case {reason}{number}")
        });
        let reasons: Vec<String> = reasons.collect();
        let unsupported = block(
            &format!(
                "@objc(unsupportedForReason:)\n\
                 {access} class func unsupported(forReason reason: {class}UnsupportedReason) \
                 -> Self"
            ),
            &["return __unsupported(withReason: reason.rawValue)".to_string()],
        );
        let result = value.result()?;
        Ok(vec![
            format!(
                "{LATER}\n{}",
                block(
                    &format!("@objc {access} enum {class}UnsupportedReason: Int"),
                    &[reasons.join("\n")]
                )
            ),
            format!(
                "{LATER}\n@objc({class}ResolutionResult)\n{}",
                block(
                    &format!("{access} class {class}ResolutionResult: {result}"),
                    &[unsupported]
                )
            ),
        ])
    }

    fn object(&self, object: &Item<'_>) -> Result<Code, String> {
        let Item { name, class, dict } = object;
        let access = self.access;
        // `INObject` has the others.
        let mut values = self
            .definition
            .values(dict, "INTypeProperties", "INTypeProperty", "")?;
        values.retain(|it| !it.is_default());
        let mut members = vec![
            self.properties(&values, &format!("{LATER}\n")),
            format!("override {access} class var supportsSecureCoding: Bool {{ true }}"),
        ];
        members.retain(|it| !it.is_empty());
        let function = |selector: String, function: &str, argument: String| {
            let label = argument.split(':').next().unwrap_or_default();
            block(
                &format!(
                    "@objc({selector}:)\n{access} class func {function}(with {argument}) -> Self"
                ),
                &[format!("return super.{function}(with: {label})")],
            )
        };
        let unavailable = |function: &str, argument: &str| {
            block(
                &format!(
                    "@available(*, unavailable)\n\
                     override {access} class func {function}(with {argument}) -> Self"
                ),
                &["fatalError()".to_string()],
            )
        };
        let results = [
            function(
                format!("successWithResolved{name}"),
                "success",
                format!("resolvedObject: {class}"),
            ),
            function(
                format!("disambiguationWith{name}sToDisambiguate"),
                "disambiguation",
                format!("objectsToDisambiguate: [{class}]"),
            ),
            function(
                format!("confirmationRequiredWith{name}ToConfirm"),
                "confirmationRequired",
                format!("objectToConfirm: {class}?"),
            ),
            unavailable("success", "resolvedObject: INObject"),
            unavailable("disambiguation", "objectsToDisambiguate: [INObject]"),
            unavailable("confirmationRequired", "objectToConfirm: INObject?"),
        ];
        Ok(Code {
            needs_core_location: needs_core_location(&values),
            parts: vec![
                format!(
                    "{INTENTS}\n@objc({class})\n{}",
                    block(&format!("{access} class {class}: INObject"), &members)
                ),
                self.result(class, "INObjectResolutionResult", &results),
            ],
        })
    }

    fn result(&self, class: &str, parent: &str, members: &[String]) -> String {
        let access = self.access;
        format!(
            "{LATER} @available(tvOS, unavailable)\n@objc({class}ResolutionResult)\n{}",
            block(
                &format!("{access} class {class}ResolutionResult: {parent}"),
                members
            )
        )
    }

    fn cases(&self, class: &str, enumeration: &Item<'_>) -> Result<String, String> {
        let access = self.access;
        let cases = enumeration.cases()?.into_iter();
        let cases = cases.map(|(name, number)| format!("case `{name}` = {number}"));
        let cases: Vec<String> = cases.collect();
        Ok(block(
            &format!("@objc {access} enum {class}: Int"),
            &[cases.join("\n")],
        ))
    }

    fn enumeration(&self, enumeration: &Item<'_>) -> Result<Code, String> {
        let Item { name, class, .. } = enumeration;
        let access = self.access;
        let results = [
            block(
                &format!(
                    "@objc(successWithResolved{name}:)\n\
                     {access} class func success(with resolvedValue: {class}) -> Self"
                ),
                &["return __success(withResolvedValue: resolvedValue.rawValue)".to_string()],
            ),
            block(
                &format!(
                    "@objc(confirmationRequiredWith{name}ToConfirm:)\n\
                     {access} class func confirmationRequired(with valueToConfirm: {class}) -> Self"
                ),
                &[
                    "return __confirmationRequiredWithValue(toConfirm: valueToConfirm.rawValue)"
                        .to_string(),
                ],
            ),
        ];
        Ok(Code {
            needs_core_location: false,
            parts: vec![
                format!("{INTENTS}\n{}", self.cases(class, enumeration)?),
                self.result(class, "INEnumResolutionResult", &results),
            ],
        })
    }
}

/// The values that the text of a response has, such as `Ready in ${minutes} minutes`.
struct Used<'a, 'b> {
    /// Each once for the long text, and once for the short one.
    values: Vec<&'a Value<'b>>,
    /// Whether there is a property of a value, such as `${drink.price}`.
    has_property: bool,
}

impl<'a, 'b> Used<'a, 'b> {
    fn new(code: &PlistDict, values: &'a [Value<'b>]) -> Self {
        let mut used = Self {
            values: Vec::new(),
            has_property: false,
        };
        for key in [
            "INIntentResponseCodeFormatString",
            "INIntentResponseCodeConciseFormatString",
        ] {
            let start = used.values.len();
            let format = text(code, key).unwrap_or_default();
            let places = format.split("${").skip(1);
            for place in places.filter_map(|it| Some(it.split_once('}')?.0)) {
                let (name, property) = place.split_once('.').unwrap_or((place, ""));
                let Some(value) = values.iter().find(|it| it.name == name) else {
                    continue;
                };
                used.has_property |= !property.is_empty();
                if !used.values[start..].iter().any(|it| it.name == name) {
                    used.values.push(value);
                }
            }
        }
        used
    }
}

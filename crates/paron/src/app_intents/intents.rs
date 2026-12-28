//! The description of an intent and of its parameters.

use serde_json::{Map, Value, json};

use super::constants::{Constant, Property, Type, Wrapper};
use super::{Problem, Target, names, unsupported, wrong};

/// The protocols that add nothing to the description.
const PLAIN_PROTOCOLS: [&str; 4] = [
    "AppIntent",
    "PersistentlyIdentifiable",
    "SystemIntent",
    "_SupportsAppDependencies",
];

/// An intent that opens the app while it runs.
const CONTINUES_IN_APP: &str = "com.apple.link.systemProtocol.ForegroundContinuable";

/// What of an intent is not in its description, although the intent is.
pub(super) fn left_out(it: Type<'_>) -> Option<String> {
    it.property("parameterSummary").map(|_| {
        format!(
            "the parameterSummary of '{}' is not supported, so Shortcuts shows the parameters in a \
             list",
            it.name()
        )
    })
}

/// The identifier of an intent, and what the system reads about it.
pub(super) fn describe(it: Type<'_>, target: Target<'_>) -> Result<(String, Value), Problem> {
    if let Some(other) = it.protocols().find(|it| !PLAIN_PROTOCOLS.contains(it)) {
        return unsupported(format!("the protocol {other} is not supported"));
    }
    if it.name().contains('<') {
        return unsupported("a generic type is not supported");
    }
    let identifier = match it.property("persistentIdentifier") {
        Some(property) => match property.value().literal() {
            Some(text) => text,
            None => return unsupported("its persistentIdentifier is not a literal"),
        },
        None => it.name().rsplit('.').next().unwrap_or_default(),
    };
    let flag = |name: &str| match it.property(name) {
        Some(property) => property.read(Constant::boolean).map(Some),
        None => Ok(None),
    };
    let is_discoverable = flag("isDiscoverable")?.unwrap_or(true);
    let opens_app = flag("openAppWhenRun")?;
    let modes = match it.property("supportedModes") {
        Some(property) => property.read(modes)?,
        None if opens_app == Some(true) => FOREGROUND,
        None => BACKGROUND,
    };
    let policy = it.property("authenticationPolicy");
    let mut parameters = Vec::new();
    for property in it.properties() {
        let name = property.name();
        let Some(wrapper) = property.wrapper() else {
            continue;
        };
        match wrapper.name() {
            "IntentParameter" => {
                parameters.push(property.read(|_| parameter(property, wrapper))?);
            }
            // The app gives itself the value.
            "AppDependency" => {}
            _ => {
                return unsupported(format!("the property wrapper of '{name}' is not supported"));
            }
        }
    }
    let (availability, is_newer) = availability(it, target.minimum_os);
    // The system cannot look for a type by its name on a version that does not have the type.
    let old_mangled_name = if is_newer { "" } else { it.mangled_name() };
    let Some(title) = it.property("title") else {
        return unsupported("the compiler does not say what its title is");
    };
    let mut out = json!({
        "assistantDefinedSchemaTraits": [],
        "assistantDefinedSchemas": [],
        "authenticationPolicy": match policy {
            Some(property) => property.read(authentication)?,
            None => 0,
        },
        "availabilityAnnotations": availability,
        "effectiveBundleIdentifiers": [],
        "fullyQualifiedTypeName": it.name(),
        "identifier": identifier,
        "isAuthPolExplicit": policy.is_some(),
        "isDiscoverable": is_discoverable,
        "mangledTypeName": old_mangled_name,
        "mangledTypeNameByBundleIdentifier": {},
        "mangledTypeNameByBundleIdentifierV2": {},
        "mangledTypeNameV2": it.mangled_name(),
        "openAppWhenRun": modes & (FOREGROUND | FOREGROUND_LATER) != 0,
        "outputFlags": 0,
        "parameters": parameters,
        "presentationStyle": 0,
        "requiredCapabilities": [],
        "supportedModes": modes,
        "systemProtocolMetadata": [],
        "systemProtocolMetadataV2": [],
        "systemProtocols": [],
        "title": title.read(Constant::localized)?,
        "typeSpecificMetadata": [],
        "visibilityMetadata": { "assistantOnly": false, "isDiscoverable": is_discoverable },
    });
    if modes & (FOREGROUND_LATER | FOREGROUND_IF_NEEDED) != 0 {
        let metadata = json!([CONTINUES_IN_APP, { "empty": {} }]);
        out["systemProtocolMetadata"] = metadata.clone();
        out["systemProtocolMetadataV2"] = metadata;
        out["systemProtocols"] = json!([CONTINUES_IN_APP]);
    }
    let description = it.property("description");
    // Apple's tool leaves out a description that is the name of a constant, too.
    let is_left_out = |it: &Property<'_>| it.value().is_nil() || it.value().is_reference();
    if let Some(description) = description.filter(|it| !is_left_out(it)) {
        out["descriptionMetadata"] = description.read(description_of_intent)?;
    }
    add_result(&mut out, it)?;
    Ok((identifier.to_string(), out))
}

const BACKGROUND: u8 = 1;
const FOREGROUND: u8 = 2;
const FOREGROUND_LATER: u8 = 4;
const FOREGROUND_IF_NEEDED: u8 = 8;

/// The bits of `supportedModes`, such as `[.background, .foreground(.dynamic)]`.
fn modes(value: Constant<'_>) -> Result<u8, Problem> {
    if let Some(elements) = value.elements() {
        let mut all = 0;
        for one in elements {
            if one.is_made() || one.elements().is_some() {
                return wrong("Unknown value in 'supportedModes'");
            }
            let mode = modes(one)?;
            let foreground = (all | mode) & !BACKGROUND;
            if foreground.count_ones() > 1 {
                return wrong("Distinct foreground values cannot be combined in 'supportedModes'");
            }
            all |= mode;
        }
        return Ok(if all == 0 { BACKGROUND } else { all });
    }
    if value.is_made() {
        return wrong("Property 'supportedModes' requires an 'IntentModes' literal");
    }
    let value = value.known("supportedModes")?;
    let argument = value.arguments().next().and_then(|(_, it)| it.member());
    match (value.member(), argument) {
        (Some("background"), None) => Ok(BACKGROUND),
        (Some("foreground"), None | Some("immediate")) => Ok(FOREGROUND),
        (Some("foreground"), Some("deferred")) => Ok(FOREGROUND_LATER),
        (Some("foreground"), Some("dynamic")) => Ok(FOREGROUND_IF_NEEDED),
        _ => unsupported("this value of supportedModes is not supported"),
    }
}

fn authentication(value: Constant<'_>) -> Result<usize, Problem> {
    const POLICIES: [&str; 3] = [
        "alwaysAllowed",
        "requiresAuthentication",
        "requiresLocalDeviceAuthentication",
    ];
    let name = "authenticationPolicy";
    number_of(value.known(name)?, &POLICIES, name)
}

/// The place of a case in the list of all cases, which is its number in the description.
fn number_of(value: Constant<'_>, cases: &[&str], what: &str) -> Result<usize, Problem> {
    let place = value
        .member()
        .and_then(|name| cases.iter().position(|it| *it == name));
    place.map_or_else(
        || unsupported(format!("this value of {what} is not supported")),
        Ok,
    )
}

/// An `IntentDescription`, or a text in its place.
fn description_of_intent(value: Constant<'_>) -> Result<Value, Problem> {
    let value = value.known("description")?;
    if value.is_text() {
        return Ok(json!({ "descriptionText": value.localized()?, "searchKeywords": [] }));
    }
    match value.made_type() {
        Some("AppIntents.IntentDescription") => {}
        Some(_) => {
            return wrong("'IntentDescription' must be initialized with a call to its initializer");
        }
        None => {
            return wrong(
                "'IntentDescription' must be initialized with a call to its initializer or a \
                 string literal",
            );
        }
    }
    let mut out = json!({ "searchKeywords": [] });
    for (label, value) in value.arguments() {
        match label {
            "" | "stringLiteral" => out["descriptionText"] = value.localized()?,
            "categoryName" => out["categoryName"] = json!({ "title": value.localized()? }),
            "resultValueName" => out["resultValueName"] = value.localized()?,
            "searchKeywords" => {
                let Some(words) = value.elements() else {
                    return unsupported("its searchKeywords are not a list in the code");
                };
                let words: Result<Vec<_>, _> = words.map(Constant::localized).collect();
                out["searchKeywords"] = json!(words?);
            }
            _ => {
                return unsupported(format!(
                    "the argument '{label}' of its description is not supported"
                ));
            }
        }
    }
    Ok(out)
}

/// What `perform()` gives back.
fn add_result(out: &mut Value, it: Type<'_>) -> Result<(), Problem> {
    const NOTHING: &str = "AppIntents.IntentResultContainer<Swift.Never, Swift.Never, \
                           Swift.Never, Swift.Never>";
    let Some(result) = it.associated("PerformResult") else {
        return unsupported("the compiler does not say what perform() returns");
    };
    let mut flags = 0;
    if !result.name().starts_with("some ") && result.name() != NOTHING {
        return unsupported(format!(
            "perform() returns {}, which is not supported",
            result.name()
        ));
    }
    for protocol in result.protocols() {
        flags |= match protocol.strip_prefix("AppIntents.") {
            Some("IntentResult" | "ReturnsValue") => 0,
            Some("OpensIntent") => 1,
            Some("ShowsSnippetView") => 2,
            Some("ProvidesDialog") => 4,
            _ => {
                return unsupported(format!(
                    "perform() returns {protocol}, which is not supported"
                ));
            }
        };
    }
    out["outputFlags"] = json!(flags);
    if let Some(value) = result.argument("AppIntents.IntentResult.Value") {
        let value = optional(value).unwrap_or(value);
        let member = array(value).map(|it| optional(it).unwrap_or(it));
        if member.and_then(array).is_some() {
            return wrong("Nested collections cannot be used in ReturnsValue");
        }
        out["outputType"] = match member {
            Some(member) => array_type(&simple_type(member)?),
            None => simple_type(value)?,
        };
    }
    Ok(())
}

/// The type in `Swift.Optional<…>`.
fn optional(name: &str) -> Option<&str> {
    name.strip_prefix("Swift.Optional<")?.strip_suffix('>')
}

/// The type in `Swift.Array<…>`.
fn array(name: &str) -> Option<&str> {
    name.strip_prefix("Swift.Array<")?.strip_suffix('>')
}

const TEXT: u8 = 0;
const BOOLEAN: u8 = 1;
const INTEGER: u8 = 2;
const DECIMAL: u8 = 7;
const DATE: u8 = 8;
const LINK: u8 = 11;

fn number_of_type(name: &str) -> Result<u8, Problem> {
    Ok(match name {
        "Swift.String" => TEXT,
        "Swift.Bool" => BOOLEAN,
        "Swift.Int" => INTEGER,
        "Swift.Double" => DECIMAL,
        "Foundation.Date" => DATE,
        "Foundation.URL" => LINK,
        _ => return unsupported(format!("the type {name} is not supported")),
    })
}

fn primitive(number: u8) -> Value {
    json!({ "primitive": { "wrapper": { "typeIdentifier": number } } })
}

fn simple_type(name: &str) -> Result<Value, Problem> {
    number_of_type(name).map(primitive)
}

fn array_type(member: &Value) -> Value {
    json!({ "array": { "wrapper": { "capabilities": 3, "memberValueType": member } } })
}

/// The types from which the system makes a value of this type.
fn sources(number: u8) -> Value {
    let all = match number {
        TEXT => vec![
            primitive(INTEGER),
            array_type(&primitive(INTEGER)),
            primitive(TEXT),
        ],
        INTEGER | DECIMAL => [INTEGER, DECIMAL, TEXT].map(primitive).to_vec(),
        LINK => [LINK, TEXT].map(primitive).to_vec(),
        other => vec![primitive(other)],
    };
    let all = all.into_iter();
    all.map(|it| json!({ "kindValue": 0, "valueType": it }))
        .collect()
}

/// `@Parameter(title: "Name", default: "x") var name: String`.
fn parameter(property: Property<'_>, wrapper: Wrapper<'_>) -> Result<Value, Problem> {
    let name = property.name();
    let refuse =
        |what: &str| unsupported(format!("{what} of the parameter '{name}' is not supported"));
    let full = property.type_name();
    let single = optional(full).unwrap_or(full);
    let number = number_of_type(array(single).unwrap_or(single))?;
    let mut out = json!({
        "capabilities": 0,
        "dynamicOptionsSupport": 0,
        "inputConnectionBehavior": 0,
        "isInput": false,
        "isOptional": optional(full).is_some(),
        "name": name,
        "resolvableInputTypes": if array(single).is_some() { json!([]) } else { sources(number) },
        "valueType": if array(single).is_some() {
            array_type(&primitive(number))
        } else {
            primitive(number)
        },
        "title": { "alternatives": [], "key": names::title(name) },
    });
    let mut details = Map::new();
    for (label, value) in wrapper.arguments() {
        match label {
            "title" => out["title"] = value.localized()?,
            "description" => out["parameterDescription"] = value.localized()?,
            "default" => {
                out["capabilities"] = json!(1);
                if let Some(value) = default_value(value, number)? {
                    details.insert("LNValueTypeSpecificMetadataKeyDefaultValue".into(), value);
                }
            }
            "inclusiveRange" => add_range(&mut details, value)?,
            "controlStyle" => {
                let style = number_of(value, &["stepper", "field", "slider"], label)?;
                details.insert(
                    "LNValueTypeMetadataKeyNumberControlStyle".into(),
                    integer(style),
                );
            }
            "kind" => {
                let kind = number_of(value, &["date", "time", "dateTime"], label)?;
                details.insert("LNValueTypeMetadataKeyDateFormat".into(), integer(kind));
            }
            "displayName" => {
                for (label, value) in value.arguments() {
                    let key = match label {
                        "true" => "LNValueTypeMetadataKeyBoolTrueDisplayName",
                        "false" => "LNValueTypeMetadataKeyBoolFalseDisplayName",
                        _ => return refuse("the displayName"),
                    };
                    let text = json!({
                        "staticDeferredLocalizedString": { "wrapper": value.localized()? }
                    });
                    details.insert(key.to_string(), text);
                }
            }
            "inputOptions" => add_text_options(&mut details, value)?,
            "inputConnectionBehavior" => {
                let cases = ["default", "never", "connectToPreviousIntentResult"];
                let behavior = number_of(value, &cases, label)?;
                out["inputConnectionBehavior"] = json!(behavior);
                out["isInput"] = json!(behavior == 2);
            }
            // The app itself asks with this text.
            "requestValueDialog" => {}
            _ => return refuse(&format!("the argument '{label}'")),
        }
    }
    let details = details.into_iter();
    out["typeSpecificMetadata"] = details
        .flat_map(|(key, value)| [json!(key), value])
        .collect();
    Ok(out)
}

fn integer(value: usize) -> Value {
    json!({ "int": { "wrapper": value } })
}

/// A number with a fraction. Apple's tool writes a whole one without `.0`.
fn decimal(value: Constant<'_>) -> Option<Value> {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    let text = value.literal()?;
    let value: f64 = text.parse().ok().or_else(|| hexadecimal(text))?;
    let number = if value.fract() == 0.0 && value.abs() < EXACT {
        json!(value as i64)
    } else {
        json!(value)
    };
    Some(json!({ "double": { "wrapper": number } }))
}

/// The value of a text such as `-0x1.8p3`.
fn hexadecimal(text: &str) -> Option<f64> {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => (-1.0, digits),
        None => (1.0, text),
    };
    let digits = digits.strip_prefix("0x")?;
    let (digits, power) = digits.split_once(['p', 'P']).unwrap_or((digits, "0"));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let digits = whole.chars().chain(fraction.chars());
    let digits = digits.map(|it| it.to_digit(16).map(f64::from));
    let digits = digits.reduce(|all, it| Some(all? * 16.0 + it?))??;
    let power = power.parse::<i32>().ok()? - 4 * i32::try_from(fraction.len()).ok()?;
    Some(sign * digits * 2f64.powi(power))
}

/// The value of `default:`. Apple's tool leaves out an `Int` in a form such as `0x10`, also in a
/// list.
fn default_value(value: Constant<'_>, number: u8) -> Result<Option<Value>, Problem> {
    if let Some(elements) = value.elements() {
        let elements = elements.map(|it| default_value(it, number));
        let elements: Vec<_> = elements
            .filter_map(Result::transpose)
            .collect::<Result<_, _>>()?;
        return Ok(Some(json!({ "array": { "elements": elements } })));
    }
    let Some(text) = value.literal() else {
        return unsupported("a default value that is not a literal is not supported");
    };
    Ok(match number {
        TEXT => Some(json!({ "string": { "wrapper": text } })),
        BOOLEAN => Some(integer(usize::from(value.boolean()?))),
        INTEGER => text
            .parse::<i64>()
            .ok()
            .map(|it| json!({ "int": { "wrapper": it } })),
        DECIMAL => decimal(value),
        _ => return unsupported("a default value of this type is not supported"),
    })
}

/// `inclusiveRange: (1, 9)`.
fn add_range(details: &mut Map<String, Value>, value: Constant<'_>) -> Result<(), Problem> {
    let ends: Option<Vec<_>> = value
        .elements()
        .and_then(|elements| elements.map(decimal).collect());
    let Some([low, high]) = ends.as_deref() else {
        return unsupported("an inclusiveRange that is not two numbers is not supported");
    };
    let names = ["RangeType", "LowerBound", "UpperBound"];
    for (name, value) in names.iter().zip([integer(0), low.clone(), high.clone()]) {
        details.insert(format!("LNValueTypeMetadataKeyNumber{name}"), value);
    }
    Ok(())
}

/// `inputOptions: String.IntentInputOptions(keyboardType: .URL, multiline: true)`.
fn add_text_options(details: &mut Map<String, Value>, value: Constant<'_>) -> Result<(), Problem> {
    const KEYBOARDS: [&str; 5] = [
        "asciiCapable",
        "numbersAndPunctuation",
        "URL",
        "numberPad",
        "default",
    ];
    const CAPITALS: [&str; 4] = ["none", "words", "sentences", "allCharacters"];
    if value.made_type() != Some("Swift.String.IntentInputOptions") {
        return unsupported("these inputOptions are not supported");
    }
    for (label, value) in value.arguments() {
        let (name, value) = match label {
            "keyboardType" => ("KeyboardType", number_of(value, &KEYBOARDS, label)?),
            "capitalizationType" => ("CapitalizationType", number_of(value, &CAPITALS, label)?),
            "multiline" => ("Multiline", usize::from(value.boolean()?)),
            "autocorrect" => ("Autocorrect", usize::from(value.boolean()?)),
            "smartQuotes" => ("SmartQuotes", usize::from(value.boolean()?)),
            "smartDashes" => ("SmartDashes", usize::from(value.boolean()?)),
            _ => return unsupported(format!("'{label}' in inputOptions is not supported")),
        };
        details.insert(
            format!("LNValueTypeMetadataKeyString{name}"),
            integer(value),
        );
    }
    Ok(())
}

/// The first two numbers of a version. One with three is for another rule in Apple's tool.
fn major_and_minor(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().map_or(Some(0), |it| it.parse().ok())?;
    parts.next().is_none().then_some((major, minor))
}

/// Whether the oldest iOS of the app does not have a type.
fn is_newer(introduced: Option<&str>, minimum_os: &str) -> bool {
    // Apple's tool compares the two as decimal numbers: 17.10 is 17.1, and with 16.6.1 no type is
    // newer.
    let number = |it: &str| it.parse::<f64>().ok();
    let major = minimum_os.split('.').next().and_then(number);
    // It counts from iOS 16, the first one with App Intents.
    let minimum = if major < Some(16.0) {
        Some(16.0)
    } else {
        number(minimum_os)
    };
    // From 17.2 on, which is before 17.10 here, no type is newer.
    let has_all = major_and_minor(minimum_os) >= Some((17, 2));
    match (introduced.and_then(number), minimum) {
        (Some(introduced), Some(minimum)) => !has_all && introduced > minimum,
        _ => false,
    }
}

/// The lowest version for a system, when the type has more than one `@available` for it.
fn introduced<'a>(it: Type<'a>, platform: &str) -> Option<&'a str> {
    let all = it.availability().iter();
    all.filter(|it| it["platform"] == platform)
        .filter_map(|it| it["introducedVersion"].as_str())
        .min_by_key(|it| {
            let parts = it.split('.').map(|it| it.parse().unwrap_or(0));
            parts.collect::<Vec<u32>>()
        })
}

/// The versions in the `@available` of a type, and whether the type is newer than the oldest iOS of
/// the app.
fn availability(it: Type<'_>, minimum_os: &str) -> (Value, bool) {
    let version = |it: &Value, key: &str| it[key].as_str().map(str::to_string);
    let is_newer = is_newer(introduced(it, "iOS"), minimum_os);
    let mut out = json!({ "LNPlatformNameWildcard": { "introducedVersion": "*" } });
    for line in it.availability() {
        let platform = line["platform"].as_str().unwrap_or_default();
        // The version of each system from which on it finds a type that an older one does not have.
        let (name, first) = match platform {
            "iOS" => ("IOS", Some((17, 2))),
            "macOS" => ("MACOS", Some((14, 2))),
            "tvOS" => ("TVOS", Some((17, 2))),
            "watchOS" => ("WATCHOS", Some((10, 2))),
            "visionOS" => ("VISIONOS", None),
            "*" => ("Wildcard", None),
            _ => continue,
        };
        let mut versions = Map::new();
        if let Some(introduced) = introduced(it, platform) {
            let raised = first.filter(|first| {
                let given = major_and_minor(introduced);
                is_newer && given.is_some_and(|it| it.0 == first.0 && it < *first)
            });
            let introduced =
                raised.map_or(introduced.to_string(), |it| format!("{}.{}", it.0, it.1));
            versions.insert("introducedVersion".into(), json!(introduced));
        }
        let ends = [
            ("deprecatedVersion", "isDeprecated"),
            ("obsoletedVersion", "isUnavailable"),
        ];
        for (key, always) in ends {
            let from_the_start = || (line[always] == true).then(|| "*".to_string());
            if let Some(version) = version(line, key).or_else(from_the_start) {
                versions.insert(key.into(), json!(version));
            }
        }
        let all = &mut out[format!("LNPlatformName{name}")];
        if name == "Wildcard" || all.is_null() {
            *all = json!({});
        }
        for (key, version) in versions {
            all[key] = version;
        }
    }
    (out, is_newer)
}

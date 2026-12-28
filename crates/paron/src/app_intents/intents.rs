//! The description of an intent and of its parameters.

use serde_json::{Map, Value, json};

use super::availability::availability;
use super::constants::{Constant, Property, Type, Wrapper};
use super::enums::Enums;
use super::types::{Kind, ValueType, decimal, integer, is_nested, metadata};
use super::{Problem, Target, names, summary, unsupported, wrong};

/// The protocols that add nothing to the description.
const PLAIN_PROTOCOLS: [&str; 4] = [
    "AppIntent",
    "PersistentlyIdentifiable",
    "SystemIntent",
    "_SupportsAppDependencies",
];

/// An intent that opens the app while it runs.
const CONTINUES_IN_APP: &str = "com.apple.link.systemProtocol.ForegroundContinuable";

/// The sentence with the parameters, if the code has one.
pub(super) fn add_summary(out: &mut Value, it: Type<'_>, enums: &Enums<'_>) -> Result<(), Problem> {
    if let Some(property) = it.property("parameterSummary") {
        out["actionConfiguration"] = property.read(|value| summary::describe(value, enums))?;
    }
    Ok(())
}

/// The identifier of an intent, and what the system reads about it.
pub(super) fn describe<'a>(
    it: Type<'a>,
    target: Target<'_>,
    enums: &Enums<'_>,
) -> Result<(&'a str, Value), Problem> {
    if let Some(other) = it.protocols().find(|it| !PLAIN_PROTOCOLS.contains(it)) {
        return unsupported(format!("the protocol {other} is not supported"));
    }
    if it.name().contains('<') {
        return unsupported("a generic type is not supported");
    }
    let identifier = it.identifier_of_intent()?;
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
                parameters.push(property.read(|_| parameter(property, wrapper, enums))?);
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
    add_result(&mut out, it, enums)?;
    Ok((identifier, out))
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
                out[label] = value.texts(label)?;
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
fn add_result(out: &mut Value, it: Type<'_>, enums: &Enums<'_>) -> Result<(), Problem> {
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
        if is_nested(value) {
            return wrong("Nested collections cannot be used in ReturnsValue");
        }
        out["outputType"] = ValueType::of(value, enums)?.describe();
    }
    Ok(())
}

/// `@Parameter(title: "Name", default: "x") var name: String`.
fn parameter(
    property: Property<'_>,
    wrapper: Wrapper<'_>,
    enums: &Enums<'_>,
) -> Result<Value, Problem> {
    let name = property.name();
    let refuse =
        |what: &str| unsupported(format!("{what} of the parameter '{name}' is not supported"));
    let of = ValueType::of(property.type_name(), enums)?;
    let mut out = json!({
        "capabilities": 0,
        "dynamicOptionsSupport": 0,
        "inputConnectionBehavior": 0,
        "isInput": false,
        "isOptional": of.is_optional,
        "name": name,
        "resolvableInputTypes": of.sources(),
        "valueType": of.describe(),
        "title": { "alternatives": [], "key": names::title(name) },
    });
    let mut details = Map::new();
    for (label, value) in wrapper.arguments() {
        match label {
            "title" => out["title"] = value.localized()?,
            "description" => out["parameterDescription"] = value.localized()?,
            "default" => {
                out["capabilities"] = json!(1);
                if let Some(value) = metadata(value, of.kind)? {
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
            "supportedValues" if let Kind::Enum(of_enum) = of.kind => {
                let mut values = value.elements().into_iter().flatten();
                if values.any(|it| of_enum.case(it).is_none()) {
                    return wrong("Expected an enum, but got unrecognized value instead");
                }
                if let Some(values) = metadata(value, of.kind)? {
                    let key = "LNValueTypeMetadataKeyLinkEnumerationSupportedValues";
                    details.insert(key.into(), values);
                }
            }
            // The app itself asks with these texts.
            "requestValueDialog" | "requestDisambiguationDialog" => {}
            _ => return refuse(&format!("the argument '{label}'")),
        }
    }
    let details = details.into_iter();
    out["typeSpecificMetadata"] = details
        .flat_map(|(key, value)| [json!(key), value])
        .collect();
    Ok(out)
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
    let number = |it: &Value| json!({ "double": { "wrapper": it } });
    for (name, value) in names.iter().zip([integer(0), number(low), number(high)]) {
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

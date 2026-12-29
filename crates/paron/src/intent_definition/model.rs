//! What a definition says, with the names that the code has for it.

use crate::formats::plist::{Plist, PlistDict};

/// Which systems have a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Since {
    /// All that have intents with parameters.
    Always,
    /// iOS 13.
    Later,
    /// `INCurrencyAmount` is newer on the Mac only.
    CurrencyAmount,
}

/// The reasons for which the system itself refuses a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Limits {
    Nothing,
    Sign,
    Range,
}

/// A type that every definition can use.
#[derive(Debug)]
pub(super) struct Kind {
    /// What the definition calls it.
    name: &'static str,
    /// The type of one value.
    one: &'static str,
    /// The type of a value in a list.
    in_list: &'static str,
    /// The type of a value that the app offers, which Objective-C must know.
    offered: &'static str,
    /// The class with which the app answers whether it takes a value.
    result: Option<&'static str>,
    since: Since,
    limits: Limits,
}

impl Kind {
    const fn new(name: &'static str, class: &'static str, result: &'static str) -> Self {
        Self {
            name,
            one: class,
            in_list: class,
            offered: class,
            result: Some(result),
            since: Since::Always,
            limits: Limits::Nothing,
        }
    }

    const fn without_result(name: &'static str, class: &'static str) -> Self {
        let mut kind = Self::new(name, class, "");
        kind.result = None;
        kind
    }

    const fn measurement(name: &'static str, class: &'static str, result: &'static str) -> Self {
        Self::new(name, class, result)
            .offered("NSMeasurement")
            .limits(Limits::Sign)
    }

    const fn in_list(mut self, class: &'static str) -> Self {
        self.in_list = class;
        self.offered = class;
        self
    }

    const fn offered(mut self, class: &'static str) -> Self {
        self.offered = class;
        self
    }

    const fn since(mut self, since: Since) -> Self {
        self.since = since;
        self
    }

    const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }
}

const KINDS: &[Kind] = &[
    Kind::new("String", "String", "INStringResolutionResult").offered("NSString"),
    Kind::new("Integer", "NSNumber", "INIntegerResolutionResult")
        .in_list("Int")
        .limits(Limits::Range),
    Kind::new("Decimal", "NSNumber", "INDoubleResolutionResult")
        .in_list("Double")
        .limits(Limits::Range),
    Kind::new("Double", "Double", "INDoubleResolutionResult"),
    Kind::new("Boolean", "NSNumber", "INBooleanResolutionResult").since(Since::Later),
    Kind::without_result("Date", "Date"),
    Kind::new(
        "DateComponents",
        "DateComponents",
        "INDateComponentsResolutionResult",
    )
    .offered("NSDateComponents")
    .since(Since::Later),
    Kind::new(
        "DateComponentsRange",
        "INDateComponentsRange",
        "INDateComponentsRangeResolutionResult",
    ),
    Kind::new("TimeInterval", "NSNumber", "INTimeIntervalResolutionResult").since(Since::Later),
    Kind::new("Person", "INPerson", "INPersonResolutionResult"),
    Kind::new("Placemark", "CLPlacemark", "INPlacemarkResolutionResult"),
    Kind::without_result("Location", "CLLocation"),
    Kind::new("URL", "URL", "INURLResolutionResult").offered("NSURL"),
    Kind::new("File", "INFile", "INFileResolutionResult").since(Since::Later),
    Kind::new(
        "CurrencyAmount",
        "INCurrencyAmount",
        "INCurrencyAmountResolutionResult",
    )
    .since(Since::CurrencyAmount)
    .limits(Limits::Range),
    Kind::new(
        "PaymentMethod",
        "INPaymentMethod",
        "INPaymentMethodResolutionResult",
    ),
    Kind::measurement(
        "Distance",
        "Measurement<UnitLength>",
        "INLengthResolutionResult",
    ),
    Kind::measurement(
        "Energy",
        "Measurement<UnitEnergy>",
        "INEnergyResolutionResult",
    )
    .since(Since::Later),
    Kind::measurement("Mass", "Measurement<UnitMass>", "INMassResolutionResult")
        .since(Since::Later),
    Kind::measurement("Speed", "Measurement<UnitSpeed>", "INSpeedResolutionResult")
        .since(Since::Later),
    Kind::measurement(
        "Temperature",
        "Measurement<UnitTemperature>",
        "INTemperatureResolutionResult",
    ),
    Kind::measurement(
        "Volume",
        "Measurement<UnitVolume>",
        "INVolumeResolutionResult",
    )
    .since(Since::Later),
    Kind::new(
        "SpeakableString",
        "INSpeakableString",
        "INSpeakableStringResolutionResult",
    ),
    Kind::without_result("Image", "INImage"),
    Kind::without_result("Data", "Data"),
];

#[derive(Debug)]
pub(super) enum Type {
    Known(&'static Kind),
    /// A type of the definition or of the system, by its class.
    Object(String),
    Enum(String),
}

/// A parameter of an intent, a value of its response, or a property of a type.
#[derive(Debug)]
pub(super) struct Value<'a> {
    pub(super) name: &'a str,
    pub(super) class: Type,
    is_list: bool,
    dict: &'a PlistDict,
}

impl Value<'_> {
    /// Its type in the code.
    pub(super) fn declared(&self) -> String {
        match &self.class {
            // A number of C, which always has a value.
            Type::Enum(_) => self.given(),
            Type::Known(kind) if kind.one == "Double" => self.given(),
            _ => self.optional(),
        }
    }

    /// The type when there is a value.
    pub(super) fn given(&self) -> String {
        match &self.class {
            _ if self.is_list => format!("[{}]", self.in_list()),
            Type::Known(kind) => kind.one.to_string(),
            Type::Object(class) | Type::Enum(class) => class.clone(),
        }
    }

    pub(super) fn optional(&self) -> String {
        format!("{}?", self.given())
    }

    pub(super) fn in_list(&self) -> &str {
        match &self.class {
            Type::Known(kind) => kind.in_list,
            Type::Object(class) => class,
            Type::Enum(_) => "Int",
        }
    }

    pub(super) fn offered(&self) -> &str {
        match &self.class {
            Type::Known(kind) => kind.offered,
            _ => self.in_list(),
        }
    }

    /// The class of the answer, without reasons of the app.
    pub(super) fn result(&self) -> Result<String, String> {
        match &self.class {
            Type::Known(Kind {
                result: Some(result),
                ..
            }) => Ok((*result).to_string()),
            Type::Known(kind) => Err(format!(
                "the parameter {} is a {}, which an app can't resolve",
                self.name, kind.name
            )),
            Type::Object(class) | Type::Enum(class) => Ok(format!("{class}ResolutionResult")),
        }
    }

    /// The result with one answer for each value.
    pub(super) fn answers(&self, result: &str) -> String {
        if self.is_list {
            format!("[{result}]")
        } else {
            result.to_string()
        }
    }

    pub(super) fn since(&self) -> Since {
        match self.class {
            Type::Known(kind) => kind.since,
            _ => Since::Always,
        }
    }

    pub(super) fn needs_core_location(&self) -> bool {
        matches!(self.class, Type::Known(kind) if kind.one.starts_with("CL"))
    }

    /// A setting of a parameter, such as `INIntentParameterConfigurable`.
    fn has(&self, setting: &str) -> bool {
        flag(self.dict, &format!("INIntentParameter{setting}"))
    }

    pub(super) fn is_resolved(&self) -> bool {
        self.has("SupportsResolution")
    }

    /// Whether the app offers the values, in Shortcuts or in the settings of a widget. It always
    /// does that for the ways to pay.
    pub(super) fn has_options(&self) -> bool {
        let is_payment = matches!(self.class, Type::Known(kind) if kind.name == "PaymentMethod");
        (is_payment || self.has("SupportsDynamicEnumeration"))
            && (self.has("Configurable") || self.is_resolved())
    }

    pub(super) fn has_search(&self) -> bool {
        self.has("SupportsSearch")
    }

    /// Whether `INObject` has the property already.
    pub(super) fn is_default(&self) -> bool {
        flag(self.dict, "INTypePropertyDefault")
    }

    pub(super) fn limits(&self) -> Limits {
        match self.class {
            Type::Known(kind) => kind.limits,
            _ => Limits::Nothing,
        }
    }

    /// Whether the answer has a class of its own, because of the reasons.
    pub(super) fn has_own_result(&self) -> Result<bool, String> {
        Ok(self.limits() != Limits::Nothing || !self.reasons()?.is_empty())
    }

    /// The reasons of the app for which it does not take a value.
    pub(super) fn reasons(&self) -> Result<Vec<&str>, String> {
        let reasons = dicts(self.dict, "INIntentParameterUnsupportedReasons")?;
        // The editor also lists those of the system, which each kind of number has.
        let own = reasons
            .into_iter()
            .filter(|it| !flag(it, "INIntentParameterUnsupportedReasonDefault"));
        let codes = own.map(|it| checked(needed(it, "INIntentParameterUnsupportedReasonCode")?));
        codes.collect()
    }
}

/// An intent, a type or an enum of the definition, which gets a class of its own.
#[derive(Debug)]
pub(super) struct Item<'a> {
    /// What the definition calls it.
    pub(super) name: &'a str,
    /// What the code calls it.
    pub(super) class: String,
    pub(super) dict: &'a PlistDict,
}

#[derive(Debug)]
pub(super) struct Definition<'a> {
    pub(super) intents: Vec<Item<'a>>,
    pub(super) types: Vec<Item<'a>>,
    pub(super) enums: Vec<Item<'a>>,
}

impl<'a> Definition<'a> {
    pub(super) fn new(definition: &'a PlistDict, prefix: &str) -> Result<Self, String> {
        let classes = |list: &str, key: &str, ending: &str| {
            let dicts = dicts(definition, list)?;
            // The system has the classes of its own intents.
            let own = dicts
                .into_iter()
                .filter(|it| key != "INIntent" || is_custom(it));
            let classes = own.map(|dict| {
                let name = checked(needed(dict, &format!("{key}Name"))?)?;
                let class = text(dict, &format!("{key}ClassName")).filter(|it| !it.is_empty());
                let class = match class {
                    Some(class) => checked(class)?.to_string(),
                    None => format!("{prefix}{name}{ending}"),
                };
                Ok(Item { name, class, dict })
            });
            classes.collect::<Result<Vec<_>, String>>()
        };
        Ok(Self {
            intents: classes("INIntents", "INIntent", "Intent")?,
            types: classes("INTypes", "INType", "")?,
            enums: classes("INEnums", "INEnum", "")?,
        })
    }

    /// The values in the list `key`, whose own keys start with `start`. `owner` is what the class
    /// of an enum without a file starts with.
    pub(super) fn values(
        &self,
        dict: &'a PlistDict,
        key: &str,
        start: &str,
        owner: &str,
    ) -> Result<Vec<Value<'a>>, String> {
        let mut dicts = dicts(dict, key)?;
        dicts.sort_by_key(|it| number(it, &format!("{start}DisplayPriority")));
        let values = dicts.into_iter().map(|dict| {
            let name = checked(needed(dict, &format!("{start}Name"))?)?;
            let class = self.class_of(dict, start, owner);
            Ok(Value {
                name,
                class: class.map_err(|error| format!("{name}: {error}"))?,
                is_list: flag(dict, &format!("{start}SupportsMultipleValues")),
                dict,
            })
        });
        values.collect()
    }

    fn class_of(&self, dict: &PlistDict, start: &str, owner: &str) -> Result<Type, String> {
        let is_of_system = |kind: &str| {
            let namespace = text(dict, &format!("{start}{kind}TypeNamespace"));
            namespace == Some("System")
        };
        if let Some(name) = text(dict, &format!("{start}EnumType")) {
            if is_of_system("Enum") {
                return Err(format!("the enum {name} of the system is not supported"));
            }
            let found = self.enums.iter().find(|it| it.name == name);
            let found = found.ok_or_else(|| format!("there is no enum {name}"))?;
            return Ok(Type::Enum(if owner.is_empty() || found.has_file() {
                found.class.clone()
            } else {
                format!("{owner}{name}")
            }));
        }
        let kind = needed(dict, &format!("{start}Type"))?;
        if kind == "Object" {
            let Some(name) = text(dict, &format!("{start}ObjectType")) else {
                return Ok(Type::Object("INObject".to_string()));
            };
            if is_of_system("Object") {
                return Ok(Type::Object(format!("IN{}", checked(name)?)));
            }
            let found = self.types.iter().find(|it| it.name == name);
            let found = found.ok_or_else(|| format!("there is no type {name}"))?;
            return Ok(Type::Object(found.class.clone()));
        }
        let known = KINDS.iter().find(|it| it.name == kind);
        let known = known.ok_or_else(|| format!("the type {kind} is not supported"))?;
        Ok(Type::Known(known))
    }
}

impl Item<'_> {
    /// Older versions of Xcode wrote an enum into the code of each intent that uses it.
    pub(super) fn has_file(&self) -> bool {
        flag(self.dict, "INEnumGeneratesHeader")
    }

    /// The names and the numbers of an enum.
    pub(super) fn cases(&self) -> Result<Vec<(&str, &str)>, String> {
        let cases = dicts(self.dict, "INEnumValues")?;
        let cases = cases.into_iter().map(|it| {
            let index = it.get("INEnumValueIndex").and_then(Plist::as_str_value);
            Ok((
                checked(needed(it, "INEnumValueName")?)?,
                index.unwrap_or("0"),
            ))
        });
        cases.collect()
    }
}

/// Intents of the system can be in a definition too. They have no class of their own.
pub(super) fn is_custom(intent: &PlistDict) -> bool {
    text(intent, "INIntentType") != Some("System")
}

pub(super) fn text<'a>(dict: &'a PlistDict, key: &str) -> Option<&'a str> {
    dict.get(key)?.as_str_value()
}

pub(super) fn needed<'a>(dict: &'a PlistDict, key: &str) -> Result<&'a str, String> {
    text(dict, key).ok_or_else(|| format!("there is no {key}"))
}

pub(super) fn flag(dict: &PlistDict, key: &str) -> bool {
    dict.get(key).and_then(Plist::as_bool_value) == Some(true)
}

fn number(dict: &PlistDict, key: &str) -> i64 {
    let number = text(dict, key).and_then(|it| it.parse().ok());
    number.unwrap_or_default()
}

pub(super) fn dicts<'a>(dict: &'a PlistDict, key: &str) -> Result<Vec<&'a PlistDict>, String> {
    let items = match dict.get(key) {
        None => return Ok(Vec::new()),
        Some(Plist::Array(items)) => items.iter(),
        Some(_) => return Err(format!("{key} is not a list")),
    };
    let items = items.map(|it| match it {
        Plist::Dict(dict) => Ok(dict),
        _ => Err(format!("{key} has something that is not a dictionary")),
    });
    items.collect()
}

/// A name that goes into the code, and into the name of a file.
pub(super) fn checked(name: &str) -> Result<&str, String> {
    let is_name = |it: char| it == '_' || it.is_alphanumeric();
    if !name.is_empty() && name.chars().all(is_name) {
        Ok(name)
    } else {
        Err(format!("\"{name}\" can't be a name in Swift"))
    }
}

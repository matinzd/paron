//! The types of the system that an app can use for a parameter, such as a file or a person.

use serde_json::{Value, json};

use super::measurements;

#[derive(Debug, Clone, Copy)]
pub(super) enum SystemType {
    /// A text with a style, `AttributedString`.
    StyledText,
    /// A day, a time or both, `DateComponents`.
    DateParts,
    /// An address, `CLPlacemark`.
    Placemark,
    Recurrence,
    Duration,
    PersonName,
    Money,
    PaymentMethod,
    Person,
    File,
    /// A length, a mass or another `Measurement`, with the number of its kind.
    Measurement(u8),
    /// An entity that another framework describes, with the identifier of that description.
    Described {
        name: &'static str,
        bundle: &'static str,
    },
}

impl SystemType {
    /// The type with this full name.
    pub(super) fn of(name: &str) -> Option<Self> {
        let described = |name, bundle| Self::Described { name, bundle };
        Some(match name {
            "Foundation.AttributedString" => Self::StyledText,
            "Foundation.DateComponents" => Self::DateParts,
            "CoreLocation.CLPlacemark" => Self::Placemark,
            "Foundation.Calendar.RecurrenceRule" => Self::Recurrence,
            "Swift.Duration" => Self::Duration,
            "Foundation.PersonNameComponents" => Self::PersonName,
            "AppIntents.IntentCurrencyAmount" => Self::Money,
            "AppIntents.IntentPaymentMethod" => Self::PaymentMethod,
            "AppIntents.IntentPerson" => Self::Person,
            "AppIntents.IntentFile" => Self::File,
            "GeoToolbox.PlaceDescriptor" => described(
                "GeoToolbox.PlaceDescriptor",
                "com.apple.-GeoToolbox-AppIntents",
            ),
            "LinkPresentation.LinkMetadata" => described(
                "LinkPresentation.LinkMetadata",
                "com.apple.LinkPresentation.-LinkPresentation-AppIntents",
            ),
            "VisualIntelligence.SemanticContentDescriptor" => described(
                "VisualIntelligence.SemanticContentDescriptor",
                "com.apple.VisualIntelligence",
            ),
            _ => return measurements::kind(name).map(Self::Measurement),
        })
    }

    pub(super) fn describe(self) -> Value {
        let (group, number) = match self {
            Self::DateParts => ("primitive", 9),
            Self::Placemark => ("primitive", 10),
            Self::StyledText => ("primitive", 12),
            Self::Recurrence => ("foundation", 0),
            Self::Person => ("intents", 3),
            Self::File => ("intents", 12),
            Self::PaymentMethod => ("intents", 13),
            Self::Money => ("intents", 14),
            Self::Duration => return codable("Swift.Duration", "s8DurationV"),
            Self::PersonName => {
                return codable(
                    "Foundation.PersonNameComponents",
                    "10Foundation20PersonNameComponentsV",
                );
            }
            Self::Measurement(kind) => {
                return json!({ "measurement": { "wrapper": { "unitType": kind } } });
            }
            Self::Described { name, bundle } => {
                return json!({ "entity": { "wrapper": {
                    "system": {
                        "bundleIdentifier": bundle,
                        "contentTypeIdentifier": format!("com.apple.{name}"),
                    },
                    "typeName": format!("{name}Entity"),
                } } });
            }
        };
        json!({ group: { "wrapper": { "typeIdentifier": number } } })
    }

    /// How a message of Apple's tool names the type with this full name.
    pub(super) fn name(type_name: &str) -> String {
        match Self::of(type_name) {
            Some(Self::Duration | Self::PersonName) => format!("Codable<{type_name}>"),
            Some(Self::Described { name, .. }) => format!("{name}Entity"),
            _ => measurements::name(type_name)
                .or_else(|| type_name.strip_prefix("AppIntents.Intent"))
                .or_else(|| type_name.rsplit('.').next())
                .unwrap_or(type_name)
                .into(),
        }
    }

    /// Whether the description says that no element is the default value of a list.
    pub(super) fn has_empty_default(self) -> bool {
        matches!(
            self,
            Self::Money | Self::PaymentMethod | Self::Person | Self::File | Self::Described { .. }
        )
    }
}

/// A type that the system reads and writes by itself since the versions of 2025.
fn codable(name: &str, mangled_name: &str) -> Value {
    let short_name = name.rsplit('.').next().unwrap_or(name);
    let systems = ["IOS", "MACOS", "TVOS", "VISIONOS", "WATCHOS"];
    let systems: serde_json::Map<_, _> = systems
        .map(|it| {
            let version = json!({ "introducedVersion": "26.0" });
            (format!("LNPlatformName{it}"), version)
        })
        .into_iter()
        .collect();
    json!({ "entity": { "wrapper": {
        "codable": {
            "availabilityAnnotations": systems,
            "contentTypeIdentifier": format!("com.apple.Foundation.{short_name}"),
            "mangledTypeName": mangled_name,
        },
        "typeName": name,
    } } })
}

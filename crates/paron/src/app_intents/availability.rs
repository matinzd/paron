//! From which version of a system on a type is there.

use serde_json::{Map, Value, json};

use super::constants::Type;

/// The first two numbers of a version. One with three is for another rule in Apple's tool.
fn major_and_minor(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().map_or(Some(0), |it| it.parse().ok())?;
    parts.next().is_none().then_some((major, minor))
}

/// Whether the oldest iOS of the app is this version or a later one.
pub(super) fn is_at_least(minimum_os: &str, version: (u32, u32)) -> bool {
    let mut parts = minimum_os.split('.').map(|it| it.parse().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) >= version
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
pub(super) fn availability(it: Type<'_>, minimum_os: &str) -> (Value, bool) {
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

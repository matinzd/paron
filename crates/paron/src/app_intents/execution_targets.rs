//! The parts of an app in which the system may run an intent, or find a value for it, `allowedExecutionTargets`.

use serde_json::{Value, json};

use super::constants::{Constant, Type};
use super::{Problem, wrong};

const PROPERTY: &str = "allowedExecutionTargets";

/// Add the parts that the code names. Without them, the system chooses.
pub(super) fn add(out: &mut Value, it: Type<'_>) -> Result<(), Problem> {
    if let Some(property) = it.property(PROPERTY) {
        out["allowedTargets"] = property.read(|value| match value.elements() {
            Some(all) => all.map(describe).collect(),
            None => Ok(json!([describe(value)?])),
        })?;
    }
    Ok(())
}

fn describe(value: Constant<'_>) -> Result<Value, Problem> {
    let extension = |of| json!({ "extensionPointIdentifier": of, "type": 3 });
    Ok(match value.member() {
        Some("default") => json!({ "type": 0 }),
        Some("main") => json!({ "type": 1 }),
        Some("appIntentsExtension") => extension("com.apple.appintents-extension"),
        Some("widgetKitExtension") => extension("com.apple.widgetkit-extension"),
        Some(other) => {
            return wrong(format!(
                "Unsupported constant value '{other}' in '{PROPERTY}'"
            ));
        }
        None if value.is_made() || value.elements().is_some() => {
            return wrong(format!("Unexpected value in '{PROPERTY}'"));
        }
        None => return wrong(format!("Unexpected value in '{PROPERTY}': runtimeValue")),
    })
}

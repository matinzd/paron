//! The description of a `parameterSummary`, the sentence with the parameters of an intent.

use serde_json::{Value, json};

use super::constants::Constant;
use super::enums::Enums;
use super::types::{Kind, ValueType, decimal};
use super::{Problem, not_constant, unsupported};

/// A `Summary`, or the choice between several with `When` or `Switch`.
pub(super) fn describe(value: Constant<'_>, enums: &Enums<'_>) -> Result<Value, Problem> {
    let Some(made) = value.made_type() else {
        return not_constant("parameterSummary");
    };
    match made.split('<').next() {
        Some("AppIntents.IntentParameterSummary") => sentence(value),
        Some("AppIntents.ParameterSummaryWhenCondition") => when(value, enums),
        Some("AppIntents.ParameterSummarySwitchCondition") => switch(value, enums),
        _ => unsupported(format!("{made} is not supported")),
    }
}

/// `Summary("Add \(\.$text)") { \.$times }`.
fn sentence(value: Constant<'_>) -> Result<Value, Problem> {
    let mut out = json!({ "otherParameterIdentifiers": [] });
    for (label, value) in value.arguments() {
        if label == "table" {
            out["table"] = json!(value.literal());
        } else if let Some(members) = value.members() {
            let names = members.map(|it| parameter(it?).map(|it| it.0));
            out["otherParameterIdentifiers"] = names.collect::<Result<_, _>>()?;
        } else {
            let names = value.segments().filter_map(Constant::key_path);
            out["summaryString"] = json!({
                "formatString": value.words()?,
                "parameterIdentifiers": names.map(|it| it.0).collect::<Vec<_>>(),
            });
        }
    }
    Ok(json!({ "actionSummary": { "wrapper": out } }))
}

/// `When(\.$isUrgent, .equalTo, true) { … } otherwise: { … }`.
fn when(value: Constant<'_>, enums: &Enums<'_>) -> Result<Value, Problem> {
    const OPERATORS: [&str; 9] = [
        "hasAnyValue",
        "notEqualTo",
        "equalTo",
        "lessThan",
        "lessThanOrEqualTo",
        "greaterThan",
        "greaterThanOrEqualTo",
        "oneOf",
        "hasNoValue",
    ];
    let mut arguments = value.arguments().map(|it| it.1);
    let (name, of) = parameter(arguments.next())?;
    let operator = arguments.next().and_then(Constant::member);
    let Some(operator) = OPERATORS.iter().position(|it| Some(*it) == operator) else {
        return unsupported("its comparison is not supported");
    };
    let mut condition = json!({ "comparisonOperator": operator, "parameterIdentifier": name });
    let mut summaries = Vec::new();
    for value in arguments {
        if value.members().is_some() {
            summaries.push(only_summary(value, enums)?);
        } else if let Some(value) = compared(value, ValueType::of(of, enums)?.kind) {
            condition["value"] = value;
        }
    }
    let [when, otherwise] = &*summaries else {
        return unsupported("a condition without two summaries is not supported");
    };
    let all = json!({ "condition": condition, "otherwise": otherwise, "when": when });
    Ok(json!({ "whenClause": { "wrapper": all } }))
}

/// `Switch(\.$size) { Case(.small) { … } DefaultCase { … } }`.
fn switch(value: Constant<'_>, enums: &Enums<'_>) -> Result<Value, Problem> {
    let mut arguments = value.arguments().map(|it| it.1);
    let (name, of) = parameter(arguments.next())?;
    let Some(cases) = arguments.next().and_then(Constant::members) else {
        return unsupported("its cases are not supported");
    };
    let mut described = Vec::new();
    for case in cases {
        let case = case?;
        let made = case.made_type().unwrap_or_default();
        let mut is_default = made.starts_with("AppIntents.ParameterSummaryDefaultCaseCondition<");
        let mut is_known = is_default;
        let mut out = json!({});
        for (_, value) in case.arguments() {
            if value.members().is_some() {
                out["configuration"] = only_summary(value, enums)?;
            } else if let Some(value) = compared_with_list(value, ValueType::of(of, enums)?.kind) {
                out["value"] = value;
                is_known = true;
            } else if value.elements().is_some() {
                // Apple's tool does this with a list that has a value it does not know.
                is_default = true;
                is_known = true;
            }
        }
        out["isDefaultCase"] = json!(is_default);
        // It leaves out a case whose only value it does not know.
        if is_known {
            described.push(out);
        }
    }
    let all = json!({ "cases": described, "parameterIdentifier": name });
    Ok(json!({ "switchStatement": { "wrapper": all } }))
}

/// The summary in the braces of a condition.
fn only_summary(value: Constant<'_>, enums: &Enums<'_>) -> Result<Value, Problem> {
    let mut members = value.members().into_iter().flatten();
    match (members.next(), members.next()) {
        (Some(only), None) => describe(only?, enums),
        _ => unsupported("a condition with more than one summary is not supported"),
    }
}

/// The name of the parameter in `\.$name`, and its type.
fn parameter<'a>(value: impl Into<Option<Constant<'a>>>) -> Result<(&'a str, &'a str), Problem> {
    let path = value.into().and_then(Constant::key_path);
    path.map_or_else(
        || unsupported("a condition without a parameter is not supported"),
        Ok,
    )
}

/// The value that a parameter is compared with. Apple's tool leaves out one that is not a literal.
fn compared(value: Constant<'_>, kind: Kind<'_>) -> Option<Value> {
    if value.elements().is_some() {
        return compared_with_list(value, kind);
    }
    let (name, value) = match kind {
        Kind::Text => ("string", json!(value.literal()?)),
        Kind::Boolean => ("bool", json!(value.boolean().ok()?)),
        Kind::Integer => ("int", json!(value.literal()?.parse::<i64>().ok()?)),
        Kind::Decimal => ("double", decimal(value)?),
        Kind::Enum(it) => {
            let value = json!({ "identifier": it.identifier, "value": it.case(value)?.0 });
            return Some(json!({ "enumeration": value }));
        }
        Kind::Date | Kind::Link => return None,
    };
    Some(json!({ name: { "value": value } }))
}

fn compared_with_list(value: Constant<'_>, kind: Kind<'_>) -> Option<Value> {
    let values: Option<Vec<_>> = match value.elements() {
        Some(elements) => elements.map(|it| compared(it, kind)).collect(),
        None => Some(vec![compared(value, kind)?]),
    };
    Some(json!({ "array": { "valueType": kind.describe(), "values": values? } }))
}

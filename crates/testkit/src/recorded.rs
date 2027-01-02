//! What a real api answered: the files of `recorded/`, which `tool/contract/run.sh --record` writes.
//! A fixture starts from one of them, so its form is the form of the api (#989).

use std::path::Path;

use serde_json::{Map, Value};

use crate::TestkitError;

/// The body of the recorded answer `name`, a file of `crates/testkit/recorded/` without `.json`.
///
/// # Errors
///
/// [`TestkitError::NotRecorded`] when there is no such answer.
pub fn recorded(name: &str) -> Result<Value, TestkitError> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("recorded");
    let text = std::fs::read_to_string(directory.join(format!("{name}.json")))?;
    let answer = serde_json::from_str::<Value>(&text).ok();
    let body = answer.and_then(|answer| answer.get("body").cloned());
    body.ok_or_else(|| TestkitError::NotRecorded(name.to_owned()))
}

/// The recorded answer `name` with the fields of `changes` in place of its own, for the values a
/// test is about. The fields inside a `{"data": {...}}` envelope are the ones changed.
///
/// # Errors
///
/// [`TestkitError::NotRecorded`] when there is no such answer, or for a field it does not have:
/// a fixture cannot give the app what the api does not send.
pub fn recorded_with(name: &str, changes: &Value) -> Result<Value, TestkitError> {
    let mut body = recorded(name)?;
    let inner = match body.get("data") {
        Some(Value::Object(_)) => body.get_mut("data"),
        _ => Some(&mut body),
    };
    let fields = inner.and_then(Value::as_object_mut);
    let unknown = || TestkitError::NotRecorded(name.to_owned());
    change(fields.ok_or_else(unknown)?, changes)?;
    Ok(body)
}

fn change(fields: &mut Map<String, Value>, changes: &Value) -> Result<(), TestkitError> {
    for (key, value) in changes.as_object().into_iter().flatten() {
        let field = fields.get_mut(key);
        *field.ok_or_else(|| TestkitError::NotRecorded(key.clone()))? = value.clone();
    }
    Ok(())
}

/// The first element of the recorded list `name`, bare or in an envelope, with the fields of
/// `changes` in place of its own, as [`recorded_with`] changes them.
///
/// # Errors
///
/// [`TestkitError::NotRecorded`] as for [`recorded_with`], or for an answer with no list.
pub fn recorded_first(name: &str, changes: &Value) -> Result<Value, TestkitError> {
    let body = recorded(name)?;
    let listed = body.get("data").unwrap_or(&body);
    let first = listed.get(0).cloned();
    let mut first = first.ok_or_else(|| TestkitError::NotRecorded(name.to_owned()))?;
    let unknown = || TestkitError::NotRecorded(name.to_owned());
    change(first.as_object_mut().ok_or_else(unknown)?, changes)?;
    Ok(first)
}

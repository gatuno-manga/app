//! The scan groups of a chapter, as `GET /chapters/:id` of the api v2.7.0 sends them
//! (`scan-group.entity.ts`: `[{"id", "name", "url"}]`, `url` null for none) and as the stored
//! manifest keeps them (`[{"name", "url"}]`). Both are read by one function, so a stored link is
//! checked again.

use gatuno_store::Migration;
use serde_json::{Value, json};

use crate::domain::ScanGroup;

/// The groups of a stored manifest. It is null in a row of before, which has none until the
/// server sends the chapter again.
pub(super) const MIGRATION: Migration = Migration {
    version: 7,
    sql: "ALTER TABLE content_manifests ADD COLUMN scan_groups TEXT;",
};

/// The groups of a `scanGroups` value, in its order. What is not a group is left out: credits
/// never keep a chapter from opening.
pub(super) fn groups_in(value: &Value) -> Vec<ScanGroup> {
    let groups = value.as_array().into_iter().flatten();
    groups.filter_map(group_in).collect()
}

fn group_in(value: &Value) -> Option<ScanGroup> {
    let name = value.get("name")?.as_str()?;
    ScanGroup::new(name, value.get("url").and_then(Value::as_str))
}

/// The groups as the stored manifest keeps them; `None` for none.
pub(super) fn groups_text(groups: &[ScanGroup]) -> Option<String> {
    let each = |group: &ScanGroup| json!({"name": group.name(), "url": group.link()});
    let stored: Vec<Value> = groups.iter().map(each).collect();
    (!stored.is_empty()).then(|| Value::from(stored).to_string())
}

/// The groups of the column of a stored manifest.
pub(super) fn groups_of(stored: Option<&str>) -> Vec<ScanGroup> {
    let parsed = stored.and_then(|text| serde_json::from_str(text).ok());
    groups_in(&parsed.unwrap_or_default())
}

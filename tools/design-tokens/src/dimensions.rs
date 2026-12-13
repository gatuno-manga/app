//! Radius, spacing and layout sizes.

use std::collections::BTreeMap;

use crate::error::TokenError;
use crate::model::{Design, ValueToken};

fn entry(key: &str, token: &ValueToken) -> Result<(String, String, u32), TokenError> {
    let target = token
        .compose
        .as_ref()
        .and_then(|compose| compose.target.as_deref())
        .ok_or_else(|| TokenError::generate(&format!("{key} has no compose.target")))?;
    let (object, field) = target.split_once('.').ok_or_else(|| {
        TokenError::generate(&format!("{key} target `{target}` is not Object.field"))
    })?;
    let value = token
        .value
        .ok_or_else(|| TokenError::generate(&format!("{key} has no value")))?;
    Ok((object.to_owned(), field.to_owned(), value))
}

/// `GeneratedDimensions.kt`: one object of `Dp` values per target object.
///
/// # Errors
///
/// Returns [`TokenError`] when a token lacks a value or a target.
pub fn dimensions(design: &Design) -> Result<String, TokenError> {
    let entries = design
        .radius
        .iter()
        .chain(design.spacing.iter())
        .chain(design.sizes.iter())
        .map(|(key, token)| entry(key, token))
        .collect::<Result<Vec<_>, _>>()?;
    let mut objects: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (object, field, value) in entries {
        objects
            .entry(object)
            .or_default()
            .push(format!("    val {field} = {value}.dp"));
    }
    let blocks: Vec<String> = objects
        .iter()
        .map(|(object, lines)| format!("object {object} {{\n{}\n}}\n", lines.join("\n")))
        .collect();
    Ok(format!(
        "{}\nimport androidx.compose.ui.unit.dp\n\n{}",
        crate::colors::HEADER,
        blocks.join("\n")
    ))
}

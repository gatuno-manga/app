//! Feeds the theme templates.
//!
//! Adds what `tools design generate` needs to the token file `tools design migrate` writes:
//! the Compose mapping of every token, and the data the templates of `design/templates/` read
//! that the token format has no place for.

use serde_json::{Map, Value, json};

use crate::error::TokenError;
use crate::model::{Compose, Design, FontSet, Stop, TypeToken};
use crate::names::{float_literal, pascal};

/// The extension key of Gatuno's own template data.
const EXTENSION: &str = "gatuno.compose";
/// The paint style target whose stops the templates write.
const GRADIENT_TARGET: &str = "GatunoColors.backgroundGradient";
/// What the target of a colour with a Material role starts with.
const SCHEME_PREFIX: &str = "colorScheme.";

fn target(compose: Option<&Compose>) -> Option<&str> {
    compose.and_then(|compose| compose.target.as_deref())
}

/// The target of the token `key` of `group`, when the design gives it one.
fn target_of<'doc>(design: &'doc Design, group: &str, key: &str) -> Option<&'doc str> {
    let compose = match group {
        "color" => design.colors.get(key)?.compose.as_ref(),
        "typography" => design.typography.get(key)?.compose.as_ref(),
        "radius" => design.radius.get(key)?.compose.as_ref(),
        "spacing" => design.spacing.get(key)?.compose.as_ref(),
        "sizes" => design.sizes.get(key)?.compose.as_ref(),
        "readerThemes" => design.reader_themes.tokens.get(key)?.compose.as_ref(),
        _ => None,
    };
    target(compose)
}

fn mapping(target: Option<&str>) -> Value {
    target.map_or_else(
        || json!({ "status": "missing" }),
        |target| json!({ "status": "match", "target": target }),
    )
}

/// The Kotlin text of a line height: fixed in dp by Figma, or a percentage of the size.
fn line_height(key: &str, style: &TypeToken) -> Result<String, TokenError> {
    if let Some(pixels) = style.line_height_px {
        return Ok(format!("{pixels}.sp"));
    }
    let (Some(percent), Some(size)) = (style.line_height_percent, style.size) else {
        return Err(TokenError::generate(&format!("{key} has no line height")));
    };
    Ok(format!("({size}f * {percent} / 100).sp"))
}

/// What the typography template writes of one style.
fn style(key: &str, token: &TypeToken) -> Result<Value, TokenError> {
    let (Some(family), Some(weight), Some(size)) =
        (token.family.as_deref(), token.weight, token.size)
    else {
        return Err(TokenError::generate(&format!(
            "{key} needs a family, a weight and a size"
        )));
    };
    Ok(json!({
        "family": pascal(family),
        "weight": weight,
        "size": size,
        "lineHeight": line_height(key, token)?,
        "letterSpacing": token.letter_spacing_percent.unwrap_or_default(),
    }))
}

fn object<'doc>(
    value: &'doc mut Value,
    name: &str,
) -> Result<&'doc mut Map<String, Value>, TokenError> {
    value.as_object_mut().ok_or_else(|| {
        TokenError::generate(&format!("`{name}` of the token file is not an object"))
    })
}

fn child<'doc>(
    parent: &'doc mut Map<String, Value>,
    name: &str,
) -> Result<&'doc mut Map<String, Value>, TokenError> {
    object(
        parent.entry(name.to_owned()).or_insert_with(|| json!({})),
        name,
    )
}

fn token(design: &Design, (group, key): (&str, &str), value: &mut Value) -> Result<(), TokenError> {
    let extensions = child(object(value, key)?, "$extensions")?;
    let platforms = child(child(extensions, "tools.design")?, "platforms")?;
    platforms.insert("compose".to_owned(), mapping(target_of(design, group, key)));
    if let Some(text) = design.typography.get(key).filter(|_| group == "typography") {
        extensions.insert(EXTENSION.to_owned(), style(key, text)?);
    }
    Ok(())
}

fn named(name: &str) -> Value {
    json!({ "name": name, "property": pascal(name) })
}

fn family(name: &str, set: &FontSet) -> Value {
    match set {
        FontSet::System(system) => json!({ "property": pascal(name), "system": pascal(system) }),
        FontSet::Files(files) => {
            let files: Vec<Value> = files
                .iter()
                .map(|file| json!({ "resource": file.resource, "weight": file.weight }))
                .collect();
            json!({ "property": pascal(name), "files": files })
        }
    }
}

fn gradient(design: &Design) -> Result<Vec<Value>, TokenError> {
    let stops: &[Stop] = design
        .paint_styles
        .values()
        .find(|style| target(style.compose.as_ref()) == Some(GRADIENT_TARGET))
        .and_then(|style| style.gradient.as_ref())
        .map(|gradient| gradient.stops.as_slice())
        .ok_or_else(|| {
            TokenError::generate(&format!("no paint style targets {GRADIENT_TARGET}"))
        })?;
    Ok(stops
        .iter()
        .map(|stop| json!({ "position": float_literal(stop.position), "token": stop.token }))
        .collect())
}

/// The Material colour roles in the order the schemes list them, each with the token that fills
/// it: a token may fill several (`colorScheme.surface + colorScheme.background`).
fn roles(design: &Design) -> Vec<Value> {
    let mut roles: Vec<(&str, &str)> = design
        .colors
        .iter()
        .flat_map(|(key, token)| {
            token
                .target()
                .split(" + ")
                .filter_map(|part| part.strip_prefix(SCHEME_PREFIX))
                .map(move |role| (role, key.as_str()))
        })
        .collect();
    roles.sort_unstable();
    roles
        .into_iter()
        .map(|(role, token)| json!({ "role": role, "token": token }))
        .collect()
}

/// The template data that belongs to no single token.
fn shared(design: &Design) -> Result<Value, TokenError> {
    let themes: Vec<Value> = design.themes.iter().map(|name| named(name)).collect();
    let modes: Vec<Value> = design
        .reader_themes
        .modes
        .iter()
        .map(|name| named(name))
        .collect();
    let fonts: Vec<Value> = design
        .fonts
        .iter()
        .map(|(name, set)| family(name, set))
        .collect();
    Ok(json!({
        "themes": themes,
        "roles": roles(design),
        "readerModes": modes,
        "fonts": fonts,
        "gradient": gradient(design)?,
    }))
}

/// Every token of the group `name`; a key that starts with `$` is not one.
fn group(design: &Design, name: &str, members: &mut Value) -> Result<(), TokenError> {
    object(members, name)?
        .iter_mut()
        .filter(|(key, _)| !key.starts_with('$'))
        .try_for_each(|(key, value)| token(design, (name, key), value))
}

/// `tokens`, the JSON text `tools design migrate` wrote from the same design, with the Compose
/// mappings and the template data.
///
/// # Errors
///
/// Returns [`TokenError`] when the token text is not the expected object or the design lacks
/// what a template needs.
pub fn enrich(design: &Design, tokens: &str) -> Result<String, TokenError> {
    let mut document: Value = serde_json::from_str(tokens)
        .map_err(|error| TokenError::generate(&format!("the token file is not JSON: {error}")))?;
    let root = object(&mut document, "root")?;
    root.iter_mut()
        .filter(|(name, _)| !name.starts_with('$'))
        .try_for_each(|(name, members)| group(design, name, members))?;
    child(root, "$extensions")?.insert(EXTENSION.to_owned(), shared(design)?);
    let text = serde_json::to_string_pretty(&document)
        .map_err(|error| TokenError::generate(&format!("cannot write the token file: {error}")))?;
    Ok(format!("{text}\n"))
}

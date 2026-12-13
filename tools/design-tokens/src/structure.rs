//! Structural checks of `design.json` itself.

use std::path::Path;

use serde_json::Value;

use crate::model::{ColorToken, Design, FontFile, FontSet, TypeToken, ValueToken};
use crate::names::color_literal;

/// Violations of the shape and the naming of the tokens.
#[must_use]
pub fn check(design: &Design, raw: &Value, root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    found.extend(legacy(raw, "design.json"));
    found.extend(colors(design));
    found.extend(values(design));
    found.extend(typography(design, root));
    found.extend(sizes(design));
    found
}

fn legacy(node: &Value, path: &str) -> Vec<String> {
    match node {
        Value::Object(map) => map
            .iter()
            .flat_map(|(key, child)| {
                let here = format!("{path}.{key}");
                let own = (key == "flutter")
                    .then(|| format!("{here}: flutter fields are gone, use compose"));
                own.into_iter()
                    .chain(legacy(child, &here))
                    .collect::<Vec<_>>()
            })
            .collect(),
        Value::Array(items) => items.iter().flat_map(|child| legacy(child, path)).collect(),
        Value::String(text) if text.contains(".dart") || text.contains("lib/core/theme") => {
            vec![format!(
                "{path}: names a Dart file or lib/core/theme: `{text}`"
            )]
        }
        _ => Vec::new(),
    }
}

fn name_of(figma: Option<&crate::model::Figma>) -> Option<&str> {
    figma.and_then(|figma| figma.name.as_deref())
}

fn target_ok(target: &str) -> bool {
    target.starts_with("colorScheme.") || target.starts_with("GatunoColors.")
}

fn color(design: &Design, key: &str, token: &ColorToken) -> Vec<String> {
    let mut found = Vec::new();
    if name_of(token.figma.as_ref()) != Some(key) {
        found.push(format!("{key}: figma.name must equal the key"));
    }
    if !target_ok(token.target()) {
        found.push(format!(
            "{key}: compose.target must name a colorScheme role or GatunoColors field"
        ));
    }
    found.extend(design.themes.iter().filter_map(|theme| {
        let value = token.values.get(theme)?;
        color_literal(value)
            .err()
            .map(|_| format!("{key}: bad hex for theme {theme}: {value}"))
    }));
    found.extend(
        design
            .themes
            .iter()
            .filter(|theme| !token.values.contains_key(*theme))
            .map(|theme| format!("{key}: no value for theme {theme}")),
    );
    found
}

fn colors(design: &Design) -> Vec<String> {
    let mut found = Vec::new();
    for (key, token) in &design.colors {
        found.extend(color(design, key, token));
    }
    for (key, token) in &design.reader_themes.tokens {
        found.extend(reader(design, key, token));
    }
    found
}

fn reader(design: &Design, key: &str, token: &crate::model::ReaderToken) -> Vec<String> {
    let mut found = Vec::new();
    if name_of(token.figma.as_ref()) != Some(key) {
        found.push(format!("{key}: figma.name must equal the key"));
    }
    found.extend(design.reader_themes.modes.iter().filter_map(|mode| {
        let valid = token
            .values
            .get(mode)
            .is_some_and(|hex| color_literal(hex).is_ok());
        (!valid).then(|| format!("{key}: bad or missing hex for mode {mode}"))
    }));
    found
}

fn value_token(group: &str, key: &str, token: &ValueToken) -> Vec<String> {
    let mut found = Vec::new();
    if name_of(token.figma.as_ref()) != Some(key) {
        found.push(format!("{key}: figma.name must equal the key"));
    }
    if token.value.is_none_or(|value| value == 0) {
        found.push(format!("{key}: value must be a positive number"));
    }
    let target = token
        .compose
        .as_ref()
        .and_then(|compose| compose.target.as_deref());
    if !target.is_some_and(|text| text.contains('.')) {
        found.push(format!(
            "{key}: {group} needs compose.target as Object.field"
        ));
    }
    found
}

fn values(design: &Design) -> Vec<String> {
    let groups = [
        ("radius", &design.radius),
        ("spacing", &design.spacing),
        ("sizes", &design.sizes),
    ];
    groups
        .into_iter()
        .flat_map(|(group, tokens)| {
            tokens
                .iter()
                .flat_map(move |(key, token)| value_token(group, key, token))
        })
        .collect()
}

fn font_exists(root: &Path, resource: &str) -> bool {
    let dir = root.join("android-native/design-system/src/main/res/font");
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| entry.path().file_stem().and_then(|stem| stem.to_str()) == Some(resource))
}

fn weight_missing(files: &[FontFile], weight: Option<u32>) -> bool {
    !files.iter().any(|file| Some(file.weight) == weight)
}

fn family_violation(design: &Design, key: &str, token: &TypeToken) -> Option<String> {
    let family = token.family.as_deref().unwrap_or_default();
    match design.fonts.get(family) {
        None => Some(format!("{key}: family `{family}` is not in fonts")),
        Some(FontSet::Files(files)) if weight_missing(files, token.weight) => Some(format!(
            "{key}: no {family} font file for weight {:?}",
            token.weight
        )),
        Some(_) => None,
    }
}

fn style_violations(design: &Design, key: &str, token: &TypeToken) -> Vec<String> {
    let mut found = Vec::new();
    if name_of(token.figma.as_ref()) != Some(key) {
        found.push(format!("{key}: figma.name must equal the key"));
    }
    found.extend(family_violation(design, key, token));
    found
}

fn missing_files(set: &FontSet, root: &Path) -> Vec<String> {
    match set {
        FontSet::Files(files) => files
            .iter()
            .filter(|file| !font_exists(root, &file.resource))
            .map(|file| format!("fonts: res/font has no file named {}", file.resource))
            .collect(),
        FontSet::System(_) => Vec::new(),
    }
}

fn typography(design: &Design, root: &Path) -> Vec<String> {
    let styles = design
        .typography
        .iter()
        .flat_map(|(key, token)| style_violations(design, key, token));
    let files = design
        .fonts
        .values()
        .flat_map(|set| missing_files(set, root));
    styles.chain(files).collect()
}

fn size_mismatch(key: &str, actual: Option<u32>, expected: Option<u32>) -> String {
    format!("{key}: value {actual:?} differs from windowSizeClasses ({expected:?})")
}

fn sizes(design: &Design) -> Vec<String> {
    let classes = &design.window_size_classes;
    let min = |name: &str| {
        classes
            .classes
            .iter()
            .find(|class| class.name.as_deref() == Some(name))
            .and_then(|class| class.min_width)
    };
    let pairs = [
        ("size/breakpoint-medium", min("Medium")),
        ("size/breakpoint-expanded", min("Expanded")),
        ("size/rail", classes.rail_width),
    ];
    pairs
        .into_iter()
        .filter_map(|(key, expected)| {
            let actual = design.sizes.get(key)?.value;
            (actual != expected).then(|| size_mismatch(key, actual, expected))
        })
        .collect()
}

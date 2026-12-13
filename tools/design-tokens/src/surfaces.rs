//! The surface files in `.impeccable/surfaces/` against the feature modules.

use std::collections::BTreeSet;
use std::path::Path;

use crate::model::Design;

/// The surface of the navigation shell, which is not a feature module.
const SHELL: &str = "shell";
const SECTIONS: [&str; 4] = ["## Route", "## Figma frames", "## Tokens used", "## Gaps"];

fn directory_names(dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

fn markdown_stems(dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let is_md = path.extension().and_then(|ext| ext.to_str()) == Some("md");
            let stem = path.file_stem()?.to_str()?.to_owned();
            is_md.then_some(stem)
        })
        .collect()
}

fn known_tokens(design: &Design) -> BTreeSet<&str> {
    let mut known: BTreeSet<&str> = BTreeSet::new();
    known.extend(design.colors.keys().map(String::as_str));
    known.extend(design.reader_themes.tokens.keys().map(String::as_str));
    known.extend(design.typography.keys().map(String::as_str));
    known.extend(design.radius.keys().map(String::as_str));
    known.extend(design.spacing.keys().map(String::as_str));
    known.extend(design.sizes.keys().map(String::as_str));
    known.extend(design.effects.keys().map(String::as_str));
    known.extend(design.paint_styles.keys().map(String::as_str));
    known
}

fn tokens_used(text: &str) -> Vec<&str> {
    let block = text
        .split_once("## Tokens used")
        .map_or("", |(_, rest)| rest);
    let block = block.split("\n## ").next().unwrap_or_default();
    block
        .lines()
        .filter_map(|line| line.strip_prefix("- `")?.strip_suffix('`'))
        .collect()
}

fn one(name: &str, text: &str, known: &BTreeSet<&str>) -> Vec<String> {
    let mut found: Vec<String> = SECTIONS
        .iter()
        .filter(|section| !text.contains(**section))
        .map(|section| format!("surface {name}.md: missing section {section}"))
        .collect();
    let used = tokens_used(text);
    found.extend(
        used.iter()
            .filter(|token| !known.contains(**token))
            .map(|token| format!("surface {name}.md: unknown token `{token}`")),
    );
    if used.is_empty() && !text.contains("Not designed") {
        found.push(format!(
            "surface {name}.md: no tokens parsed from '## Tokens used'"
        ));
    }
    found
}

fn surface(dir: &Path, name: &str, known: &BTreeSet<&str>) -> Vec<String> {
    std::fs::read_to_string(dir.join(format!("{name}.md"))).map_or_else(
        |_| {
            vec![format!(
                "missing surface file: .impeccable/surfaces/{name}.md"
            )]
        },
        |text| one(name, &text, known),
    )
}

/// Violations of the surface files: one per feature module plus `shell`.
#[must_use]
pub fn check(design: &Design, root: &Path) -> Vec<String> {
    let mut required = directory_names(&root.join("android-native/features"));
    required.insert(SHELL.to_owned());
    let dir = root.join(".impeccable/surfaces");
    let present = markdown_stems(&dir);
    let known = known_tokens(design);
    let mut found: Vec<String> = required
        .iter()
        .flat_map(|name| surface(&dir, name, &known))
        .collect();
    found.extend(
        present
            .difference(&required)
            .map(|name| format!("unexpected surface file: .impeccable/surfaces/{name}.md")),
    );
    found
}

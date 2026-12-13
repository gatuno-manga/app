//! Generates the Compose theme from `.impeccable/design.json` and checks that
//! the committed theme, `DESIGN.md` and the surface files agree with it.

pub mod colors;
pub mod design_md;
pub mod dimensions;
pub mod error;
pub mod generate;
pub mod model;
pub mod names;
pub mod structure;
pub mod surfaces;
pub mod typography;

use std::path::Path;

pub use error::TokenError;
pub use model::Design;

/// The design file, relative to the repository root.
pub const DESIGN_JSON: &str = ".impeccable/design.json";
/// The design document, relative to the repository root.
pub const DESIGN_MD: &str = "DESIGN.md";

fn read(path: &Path) -> Result<String, TokenError> {
    std::fs::read_to_string(path).map_err(|source| TokenError::Read {
        path: path.to_path_buf(),
        source,
    })
}

/// Writes the generated Kotlin files under `root`.
///
/// # Errors
///
/// Returns [`TokenError`] when the design cannot be read, generated or written.
pub fn write(root: &Path) -> Result<(), TokenError> {
    let design = Design::load(&root.join(DESIGN_JSON))?;
    generate::write_all(root, &generate::generate(&design)?)
}

fn stale(root: &Path, design: &Design) -> Result<Vec<String>, TokenError> {
    let files = generate::generate(design)?;
    Ok(files
        .iter()
        .filter(|file| read(&root.join(&file.path)).ok().as_deref() != Some(file.content.as_str()))
        .map(|file| {
            format!(
                "{} is stale or missing: run `just design-tokens-gen` and commit it",
                file.path.display()
            )
        })
        .collect())
}

/// Runs every check; an empty list means the design context is consistent.
///
/// # Errors
///
/// Returns [`TokenError`] when a file cannot be read or the design cannot be
/// generated.
pub fn check(root: &Path) -> Result<Vec<String>, TokenError> {
    let path = root.join(DESIGN_JSON);
    let design = Design::load(&path)?;
    let raw = serde_json::from_str(&read(&path)?).map_err(|source| TokenError::Json {
        path: path.clone(),
        source,
    })?;
    let mut found = structure::check(&design, &raw, root);
    if !found.is_empty() {
        return Ok(found);
    }
    found.extend(stale(root, &design)?);
    found.extend(design_md::check(&design, &read(&root.join(DESIGN_MD))?));
    found.extend(surfaces::check(&design, root));
    Ok(found)
}

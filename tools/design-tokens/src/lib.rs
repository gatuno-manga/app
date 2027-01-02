//! Checks that `.impeccable/design.json`, `DESIGN.md` and the surface files agree, and adds to
//! the token file what `tools design generate` needs to write the Compose theme.

pub mod design_md;
pub mod enrich;
pub mod error;
pub mod model;
pub mod names;
pub mod structure;
pub mod surfaces;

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

/// The token file text `tokens`, made from the design under `root`, with what the theme
/// templates need.
///
/// # Errors
///
/// Returns [`TokenError`] when the design cannot be read or lacks what a template needs.
pub fn tokens_for_generation(root: &Path, tokens: &str) -> Result<String, TokenError> {
    enrich::enrich(&Design::load(&root.join(DESIGN_JSON))?, tokens)
}

/// Runs every check; an empty list means the design context is consistent.
///
/// # Errors
///
/// Returns [`TokenError`] when a file cannot be read or parsed.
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
    found.extend(design_md::check(&design, &read(&root.join(DESIGN_MD))?));
    found.extend(surfaces::check(&design, root));
    Ok(found)
}

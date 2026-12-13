//! The generated Kotlin files and how they are written and compared.

use std::path::{Path, PathBuf};

use crate::error::TokenError;
use crate::model::Design;
use crate::{colors, dimensions, typography};

/// The generated Kotlin directory, relative to the repository root.
pub const OUTPUT_DIR: &str =
    "android-native/design-system/src/main/kotlin/com/gatuno/designsystem/theme/generated";

/// One generated file.
#[derive(Debug)]
pub struct Generated {
    /// The path relative to the repository root.
    pub path: PathBuf,
    /// The file text.
    pub content: String,
}

fn file(name: &str, content: String) -> Generated {
    Generated {
        path: Path::new(OUTPUT_DIR).join(name),
        content,
    }
}

/// Produces every generated file from `design`.
///
/// # Errors
///
/// Returns [`TokenError`] when the design cannot be turned into Kotlin.
pub fn generate(design: &Design) -> Result<Vec<Generated>, TokenError> {
    Ok(vec![
        file("GeneratedColorSchemes.kt", colors::schemes(design)?),
        file("GeneratedGatunoColors.kt", colors::gatuno_colors(design)?),
        file("GeneratedReaderPalettes.kt", colors::reader(design)?),
        file("GeneratedTypography.kt", typography::typography(design)?),
        file("GeneratedFonts.kt", typography::fonts(design)),
        file("GeneratedDimensions.kt", dimensions::dimensions(design)?),
    ])
}

fn write_error(path: &Path) -> impl FnOnce(std::io::Error) -> TokenError {
    let owned = path.to_path_buf();
    move |source| TokenError::Write {
        path: owned,
        source,
    }
}

fn write_one(root: &Path, generated: &Generated) -> Result<(), TokenError> {
    let path = root.join(&generated.path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(write_error(parent))?;
    }
    std::fs::write(&path, &generated.content).map_err(write_error(&path))
}

/// Writes the generated files under `root`.
///
/// # Errors
///
/// Returns [`TokenError`] when a file cannot be written.
pub fn write_all(root: &Path, files: &[Generated]) -> Result<(), TokenError> {
    files
        .iter()
        .try_for_each(|generated| write_one(root, generated))
}

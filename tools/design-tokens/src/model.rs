//! The parts of `.impeccable/design.json` the tool reads.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::error::TokenError;

/// The Figma name of a token.
#[derive(Debug, Deserialize)]
pub struct Figma {
    /// The variable or style name; equals the token key.
    pub name: Option<String>,
}

/// Where the generator puts a token.
#[derive(Debug, Deserialize)]
pub struct Compose {
    /// The Material role, `GatunoColors` field or other slot written.
    pub target: Option<String>,
}

/// A colour with one value per theme.
#[derive(Debug, Deserialize)]
pub struct ColorToken {
    /// The Figma name.
    pub figma: Option<Figma>,
    /// The hex value of each theme.
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    /// The Compose mapping.
    pub compose: Option<Compose>,
}

/// A text style.
#[derive(Debug, Deserialize)]
pub struct TypeToken {
    /// The Figma name.
    pub figma: Option<Figma>,
    /// The font family.
    pub family: Option<String>,
    /// The font weight.
    pub weight: Option<u32>,
    /// The size in dp.
    pub size: Option<u32>,
    /// The line height as a percentage of the size.
    #[serde(rename = "lineHeightPercent")]
    pub line_height_percent: Option<u32>,
    /// The line height in dp, when Figma fixes it.
    #[serde(rename = "lineHeightPx")]
    pub line_height_px: Option<u32>,
    /// The letter spacing as a percentage of the size.
    #[serde(rename = "letterSpacingPercent")]
    pub letter_spacing_percent: Option<u32>,
    /// The Compose mapping.
    pub compose: Option<Compose>,
}

/// A radius, spacing or size in dp.
#[derive(Debug, Deserialize)]
pub struct ValueToken {
    /// The Figma name.
    pub figma: Option<Figma>,
    /// The value in dp.
    pub value: Option<u32>,
    /// The Compose mapping.
    pub compose: Option<Compose>,
}

/// A token that only needs a Figma name here.
#[derive(Debug, Deserialize)]
pub struct Named {
    /// The Figma name.
    pub figma: Option<Figma>,
}

/// A reader palette colour, one value per reader mode.
#[derive(Debug, Deserialize)]
pub struct ReaderToken {
    /// The Figma name.
    pub figma: Option<Figma>,
    /// The hex value of each mode.
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    /// The Compose mapping.
    pub compose: Option<Compose>,
}

/// The reader palettes.
#[derive(Debug, Deserialize)]
pub struct Reader {
    /// The mode names.
    pub modes: Vec<String>,
    /// The palette tokens.
    pub tokens: BTreeMap<String, ReaderToken>,
}

/// One stop of a gradient, naming a colour token.
#[derive(Debug, Deserialize)]
pub struct Stop {
    /// The colour token key.
    pub token: String,
    /// The position from 0 to 1.
    pub position: f64,
}

/// The stops of a gradient.
#[derive(Debug, Deserialize)]
pub struct Gradient {
    /// The stops in order.
    pub stops: Vec<Stop>,
}

/// A paint style; only gradients are generated.
#[derive(Debug, Deserialize)]
pub struct PaintStyle {
    /// The Figma name.
    pub figma: Option<Figma>,
    /// The gradient, when the style is one.
    pub gradient: Option<Gradient>,
    /// The Compose mapping.
    pub compose: Option<Compose>,
}

/// One font file of a family.
#[derive(Debug, Deserialize)]
pub struct FontFile {
    /// The weight the file provides.
    pub weight: u32,
    /// The resource name under `res/font`, without extension.
    pub resource: String,
}

/// The font files of a family, or a system family name.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum FontSet {
    /// A platform family such as `monospace`.
    System(String),
    /// Bundled font resources.
    Files(Vec<FontFile>),
}

/// A known divergence between Figma and the app.
#[derive(Debug, Deserialize)]
pub struct Gap {
    /// The gap id `DESIGN.md` lists in bold.
    #[serde(rename = "id")]
    pub name: String,
}

/// One window size class.
#[derive(Debug, Deserialize)]
pub struct WindowClass {
    /// The class name.
    pub name: Option<String>,
    /// The smallest width in dp.
    #[serde(rename = "minWidth")]
    pub min_width: Option<u32>,
}

/// The window size classes.
#[derive(Debug, Default, Deserialize)]
pub struct WindowClasses {
    /// The classes in order.
    #[serde(default)]
    pub classes: Vec<WindowClass>,
    /// The navigation rail width in dp.
    #[serde(rename = "railWidth")]
    pub rail_width: Option<u32>,
}

/// The whole design file.
#[derive(Debug, Deserialize)]
pub struct Design {
    /// The theme names in order.
    pub themes: Vec<String>,
    /// The colour tokens.
    pub colors: BTreeMap<String, ColorToken>,
    /// The text styles.
    pub typography: BTreeMap<String, TypeToken>,
    /// The radii.
    pub radius: BTreeMap<String, ValueToken>,
    /// The spacing steps.
    pub spacing: BTreeMap<String, ValueToken>,
    /// The layout sizes.
    pub sizes: BTreeMap<String, ValueToken>,
    /// The effect styles.
    #[serde(default)]
    pub effects: BTreeMap<String, Named>,
    /// The reader palettes.
    #[serde(rename = "readerThemes")]
    pub reader_themes: Reader,
    /// The paint styles.
    #[serde(rename = "paintStyles", default)]
    pub paint_styles: BTreeMap<String, PaintStyle>,
    /// The font families.
    pub fonts: BTreeMap<String, FontSet>,
    /// The known gaps.
    #[serde(default)]
    pub gaps: Vec<Gap>,
    /// The window size classes.
    #[serde(rename = "windowSizeClasses", default)]
    pub window_size_classes: WindowClasses,
}

impl Design {
    /// Reads and parses the file at `path`.
    ///
    /// # Errors
    ///
    /// Returns [`TokenError`] when the file cannot be read or parsed.
    pub fn load(path: &Path) -> Result<Self, TokenError> {
        let text = std::fs::read_to_string(path).map_err(|source| TokenError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        serde_json::from_str(&text).map_err(|source| TokenError::Json {
            path: path.to_path_buf(),
            source,
        })
    }
}

impl ColorToken {
    /// The target text, empty when missing.
    #[must_use]
    pub fn target(&self) -> &str {
        self.compose
            .as_ref()
            .and_then(|compose| compose.target.as_deref())
            .unwrap_or_default()
    }
}

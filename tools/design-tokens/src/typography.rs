//! The typography and font-family files.

use std::collections::BTreeSet;

use crate::error::TokenError;
use crate::model::{Design, FontFile, FontSet, TypeToken};
use crate::names::pascal;

const TARGET_PREFIX: &str = "typography.";
const MATERIAL_SLOTS: [&str; 15] = [
    "displayLarge",
    "displayMedium",
    "displaySmall",
    "headlineLarge",
    "headlineMedium",
    "headlineSmall",
    "titleLarge",
    "titleMedium",
    "titleSmall",
    "bodyLarge",
    "bodyMedium",
    "bodySmall",
    "labelLarge",
    "labelMedium",
    "labelSmall",
];

fn missing(key: &str, field: &str) -> TokenError {
    TokenError::generate(&format!("{key} has no {field}"))
}

fn line_height(key: &str, token: &TypeToken) -> Result<String, TokenError> {
    if let Some(pixels) = token.line_height_px {
        return Ok(format!("{pixels}.sp"));
    }
    let percent = token
        .line_height_percent
        .ok_or_else(|| missing(key, "line height"))?;
    let size = token.size.ok_or_else(|| missing(key, "size"))?;
    Ok(format!("({size}f * {percent} / 100).sp"))
}

fn style(key: &str, token: &TypeToken) -> Result<String, TokenError> {
    let family = token
        .family
        .as_deref()
        .ok_or_else(|| missing(key, "family"))?;
    let weight = token.weight.ok_or_else(|| missing(key, "weight"))?;
    let size = token.size.ok_or_else(|| missing(key, "size"))?;
    let spacing = token.letter_spacing_percent.unwrap_or_default();
    Ok(format!(
        "TextStyle(\n        fontFamily = GatunoFontFamilies.{},\n        fontWeight = FontWeight({weight}),\n        \
         fontSize = {size}.sp,\n        lineHeight = {},\n        letterSpacing = ({spacing} / 100f).em,\n    )",
        pascal(family),
        line_height(key, token)?
    ))
}

fn slots(design: &Design) -> Result<Vec<(String, String)>, TokenError> {
    design
        .typography
        .iter()
        .map(|(key, token)| {
            let target = token
                .compose
                .as_ref()
                .and_then(|compose| compose.target.as_deref())
                .and_then(|text| text.strip_prefix(TARGET_PREFIX))
                .ok_or_else(|| missing(key, "compose.target"))?;
            Ok((target.to_owned(), style(key, token)?))
        })
        .collect()
}

/// `GeneratedTypography.kt`: the Material typography and the extra styles.
///
/// # Errors
///
/// Returns [`TokenError`] when a style lacks a field.
pub fn typography(design: &Design) -> Result<String, TokenError> {
    let (material, extra): (Vec<_>, Vec<_>) = slots(design)?
        .into_iter()
        .partition(|(slot, _)| MATERIAL_SLOTS.contains(&slot.as_str()));
    let material_lines: Vec<String> = material
        .iter()
        .map(|(slot, text)| format!("    {slot} = {text},"))
        .collect();
    let extra_lines: Vec<String> = extra
        .iter()
        .map(|(slot, text)| format!("    val {slot} = {text}\n"))
        .collect();
    Ok(format!(
        "{}\nimport androidx.compose.material3.Typography\n\
         import androidx.compose.ui.text.TextStyle\n\
         import androidx.compose.ui.text.font.FontWeight\n\
         import androidx.compose.ui.unit.em\nimport androidx.compose.ui.unit.sp\n\n\
         internal val GatunoTypography = Typography(\n{}\n)\n\n\
         /** The styles Material has no text role for. */\nobject GatunoTextStyles {{\n{}}}\n",
        crate::colors::HEADER,
        material_lines.join("\n"),
        extra_lines.join("\n")
    ))
}

fn font_line(file: &FontFile) -> String {
    format!(
        "        Font(R.font.{}, FontWeight({})),",
        file.resource, file.weight
    )
}

fn family(name: &str, set: &FontSet) -> String {
    let property = pascal(name);
    match set {
        FontSet::System(system) => {
            let generic = pascal(system);
            format!("    val {property}: FontFamily = FontFamily.{generic}\n")
        }
        FontSet::Files(files) => {
            let fonts: Vec<String> = files.iter().map(font_line).collect();
            format!(
                "    val {property}: FontFamily = FontFamily(\n{}\n    )\n",
                fonts.join("\n")
            )
        }
    }
}

/// `GeneratedFonts.kt`: a family per font the typography uses.
#[must_use]
pub fn fonts(design: &Design) -> String {
    let families: Vec<String> = design
        .fonts
        .iter()
        .map(|(name, set)| family(name, set))
        .collect();
    format!(
        "{}\nimport androidx.compose.ui.text.font.Font\n\
         import androidx.compose.ui.text.font.FontFamily\n\
         import androidx.compose.ui.text.font.FontWeight\nimport com.gatuno.designsystem.R\n\n\
         /** The bundled font families, resources of this module. */\n\
         object GatunoFontFamilies {{\n{}}}\n",
        crate::colors::HEADER,
        families.join("\n")
    )
}

/// The font families the text styles name.
#[must_use]
pub fn used_families(design: &Design) -> BTreeSet<&str> {
    design
        .typography
        .values()
        .filter_map(|token| token.family.as_deref())
        .collect()
}

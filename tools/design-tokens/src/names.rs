//! Kotlin names and colour literals.

use crate::error::TokenError;

/// Folds the Latin letters the token names use to ASCII.
const fn fold(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'ê' | 'è' => 'e',
        'í' | 'ì' => 'i',
        'ó' | 'ô' | 'õ' | 'ò' => 'o',
        'ú' | 'ù' => 'u',
        'ç' => 'c',
        other => other,
    }
}

fn capitalise(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// `True-dark` becomes `TrueDark`; separators go and accents fold.
#[must_use]
pub fn pascal(text: &str) -> String {
    let folded: String = text.chars().map(fold).collect();
    folded
        .split(|letter: char| !letter.is_alphanumeric())
        .map(capitalise)
        .collect()
}

/// `Alto contraste` becomes `altoContraste`.
#[must_use]
pub fn camel(text: &str) -> String {
    let name = pascal(text);
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

/// `#rrggbb` or `#rrggbbaa` as a Compose `Color(0xAARRGGBB)` literal.
///
/// # Errors
///
/// Returns [`TokenError`] when `hex` is not a hex colour.
pub fn color_literal(hex: &str) -> Result<String, TokenError> {
    let digits = hex.strip_prefix('#').unwrap_or_default();
    let bad = || TokenError::generate(&format!("`{hex}` is not a hex colour"));
    if !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return Err(bad());
    }
    let alpha = match digits.len() {
        6 => "ff",
        8 => digits.get(6..8).ok_or_else(bad)?,
        _ => return Err(bad()),
    };
    let rgb = digits.get(..6).ok_or_else(bad)?;
    let argb = format!("{alpha}{rgb}").to_uppercase();
    Ok(format!("Color(0x{argb})"))
}

/// A Kotlin float literal: `0.55` becomes `0.55f` and `1` becomes `1f`.
#[must_use]
pub fn float_literal(value: f64) -> String {
    format!("{value}f")
}

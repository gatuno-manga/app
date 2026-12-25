//! The email rule of the api: `IsEmail` of class-validator (validator 13.15) and the pattern of
//! its `EmailVO`. An address the api takes is never refused here; for the rare one it refuses
//! and this rule does not (a quoted local part), the api answers 400.

use std::ops::RangeInclusive;

/// What is wrong with the email field (`AUTH-C2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailError {
    /// Nothing was typed.
    Missing,
    /// It is not an email address.
    Malformed,
}

const MAX_LENGTH: usize = 254;
const MAX_LOCAL_BYTES: usize = 64;
const MAX_DOMAIN_BYTES: usize = 254;
const MAX_LABEL: usize = 63;
const LOCAL_SYMBOLS: &str = "!#$%&'*+-/=?^_`{|}~";
/// The first character past ASCII that a domain or a local part may hold.
const FIRST_WIDE: char = '\u{a1}';
/// The wide characters a local part may hold.
const LOCAL_WIDE: [RangeInclusive<char>; 3] = [
    FIRST_WIDE..='\u{d7ff}',
    '\u{f900}'..='\u{fdcf}',
    '\u{fdf0}'..='\u{ffef}',
];
/// The full-width forms, which a domain may not hold.
const FULL_WIDTH: RangeInclusive<char> = '\u{ff01}'..='\u{ff5e}';

/// The length JavaScript gives a text.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Checks the email field.
pub(super) fn check(email: &str) -> Option<EmailError> {
    if email.is_empty() {
        Some(EmailError::Missing)
    } else if is_email(email) {
        None
    } else {
        Some(EmailError::Malformed)
    }
}

fn is_email(text: &str) -> bool {
    units(text) <= MAX_LENGTH
        && !text.contains(char::is_whitespace)
        && text
            .rsplit_once('@')
            .is_some_and(|(local, domain)| is_local(local) && is_domain(domain))
}

fn is_local(local: &str) -> bool {
    let quoted = local.len() > 1 && local.starts_with('"') && local.ends_with('"');
    local.len() <= MAX_LOCAL_BYTES
        && !local.contains('@')
        && (quoted || local.split('.').all(is_local_part))
}

fn is_local_part(part: &str) -> bool {
    !part.is_empty() && part.chars().all(is_local_char)
}

fn is_local_char(letter: char) -> bool {
    letter.is_ascii_alphanumeric()
        || LOCAL_SYMBOLS.contains(letter)
        || LOCAL_WIDE.iter().any(|range| range.contains(&letter))
}

fn is_domain(domain: &str) -> bool {
    domain.len() <= MAX_DOMAIN_BYTES
        && domain.split('.').all(is_label)
        && domain
            .rsplit_once('.')
            .is_some_and(|(_, last)| is_top(last))
}

fn is_label(label: &str) -> bool {
    !label.is_empty()
        && units(label) <= MAX_LABEL
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label.chars().all(is_label_char)
}

fn is_label_char(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || letter == '-' || is_wide(letter)
}

fn is_wide(letter: char) -> bool {
    letter >= FIRST_WIDE && !FULL_WIDTH.contains(&letter)
}

/// The last label: letters only, two at least, or the ASCII form of an international one.
fn is_top(label: &str) -> bool {
    let letters = label
        .chars()
        .all(|letter| letter.is_ascii_alphabetic() || is_wide(letter));
    let encoded = label
        .get(..2)
        .is_some_and(|start| start.eq_ignore_ascii_case("xn"));
    (letters && units(label) > 1) || (encoded && label.len() > 3)
}

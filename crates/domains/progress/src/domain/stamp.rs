//! The time the server gave a row, as the text it sent (`SYNC-G1`).

use std::cmp::Ordering;

/// The shape of the whole seconds of a stamp: `0` stands for any digit.
const SECONDS: &[u8] = b"0000-00-00T00:00:00";

/// A stamp of the server: a UTC time in the form the api writes, `2026-02-03T04:05:06.789Z`.
///
/// It is kept and sent back as the text received; only the order of two is read from it, and no
/// device clock takes part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp(String);

impl Stamp {
    /// The stamp of `text`; `None` for a text of another form, which could not be ordered.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        parts(text).map(|_| Self(text.to_owned()))
    }

    /// The text as received.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether this stamp is later than `stored`. A row with no stamp, or with one that cannot
    /// be read, is older than any row of the server.
    #[must_use]
    pub fn is_newer_than(&self, stored: Option<&str>) -> bool {
        let own = parts(&self.0);
        stored
            .and_then(parts)
            .is_none_or(|stored| own.cmp(&Some(stored)) == Ordering::Greater)
    }
}

/// The whole seconds and the digits of their fraction without trailing zeros, which order as
/// texts in the order of the times.
fn parts(text: &str) -> Option<(&str, &str)> {
    let time = text.strip_suffix('Z')?;
    let (seconds, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let shaped = seconds.len() == SECONDS.len() && seconds.bytes().zip(SECONDS).all(fits);
    let digits = !fraction.is_empty() && fraction.bytes().all(|each| each.is_ascii_digit());
    (shaped && digits).then(|| (seconds, fraction.trim_end_matches('0')))
}

/// Whether the byte found stands where the shape wants it.
const fn fits((found, &wanted): (u8, &u8)) -> bool {
    if wanted == b'0' {
        found.is_ascii_digit()
    } else {
        found == wanted
    }
}

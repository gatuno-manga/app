//! Identifier newtypes shared by more than one crate.
//!
//! Each id wraps a canonical lowercase hyphenated UUID. The type is what keeps a book id from
//! being passed where a chapter id belongs, so the constructor is the only way in.

use std::fmt;

/// Length of a hyphenated UUID, such as `123e4567-e89b-12d3-a456-426614174000`.
const UUID_LEN: usize = 36;

/// Positions of the hyphens in a hyphenated UUID.
const HYPHENS: [usize; 4] = [8, 13, 18, 23];

/// The text given to an id constructor is not a hyphenated UUID.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a hyphenated UUID: {value:?}")]
pub struct InvalidId {
    value: String,
}

impl InvalidId {
    /// The text that was rejected.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// Whether the byte at `position` is right for a hyphenated UUID.
fn fits(position: usize, byte: u8) -> bool {
    if HYPHENS.contains(&position) {
        return byte == b'-';
    }
    byte.is_ascii_hexdigit()
}

/// Returns the lowercase form of `text` when it is a hyphenated UUID.
fn canonical_uuid(text: &str) -> Result<String, InvalidId> {
    let well_formed = text.len() == UUID_LEN
        && text
            .bytes()
            .enumerate()
            .all(|(position, byte)| fits(position, byte));
    if !well_formed {
        return Err(InvalidId {
            value: text.to_owned(),
        });
    }
    Ok(text.to_ascii_lowercase())
}

macro_rules! uuid_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl $name {
            /// Builds the id from a hyphenated UUID in any letter case, stored lowercase.
            ///
            /// # Errors
            ///
            /// Returns [`InvalidId`] when `text` is not a hyphenated UUID.
            pub fn new(text: &str) -> Result<Self, InvalidId> {
                canonical_uuid(text).map(Self)
            }

            /// The canonical lowercase text of the id.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}

uuid_id!(
    /// The id of a user account.
    UserId
);
uuid_id!(
    /// The id of a book.
    BookId
);
uuid_id!(
    /// The id of a chapter.
    ChapterId
);
uuid_id!(
    /// The id of this device, sent to the server.
    DeviceId
);

#[cfg(test)]
mod tests {
    use crate::identifier::{BookId, ChapterId, DeviceId, UserId};

    const SAMPLE: &str = "123e4567-e89b-12d3-a456-426614174000";

    #[test]
    fn accepts_a_uuid_and_lowercases_it() {
        let upper = SAMPLE.to_ascii_uppercase();
        assert_eq!(UserId::new(&upper).unwrap().as_str(), SAMPLE);
        assert_eq!(BookId::new(SAMPLE).unwrap().to_string(), SAMPLE);
        assert_eq!(ChapterId::new(SAMPLE).unwrap().as_str(), SAMPLE);
        assert_eq!(DeviceId::new(SAMPLE).unwrap().as_str(), SAMPLE);
    }

    #[test]
    fn equal_text_gives_equal_ids() {
        let upper = SAMPLE.to_ascii_uppercase();
        assert_eq!(BookId::new(&upper), BookId::new(SAMPLE));
    }

    fn rejected(bad: &str) {
        assert_eq!(BookId::new(bad).unwrap_err().value(), bad);
    }

    #[test]
    fn rejects_anything_else() {
        [
            "",
            " ",
            "42",
            "123e4567e89b12d3a456426614174000",
            "123e4567-e89b-12d3-a456-42661417400",
            "123e4567-e89b-12d3-a456-4266141740000",
            "123e4567-e89b-12d3-a456-42661417400g",
            "123e4567_e89b-12d3-a456-426614174000",
            " 123e4567-e89b-12d3-a456-426614174000",
            "123e4567-e89b-12d3-a456-42661417400é",
        ]
        .into_iter()
        .for_each(rejected);
    }
}

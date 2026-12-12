//! The secret-store port: the trait the Android shell implements over the Keystore (#383).
//!
//! Two callers use it: this crate for the tokens and cookies (`Owner::Session`) and
//! `gatuno-preferences` for the protected settings (`Owner::Preferences`). Entries are grouped by
//! owner because a server change clears one owner and keeps the other.

use std::fmt;

use zeroize::{Zeroize, ZeroizeOnDrop};

/// Who owns an entry. One Keystore key per owner, so losing one owner's key keeps the other's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Owner {
    /// The tokens and the cookies, kept by `gatuno-session`.
    Session,
    /// The protected settings, kept by `gatuno-preferences`.
    Preferences,
}

impl Owner {
    /// The name used for the key alias and the directory of the owner.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Session => "session",
            Self::Preferences => "preferences",
        }
    }
}

/// The name of one entry. Lower-case ASCII letters, digits and `_`, so it is safe as a file name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecretName(String);

/// A name that is empty or has a character outside `[a-z0-9_]`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid secret name")]
pub struct InvalidSecretName;

impl SecretName {
    /// Checks and wraps the name.
    ///
    /// # Errors
    /// [`InvalidSecretName`] when the name is empty or has a character outside `[a-z0-9_]`.
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidSecretName> {
        let name = name.into();
        let valid = !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
        valid.then_some(Self(name)).ok_or(InvalidSecretName)
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The address of one entry: its owner and its name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecretId {
    /// Who owns the entry.
    pub owner: Owner,
    /// The name of the entry within the owner.
    pub name: SecretName,
}

impl SecretId {
    /// The address of `name` under `owner`.
    #[must_use]
    pub const fn new(owner: Owner, name: SecretName) -> Self {
        Self { owner, name }
    }
}

/// A secret value. It never prints its bytes and zeroes its memory on drop (best effort: copies
/// made across the FFI are out of reach).
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct Secret(Vec<u8>);

impl Secret {
    /// Wraps the bytes.
    #[must_use]
    pub const fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The bytes. The only way to read them.
    #[must_use]
    pub fn expose(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(<redacted>)")
    }
}

/// Why the store could not answer. The callers act differently on each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SecretStoreError {
    /// A failure that may pass: the caller keeps its state and retries.
    #[error("secret store transient failure")]
    Transient,
    /// The key is gone for good: the entries of that owner are lost. Clearing the owner and
    /// writing again starts over under a new key.
    #[error("secret store key invalidated")]
    Invalidated,
}

/// The store the shell implements. Calls are synchronous and local; an async caller wraps them
/// in `spawn_blocking`.
pub trait SecretStore: Send + Sync + fmt::Debug {
    /// The value, or `None` when there is no entry.
    ///
    /// # Errors
    /// [`SecretStoreError`] when the store could not answer; never an empty value instead.
    fn read(&self, address: &SecretId) -> Result<Option<Secret>, SecretStoreError>;

    /// Stores the value. All or nothing: after a failure, a read returns the previous value.
    ///
    /// # Errors
    /// [`SecretStoreError`] when the value was not stored.
    fn write(&self, address: &SecretId, value: &Secret) -> Result<(), SecretStoreError>;

    /// Deletes one entry. Deleting a missing entry succeeds.
    ///
    /// # Errors
    /// [`SecretStoreError`] when the entry may remain.
    fn delete(&self, address: &SecretId) -> Result<(), SecretStoreError>;

    /// Deletes every entry of the owner and its key, so a later write works under a new key even
    /// after an invalidation.
    ///
    /// # Errors
    /// [`SecretStoreError`] when entries may remain; the call can be repeated.
    fn clear_owner(&self, owner: Owner) -> Result<(), SecretStoreError>;
}

#[cfg(test)]
mod tests {
    use super::{Secret, SecretName};

    #[test]
    fn a_name_is_lower_case_letters_digits_and_underscores() {
        assert!(SecretName::new("access_token_2").is_ok());
        let accepted = ["", "Token", "a/b", "a.b", "tökén", "a b"]
            .into_iter()
            .filter(|bad| SecretName::new(*bad).is_ok())
            .count();
        assert_eq!(accepted, 0);
    }

    #[test]
    fn a_secret_does_not_print_its_bytes() {
        let secret = Secret::new(b"hunter2".to_vec());
        assert_eq!(format!("{secret:?}"), "Secret(<redacted>)");
    }
}

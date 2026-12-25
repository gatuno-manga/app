//! An account whose password is zeroed when it is dropped, also with an aborted submit.
//!
//! The domain layer imports no `zeroize`, so the wipe is here. It is best effort: the copies the
//! bindings and the TLS client make are out of reach.

use zeroize::Zeroize as _;

use crate::domain::Account;

#[derive(Debug)]
pub(super) struct Sealed(Account);

impl Sealed {
    pub(super) const fn new(account: Account) -> Self {
        Self(account)
    }

    pub(super) const fn account(&self) -> &Account {
        &self.0
    }
}

impl Drop for Sealed {
    fn drop(&mut self) {
        self.0.password_mut().zeroize();
    }
}

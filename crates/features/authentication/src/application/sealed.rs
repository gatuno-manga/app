//! A value whose secret texts are zeroed when it is dropped, also with an aborted task.
//!
//! The domain layer imports no `zeroize`, so the wipe is here. It is best effort: the copies the
//! bindings and the TLS client make are out of reach.

use zeroize::Zeroize as _;

use crate::domain::Secrets;

#[derive(Debug)]
pub(super) struct Sealed<T: Secrets>(T);

impl<T: Secrets> Sealed<T> {
    pub(super) const fn new(value: T) -> Self {
        Self(value)
    }

    pub(super) const fn get(&self) -> &T {
        &self.0
    }
}

impl<T: Secrets> Drop for Sealed<T> {
    fn drop(&mut self) {
        self.0.wipe(String::zeroize);
    }
}

//! Values that hold secret texts, and how whoever holds one wipes it.

/// A value with texts that must be zeroed when it is dropped. The domain layer imports no
/// `zeroize`, so the holder hands the wipe in.
pub trait Secrets {
    /// Calls `wipe` with each secret text.
    fn wipe(&mut self, wipe: fn(&mut String));
}

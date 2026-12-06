//! The store capability crate: SQLite, per-crate migration sets and the read-through helper.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

/// The store capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Store {}

impl Store {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Store;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Store::build()), "Store");
    }
}

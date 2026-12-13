//! The value types of a migration set and the trait a crate implements to register one.

use crate::StoreError;

/// The tier of the crate that owns a set. The derived order is the composition order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// A capability crate.
    Capability,
    /// A domain crate.
    Domain,
    /// A feature crate.
    Feature,
    /// The app crate.
    App,
}

/// One schema step: a version and the SQL that moves the set to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Migration {
    /// The version this step reaches. Versions of a set start at 1 and increase by one or more.
    pub version: u32,
    /// The SQL, run as one batch inside one transaction.
    pub sql: &'static str,
}

/// The migrations of one crate. A crate that owns tables offers one through [`Migrations`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationSet {
    name: &'static str,
    tier: Tier,
    after: &'static [&'static str],
    migrations: &'static [Migration],
}

impl MigrationSet {
    /// A set named after its crate, in the crate's tier, that comes after no other set.
    #[must_use]
    pub const fn new(name: &'static str, tier: Tier, migrations: &'static [Migration]) -> Self {
        Self {
            name,
            tier,
            after: &[],
            migrations,
        }
    }

    /// The same-tier crates, from the crate table, whose sets must run first.
    #[must_use]
    pub const fn after_sets(mut self, after: &'static [&'static str]) -> Self {
        self.after = after;
        self
    }

    /// The set name, the name of the owning crate.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The tier of the owning crate.
    #[must_use]
    pub const fn tier(&self) -> Tier {
        self.tier
    }

    /// The same-tier sets that run before this one.
    #[must_use]
    pub const fn after(&self) -> &'static [&'static str] {
        self.after
    }

    /// The steps, oldest first.
    #[must_use]
    pub const fn migrations(&self) -> &'static [Migration] {
        self.migrations
    }

    /// The newest version of the set, 0 when it has no step.
    #[must_use]
    pub fn latest(&self) -> u32 {
        self.migrations.last().map_or(0, |last| last.version)
    }

    /// Checks the versions start above 0 and strictly increase.
    ///
    /// # Errors
    ///
    /// [`StoreError::InvalidVersions`] when they do not.
    pub fn check_versions(&self) -> Result<(), StoreError> {
        valid_versions(self.migrations)
            .then_some(())
            .ok_or(StoreError::InvalidVersions { set: self.name })
    }
}

fn valid_versions(steps: &[Migration]) -> bool {
    steps.first().is_none_or(|first| first.version > 0)
        && steps
            .windows(2)
            .all(|pair| matches!(pair, [older, newer] if older.version < newer.version))
}

/// Implemented by a domain or feature crate that owns tables.
pub trait Migrations {
    /// The crate's migration set.
    fn set() -> MigrationSet;
}

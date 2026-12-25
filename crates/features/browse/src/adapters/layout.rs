//! The layout choice in the crate's own table (`BOOK-C8`). Nobody else reads it. It belongs to
//! the device: a sign-out leaves it, and a server change removes it with the store directory.

use std::sync::Arc;

use gatuno_store::rusqlite::{self, Connection, OptionalExtension};
use gatuno_store::{Database, Migration};

use crate::domain::{Columns, Layout, LayoutError, LayoutMode, LayoutStore};

/// The migrations of the crate's set. `browse_layout` holds one row at most.
pub const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: "CREATE TABLE browse_layout (\
          id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1), \
          mode TEXT NOT NULL, \
          columns INTEGER NOT NULL);",
}];

/// The stored layout.
#[derive(Debug, Clone)]
pub struct StoredLayout {
    database: Arc<Database>,
}

impl StoredLayout {
    /// The port over the store, migrated with [`MIGRATIONS`].
    #[must_use]
    pub const fn new(database: Arc<Database>) -> Self {
        Self { database }
    }
}

impl LayoutStore for StoredLayout {
    fn read(&self) -> Result<Option<Layout>, LayoutError> {
        let connection = self.database.connection();
        let found = select(&connection);
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }

    fn write(&self, layout: Layout) -> Result<(), LayoutError> {
        let connection = self.database.connection();
        let written = connection.execute(
            "INSERT OR REPLACE INTO browse_layout (id, mode, columns) VALUES (1, ?1, ?2)",
            (word(layout.mode), layout.columns.count()),
        );
        drop(connection);
        written.map(drop).map_err(|cause| failed(&cause))
    }
}

fn select(connection: &Connection) -> rusqlite::Result<Option<Layout>> {
    let row = connection.query_row(
        "SELECT mode, columns FROM browse_layout WHERE id = 1",
        [],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?)),
    );
    let found = row.optional()?;
    Ok(found.map(|(mode, columns)| Layout {
        mode: mode_of(&mode),
        columns: Columns::new(columns),
    }))
}

const fn word(mode: LayoutMode) -> &'static str {
    match mode {
        LayoutMode::Grid => "grid",
        LayoutMode::List => "list",
        LayoutMode::CoverOnly => "cover",
    }
}

/// The layout of a stored word; one this build does not know is the default.
fn mode_of(stored: &str) -> LayoutMode {
    [LayoutMode::Grid, LayoutMode::List, LayoutMode::CoverOnly]
        .into_iter()
        .find(|mode| word(*mode) == stored)
        .unwrap_or_default()
}

fn failed(cause: &rusqlite::Error) -> LayoutError {
    tracing::warn!(%cause, "the stored layout of the books list failed");
    LayoutError
}

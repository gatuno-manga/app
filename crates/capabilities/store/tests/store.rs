//! The store: composition order, migrations, the directory and the rules on foreign keys.

use std::path::Path;

use gatuno_store::fixture::{self, MARKS, NOTES};
use gatuno_store::rusqlite::Connection;
use gatuno_store::rusqlite::types::FromSql;
use gatuno_store::{
    DATABASE_FILE, Database, Migration, MigrationSet, Store, StoreError, Tier, composition_order,
};
use gatuno_testkit::{TempSqlite, in_memory_store};

const BASE: &[Migration] = &[Migration {
    version: 1,
    sql: "CREATE TABLE base (id INTEGER PRIMARY KEY);",
}];
const POINTS_ACROSS: &[Migration] = &[Migration {
    version: 1,
    sql: "CREATE TABLE leaf (id INTEGER PRIMARY KEY, base_id INTEGER REFERENCES base(id));",
}];
const BROKEN_SECOND: &[Migration] = &[
    Migration {
        version: 1,
        sql: "CREATE TABLE ok (id INTEGER PRIMARY KEY);",
    },
    Migration {
        version: 2,
        sql: "CREATE TABLE half (id INTEGER PRIMARY KEY); THIS IS NOT SQL;",
    },
];

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

fn names(sets: &[MigrationSet]) -> Outcome<Vec<&'static str>> {
    Ok(composition_order(sets)?
        .iter()
        .map(MigrationSet::name)
        .collect())
}

const fn set(name: &'static str, tier: Tier, steps: &'static [Migration]) -> MigrationSet {
    MigrationSet::new(name, tier, steps)
}

fn scalar<T: FromSql>(connection: &Connection, sql: &str) -> Outcome<T> {
    Ok(connection.query_row(sql, [], |row| row.get(0))?)
}

fn pragma<T: FromSql>(store: &Database, name: &str) -> Outcome<T> {
    scalar(&store.connection(), &format!("PRAGMA {name}"))
}

fn exec(store: &Database, sql: &str) -> Outcome<()> {
    store.connection().execute(sql, [])?;
    Ok(())
}

fn files(dir: &Path) -> Outcome<Vec<String>> {
    let mut found = std::fs::read_dir(dir)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect::<Outcome<Vec<String>>>()?;
    found.sort();
    Ok(found)
}

#[test]
fn order_is_by_tier_then_edges_then_name_whatever_the_input_order() {
    let later = set("b-later", Tier::Capability, BASE).after_sets(&["z-first"]);
    let first = set("z-first", Tier::Capability, BASE);
    let domain = set("a-domain", Tier::Domain, BASE);
    let feature = set("a-feature", Tier::Feature, BASE);
    let expected = vec!["z-first", "b-later", "a-domain", "a-feature"];
    assert_eq!(names(&[feature, domain, later, first]).unwrap(), expected);
    assert_eq!(names(&[first, later, domain, feature]).unwrap(), expected);
}

#[test]
fn a_duplicate_set_is_refused() {
    let one = set("one", Tier::Domain, BASE);
    let error = composition_order(&[one, one]);
    assert!(matches!(
        error,
        Err(StoreError::DuplicateSet { set: "one" })
    ));
}

#[test]
fn an_edge_to_a_missing_set_or_another_tier_is_refused() {
    let lonely = set("two", Tier::Domain, BASE).after_sets(&["missing"]);
    let unknown = composition_order(&[lonely]);
    assert!(matches!(
        unknown,
        Err(StoreError::UnknownDependency {
            after: "missing",
            ..
        })
    ));
    let one = set("one", Tier::Domain, BASE);
    let other_tier = set("three", Tier::Feature, BASE).after_sets(&["one"]);
    let across = composition_order(&[one, other_tier]);
    assert!(matches!(across, Err(StoreError::UnknownDependency { .. })));
}

#[test]
fn a_cycle_of_edges_is_refused() {
    let ring_a = set("a", Tier::Domain, BASE).after_sets(&["b"]);
    let ring_b = set("b", Tier::Domain, BASE).after_sets(&["a"]);
    let error = composition_order(&[ring_a, ring_b]);
    assert!(matches!(error, Err(StoreError::CyclicDependency)));
}

#[test]
fn versions_must_increase_from_one() {
    const ZERO: &[Migration] = &[Migration {
        version: 0,
        sql: "SELECT 1;",
    }];
    let error = in_memory_store(&[set("zero", Tier::Domain, ZERO)]).unwrap_err();
    assert!(matches!(error, StoreError::InvalidVersions { set: "zero" }));
}

#[test]
fn two_crates_sets_compose_on_the_in_memory_store() {
    let store = in_memory_store(&fixture::current()).unwrap();
    assert_eq!(store.version(NOTES).unwrap(), Some(2));
    assert_eq!(store.version(MARKS).unwrap(), Some(2));
    exec(&store, "INSERT INTO notes (id, body) VALUES (1, 'a')").unwrap();
    exec(&store, "INSERT INTO marks (id, note_id) VALUES (1, 1)").unwrap();
}

#[test]
fn a_foreign_key_to_another_sets_table_is_rejected() {
    let base = set("base", Tier::Domain, BASE);
    let leaf = set("leaf", Tier::Feature, POINTS_ACROSS);
    let error = in_memory_store(&[base, leaf]).unwrap_err();
    assert!(matches!(
        error,
        StoreError::ForeignKeyAcrossSets { set: "leaf", ref table, ref parent }
            if table == "leaf" && parent == "base"
    ));
}

#[test]
fn a_foreign_key_inside_one_set_is_accepted() {
    const OWN: &[Migration] = &[Migration {
        version: 1,
        sql: "CREATE TABLE p (id INTEGER PRIMARY KEY); \
              CREATE TABLE c (id INTEGER PRIMARY KEY, p_id INTEGER REFERENCES p(id));",
    }];
    assert!(in_memory_store(&[set("own", Tier::Domain, OWN)]).is_ok());
}

#[test]
fn a_failed_migration_leaves_the_previous_version_and_returns_a_typed_error() {
    let temp = TempSqlite::new().unwrap();
    let dir = temp.dir().join("store");
    drop(Database::open(&dir, &[set("broken", Tier::Domain, &BROKEN_SECOND[..1])]).unwrap());
    let error = Database::open(&dir, &[set("broken", Tier::Domain, BROKEN_SECOND)]).unwrap_err();
    assert!(matches!(
        error,
        StoreError::MigrationFailed {
            set: "broken",
            version: 2,
            ..
        }
    ));
    let connection = Connection::open(dir.join(DATABASE_FILE)).unwrap();
    let version: u32 = scalar(
        &connection,
        "SELECT version FROM _gatuno_migrations WHERE name = 'broken'",
    )
    .unwrap();
    let half: u32 = scalar(
        &connection,
        "SELECT count(*) FROM sqlite_master WHERE name = 'half'",
    )
    .unwrap();
    assert_eq!((version, half), (1, 0));
}

#[test]
fn the_directory_is_created_by_the_first_open() {
    let temp = TempSqlite::new().unwrap();
    let dir = temp.dir().join("deep").join("store");
    assert!(!dir.exists());
    drop(Database::open(&dir, &fixture::current()).unwrap());
    assert!(dir.join(DATABASE_FILE).is_file());
}

#[test]
fn every_file_of_a_written_store_is_inside_the_store_directory() {
    let temp = TempSqlite::new().unwrap();
    let dir = temp.dir().join("store");
    let store = Database::open(&dir, &fixture::current()).unwrap();
    exec(&store, "INSERT INTO notes (id, body) VALUES (1, 'a')").unwrap();
    assert!(
        files(&dir)
            .unwrap()
            .iter()
            .all(|name| name.starts_with(DATABASE_FILE))
    );
    assert!(
        files(&dir)
            .unwrap()
            .iter()
            .any(|name| name.ends_with("-wal"))
    );
    assert_eq!(files(temp.dir()).unwrap(), ["gatuno-test.db", "store"]);
}

#[test]
fn a_wiped_directory_needs_no_special_case() {
    let temp = TempSqlite::new().unwrap();
    let dir = temp.dir().join("store");
    drop(Database::open(&dir, &fixture::current()).unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
    let again = Database::open(&dir, &fixture::current()).unwrap();
    assert_eq!(again.version(NOTES).unwrap(), Some(2));
}

#[test]
fn connections_use_wal_and_a_busy_timeout() {
    let temp = TempSqlite::new().unwrap();
    let store = Database::open(&temp.dir().join("store"), &fixture::current()).unwrap();
    assert_eq!(pragma::<String>(&store, "journal_mode").unwrap(), "wal");
    assert!(pragma::<u32>(&store, "busy_timeout").unwrap() > 0);
}

#[test]
fn reopening_keeps_rows() {
    let temp = TempSqlite::new().unwrap();
    let dir = temp.dir().join("store");
    let first = Database::open(&dir, &fixture::current()).unwrap();
    exec(&first, "INSERT INTO notes (id, body) VALUES (7, 'kept')").unwrap();
    drop(first);
    let second = Database::open(&dir, &fixture::current()).unwrap();
    let body: String = scalar(&second.connection(), "SELECT body FROM notes WHERE id = 7").unwrap();
    assert_eq!(body, "kept");
}

#[test]
fn a_database_newer_than_the_build_is_refused() {
    let temp = TempSqlite::new().unwrap();
    let dir = temp.dir().join("store");
    drop(Database::open(&dir, &fixture::current()).unwrap());
    let error = Database::open(&dir, &fixture::released()).unwrap_err();
    assert!(matches!(
        error,
        StoreError::DatabaseNewer {
            found: 2,
            known: 1,
            ..
        }
    ));
}

#[test]
fn build_returns_the_stub() {
    assert_eq!(format!("{:?}", Store::build()), "Store");
}

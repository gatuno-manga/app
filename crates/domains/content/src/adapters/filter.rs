//! The `WHERE` and `ORDER BY` of a list query over the cached books. They mirror the filters
//! of the server (`books/application/strategies` of the api).
//!
//! The title is searched and ordered through `title_folded`, the title lowercased by Rust when
//! the book is written: SQLite's `lower()` folds ASCII only, so "Épée" would not match "épée".
//!
//! A book whose relations are not known never passes a filter on tags, authors or sensitive
//! content: hiding it is safer than guessing.
//!
//! Every clause starts with the owner of the rows, so no query reads the books of another user.

use gatuno_store::rusqlite::types::Value;

use crate::domain::{IdFilter, ListQuery, Logic, OrderBy, PublicationOperator};

/// The names of the sensitive-content filter that mean "no classification".
const SAFE: [&str; 2] = ["safe", "0"];

/// The conditions of a query and the values their `?` stand for, in order.
#[derive(Debug, Default)]
pub(super) struct Clause {
    conditions: Vec<String>,
    values: Vec<Value>,
}

impl Clause {
    fn push(&mut self, condition: String, values: impl IntoIterator<Item = Value>) {
        self.conditions.push(condition);
        self.values.extend(values);
    }

    /// The conditions joined by `AND`. The owner is always one of them.
    pub(super) fn sql(&self) -> String {
        self.conditions.join(" AND ")
    }

    /// The values to bind.
    pub(super) fn values(&self) -> Vec<Value> {
        self.values.clone()
    }
}

/// The clause of `query` over the books of `owner`.
pub(super) fn clause(owner: &str, query: &ListQuery) -> Clause {
    let mut clause = Clause::default();
    clause.push("content_books.owner = ?".to_owned(), [text(owner)]);
    search(query, &mut clause);
    types(query, &mut clause);
    publication(query, &mut clause);
    relation((&query.tags, Link::Tags, Match::Has), &mut clause);
    relation((&query.exclude_tags, Link::Tags, Match::Lacks), &mut clause);
    relation((&query.authors, Link::Authors, Match::Has), &mut clause);
    sensitive(query, &mut clause);
    clause
}

/// The `ORDER BY` of `query`, ending in the id so that pages do not overlap.
pub(super) fn ordering(query: &ListQuery) -> String {
    let column = match query.order_by {
        OrderBy::CreatedAt => "created_at",
        OrderBy::UpdatedAt => "updated_at",
        OrderBy::Title => "title_folded",
        OrderBy::Publication => "publication",
    };
    format!("{column} {}, id ASC", query.order.name())
}

fn search(query: &ListQuery, clause: &mut Clause) {
    let Some(text) = query.search.as_deref().map(str::trim) else {
        return;
    };
    if text.is_empty() {
        return;
    }
    let escaped = text
        .to_lowercase()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let pattern = Value::Text(format!("%{escaped}%"));
    clause.push("title_folded LIKE ? ESCAPE '\\'".to_owned(), [pattern]);
}

fn types(query: &ListQuery, clause: &mut Clause) {
    if query.types.is_empty() {
        return;
    }
    let names = query.types.iter().map(|each| text(each.name()));
    clause.push(format!("type IN ({})", marks(query.types.len())), names);
}

fn publication(query: &ListQuery, clause: &mut Clause) {
    // The server ignores a year of 0, so the cache does too.
    let Some(found) = query.publication.filter(|found| found.year != 0) else {
        return;
    };
    let operator = match found.operator {
        PublicationOperator::Equal => "=",
        PublicationOperator::After => ">",
        PublicationOperator::Before => "<",
        PublicationOperator::AtLeast => ">=",
        PublicationOperator::AtMost => "<=",
    };
    let year = Value::Integer(i64::from(found.year));
    clause.push(format!("publication {operator} ?"), [year]);
}

/// Which table links a book to the ids of a filter.
#[derive(Clone, Copy)]
enum Link {
    Tags,
    Authors,
}

/// Whether the book must have the ids or lack them.
#[derive(Clone, Copy)]
enum Match {
    Has,
    Lacks,
}

fn relation(each: (&IdFilter, Link, Match), clause: &mut Clause) {
    let (filter, link, wanted) = each;
    if filter.ids.is_empty() {
        return;
    }
    let (table, column) = match link {
        Link::Tags => ("content_book_tags", "tag_id"),
        Link::Authors => ("content_book_authors", "author_id"),
    };
    let one = format!(
        "EXISTS (SELECT 1 FROM {table} WHERE {table}.owner = content_books.owner \
         AND {table}.book_id = content_books.id AND {table}.{column} = ?)"
    );
    let glue = match filter.logic {
        Logic::All => " AND ",
        Logic::Any => " OR ",
    };
    let joined = vec![one; filter.ids.len()].join(glue);
    let negation = match wanted {
        Match::Has => "",
        Match::Lacks => "NOT ",
    };
    let sql = format!("(relations_known = 1 AND {negation}({joined}))");
    clause.push(sql, filter.ids.iter().map(|each| text(each)));
}

/// A book passes when it has any of the classes named, or, when `Safe` is among them, none.
fn sensitive(query: &ListQuery, clause: &mut Clause) {
    let wanted = &query.sensitive_content;
    if wanted.is_empty() {
        return;
    }
    let names: Vec<String> = wanted
        .iter()
        .map(|each| each.to_lowercase())
        .filter(|each| !SAFE.contains(&each.as_str()))
        .collect();
    let options = sensitive_options(names.len(), wanted.len());
    let sql = format!("(relations_known = 1 AND ({options}))");
    clause.push(sql, names.iter().map(|each| text(each)));
}

/// The alternatives of the sensitive-content condition: one for the `names` kept of the `asked`
/// ones, one for `Safe` when some asked one was dropped as it.
fn sensitive_options(names: usize, asked: usize) -> String {
    let mut options = Vec::new();
    if names > 0 {
        options.push(format!(
            "EXISTS (SELECT 1 FROM content_book_sensitive_content AS class \
             WHERE class.owner = content_books.owner AND class.book_id = content_books.id \
             AND lower(class.name) IN ({}))",
            marks(names)
        ));
    }
    if names < asked {
        options.push(
            "NOT EXISTS (SELECT 1 FROM content_book_sensitive_content AS class \
             WHERE class.owner = content_books.owner AND class.book_id = content_books.id)"
                .to_owned(),
        );
    }
    options.join(" OR ")
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

fn marks(count: usize) -> String {
    vec!["?"; count].join(", ")
}

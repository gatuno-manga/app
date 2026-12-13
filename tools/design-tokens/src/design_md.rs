//! `DESIGN.md` against `design.json`: mentions, gap ids and table values.

use crate::model::{ColorToken, Design};

/// A markdown table: its header cells and its rows.
struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

/// A theme column of a colour table.
struct Column<'name> {
    theme: &'name str,
    index: usize,
}

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().trim_matches('`').to_owned())
        .collect()
}

fn is_separator(row: &[String]) -> bool {
    row.iter()
        .all(|cell| cell.chars().all(|letter| matches!(letter, '-' | ':' | ' ')))
}

fn is_row(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

fn table_of(run: &[&str]) -> Option<Table> {
    let (head, body) = run.split_first()?;
    Some(Table {
        header: cells(head),
        rows: body
            .iter()
            .map(|line| cells(line))
            .filter(|row| !is_separator(row))
            .collect(),
    })
}

fn tables(text: &str) -> Vec<Table> {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .chunk_by(|first, second| is_row(first) == is_row(second))
        .filter(|run| run.first().is_some_and(|line| is_row(line)))
        .filter_map(table_of)
        .collect()
}

fn column(table: &Table, name: &str) -> Option<usize> {
    table.header.iter().position(|cell| cell == name)
}

impl Column<'_> {
    fn diff(&self, row: &[String], token: &ColorToken) -> Option<String> {
        let cell = row.get(self.index)?;
        let want = token.values.get(self.theme)?;
        let theme = self.theme;
        let key = row.first()?;
        (cell != want)
            .then(|| format!("DESIGN.md: {key} in {theme} is {cell}, design.json has {want}"))
    }
}

fn color_row(row: &[String], design: &Design, columns: &[Column<'_>]) -> Vec<String> {
    let Some(token) = row.first().and_then(|key| design.colors.get(key)) else {
        return Vec::new();
    };
    columns
        .iter()
        .filter_map(|column| column.diff(row, token))
        .collect()
}

fn colors_in(table: &Table, design: &Design) -> Vec<String> {
    let columns: Vec<Column<'_>> = design
        .themes
        .iter()
        .filter_map(|theme| {
            let index = column(table, theme)?;
            Some(Column { theme, index })
        })
        .collect();
    if columns.len() != design.themes.len() {
        return Vec::new();
    }
    table
        .rows
        .iter()
        .flat_map(|row| color_row(row, design, &columns))
        .collect()
}

fn number_diff(row: &[String], field: (&str, usize), want: Option<u32>) -> Option<String> {
    let (label, index) = field;
    let cell = row.get(index)?;
    let key = row.first()?;
    let expected = want?.to_string();
    (*cell != expected)
        .then(|| format!("DESIGN.md: {key} {label} is {cell}, design.json has {expected}"))
}

fn typography_row(row: &[String], design: &Design, columns: (usize, usize)) -> Vec<String> {
    let Some(token) = row.first().and_then(|key| design.typography.get(key)) else {
        return Vec::new();
    };
    [
        number_diff(row, ("weight", columns.0), token.weight),
        number_diff(row, ("size", columns.1), token.size),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn typography_in(table: &Table, design: &Design) -> Vec<String> {
    let (Some(weight), Some(size)) = (column(table, "Weight"), column(table, "Size dp")) else {
        return Vec::new();
    };
    table
        .rows
        .iter()
        .flat_map(|row| typography_row(row, design, (weight, size)))
        .collect()
}

fn mentions(design: &Design, text: &str) -> Vec<String> {
    let keys = design
        .colors
        .keys()
        .chain(design.reader_themes.tokens.keys())
        .chain(design.typography.keys())
        .chain(design.radius.keys())
        .chain(design.spacing.keys())
        .chain(design.sizes.keys())
        .chain(design.effects.keys());
    let missing_tokens = keys
        .filter(|key| !text.contains(&format!("`{key}`")))
        .map(|key| format!("DESIGN.md does not mention token `{key}`"));
    let missing_gaps = design
        .gaps
        .iter()
        .filter(|gap| !text.contains(&format!("**{}**", gap.name)))
        .map(|gap| format!("DESIGN.md gaps section lacks gap id {}", gap.name));
    missing_tokens.chain(missing_gaps).collect()
}

/// Every disagreement between `DESIGN.md` and the design.
#[must_use]
pub fn check(design: &Design, text: &str) -> Vec<String> {
    let mut found = mentions(design, text);
    for table in tables(text) {
        found.extend(colors_in(&table, design));
        found.extend(typography_in(&table, design));
    }
    found
}

//! Violations and the report that collects them.

use std::fmt;
use std::path::{Path, PathBuf};

/// One broken rule at one location.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    path: PathBuf,
    line: usize,
    rule: String,
    message: String,
}

impl Violation {
    /// A violation of the rule named `rule` at `line` of the file at `path`.
    #[must_use]
    pub fn new(rule: &str, path: &Path, line: usize) -> Self {
        Self {
            message: String::new(),
            path: path.to_path_buf(),
            line,
            rule: rule.to_owned(),
        }
    }
}

impl Violation {
    /// The same violation, explained by `message`.
    #[must_use]
    pub fn explained(mut self, message: &str) -> Self {
        message.clone_into(&mut self.message);
        self
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let place = self.path.display();
        write!(
            formatter,
            "{place}:{}: [{}] {}",
            self.line, self.rule, self.message
        )
    }
}

/// All violations found in one run, sorted by path and line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report(Vec<Violation>);

impl Report {
    /// Collects and sorts `violations`.
    #[must_use]
    pub fn new(mut violations: Vec<Violation>) -> Self {
        violations.sort();
        Self(violations)
    }

    /// Whether no rule was broken.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether at least one violation breaks the rule named `rule`.
    #[must_use]
    pub fn contains(&self, rule: &str) -> bool {
        self.0.iter().any(|violation| violation.rule == rule)
    }
}

impl fmt::Display for Report {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|violation| writeln!(formatter, "{violation}"))?;
        writeln!(formatter, "{} architecture violation(s)", self.0.len())
    }
}

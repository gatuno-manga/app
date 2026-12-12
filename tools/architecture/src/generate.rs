//! Generates `arch-lint.toml` from the crate table.

use std::fmt::Write as _;

use crate::table::{Crate, FFI, TESTKIT, Table, Tier};

const HEADER: &str = "\
# Architecture boundaries checked by arch-lint, run through tools/architecture
# (`just rust-arch`). GENERATED from architecture.toml: do not edit; run
# `just rust-arch-gen` after changing the table. Rules follow cosmo d268c85f.
# Scope globs use the **/src/<layer>/** form: arch-lint resolves crate:: paths
# against src/<module>/mod.rs files. Fixtures under tools/architecture/tests/fixtures
# hold only *.txt files, so no glob here reaches them.
preset = \"minimal\"

[rules.no-unwrap-expect]
allow_in_tests = true

[[scopes]]
name = \"domain\"
paths = [\"**/src/domain/**\"]

[[scopes]]
name = \"application\"
paths = [\"**/src/application/**\"]

[[scopes]]
name = \"adapters\"
paths = [\"**/src/adapters/**\"]

[[deny-scope-dep]]
name = \"domain-is-innermost\"
from = \"domain\"
to = [\"application\", \"adapters\"]
message = \"domain must not depend on application or adapters\"
severity = \"error\"

[[deny-scope-dep]]
name = \"application-before-adapters\"
from = \"application\"
to = [\"adapters\"]
message = \"application must not depend on adapters\"
severity = \"error\"
";

const STD_IMPORTS: [&str; 3] = ["std::**", "core::**", "alloc::**"];

const TESTKIT_COMMENT: &str = "\
# The fakes depend on the crate that owns a trait, so a fake used from an in-file test
# module meets a second copy of that trait. Tests that use the testkit live in tests/
# (crates/testkit/README.md).
";

const CORE_TESTS_COMMENT: &str = "\
# Sample tests drive the shared fixtures (crates/testkit) with real clients. This
# rule replaces the std-only rule for tests/ only: src/ keeps the strict one, and
# the core crate's [dependencies] stay std and thiserror. benches/, examples/ and
# build.rs do not exist; add them to core-imports-std-only if one appears.
";

/// One `[[restrict-use]]` rule.
struct Rule {
    name: String,
    files: Vec<String>,
    deny: Vec<String>,
    except: Vec<String>,
    message: String,
}

fn emit(rule: &Rule, out: &mut String) {
    let except = if rule.except.is_empty() {
        String::new()
    } else {
        format!("except = {}\n", list(&rule.except))
    };
    let note = note_for(rule)
        .map(|text| format!("\n{text}"))
        .unwrap_or_default();
    let _ = write!(
        out,
        "{note}\n[[restrict-use]]\nname = \"{}\"\nfiles = {}\ndeny = {}\n{except}message = \"{}\"\nseverity = \"error\"\ncheck-inline = false\n",
        rule.name,
        list(&quoted_all(&rule.files)),
        list(&rule.deny),
        rule.message
    );
}

/// The text of `arch-lint.toml` for `table`.
#[must_use]
pub fn generate(table: &Table) -> String {
    let mut out = String::from(HEADER);
    let rules = core_rules(table)
        .into_iter()
        .chain(std::iter::once(testkit_rule(table)))
        .chain(layer_rules(table))
        .chain(isolation_rules(table));
    for rule in rules {
        emit(&rule, &mut out);
    }
    out
}

fn note_for(rule: &Rule) -> Option<&'static str> {
    match rule.name.as_str() {
        "core-tests-imports" => Some(CORE_TESTS_COMMENT),
        "testkit-only-in-tests" => Some(TESTKIT_COMMENT),
        _ => None,
    }
}

fn core_rules(table: &Table) -> Vec<Rule> {
    table
        .in_tier(Tier::Core)
        .into_iter()
        .flat_map(core_pair)
        .collect()
}

fn core_pair(row: &Crate) -> [Rule; 2] {
    let dir = row.dir_text();
    let strict = std_and_crate();
    let mut tests = strict.clone();
    tests.extend(core_test_imports(row));
    [
        Rule {
            name: "core-imports-std-only".to_owned(),
            files: vec![format!("{dir}/src/**")],
            deny: everything(),
            except: strict,
            message: format!("{} may import only std and thiserror", row.package),
        },
        Rule {
            name: "core-tests-imports".to_owned(),
            files: vec![format!("{dir}/tests/**")],
            deny: everything(),
            except: tests,
            message: format!(
                "{} tests may import only std, the test fixtures and their clients",
                row.package
            ),
        },
    ]
}

fn std_and_crate() -> Vec<String> {
    let mut paths = quoted(&STD_IMPORTS);
    paths.extend(quoted(&["thiserror::**", "crate::**"]));
    paths
}

fn core_test_imports(row: &Crate) -> Vec<String> {
    let own = format!("{}::**", row.module());
    let others = [
        "gatuno_testkit::**",
        "reqwest::**",
        "rumqttc::**",
        "rusqlite::**",
        "tokio::**",
    ];
    let mut paths = quoted(&[own.as_str()]);
    paths.extend(quoted(&others));
    paths
}

fn everything() -> Vec<String> {
    quoted(&["**"])
}

fn testkit_rule(table: &Table) -> Rule {
    let files: Vec<String> = table
        .crates()
        .iter()
        .filter(|row| row.package != TESTKIT)
        .map(src_glob)
        .collect();
    Rule {
        name: "testkit-only-in-tests".to_owned(),
        files,
        deny: quoted(&["gatuno_testkit::**"]),
        except: Vec::new(),
        message: "gatuno_testkit may be used from tests/ only, never from src/ (crates/testkit/README.md)"
            .to_owned(),
    }
}

fn src_glob(row: &Crate) -> String {
    format!("{}/src/**", row.dir_text())
}

fn layer_rules(table: &Table) -> Vec<Rule> {
    let tiers = [Tier::Domain, Tier::Feature, Tier::App];
    let rows = tiers.into_iter().flat_map(|tier| table.in_tier(tier));
    rows.flat_map(|row| {
        [
            Some(domain_layer_rule(table, row)),
            capability_rule(table, row),
        ]
    })
    .flatten()
    .collect()
}

/// `src/domain/` may import `gatuno_core`, std, `thiserror` and the domain-tier
/// crates the crate may depend on: its same-tier edges for a domain crate, every
/// domain-tier crate for a feature or the app crate.
fn domain_layer_rule(table: &Table, row: &Crate) -> Rule {
    let mut allowed = quoted(&["gatuno_core::**", "thiserror::**", "crate::domain::**"]);
    allowed.extend(quoted(&STD_IMPORTS));
    let domains = table.in_tier(Tier::Domain);
    let reachable = domains.into_iter().filter(|domain| may_import(row, domain));
    allowed.extend(reachable.map(import_of));
    Rule {
        name: format!("{}-domain-layer-imports", row.dir_name()),
        files: vec![format!("{}/src/domain/**", row.dir_text())],
        deny: everything(),
        except: allowed,
        message: format!(
            "the domain layer of {} may import only gatuno-core, std, thiserror and domain-tier crates",
            row.package
        ),
    }
}

fn may_import(row: &Crate, domain: &Crate) -> bool {
    let own_tier_listed = row.tier != Tier::Domain || row.edges.contains(&domain.package);
    domain.package != row.package && own_tier_listed
}

fn import_of(row: &Crate) -> String {
    quote(&format!("{}::**", row.module()))
}

/// Only `src/adapters/` imports a capability crate (#331 decision 19).
fn capability_rule(table: &Table, row: &Crate) -> Option<Rule> {
    let denied: Vec<String> = table
        .in_tier(Tier::Capability)
        .into_iter()
        .map(import_of)
        .collect();
    let dir = row.dir_text();
    (!denied.is_empty()).then(|| Rule {
        name: format!("{}-capabilities-only-in-adapters", row.dir_name()),
        files: vec![
            format!("{dir}/src/domain/**"),
            format!("{dir}/src/application/**"),
        ],
        deny: denied,
        except: Vec::new(),
        message: format!(
            "only src/adapters/ of {} imports a capability crate",
            row.package
        ),
    })
}

fn isolation_rules(table: &Table) -> Vec<Rule> {
    let features = table.in_tier(Tier::Feature);
    features
        .iter()
        .map(|row| isolation_rule(&features, row))
        .collect()
}

fn isolation_rule(features: &[&Crate], row: &Crate) -> Rule {
    let mut denied: Vec<String> = features
        .iter()
        .filter(|other| other.package != row.package)
        .map(|other| import_of(other))
        .collect();
    denied.push(quote(&format!("{}::**", FFI.replace('-', "_"))));
    Rule {
        name: format!("slice-{}-is-isolated", row.dir_name()),
        files: vec![src_glob(row)],
        deny: denied,
        except: Vec::new(),
        message: format!(
            "slice {} must not use another slice or gatuno-ffi",
            row.dir_name()
        ),
    }
}

fn quoted_all(items: &[String]) -> Vec<String> {
    items.iter().map(|item| quote(item)).collect()
}

fn quoted(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| quote(item)).collect()
}

fn quote(text: &str) -> String {
    format!("\"{text}\"")
}

fn list(items: &[String]) -> String {
    format!("[{}]", items.join(", "))
}

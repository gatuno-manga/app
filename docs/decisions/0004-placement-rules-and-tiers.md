# 0004: Placement rules and tiers replace the 13 noun slices

- Status: proposed
- Date: 2026-12-04
- Issue: #529 (plan and history in #331, decisions 59 to 72)

## Context

The native scaffold copied the Flutter app's 13 feature folders as 13 Rust
slices (`crates/features/*`) and 13 Kotlin modules. Planning the real work on
top of that list kept producing pieces that belonged to none of the slices:

- Book details shows a book, each chapter's reading progress and its download
  state. `reading` and `downloads` already depend on `books`, so `books` could
  not read them back. On `main`, `downloads` imports `books` 33 times,
  `reading` imports it 30 times, and `books` imports both back.
- Sync only moves reading progress, yet it was a slice of its own, in a cycle
  with `reading`.
- Reader preferences, the sensitive-content flag and the download rules are
  each read by several slices.
- The bottom tabs, the offline banner, the error screen and the start route
  belong to no feature at all.

Each gap was first patched with one more crate (a read-model slice, then a
preferences owner, then a shell). A fixed list cannot say where a new piece
goes; only a rule can.

## Decision

Where a piece goes is decided by four questions, asked in order, stopping at
the first yes:

1. Does it talk to the outside world and have no app meaning (HTTP, SQLite,
   MQTT, files, secrets, TLS)? It is a **capability** crate.
2. Does it own data or rules that more than one feature needs? It is a
   **domain** crate. A new one is created when the data has its own life
   cycle, not because a list says so.
3. Is it one place the user navigates to, with its own use cases? It is a
   **feature**: its Rust crate plus its Compose screen.
4. Does it span or host features (start destination, redirects, global
   states, sign-out, server change)? It belongs to the **app** tier.

Two rules bound the output. A feature gets a Rust crate only when it has a use
case; a feature that is only a screen is a Kotlin module. Rust owns a port to
the OS only when a Rust rule decides when it fires; anything else that needs
the OS is started by the screen, which passes Rust the result.

The tiers, lowest first: `gatuno-core`, capability, domain, feature, app,
`ffi`, platform shell. A crate depends on lower tiers through plain Cargo
dependencies, and on a crate of its own tier only where the crate table in
[the design document](../architecture/README.md) lists that edge. Features
never depend on each other.

The rules and the tier order are the decision. The lists of capability crates,
domains and features are the rules' output. They live in the design document
and change there, with a pull request, without a new ADR.

The app tier is Rust: it decides where the app must be, and the platform shell
keeps the back stack and renders. `ffi` holds bindings only.

## Why

- **A rule answers questions the list did not foresee.** Every piece the
  review could not place has a home under rule 2 or rule 4.
- **Cargo enforces the direction.** A lower tier cannot name a higher one, so
  the `dyn` ports, the port table and the fixed build order that the noun
  slices needed are not built.
- **A joined screen is just a feature.** Book details depends on three
  domains; no read-model slice is needed.
- **Logic stays out of Kotlin.** Rule 4 puts spanning logic in Rust, so a
  second shell could reuse it. A desktop app is possible later; it is not
  planned and not a requirement, so nothing is built for it now.

## Consequences

- The 13 scaffolded stubs are regrouped, and the Rust `Feature` trait, its
  registry and the tests that assert 13 features are removed. The design
  document lists the touchpoints.
- `tools/architecture` checks tiers from a crate table instead of "only `ffi`
  depends on a feature crate". `arch-lint.toml` keeps the layer rules inside a
  crate. The directory check asks that every Rust feature crate has a Kotlin
  module, not the reverse.
- "Domain" already names the innermost layer of a crate in `arch-lint.toml`.
  The tier keeps the name. Whether the layer is renamed is an open question
  in the design document.
- The parity checklists in `docs/parity/` stay per v0.4.1 feature. They
  describe behaviour to match, not structure.
  [parity-placement.md](../architecture/parity-placement.md) gives every row
  its home under the rules and is the test of the rules: a row that fits no
  rule sends the rule back for revision.
- Features are tested against the real domain crates on an in-memory store.
  They cannot be tested with a fake domain, and a domain's public API is a
  compatibility surface for every feature above it.

## Rejected

- **Keep the 13 slices with one-way `dyn` ports and a read-model slice.** Every
  joined screen adds ports, and settings and sync need the same treatment.
- **Merge books, reading and downloads into one slice.** One crate would hold
  most of the app, and the strict per-crate lints would stop separating the
  parts that matter most.
- **Put the spanning pieces in the Kotlin `:app` module.** The start route and
  redirect rules would be logic outside Rust.
- **Hold the route stack in Rust.** It works against Android's navigation
  (predictive back, state restoration, deep links) for a desktop app that is
  not planned.

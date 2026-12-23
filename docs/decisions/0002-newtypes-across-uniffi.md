# 0002: Newtypes cross UniFFI as custom types mapped to Kotlin value classes

- Status: accepted
- Date: 2026-12-03
- Issue: #349 (part of #345 and #331); blocks #365

## Context

Decision 18 of #331 leaves one question to a spike: how do Rust newtypes (a book
id, a slug) cross the UniFFI boundary into Kotlin? The Rust lint regime exists
to keep domain values typed, so the answer decides whether that typing survives
in the Kotlin app. #365 ("newtypes and error codes") builds the domain
primitives on top of this choice.

Four candidates, all on `uniffi =0.33.0`:

- **(a)** `uniffi::custom_newtype!`, no Kotlin mapping. The generated Kotlin is
  `typealias NtId = ULong`.
- **(b)** `uniffi::custom_newtype!` plus a `uniffi.toml` custom-type mapping to
  a hand-written `@JvmInline value class Id(val value: ULong)`.
- **(c)** A `uniffi::Record` wrapper (`RecId { value }`), a Kotlin data class.
- **(d)** Raw primitives across the boundary; newtypes live only inside Rust.

## Decision

**Candidate (b).** Each Rust newtype crossing the boundary is declared with
`uniffi::custom_newtype!` and mapped in `uniffi.toml` to a Kotlin value class:

```toml
[crates.<crate>.bindings.kotlin.custom_types.BookId]
type_name = "BookId"
into_custom = "BookId({})"
from_custom = "{}.value"
```

```kotlin
@JvmInline value class BookId(val value: ULong)
```

The rule was fixed before measuring: rank by Kotlin type safety, b > c > a > d,
and take the highest-ranked candidate that passes every gate (falling back to
(d) if none above it does). The gates are:

1. median call overhead within 2x of (d) on the ART emulator (authoritative;
   host JVM secondary), for `Id(u64)`, `Slug(String)`, `Option<Id>`, a record
   with newtype fields and `Vec<Id>` of 1k;
2. the fixture passes the cosmo clippy lints;
3. the detekt rules (3 params, no Boolean params) pass on hand-written call
   sites.

(b) is first in the ranking and passes gates 1 and 2. Gate 3 could not run (see
Caveats), so it carries over to #350 and #365. (c) fails gate 1: a scalar id in
a record costs about 75 times a primitive. (a) passes but is ranked below (b).

## Measurements

Setup: release build, 30 timed runs of N calls (100k for scalar shapes, fewer
for the heavy ones), median of the per-call time. Warmup is one chunk of min(N,
10k) calls, then 10k more calls in chunks of that size: about 20k calls for the
scalar shapes, about 10k plus one chunk for the others. The fixture returns or
echoes the value, so the numbers are mostly boundary cost. All tables come from
the fixture as first written, before the lint-driven renames listed under
Caveats.

**Resolution.** (a) and (d) run the same code path on the JVM (a Kotlin
typealias of `ULong` against `ULong`), yet (a) reads 1.05x to 1.22x of (d). That
gap is the noise floor of this setup (one pass per candidate on a shared, loaded
emulator), so differences under about 20% are not resolvable. The only claims
below are the large ones: (c) is far outside the gate, and (b) is inside it.

**ART, x86_64 emulator, API 35.** Median ns per call (ratio to (d) in brackets,
computed from the unrounded medians). The first five rows are gated.

| Shape | (a) | (b) | (c) | (d) |
| --- | --- | --- | --- | --- |
| `echo(Id)` | 138 (1.22) | 112 (0.99) | 8466 (74.9) | 113 |
| `echo(Slug)` | 12994 (1.11) | 13092 (1.12) | 11874 (1.02) | 11697 |
| `echo(Option<Id>)` | 9251 (1.08) | 9586 (1.12) | 8594 (1.00) | 8558 |
| `echo(Mixed record)` | 13921 (1.17) | 12945 (1.08) | 12070 (1.01) | 11941 |
| `echo(Vec<Id>)` 1k | 62858 (1.06) | 58499 (0.99) | 59476 (1.00) | 59348 |
| `lookup(Id) -> Result<Id, ErrorCode>` | 129 (1.18) | 113 (1.03) | 8490 (77.6) | 109 |
| `Vec<Id>` 1k returned | 23961 (1.07) | 24144 (1.08) | 23002 (1.03) | 22314 |
| `Vec<Id>` 100k returned | 2268801 (1.15) | 1972685 (1.00) | 1962908 (1.00) | 1964557 |
| `Vec<Book>` 100 books x 10 chapters | 334092 (1.17) | 279532 (0.98) | 325884 (1.15) | 284446 |
| `Page` 100 books x 10 chapters | 348544 (1.20) | 280754 (0.96) | 313586 (1.08) | 291347 |
| 1000 callback events (one `Id` each) | 8166798 (1.05) | 7877090 (1.02) | 11319679 (1.46) | 7760675 |

The host JVM pass (JNA on x86_64 Linux, `results.csv` from `run-host.sh`) has
the same outlier: `echo(Id)` is 104 / 114 / 6038 / 124 ns for (a) / (b) / (c) /
(d). The rest of its rows are noisier (host load average about 12 while it ran;
`Page` shows 2.6x for (b) there and 0.96x on ART), so only the ART column is
used for the gate. The harness's `p99` column is the second-largest of 30 runs,
so read it as a worst-case indicator, not a percentile.

**Why (c) is slow:** a record is serialised through a `RustBuffer` allocation on
every call, while a custom newtype over `u64` crosses as the bare primitive. The
cost disappears when the payload already goes through a buffer (strings,
`Option`, nested records), which is why (c) ties on those rows.

**Binding size** (generated `.kt`, same API surface, one candidate per library):

| | (a) | (b) | (c) | (d) |
| --- | --- | --- | --- | --- |
| Lines | 2225 | 2287 | 2293 | 2215 |
| Bytes | 80576 | 82153 | 81974 | 80623 |
| Compiled classes (JVM, bytes) | 292882 | 306723 | 306423 | 292435 |

(b) adds about 3.3% generated lines and 4.9% compiled bytes over (d). That is
small, and part of it is the value-class converters.

**Build time**, with dependencies cached: fixture crate 0.7 s (median of three
forced rebuilds), binding generation 0.1 s and `kotlinc` 7.0 to 7.4 s (the last
two are single runs), for every candidate. The candidates do not differ here.

## Ergonomics

- **(a) gives no Kotlin type safety.** `typealias NtId = ULong` means a book id
  and a chapter id are the same type to the Kotlin compiler, so the lint
  regime's goal is lost at the boundary. This is why (a) ranks below (b) despite
  equal speed.
- **(b)** keeps distinct types in Kotlin, and its ART numbers sit inside the
  noise of (d). Value classes inside `List<Id>` box, as `List<ULong>` does in
  (d), so the `Vec<Id>` rows show no gap. The price is boilerplate: one value
  class and one `uniffi.toml` block per newtype, with the names kept in step
  with the Rust type.
- **(c)** is type safe but allocates per call, reads `RecId(value = 1UL)` at
  every call site and makes `data class` equality and `copy` available where an
  id should not have them.
- **(d)** ties (b) on speed and is the least safe: every id is a `ULong` in
  Kotlin.
- **Error codes:** a unit-variant `#[derive(uniffi::Error)]` enum generates
  `sealed class ErrorCode : kotlin.Exception()` with one subclass per code,
  which fits decision 6 of #331 (typed codes mapped to string resources). It
  does not vary between the candidates.
- **Events:** UniFFI 0.33 has no native `Stream` or `Flow` type. Its bindings
  use `async fn` (a Kotlin `suspend` function) and foreign traits (callback
  interfaces) instead. The fixture's `with_foreign` listener works with newtype
  payloads at 7.8 us per event on ART for (b), the same as (d). The expected
  pattern is a Rust `subscribe(listener)` that returns a handle object, wrapped
  in a Kotlin `callbackFlow` that cancels the handle on close. That wrapper was
  not built or measured here; #365 or the first feature that needs events owns
  it.
- **Lints:** the fixture uses the `crates/ffi` lint tables. Two rules bite every
  exported signature and are worth knowing before #365: `min_ident_chars`
  rejects two-character names, so a field or parameter named `id` is rejected
  (use `identifier` or similar), and `unreachable_pub` needs the modules holding
  exported types to be `pub`.

## Consequences

- #365 defines its domain newtypes as `custom_newtype!` types and adds one
  Kotlin value class plus one `uniffi.toml` mapping per crossing newtype. A
  small generator or a test comparing the Rust newtype list with the
  `uniffi.toml` keys would keep them in step; that is #365's call.
- Kotlin code gets distinct id types at a cost below this setup's noise floor,
  and #350 could add detekt rules that ban bare `ULong` and `String` for ids in
  domain-facing signatures.
- Rust-side records still go through the buffer path, so a hot call that crosses
  a single id should take the newtype, not a one-field record.
- Moving to (a) later is mechanical (drop the `uniffi.toml` mapping and unwrap
  the call sites the compiler flags); moving to
  (d) means rewriting the exported Rust signatures. Moving from (a) or (d) to
  (b) later touches every call site, so choosing (b) now is the cheap order.

## Caveats

- Not run on a cold-booted emulator: a shared x86_64 emulator (API 35, between
  minSdk 34 and targetSdk 36) was already running, and other work was active on
  the machine. Numbers are relative between candidates in the same run, not
  absolute device figures.
- The ART pass runs the harness with `app_process` from a dex built with `d8`,
  not as an app in #346's Gradle project, because the harness needs no UI or
  manifest and this avoids touching `android-native/`. The ART runtime and JIT
  are the same; the process is not an app process.
- Gate 3 (detekt on hand-written call sites) was not run: #346 ships no detekt
  configuration (#350 adds it). Nothing in the choice depends on it (value class
  construction has one parameter and no Boolean), but #350 or #365 should
  confirm it against the first real call sites.
- Warmup is only about 20k calls on the scalar shapes, so ART's JIT may not have
  finished compiling when timing began; this applies equally to every candidate.
- The benchmarks ran before the fixture was renamed to satisfy the lint tables
  (`id` to `identifier`, modules `nt` and `rec` to `newtype` and `record`). Only
  identifiers and `const` qualifiers changed; the renamed fixture was rebuilt,
  bound and compiled for all four candidates (binding sizes above come from it)
  but not re-benchmarked.
- The ART pass measured the Rust library for `x86_64-linux-android`; arm64
  devices were not measured. The boundary mechanics are the same.

## Alternatives considered

- **(a) custom newtype, Kotlin primitive.** Same speed and size, no Kotlin type
  safety. Rejected for that reason; it stays the fallback if value classes ever
  cause a problem (for example with a library that cannot handle them).
- **(c) Record wrapper.** About 75 times slower on scalar ids, because each call
  allocates a buffer. Rejected.
- **(d) raw primitives.** Fastest and simplest, but throws away typing at the
  boundary, which is the reason for the Rust lint regime.

## Addendum (2026-12-23, #483): numbers that only travel outbound

A number may cross as a primitive, without a newtype and a value class, when
both conditions hold:

- it only travels from Rust to Kotlin, for display: no exported command takes
  it as an argument;
- its unit is named where Kotlin reads it: in the field name, or in a closed
  `unit` enum beside the value when one record type serves several units.

The rule above protects a value that a call site into Rust could confuse with
another of the same primitive (a book id where a chapter id is expected). A
number that is never an argument has no such call site. The reader values of
`preferences` are the first case: the font size, the line height and the two
spacings cross as `StepperValue { value: u8, unit, limit }` in fields named
with their unit, and every write of one is a step command that carries no
number. A number that Kotlin sends back to Rust still crosses as a value class.

Status of the addendum: taken by the coordinator of #483, to be confirmed by
the owner.

## Reproduce

The fixture, harness and scripts are committed in [`0002/`](0002/README.md) with
the exact commands. It is a measurement fixture, not product code: it is outside
the cargo workspace and not built by CI.

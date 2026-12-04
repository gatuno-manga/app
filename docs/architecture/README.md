# Architecture of the v1.0.0 rewrite

This is the current design of the Rust core and the Android shell. It is the
one document to read before writing or rewriting an issue for milestone
v1.0.0.

- **Why this structure:**
  [ADR 0004](../decisions/0004-placement-rules-and-tiers.md).
- **History:** the numbered decisions in #331. A decision is cited here as
  `(d49)`. Where this document and #331 differ, this document is current.
- **Not built yet.** The scaffold on `main`, `arch-lint.toml`,
  `tools/architecture`, `AGENTS.md` and `CONTRIBUTING.md` still describe 13
  noun slices. [Changes to the scaffold](#changes-to-the-scaffold) lists what
  the first tasks must change.

Two kinds of statement appear below:

- Unmarked text was decided with the author and is recorded in #331.
- Text marked **Proposed** comes from the fifth plan-review round. The
  reviewers agreed on it, and the author has not confirmed it yet. Merging
  this document confirms it. The findings of the parity test are not in this
  group: the author decided each of them.

## Placement rules

Where a piece goes is decided by four questions, asked in order, stopping at
the first yes (d66):

1. Does it talk to the outside world and have no app meaning (HTTP, SQLite,
   MQTT, files, secrets, TLS)? It is a **capability** crate.
2. Does it own data or rules that more than one feature needs? It is a
   **domain** crate, created when the data has its own life cycle.
3. Is it one place the user navigates to, with its own use cases? It is a
   **feature**: its Rust crate plus its Compose screen.
4. Does it span or host features? It belongs to the **app** tier.

The lists in the next section are the rules' output. They change here, by
pull request. [parity-placement.md](parity-placement.md) runs every row of
`docs/parity/` through the rules; a row that fits no rule means a rule is
wrong.

## Tiers and crates

Lowest tier first. A crate depends on any lower tier, and on its own tier only
through the edges in the "Same-tier edges" column. Features never depend on
each other (d59, d63).

| Tier | Crate | Owns | Same-tier edges |
| --- | --- | --- | --- |
| core | `gatuno-core` | ids, primitives, error codes; std only | |
| capability | `logging` | log sink | |
| capability | `store` | SQLite, per-crate migration sets | |
| capability | `session` | tokens, cookie jar, auth state with the user's id and roles, generation | |
| capability | `http` | client, credential attach, refresh call, reachability | `session` |
| capability | `realtime` | MQTT client | `session` |
| capability | `images` | authenticated image loading and caching: covers, pages, avatars, banners; eviction | `http`, `store` |
| capability | `device` | ports the shell implements: biometric prompt, intents, share, file picker, camera | |
| domain | `preferences` | the kept settings file, protected values in the secret store, typed watchable values | |
| domain | `account` | everything fetched from the profile endpoint: cache and fetch | |
| domain | `content` | cached books and chapters, chapter manifest, read-through fetch, cover pins, the sensitive-content filter | `preferences` |
| domain | `progress` | reading progress, read marks, merge, push and pull, MQTT handling | `content` |
| domain | `downloads` | queue, files, storage counts, auto-download, new-chapter ledger | `content`, `preferences` |
| feature | `welcome`, `authentication`, `profile`, `settings`, `app-lock`, `home`, `browse`, `book-details`, `reader`, `library`, `book-requests` | screen-level use cases; private data nobody else reads | none |
| feature | `certificates` | only if the #433/#434 spike says keep | none |
| app | app crate | destination table and guards, start destination, redirects, global states, the lock state machine, sign-out, server change, recovery | |
| ffi | `gatuno-ffi` | bindings only | |
| shell | `android-native` | the host, back stack, tab state, list-detail layout, permissions, notifications, Workers, the `device` port implementations | |

Notes on the table:

- **A feature** is its Rust crate plus its Compose screen, so a feature's
  accessibility and layout rows belong to the feature. The Rust crate holds
  screen-level use cases over the domains (pagination, the reader's page
  pipeline, the book details join). A feature may own private data and keeps
  its own persisted choices in `store`; when a second feature needs the data,
  it is promoted to a domain (d62).
- **The shell** is what is left: the host, the back stack, the tabs, and
  list-detail as a rendering mode. No feature hosts another. Shared components
  and the theme belong to the design-system module.
- **OS services** go through the `device` capability: a Rust crate defines a
  port per service and the shell implements it, as it does the secret store.
  A feature calls Rust only.
- **There is no `sync` feature and no `downloads` feature.** Sync lives in
  `progress` (d61). v0.4.1 has no downloads screen: the download UI is part of
  `book-details` and the rules are edited in `settings` (d71).
- **`library`** is the "coming soon" placeholder only (d24).
- **Wiring.** A crate lists what it uses in its `Cargo.toml` and holds it as
  an `Arc`. Each crate has a `build()` constructor; `ffi` calls them in tier
  order, once (d39, d63).
- **Tests.** A feature is tested against the real domain crates on an
  in-memory store with `testkit` (d63).

**Proposed:** the generic read-through helper (network first, cache when
offline) that `content`, `account` and features with private data all need is
part of `store`'s public API plus a small function in `http`, not a crate of
its own. If it needs both crates in one place, it becomes a seventh capability
crate with the same edges as `images`.

## The app tier

A Rust app crate above the features holds everything that spans them (d67):

- the destination table: every destination, where it is mounted, and whether
  it needs a signed-in user. Features declare nothing; the app tier enforces
  the guards;
- the start destination (welcome, locked, sign-in or home);
- forced redirects: locked, signed out, changing server;
- the global states every screen reacts to: offline, fatal error;
- the lock state machine: start locked, re-lock after the grace period, one
  prompt at a time. It reads its settings from `preferences` and prompts
  through the `device` port. The `app-lock` feature is the settings page and
  the cover screen;
- the cross-feature flows: first server set-up, sign-out, server change,
  startup recovery.

Rust decides where the app must be. The platform shell holds the back stack
and tab state, and reconciles them when Rust says the destination changed.
The shell also keeps what differs per platform: the back gesture, windows,
permissions, notification display and Workers. `ffi` contains no logic.

**Flows are commands.** The app crate exposes its flows over FFI: sign out,
probe a server, start a server change, set the first server. A feature's
Compose screen may call them directly, beside its own feature's use cases. It
never calls another feature. No feature crate depends on the app crate.

Why Rust: a second shell could reuse every decision. A desktop app is possible
later. It is not planned and not a requirement, so nothing is built for it
now.

## Signals

There is no event bus (d64). A crate that owns a state exposes its current
value as something a higher tier can watch:

- `session`: the auth state (signed out, or signed in as a user).
- `http`: reachability of the server.
- `preferences`: each setting.

A late subscriber sees the current value, so nothing is missed.

**Proposed:** reachability is owned by `http` and is defined as: request
outcomes, plus a probe with backoff while unreachable, and "reachable" is
reported only after it has held for a short stable period. The stable period
and the probe interval are set by the task that builds it.

## Startup

`Core` is built once per process, off the main thread, behind one accessor
that initialises once even when an Activity and a Worker start together. The
Rust side owns the async runtime (d56).

**Proposed** order, which fixes a contradiction in #331 (recovery ran after
the store was already open):

1. The shell builds a config record: the storage paths, the secret-store
   port, and the contents of the bootstrap file (server URL, pending-change
   marker, device id).
2. **Recovery**, a function of the config record only, runs first. It opens
   no database and builds no crate. If a marker exists it performs step 8 of
   the server change.
3. Capability crates are built, then domains, then features, then the app
   crate. No domain task starts before recovery has returned.

**Proposed** init contract:

- The accessor is a suspend function that returns ready or a typed init
  error. Blocking on it is banned by detekt.
- A failed init is retried only on an explicit Retry or in a new process.
- The Activity shows a splash, then the app or an error screen with Retry and
  "clear app data". A Worker returns "retry with backoff". A foreground
  service calls `startForeground` before it waits.
- Callbacks passed in the config record never call the accessor.

## Storage and wipe

| Location | Holds | On a server change | On sign-out |
| --- | --- | --- | --- |
| Bootstrap file (app tier) | server URL, marker, device id | kept, rewritten | kept |
| Settings file (`preferences`) | reader, theme, sensitive-content flag, download rules | kept | kept |
| Protected settings (`preferences`, in the secret store) | app lock: enabled, grace period, device-credential fallback | kept | kept |
| Store directory | every SQLite file | wiped | kept |
| Cover, page cache and download directories | images and chapters | wiped | kept |
| Session secrets (`session`, in the secret store) | tokens, cookies | cleared | cleared |

- **The wipe moves whole directories** to a trash directory and deletes them
  in the background. There are no wipe hooks and no Rust `Feature` trait
  (d55, d65).
- **Server-scoped data lives only in the wiped locations** and the secret
  store. One test seeds data in every crate, changes server and asserts that
  only the two kept files survive.
- **Sign-out keeps the data**, as v0.4.1 does (d9b). Rows are keyed by
  (user, chapter), so a second user does not see the first user's progress.

**Proposed:**

- The device id moves from the settings file (d55) to the bootstrap file,
  because `http` needs it before `preferences` is built.
- The sensitive-content flag and the download rules are in the settings file.
  v0.4.1 keeps them across a server change, and d55 did not list them.
- The store has its own directory, and the directory is what moves, so the
  SQLite `-wal` and `-shm` files go with it.
- Each wiped root has its trash as a sibling on the same filesystem. A missing
  source counts as done. If a rename fails, recovery deletes in place. Every
  start sweeps leftover trash in the background.
- The shell holds nothing server-scoped: Work input carries no ids (a Worker
  asks Rust what to do), Coil's disk cache is off, and after a recovery the
  shell cancels all work and notifications and drops saved navigation state
  before any screen is shown. An instrumented test asserts this.

A protected value that cannot be read (for example after a keystore reset)
falls back to the safe default; for the lock that is "still locked". This
amends `LOCK-C9`: v0.4.1 falls back to "off".

Still open: where the log file lives, and whether the certificate trust list
(if the feature is kept) survives a server change as it does in v0.4.1.

## Server change

A server change restarts the process, and the wipe runs only in startup
recovery, with nothing else running (d49). Owner per step:

| Step | What | Owner |
| --- | --- | --- |
| 1 | Probe the new server; a wrong URL changes nothing | app crate |
| 2 | Flush unsynced progress to the old server, 10 s at most; skipped if the old server is unreachable or the user is a guest | app crate, `progress` |
| 3 | Dialog: download count and size, cache, session, number of chapters with unsynced progress or read marks (all local progress for a guest); counts are read again on confirm | `settings` feature |
| 4 | On confirm, write the marker. Never before, so a cancel leaves nothing | app crate |
| 5 | Call the old server's logout, best effort, 5 s | app crate, `session` |
| 6 | Cancel Workers and the foreground service, and wait for the result | shell |
| 7 | Relaunch the app and exit the process | shell |
| 8 | Recovery: move the wiped directories to the trash, clear the session secrets (the protected settings stay), then switch the URL and clear the marker in one atomic write | app crate |
| 9 | Land on sign-in | app crate |

**Proposed** hardening:

- Writing the marker puts `Core` in a terminal "changing server" state: every
  call fails with a typed error and the shell shows a blocking screen. A
  second change cannot start.
- Steps 5 and 6 are bounded. Exit is unconditional; the relaunch is best
  effort. If the relaunch does not happen, the app is simply closed and the
  next start recovers. That is the fallback if the relaunch spike fails, not
  an in-process change.
- The relaunch uses no second process (d8).
- The first server set-up on the welcome screen has no previous server and no
  restart: the URL is written directly.
- A guest lands on home after a change, not on sign-in.

A deliberate parity break: v0.4.1 keeps the session and the progress rows
across a server change. `SET-C6` is amended.

## Sign-in and sign-out

**Sign-in** stores the tokens and changes the auth state. Nothing else is
ordered: `progress` reacts to the state and pulls (d70).

**Guest rows** are adopted inside the pull, in the same transaction that
stores the pulled rows. A guest row is adopted only for a chapter where the
account has no row, on the server or locally; otherwise it is dropped. Until
the first successful pull, a signed-in user reads through to a guest row when
they have no row of their own. A failed pull leaves the guest rows for the
next one (d51, d70).

**Sign-out** is a direct, ordered sequence in the app crate. Every request
captures (generation, user id) when it starts, and the HTTP and MQTT adapters
drop a result from an older generation. No write falls back to "the current
user". A test signs out in the middle of a pull (d50).

**Proposed** order, which closes a window where a late token refresh could
sign the user back in:

1. Set the auth state to signed out, so no new authenticated request starts.
2. Disconnect realtime and cancel sync.
3. In one step: take the tokens out of the session, clear the persisted copy
   and bump the generation.
4. Call logout with the detached token, no refresh, 5 s, best effort.

**Proposed:** the sync single-flight is keyed by (generation, user id), so a
second user cannot join the first user's cancelled run.

**Session and account.** `session` exposes identity (user id and roles,
decoded from the token) as part of the auth state; `account` owns everything
fetched from the profile endpoint. When a refresh is refused, `session` only
reports "session ended"; the app tier runs the sign-out flow.

**Session rules** (d45): credentials are attached only to the origin that
issued them. Only a 401 or 403 from the refresh endpoint signs the user out;
a timeout, network error or 5xx keeps the tokens and fails the waiting
requests with a typed transient error. New tokens are saved before the
waiting requests are released. `realtime` gets its token through the same
single-flight entry.

## Progress sync

Sync is part of `progress`: push, pull, single-flight, the last-sync time and
the MQTT handling. A save triggers its sync by a plain call (d61).

- **Merge on pull:** the whole row of the newest write wins, as in v0.4.1.
  "Highest page" and "completed never regresses" apply to local saves only
  (d43).
- **Newest** compares server time. The server stamps a row when it accepts
  it; a local unsynced row is newer than anything pulled until it is pushed.
  This fixes `SYNC-G1`. Whether the api already returns the stamp is an open
  question.
- **Push acknowledgement:** each row has a local revision. An acknowledgement
  stores the server stamp and clears "unsynced" only if the revision has not
  changed since the push started (d52).

**Proposed:**

- A row is dropped and its chapter pulled again only on 400, 404, 410 or 422
  for that row, and only if its revision is unchanged. A 401 goes through
  refresh; 408, 429 and 5xx retry with backoff; 409 pulls that chapter. A
  batch answer carries a status per row.
- Read marks follow the same revision rule.
- `progress` syncs on a transition into "signed in and reachable", including
  at start, at most once per minimum interval, and a failed run retries with
  capped backoff on its own.

## Live sync and the broker

- The api advertises only the broker port and a TLS flag. The app always
  connects to the server URL's own host (d54).
- An https server that advertises a non-TLS broker is refused. No advertised
  field means the api is too old and live sync is off; progress still syncs
  over HTTP (d33).
- The status is shown only in the sync row of the reader settings sheet, with
  Retry: live, HTTP only with the reason, or offline (d34).
- TLS trust is the platform verifier, for HTTP and MQTT alike. Whether that
  alone covers self-hosted servers is the #433/#434 spike (d9, d28).

Still open: the closed table of statuses (cause, string, what Retry does), the
connect timeout length, and what exactly authenticates to the broker (the
access token alone is assumed).

## Images

- Rust downloads into a Rust-owned location and returns a file path; a Coil
  fetcher decodes it. No image bytes cross the FFI (d22).
- `images` owns the cover store and the page cache with one eviction
  implementation. `content` pins a cover by calling it (d41).
- The page cache is bounded at min(512 MB, 10% of free space), keyed by a hash
  of (server origin, resource id). A file missing at decode time is a miss and
  is fetched again once (d47).
- The page cache is read only while the server answers. Offline reading means
  downloads, as in v0.4.1 (d53).

## What the parity test found

All 416 rows of `docs/parity/` were run through the rules: 252 land in a
feature, 71 in a domain, 46 in the app tier, 29 in a capability and 18 in the
platform shell. Most placed without argument. The ones that did not are
listed, with their row IDs, in
[parity-placement.md](parity-placement.md#rows-that-tested-the-rules). The
author decided each one; the decisions are worked into the sections above.

| Finding | Decision |
| --- | --- |
| A feature's accessibility and layout rows exist only in Compose code | A feature is its Rust crate plus its Compose screen. The shell is what is left |
| The biometric prompt, intents, the file picker, the camera and the share sheet need the OS | A `device` capability defines a port per service; the shell implements them |
| App lock settings were in secure storage; `preferences` is a plain file | `preferences` stores protected values through the secret-store port. Today those are the three app lock values |
| The app lock is a settings page and a global cover with a re-lock rule | The lock state machine is app-tier logic. `app-lock` is the settings page and the cover screen |
| Screens start app-tier flows (log out, change server, probe) | The app crate exposes flows as commands; a screen may call them |
| On wide windows, settings shows other features' pages beside its list | List-detail is a rendering mode of the shell. No feature hosts another |
| Route rows mix a screen's inputs, where it is mounted and its guard | The app crate owns the destination table with mounting and guards. Inputs belong to the feature |
| Rule 2 said "more than one screen" | Rule 2 reads "more than one feature" |
| A feature's own persisted choice (the browse layout) had no home | A feature keeps private persisted state in `store` |
| "A downloaded chapter always opens" composes `downloads` and `content` | It stays in `reader` while the reader is the only feature that opens chapters, by rule 2 |
| The sensitive-content filter was applied by the browse screen only | It is a `content` rule for every book list. Continue reading and a book opened directly are exempt. A gap fix, with new parity rows for home |
| `session` decodes the user's id and roles; `account` owns the profile | `session` exposes identity; `account` owns what the profile endpoint returns |
| A refused refresh had `session` signing the user out | `session` reports "session ended"; the app tier runs sign-out |
| `images` was described as covers and pages only | `images` is authenticated image loading and caching |
| Three rows describe go_router URLs (`REQ-R3`, `HOME-R5`, `READ-C13`) | The rows are amended: the native app has destinations, not URL paths |

Still conditional: the trust store was placed in `http`, but `images` and
`realtime` need it too. If spike #433/#434 keeps the certificates feature, a
`trust` capability is shared by the three.

One fact the test found at the `v0.4.1` tag: the sync button on book details
(`BOOK-G6`) is never wired, so `SYNC-C12` ("no sync button") and `BOOK-G6`
disagree.

## Changes to the scaffold

What the first tasks change on `main`:

- **Crates:** regroup `crates/features/*`: `books` splits into `browse` and
  `book-details`, `reading` becomes `reader`, `users` becomes `profile`,
  `sync` and `downloads` are removed as features. Add the capability, domain
  and app crates. Root `Cargo.toml` members and the `ffi` dependencies follow.
- **Removed:** `crates/core/src/feature.rs`, `crates/ffi/src/registry.rs` and
  its tests, `Core.features()` and `CoreError::InvalidFeature`, every
  feature's `feature()` function, and `FeatureParityTest.kt`. The Rust and
  Kotlin directory-parity check moves to `tools/architecture`.
- **Checks:** `tools/architecture` reads the crate table above (crate,
  directory, tier, same-tier edges). The 13 hand-written isolation rules in
  `arch-lint.toml` are generated from it.
- **Kotlin:** modules follow the feature list one to one. Each renamed module
  needs its package, `META-INF/services` entry, strings and entry id renamed;
  `settings.gradle.kts` discovers directories, so it does not change.
- **Docs:** `docs/parity/` keeps its 13 files. The "13 features" lines in
  `docs/parity/README.md` and `CONTRIBUTING.md` are reworded.
- **`Core::new()`** takes the config record of [Startup](#startup).

## Open questions

| Question | Decided by | Blocks |
| --- | --- | --- |
| Name of the domain tier (`arch-lint.toml` uses "domain" for a layer) | the scaffold task | the crate regrouping |
| Whether `gatuno-lifecycle` is the app crate or a crate inside the app tier | the scaffold task | the app crate |
| Relaunch-and-exit on Android with a foreground service running and a Worker pending, at minSdk and the latest API, single process | a spike with that pass rule | the server-change task |
| The watch type for the state streams and the tokio features it needs | the `session` task | `session`, `http` |
| Whether the api returns a server stamp on push and pull | a check against gatuno-manga/api; an api issue if not | the `progress` merge task |
| Which api response carries the broker port and TLS flag | a new gatuno-manga/api issue | the `realtime` task |
| Statuses of live sync, connect timeout, what authenticates to the broker | the `realtime` task | the reader's sync row |
| Whether system and user CAs replace the certificates feature | spike #433/#434 | `certificates` |
| Where the log file lives; whether the trust list survives a server change | the app crate task | the survivors test |
| How `area:*` labels follow the feature list | the issue rewrite | nothing |

## Parity

`docs/parity/` stays the definition of done: behaviour parity with v0.4.1,
row by row (d13). Two things connect it to this design:

- [parity-placement.md](parity-placement.md) gives every row its home.
- A decision that changes a row must amend the row in the same pull request
  as the code. The rows this design changes, by topic:

| Topic | Rows |
| --- | --- |
| Server change restarts, signs out and wipes | `SET-C5`, `SET-C6`, `SET-C7`, `WELC-C5`, `DOWN-C18` |
| Sign-out sequence | `AUTH-C18`, `USER-C14` |
| Guest rows at sign-in | `SYNC-C4`, `SYNC-C5`, `READ-C26` |
| Merge on server time, push acknowledgement | `SYNC-C2`, `SYNC-C5`, `SYNC-C8`, `SYNC-G1`, `SYNC-G3` |
| Broker port and TLS flag from the api | `SYNC-C9`, `SYNC-C10`, `SYNC-G4`, `SYNC-G5`, `SYNC-G6`, `SYNC-G8` |
| Sync status row in the reader | `SYNC-C12`, `SYNC-A1`, `SYNC-G7` |
| Refresh failure policy | `AUTH-C12`, `AUTH-C13`, `AUTH-C15`, `AUTH-C16` |
| Clean slate, no v0.x data | `SET-C15`, `DOWN-C21` |

The list comes from the fifth plan-review round and is a starting point: the
task that implements a topic checks each row's text before amending it.

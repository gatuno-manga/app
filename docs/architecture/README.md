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

- Unmarked text was decided with the author. It is recorded in #331 or in
  [Decisions of the second plan review](#decisions-of-the-second-plan-review).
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

| Tier | Crate | Directory | Owns | Same-tier edges |
| --- | --- | --- | --- | --- |
| core | `gatuno-core` | `crates/core` | ids, primitives, error codes; std only | |
| capability | `gatuno-logging` | `crates/capabilities/logging` | log sink | |
| capability | `gatuno-store` | `crates/capabilities/store` | SQLite, per-crate migration sets, the read-through helper | |
| capability | `gatuno-session` | `crates/capabilities/session` | tokens, cookie jar, auth state with the user's id and roles, generation | |
| capability | `gatuno-http` | `crates/capabilities/http` | client, server address with a typed "no server" state, credential attach, refresh call, reachability | `gatuno-session` |
| capability | `gatuno-realtime` | `crates/capabilities/realtime` | MQTT client, the live-sync status | `gatuno-session` |
| capability | `gatuno-images` | `crates/capabilities/images` | authenticated image loading and caching: covers, pages, avatars, banners; eviction | `gatuno-http`, `gatuno-store` |
| capability | `gatuno-device` | `crates/capabilities/device` | the biometric prompt port; the gate that allows one prompt at a time; four watchable values: "prompt showing", set by the gate, and "device can authenticate", lifecycle and network, supplied by the shell | |
| domain | `gatuno-preferences` | `crates/domains/preferences` | the kept settings file, protected values in the secret store, typed watchable values | |
| domain | `gatuno-account` | `crates/domains/account` | everything that comes from the profile endpoint: the watchable profile, its cache and fetch, the avatar and banner uploads | |
| domain | `gatuno-content` | `crates/domains/content` | cached books and chapters, chapter manifest, read-through fetch, cover pins, the sensitive-content filter | `gatuno-preferences` |
| domain | `gatuno-progress` | `crates/domains/progress` | reading progress, read marks, merge, push and pull, MQTT handling, the sync status and Retry | `gatuno-content` |
| domain | `gatuno-downloads` | `crates/domains/downloads` | queue, files, storage counts, auto-download, new-chapter ledger | `gatuno-content`, `gatuno-preferences` |
| feature | `gatuno-authentication`, `gatuno-profile`, `gatuno-settings`, `gatuno-app-lock`, `gatuno-home`, `gatuno-library`, `gatuno-browse`, `gatuno-book-details`, `gatuno-reader`, `gatuno-book-requests` | `crates/features/<name>` | screen-level use cases; private data nobody else reads | none |
| feature | no crate: `welcome` | | a Kotlin module only; the feature has no use case | |
| app | `gatuno-app` | `crates/app` | destination table and guards, `open(destination)`, start destination, redirects, global states, the lock state machine, the bootstrap file, the server probe, lifecycle and network wiring, sign-out, server change, recovery | |
| ffi | `gatuno-ffi` | `crates/ffi` | bindings only | |
| tool | `gatuno-testkit`, `uniffi-bindgen`, `gatuno-architecture`, `gatuno-design-tokens` | `crates/testkit`, `crates/uniffi-bindgen`, `tools/architecture`, `tools/design-tokens` | test fixtures and fakes, the binding generator, the tier check, the theme generator and design check; not part of the app | |
| shell | `android-native` | `android-native` | the host, back stack, tab state, list-detail layout, permissions, notifications, Workers, the biometric prompt and the values behind `gatuno-device` | |

Notes on the table:

- **Names.** Every package is named `gatuno-<name>`, after its directory
  (#539). A lib named `http` would collide with the `http` crate that reqwest
  uses, so no crate drops the prefix. The text of this document also uses the
  short name: `http` is `gatuno-http`. The app crate is `gatuno-app`
  ([The app tier](#the-app-tier)).
- **The tool tier** is outside the tier order (#541). A crate of the app tiers
  never lists a tool crate in `[dependencies]` or `[build-dependencies]`.
  `gatuno-testkit` may depend on any crate below `ffi`, and on
  `gatuno-architecture`, so that it can compare migration sets with the table
  (#634). `uniffi-bindgen` and `gatuno-architecture` depend on no workspace
  crate.
- **Dev-dependencies** follow the same tier rules with one addition: any crate
  may list `gatuno-testkit`. A dev-dependency on a higher tier, or on a
  same-tier crate the table does not list, fails the check. Fakes are used
  from `tests/` directories only (#591).
- **Test support.** A test constructor of a capability crate, and the seam it
  fills (the scripted transport of `gatuno-http`, the scripted connect
  function of `gatuno-realtime`), exist only under one cargo feature,
  `test-support` (#591). It is off by default and has the same name in every
  crate that has it. It is enabled through `[dev-dependencies]` only: a
  crate's own `tests/` get it from a dev-dependency of the crate on itself
  with `features = ["test-support"]`, and a dependant's `tests/` from its
  dev-dependency on the capability crate with the same feature. #539 declares
  the app crate's lines once, one per capability crate, and the app-crate
  tasks add none. No manifest enables the feature outside
  `[dev-dependencies]`.
  `just rust-test` needs no flag. The release check fails when the release
  build of `gatuno-ffi` resolves `test-support` or `test-roots` in any crate
  (#562).
- **Test roots.** `gatuno-http` accepts extra root certificates only under the
  cargo feature `test-roots` (d35, #562): one constructor,
  `Http::build_with_roots`, whose verifier is the platform verifier with the
  roots of the test added. On the host, where these tests run, that verifier
  is webpki over the native roots plus the extra ones; on Android it is the
  JNI verifier, which takes no extra root and is covered by device tests, not
  by these. It is off by default and no manifest enables it,
  not even `[dev-dependencies]`: `just rust-test` runs the tests of every
  workspace crate that declares the feature a second time with it on. Without
  the feature no public item of the crate takes a root certificate or a
  verifier: a test compiled without it fails to build if the constructor
  exists, and clippy (`disallowed-methods` in `clippy.toml`) refuses every
  reqwest call that adds a root, swaps the TLS configuration or switches a
  check off. The release check is `just rust-feature-guard`
  (`tool/check-release-features.sh`): it reads the features cargo resolves
  for `gatuno-ffi` over normal and build dependencies, for every target, once
  with its default features and once with all of them, and fails on
  `test-roots`, `test-support` or tokio's `test-util` in any crate. It cannot
  see a `--features <dependency>/<feature>` typed on a cargo command line.
  `just rust-feature-guard-test` shows it failing on a build with
  `test-roots` of `gatuno-http` and on the fixtures under
  `tool/fixtures/release-features/`; both run in `just rust-check`.
- **Layers inside a crate.** The tier keeps the name "domain", and so does the
  innermost layer of a crate; nothing is renamed (#541). The layer order rules
  run for every crate that has the layer directories; a capability crate and
  `ffi` need not have them. The import rule of the `domain` layer is generated
  per crate: `src/domain/` may import `gatuno_core`, std, `thiserror` and the
  domain-tier crates the crate may depend on: its same-tier edges for a domain
  crate, every domain-tier crate for a feature or the app crate. Only
  `src/adapters/` of a domain, feature or app crate imports capability crates
  (d19); a generated rule denies them from `src/domain/` and `src/application/`.
- **The machine-readable table** is `architecture.toml` at the repository root,
  one `[[crate]]` row per workspace crate with its package, directory, tier and
  same-tier edges (#541). `tools/architecture` compares it with the `members` of
  the root `Cargo.toml`, judges each manifest by it (`[dependencies]`,
  `[build-dependencies]` and `[dev-dependencies]` apart), checks that each
  feature crate has a Kotlin module under `android-native/features/`, and
  generates the whole of `arch-lint.toml` from it: `just rust-arch-gen` writes
  the file and `just rust-arch` fails when the committed file differs. This
  table stays prose; a test fails when its packages or tiers differ from
  `architecture.toml`.
- **A feature** is its Rust crate plus its Compose screen, so a feature's
  accessibility and layout rows belong to the feature. The Rust crate holds
  screen-level use cases over the domains (pagination, the reader's page
  pipeline, the book details join). A feature may own private data and keeps
  its own persisted choices in `store`; when a second feature needs the data,
  it is promoted to a domain (d62).
- **A feature gets a Rust crate only when it has a use case.** `welcome` is a
  Kotlin module only. Its screen calls the app crate's first set-up command,
  and the probe tests live in the app crate. `library` was one too while it was
  a placeholder (d24); it has a crate since #986, for the downloads page that
  is its tab in v1.0.0. Every Rust feature crate
  has a Kotlin module; a Kotlin module needs no Rust crate.
- **Screen state.** A feature crate exports one UniFFI object per screen,
  built from the destination's inputs, with a state stream and commands. The
  screen's ViewModel is scoped to the back-stack entry: it creates the object,
  bridges the stream to `StateFlow` and closes the object in `onCleared`.
  Process death rebuilds it from the inputs. No Rust state is saved.
  The ViewModel extends `ScreenViewModel` of `:feature-api` (#587), which does
  the three for it: the `StateFlow` starts at the state the object answers when
  it is created, and a command sent after the
  ViewModel was cleared does nothing; a command the core refuses with an error
  code reaches `refused` and is never an uncaught exception. The object's
  creating method and `state()` touch only memory (the ViewModel is built on
  the main thread; `crates/ffi/src/screen_guard.rs` checks it); anything that needs I/O is a loading variant of the
  feature's own state. The inputs are the route of the entry; a
  screen whose inputs change while it is open (the reader) saves the new ones
  in the saved state of the entry, as a value of the same route type. A
  factory the core refuses fails the ViewModel: the gate only refuses in the
  terminal "changing server" state, when the shell shows its blocking screen.
- **The shell** is what is left: the host, the back stack, the tabs, and
  list-detail as a rendering mode. No feature hosts another. Shared components
  and the theme belong to the design-system module.
- **The design-system module** is `:design-system`, at
  `android-native/design-system` (#586). It holds the theme, the atoms, the
  molecules, the image atom, the book molecules that two features share, and
  the `common`, `error` and `offline` strings with the error-code helper. The
  feature convention plugin adds `:design-system` and `:core` to every feature
  module, the Kotlin-only ones included. `:app` depends on `:design-system`;
  `:design-system` depends on `:core`, on `:feature-api`
  (`PanePlacement`, for the sub-page template) and on no feature module.
- **The theme is generated** (#390, #939). `tools design generate` of
  `jaoppb/tools` writes the colour schemes of the five themes, the extra Gatuno
  colours, the reader palettes, the typography, the font families, and the
  radius, spacing and size values into `...designsystem.theme.generated`, from
  the templates of `design/templates/` and `.impeccable/tokens.json`. That file
  is `.impeccable/design.json` converted by `tools design migrate`, to which
  `tools/design-tokens` (`gatuno-design-tokens`) adds the Compose mappings.
  `just design-tokens-gen` writes them; `just design-tokens` (part of
  `native-check`) fails when a committed file differs, when `DESIGN.md` and
  `design.json` disagree, or when a surface file in `.impeccable/surfaces/` (one
  per feature module, plus `shell`) names a token that does not exist. The fonts
  and the logo are resources of the module.
- **Generated objects and fakes** (#586). Only `Core` has a UniFFI
  constructor. Kotlin gets every other object from a `Core` accessor or from a
  method of another object. Feature code names the generated classes as types
  and never constructs one. The bindings type a method that returns an object
  with the generated class, not with its interface. So a fake subclasses the
  generated class through its no-handle constructor and overrides its methods,
  and a JVM test passes it. The fake of `Core` is `FakeCore` in `:testing`,
  written the same way. The no-handle constructor is used only in `:testing`.
- **OS services.** Rust owns a port only when a Rust rule decides when it
  fires. That is the biometric prompt: the lock state machine decides when to
  prompt, so `device` defines the port and the shell implements it, as it does
  the secret store. A screen starts external intents, the share sheet, the
  file picker and the camera itself, with the platform's own APIs, and passes
  Rust the result: a URI, a path or an outcome. The `FileProvider` for log
  files is declared once, in `android-native/app` (#564), and the log export
  of `settings` reuses it (#425). A helper in `:core` builds the content URI
  of a log file, the share intent and the view intent, each with the read
  grant. Its Robolectric test is in `:app`, where the provider is declared,
  and is the one place where the URIs and the read grant are asserted (#564).
  `profile` declares its own, limited to one
  cache subdirectory (#574).
- **`device`** holds no feature rule (#544). The port has one call. It shows
  the prompt, with "device credential allowed" as an input, and returns one
  outcome of a closed type: success, cancelled, locked out, no screen lock, no
  biometrics enrolled, no sensor, unavailable, failed, no UI. The gate opens
  at most one prompt: a request made while a prompt is open opens no second
  one and returns the outcome of the open prompt. A request for a biometric
  only never gets the outcome of a prompt that accepts the device credential:
  the gate answers it at once with an outcome of its own, busy, which is no
  success. The gate decides both under one lock (#430). The app crate (the cover)
  and `app-lock` (the settings page) both prompt through the gate. The four
  values:
  - "prompt showing" has two states. It is "showing" from the moment the gate
    calls the port until the outcome returns.
  - "device can authenticate" has three states: nothing, device credential
    only, biometric enrolled. The shell supplies it again on every resume.
    `settings` reads it for its hub list (`LOCK-C10`, `LOCK-C11`), and the
    `app-lock` page reads the same value.
  - The lifecycle is foreground or background. Each change carries the time
    since boot that the shell read when it happened, so "time away" does not
    depend on the wall clock. It starts as background when no Activity is
    started, and as foreground when the Activity that asked for `Core` is.
  - The network is none, metered or unmetered. It changes on every network
    change, also when the kind stays the same.
- **`http`** decodes no response body (#369). The workspace pins reqwest with
  default features off, and `gatuno-http` enables none of its decompression
  features. A response that carries a `Content-Encoding` reaches the caller as
  the bytes the server sent, with its `Content-Encoding` and `Content-Length`
  headers kept.
- **`http`** gives one request its own timeouts when it asks for them (#415):
  a send and a receive timeout in place of the 3 s receive timeout of
  `SYNC-O6`. reqwest does not say when the body of a request has gone out, so
  the answer must start within the sum of the two, and each later part of the
  body within the receive timeout. A wait that runs out is the transient
  failure. The uploads of `account` use 60 s and 30 s (`USER-C10`), creating a
  book request 10 s and 20 s (#457), and sign-in and sign-up 5 s and 20 s
  (#850).
- **`http`** has one GraphQL call (#371): a `POST` of the operation and its
  typed variables to `/graphql` through the request path of every other
  request, so the origin rule, the refresh after a 401, the generation rule,
  the timeouts and the "no server" state are the same. It returns the `data`
  of the answer as the type the caller names. A 2xx answer with a non-empty
  `errors` list is a failure, also when it holds a part of the data, and so
  is a 2xx body that is not the data asked for; both map to the "server
  error" code, as the failed query does in v0.4.1. The one exception is an
  `errors` entry whose `extensions.code` is `UNAUTHENTICATED` (how the api's
  GraphQL guards refuse a token, with HTTP 200): it takes the path of a 401,
  one refresh and one retry, then "unauthorized" (#650). A token an optional
  guard silently drops looks like a guest answer and is not detected.
- **`http`** has one rule for "too many requests" (#944). The api answers 429,
  or a GraphQL 200 whose error names `ThrottlerException`, before the route
  runs, so nothing was done and the request is sent again: after the longest
  `Retry-After` of the answer (also `Retry-After-short`, `-medium` and `-long`;
  seconds or a date), else after 1, 2 and 4 s, three times at most. All the
  waits of one request take 10 s together at most, its place in the line (below)
  included. A wait that would pass that is not made: the request fails at once
  and the failure carries the wait the server named, a day at most, for a caller
  that can hold (`downloads`, #945, which has its own longer patience). Sign-in,
  sign-up, MFA and the token refresh keep their own rule, and a GraphQL mutation
  and a streamed body (`send_stream`) are not repeated. Requests refused together come back 350 ms
  apart, in 10 places, which adds 3.15 s to a wait at most; a request that stops
  waiting gives its place back. A wait that would end after the deadline of the
  request is not made either. Behind a redirect only the refused hop is sent again. A 429 changes nothing in the
  reachability, also as the answer to a probe. The numbers are
  `THROTTLE_BACKOFF`, `THROTTLE_BUDGET`, `THROTTLE_GAP`, `THROTTLE_PLACES` and
  `MAX_NAMED_WAIT` in `constants.rs`. A caller that waits for all of its requests
  together asks for one send (`RequestBuilder::once`): the manifests of `downloads`
  do, since three repeats in `http` and the tries of the engine would multiply. A write that waits can be overtaken by a newer one. Whoever sends saves of one
  thing, such as the flush of the progress (#487), sends them one at a time or
  drops the older one.
- **`http`** tells "no access" apart (#946): a 403 is an `ErrorCode` of its own
  and not "validation". The api lets a guest use the book and chapter routes,
  so an expired token is answered there as a guest's, with a 403 and not a 401.
  A 403 to a request whose token has expired, or expires within 60 s, therefore
  refreshes once and sends the request again; a second 403 is "no access". The
  time is the `Date` of the answer, since the clock of the device may be the
  reason the token was old, and the device's when the answer has none. Only a
  request that changes nothing (`GET`, `HEAD`) does this: the routes that change
  something take no guest, so they answer an expired token with a 401. The one
  read by `POST` that takes a guest, `/chapters/batch/data`, has no caller here
  and would need a rule of its own. A
  refresh that is refused ends the session as after a 401, and one without an
  answer is the transient failure. Every other 403 is believed at once, one of
  a proxy included. A GraphQL answer that says `FORBIDDEN` in its errors stays
  a "server error". A 403 that is believed never falls back to the cache. One
  that could not be checked, because its refresh got no answer, counts as no
  answer, as a 401 does: a read then shows what the device already has. A
  downloaded chapter still opens. In `downloads` a 403 of the manifest is a reason of its own
  (`no_access`), which only the user tries again; a 403 of a file is not, since
  the files are in public storage.
- **There is no `sync` feature and no `downloads` feature.** Sync lives in
  `progress` (d61). The download UI is part of `book-details`, and the rules are
  edited in `settings`. v0.4.1 has no page of all downloads and d71 left it
  out; that part of d71 is replaced (2027-01-02, #985): `library` shows every
  download by book, over `downloads` and the cached books of `content` (#986).
- **Wiring.** A crate lists what it uses in its `Cargo.toml` and holds it as
  an `Arc`. Each crate has a `build()` constructor; `ffi` calls them in tier
  order, once (d39, d63). `Core` holds one typed field and one accessor per
  crate.
- **Bindings.** `ffi` has one file per crate, `crates/ffi/src/<crate>.rs`,
  named after the crate's directory with underscores (`core.rs`, `http.rs`,
  `book_details.rs`, `app_lock.rs`, `book_requests.rs`), with that crate's
  records, objects and error mapping. The app crate has one file per module,
  `crates/ffi/src/app_<module>.rs` (see [The app tier](#the-app-tier)). A task
  edits only its own crate's file. `welcome` has no file.
  Two capability and domain files have a caller in the shell:
  `crates/ffi/src/images.rs` exports the path request, with its typed
  failures, that the Coil fetcher calls (#375, #396), and
  `crates/ffi/src/account.rs` exports the watchable profile summary that the
  home and library top bars read (#415).
- **Tests.** A feature is tested against the real domain crates on an
  in-memory store with `testkit` (d63).

The generic read-through helper (network first, cache when offline) that
`content`, `account` and features with private data all need is one generic
async function in `gatuno-store` (#374). The caller supplies the fetch, the
cache read and the cache write, and the server as a `ServerPresence` (a trait of
`gatuno-core` that `Http` implements), so the helper needs no edge to `http` and
no crate of its own. The capability tier stays at seven crates.

The rule on a server that does not answer is in that helper alone (#829), and
so is the one on a server that answers "too many requests" (#973):

- A fetch that cannot connect or times out returns the cached value, marked as
  coming from the cache. A 4xx, a 5xx and any other failure is returned as it
  is: the server answered. The error of `http` stays `Transient` for a timeout,
  because a write that timed out may have reached the server.
- With nothing cached, a fetch that timed out waits for the probe the timeout
  started. The server is away: the typed offline error. It is there, and one
  route is slow: the timeout itself, for Retry. A user waits one timeout (3 s)
  for saved data, and two at most (6 s) to read "offline".
- While `http` knows the server is away, a cached value is returned at once,
  with no fetch. With nothing cached the fetch runs, because the server may be
  back.
- "Too many requests" on what the app loads on its own (`Ask::Saved`) returns
  the cached value marked as `Limited`: saved data, with the server there. So
  that it shows soon, the helper tells the fetch that something is cached, and
  the client then waits 1.5 s in all (`THROTTLE_BUDGET_BRIEF`): an answer
  within that is the answer, so nothing old flashes. With nothing cached the
  client waits as always and the error is "too many requests", never offline. A
  refresh or Retry of the user gets the error too, so the screen keeps what it
  shows and says why. Nothing repeats by itself, except the profile, which asks
  once more after a minute. A screen says the data is saved with its own words,
  and never with "offline": book details has `SavedBanner`, the requests list
  the error with its Retry, home the error of the section.
- `Ask` says how far a read goes. `Saved` is that rule, for what the app loads
  on its own. `Server` asks the server also while it is known to be away, for a
  refresh or Retry of the user, and then falls back. `ServerOnly` never falls
  back: the list of a whole-book download, the images of a chapter.
- Whoever shows saved data asks again once when the server is reachable again:
  the home, the books list, the book details, the profile and the book requests.
  What failed with a timeout is repeated then too. An error of the server is
  not. This cannot loop: only a server that failed its probe, or refused a
  connection, comes back (#814).

The cache write runs only after a fetch that succeeded.

## The app tier

A Rust app crate above the features holds everything that spans them (d67):

- the destination table: every destination, where it is mounted, and whether
  it needs a signed-in user. Features declare nothing; the app tier enforces
  the guards;
- the start destination: welcome while no server address is saved, home
  otherwise, with sign-in above home when the landing after a server change
  says so (#551);
- the locked cover, the signed-out landing and the changing-server redirect.
  Locked is a cover over every destination, not a destination, and `open`
  keeps answering under it;
- the global states every screen reacts to: offline, fatal error;
- the lock state machine: start locked, re-lock after the grace period. It
  reads its settings from `preferences` and prompts through the gate of
  `device`. It ignores a pause while the "prompt showing" value is true, so
  the prompt's own pause opens no second prompt. The `app-lock` feature is the
  settings page and the cover screen;
- the bootstrap file and the server probe (see [Startup](#startup));
- the lifecycle and network wiring (see [Signals](#signals));
- the cross-feature flows: first server set-up, sign-out, server change,
  startup recovery.

Rust decides where the app must be. The platform shell holds the back stack
and tab state, and reconciles them when Rust says the destination changed.
The shell also keeps what differs per platform: the back gesture, windows,
permissions, notification display and Workers. `ffi` contains no logic.

**The crate.** The app tier is one crate, in `crates/app`, with the package
name `gatuno-app` (lib `gatuno_app`), after its directory like every other
package (#539). There is no `gatuno-lifecycle`: the lifecycle and network
wiring is the `wiring` module of this crate, not a crate of its own, and the
app tier has no second crate.

**Modules.** The app crate has one module per flow (#539), each filled by one
task: `config` (#384), `bootstrap` (#402), `destinations` (#408), `navigation`
(#551), `global_state` (#571), `lock_state` (#429), `recovery` (#552),
`server_change_prepare` (#572), `server_change_commit` (#554), `sign_out`
(#555) and `wiring` (#588). Each has its ffi file, `app_<module>.rs`, except
`wiring`, which exports nothing.

**Navigation is one command.** Every forward navigation to another screen is
one app-crate command, `open(destination)`. The destination is a closed type
that carries its inputs: a book id, a chapter id and page, a return target.
The command is not async. It reads only values already in memory, and it
never waits on the network or the store. The answer may be another
destination, for example sign-in with a return target when a guest asks for a
guarded one. The shell pushes the answer. Back and tab switches stay in the
shell. Rust holds no route stack, no screen registry and no saved screen
state.

A change inside a screen is not an `open` call. It is a command of that
screen's object. Previous and Next chapter are no such change: each opens the
neighbour with `open`, so Back returns to the chapter read just before
(`READ-G3`, which amends `READ-C12`; #583).

**The navigation contract** has five cases. #551 states them and the shell
applies each one (#398):

- **(a) Open.** A screen asks with `open(destination)`. The shell pushes the
  destination the command answers, also when it is not the one asked for. The
  asking screen stays on the stack.
- **(b) Signed in.** When the screen object of a sign-in, sign-up or MFA
  challenge screen reports a success, that screen calls one "signed in"
  command, once, with its return target or none. The command is not async.
  Its answer is a closed value with two cases. With a return target it is
  "replace the authentication screens with" that destination, checked by the
  guard: the shell removes every authentication screen and pushes the
  destination in their place, so back does not return to them. With none it
  is "close the authentication screens": the shell removes them and shows
  what was under them. Something is always under them: the screen they were
  opened from (the settings hub after the profile card), or home when sign-in
  was forced at start (case d). This is the one case where Rust tells the
  shell to replace. It amends `AUTH-C1`: v0.4.1 always goes to home.
- **(c) Signed out.** When the auth state changes to signed out, or is signed
  out when a saved stack is restored, the shell removes every signed-in-only
  destination from every tab's stack. When the destination shown was one of
  them, the shell replaces it with the settings hub in the current tab. A
  user on a destination open to guests stays there. Nothing answers sign-in.
  See "After sign-out" in [Sign-in and sign-out](#sign-in-and-sign-out).
- **(d) Start destination.** The start destination is a watchable value:
  welcome, home, or home with sign-in above it. The shell starts on the
  current value when it has no saved stack, also when the Activity is
  recreated with no saved stack. The forced sign-in after a server change has
  one rule, the five points below:
  - The landing input (sign-in or home) comes from the server change: #554
    writes it in the marker, and the recovery of #552 copies it to the landing
    field of the bootstrap file (#402). The filesystem-only entry (#402) reads it once
    at start, and the app crate holds it in memory for the process. Nothing
    reads the file for it again.
  - The value is "home with sign-in above it" only while the held input says
    sign-in and the auth state is signed out. It becomes "home" when the auth
    state first becomes signed in, or when the user closes the sign-in screen,
    which the shell reports with the "sign-in closed" command. It never goes
    back to "home with sign-in above it" in that process, also after a later
    sign-out.
  - The acknowledge of the shell (#573) clears the landing field and the
    "shell clean-up pending" field in the file only. It does not change the
    input held in memory, so it does not change the value.
  - Stack reset. The shell resets every tab's stack only on the change from
    welcome to home, which is first set-up finished in a running app. The
    change from "home with sign-in above it" to "home" resets nothing: the
    sign-in screen was closed by the user or removed by case (b) already.
  - A server change restarts the process, so "home with sign-in above it" is
    always a value read at start and never a change in a running app. An
    Activity recreated with no saved stack shows sign-in again only when the
    user is still signed out and has not closed it.
- **(e) A saved destination that no longer decodes.** A saved back-stack entry
  whose route does not convert to a destination never reaches Rust. The shell
  drops it and shows the root of the tab it was in. No error screen shows.

**"Sign-in closed"** is the third command of the contract, beside `open` and
"signed in" (#551). It has no input and is not async. The shell calls it when
the sign-in screen that the start value put on the stack is removed (#398). A
call when the value is not "home with sign-in above it" changes nothing.

**The stacks.** Each tab has its own `NavController` and its own host, under
a root host that holds the tab area and the destinations mounted outside the
tabs (#398). The three tab controllers exist while the root host does, shown
or not, so case (c) can remove destinations from a tab that is not shown.

**Back with nothing to pop** is one host-wide rule, applied by #593: when the
screen shown is not the root of a tab and nothing is under it, the host shows
the pop fallback of #571 in its place. A screen asks the shell for back and
holds no fallback of its own.

**The error destination** is a variant of the closed type, and every
destination has a "can be shown" mark (#408). `open` answers the error
destination when the table marks the asked destination as one that cannot be
shown (#551). #571 raises the fatal error global state only.

**The global states** are the `GlobalState` value of the `global_state` module
(#571), watchable like the navigation state and kept apart from it: the offline
state (`HOME-O5`), the fatal error and the default settings detail
(`SET-C17`). Offline is the reachability of `gatuno-http` while a server
address is set; in the "no server" state it is online, so welcome shows no
banner. The fatal error is none or one `ErrorCode`, set by one app-crate entry,
`GlobalStates::raise_fatal`; the first code stays until the process ends. Its
callers are Rust-side app-tier flows that reach a state the process cannot
continue from; none exists yet, and an init error never reaches it (#564).
The entry is not exported to Kotlin: a screen cannot raise it. The state offers
the error screen (#593) the code only; Retry and a log export are not carried
until #593 decides. The pop fallback (`READ-R4`) is the value `pop_fallback()`,
home, read by the host.

**No secret is a destination input.** The MFA challenge token is kept in
memory in `gatuno-authentication` only and is never written to saved state
(#408). The challenge destination carries the return target only. After
process death the challenge screen cannot be rebuilt, and the user lands on
sign-in. This amends `AUTH-R3` and `AUTH-C8` (#407); `AUTH-G4` is `keep` for
that reason.

**The Kotlin side of a destination** is #585's. The UniFFI `Destination`
cannot be a navigation-compose route. So `:feature-api` has one
`@Serializable` Kotlin route type per destination variant, with the same
inputs, and a two-way codec between a route and the UniFFI `Destination`. The
codec is exhaustive over the variants. A route that fails to convert gives "no
destination" and no exception: that is case (e). Route fields are flat: a
primitive, a string or an enum, which navigation-compose saves and restores
with no custom `NavType`. A nested closed type, such as the return target, is
flattened into such fields in the route that carries it. So no route needs a
`typeMap`. A back-stack entry is a navigation-compose `NavBackStackEntry`
whose route is one of these types. It
is the `ViewModelStoreOwner` and the saved-state owner that the screen-state
handle uses (#587). The host (#398) and the handle build on this and define no
stack, entry type or codec of their own.

**Locked, cannot prompt.** The lock state has a third value beside locked and
unlocked (#429). It is reported when the app is locked and the gate of
`device` answers an unlock request with an outcome that says the prompt cannot
run: no screen lock, no biometrics enrolled, no sensor, unavailable. The port
returns "no biometrics enrolled" only when no prompt was shown, so it is
always a "cannot run" outcome, with the fallback on or off. The stored lock
values do not matter, readable or not. The outcomes cancelled, failed, locked
out and "no UI" keep the state locked. Busy asked the user nothing and leaves
the state as it is. The state leaves "locked, cannot
prompt" only by a later unlock request with another outcome, or by Reset.

**Reset** is a command for that state only; in any other state it fails with
a typed error. The cover shows it from the state, not from an outcome it keeps
itself (#431). Reset first runs the sign-out sequence of
[Sign-in and sign-out](#sign-in-and-sign-out) as it is, from any auth state,
with its best-effort logout call; a failed logout does not fail the reset. It
reads the result of the sequence. On "cleared" or "marked pending" it writes
the lock values as "off" through the recover entry of `preferences`, and the
state is unlocked. On "may remain" it writes nothing, returns a typed error
and the app stays locked. The cover has a "reset running" state, kept by the
screen from the confirm until the reset command returns: the Reset action is
busy, Retry and Reset take no tap, and back is swallowed (#431). Downloads,
caches, progress rows and settings stay. No path opens a signed-in session
without a passed device authentication: Reset is the only one that writes the
lock as off without it, and it signs out. This amends `LOCK-C6` and `LOCK-C9`.

**Choices that went back to their defaults** are said (#980). Recover of
`preferences` keeps a mark of its own beside the settings file before it
touches a value, when it puts the grace period or the fallback back to the
default over one it could not read or a different one. The mark outlives the
values, their key and the process. The app lock page says so and ends the
mark, once the choices are on it: with the lock on and a screen lock. The tab
area says it after an unlock, while the lock is on, and leads to that page;
answering it ends only the notice, in memory, until a choice is lost again.
The values recover writes are the same as before.

**Under the lock cover** the shell composes no screen (#431): a dialog, a
sheet or a menu is a window of its own and would lie above the cover, and a
screen that is not composed cannot be seen, focused, read or tapped. The
stacks, their ViewModels and the saved state of the screens are kept, so the
unlock looks like the end of a rotation: what a screen holds in a plain
`remember` is gone. The window is secure from `onCreate` until the app crate
says that the lock is off and the app unlocked, through `SecureWindows` of
`:feature-api`.

**A return to the app** shows nothing before the core said whether it locks.
The navigation state carries, in the same value as the cover, which lifecycle
change that cover takes into account (`CoverBasis`): the lock state machine
publishes both after it handled the change. While the lock is on, the shell
(`ReturnGate`) hides the content and the other windows of the Activity when it
stops, and holds the frames of the composition. It goes on when the state is
as of the return, and shows the windows once that state is applied. Without an
answer for one second it shows the lock cover, which a later answer replaces.
Nothing blocks the main thread. With the lock off the state says so and the
shell hides and waits for nothing.

**Flows are commands.** The app crate exposes its flows over FFI: sign out,
set the first server, start a server change. A feature's Compose screen may
call them directly, beside its own feature's use cases. It never calls another
feature. No feature crate depends on the app crate.

Why Rust: a second shell could reuse every decision. A desktop app is possible
later. It is not planned and not a requirement, so nothing is built for it
now.

## Signals

There is no event bus (d64). A crate that owns a state exposes its current
value as something a higher tier can watch:

- `session`: the auth state (signed out, or signed in as a user).
- `http`: reachability of the server.
- `preferences`: each setting.
- `account`: the profile (the guest, or the signed-in user with the last
  profile known of them) and the summary of it that a top bar shows.
- `device`: the app lifecycle, the network, "device can authenticate" and
  "prompt showing".

A late subscriber sees the current value, so nothing is missed.

**The watch type** (#370). Each value is a `tokio::sync::watch` channel behind
a small `Watch<T>` handle of the owning crate (`current()` and an async
`changed()`), so the tokio type is not public API. The only tokio feature a
crate needs for it is `sync`; the value is set with `send_replace` or
`send_if_modified`, so a late subscriber sees the current value and a change is
announced only when the value differs. `session` has two: the auth state, and a
count of sign-ins whose tokens the secret store accepted (the app crate's
sign-out module watches it to reset "clear session pending"; it holds no token).
`http`, `realtime` and `preferences` use the same shape.

**To Kotlin** (#381). UniFFI has no stream type (ADR 0002, "Events"), so a
watched value crosses as a `subscribe…(listener)` export that returns a
`Subscription`; Kotlin wraps the pair in a `Flow` with `watchFlow`
(`android-native/core`, package `com.gatuno.core.stream`). The auth state
(`Session.authState()`: signed out, or the user id and the roles, never a
token), the reachability (`Http.reachability()`), the theme choice
(`Preferences.appTheme()`), the reader values (`Preferences.readerValues()`,
#483) and the profile summary (`Account.subscribeProfileSummary`: the guest, or
signed in with the display name and the avatar URL, each of which is none until
it is known; no email, role, ban status or date) cross this way. The bridge
is `crates/ffi/src/stream.rs`. A crate's file under `crates/ffi/src/` declares
the listener interface of its value and passes its `Watch<T>` to
`Gate::subscribe`; the bridge itself does not change for a new value.

- A collector gets the current value first, also when it last changed long
  before, then the changes. Each collector has its own subscription.
- One task of the runtime of `Core` per subscription reads the watch and calls
  the listener, so calls come one at a time, in order, on a runtime thread and
  never on the thread that subscribed (one exception: a subscription made
  after the runtime stopped is told `closed` inside the subscribing call). The
  value is cloned out of the watch
  first: no lock of the bridge or of the owning crate is held during a call,
  and whoever sets the value never waits for a listener.
- The watch keeps only the newest value and so does the one-item buffer of
  the `Flow`: a slow collector misses the values in between and always gets
  the last one. An equal value can arrive twice when it changes while the
  subscription starts.
- A listener call returns at once and never calls the `Core` accessor. One
  that throws is logged as a warning, with no value in the line, and is told
  the next value all the same.
- A collector that stops cancels the subscription. `cancel` takes no lock and
  never waits, not even for a call in flight; the task is dropped and the watch
  released. Because of that, one call the task was already starting (a value
  or `closed`) may still arrive after `cancel` returned, and no second one.
  The sink of `watchFlow` drops it. Dropping the last reference to the
  `Subscription` does the same.
- When the owner of the value is dropped, or the runtime stops because `Core`
  was closed, the listener is told `closed` after the last value and the
  `Flow` completes. The watch is released before that call.
- A subscription passes the gate like a command: when the core refuses
  everything, the collector fails with the gate's `ErrorCode`. One that
  started goes on when the gate closes later.

**Who calls the entries.** `session`, `http` and `images` cannot depend on
`device`, so their lifecycle and network entries need a caller.
The app crate is that caller, in its `wiring` module (#588). It watches the
lifecycle and network values of `device` and the reachability of `http`, and
calls six entries:

- A change to background calls the pause entry of `session`.
- A change to foreground calls the "resumed" entry of `http` first and the
  resume entry of `session` second.
- A change of the network value calls the "network changed" entry of `http`.
  Changes less than 1 s apart give one call, made 1 s after the last of them.
  The "network changed" entry of `images` comes second, unless the device is left
  with no network (#878).
- Each change of reachability to reachable, the first value included, calls
  the "server is reachable again" entry of `session`, because `session` cannot
  depend on `http`. A change to unreachable calls nothing.

The wiring starts when the app crate is built and applies the current values
at once: a process that starts in the background calls the pause entry once. A
start in the foreground calls nothing, and the network value at start is not a
change, so it calls nothing either. Every wake-up to foreground calls the two
foreground entries, also when the state is the one applied last: a watch keeps
only the newest value, so a background and a foreground that follow each other
at once (a freeze, Doze) can arrive as one foreground, and both entries are
safe to repeat. Background pauses on a real transition only.
Lifecycle changes are handled one at a time, in the order they arrived. An
entry that fails is logged and does not stop the wiring. The order of the
calls and the 1 s debounce live in this module only. The stable period of
reachability stays in `http`.

Domain crates need no caller. `progress`, `downloads` and the others watch the
`device`, `session` and `http` values themselves. The lock state machine
watches the lifecycle value itself.

**Proposed:** reachability is owned by `http` and is defined as: request
outcomes, plus a probe with backoff while unreachable, and "reachable" is
reported only after it has held for a short stable period. As built (#377):

- The value is reachable until something disproves it, also with no server
  set, where no probe runs.
- Only the server origin counts. A request that cannot connect flips the value
  at once and a probe confirms. A request that times out or breaks after that,
  and a 502, 503 or 504, only trigger a probe, and the probe decides (#814): a
  server with one slow endpoint stays reachable and nobody who watches the
  value is told anything, and a server that hangs is unreachable when the
  probe has timed out, one receive timeout (3 s) after the request. A probe
  already due or running is not started over. A request has 3 s for the
  connection and the start of the answer together, so a connection that never
  opens (packets dropped on the way) ends as a timeout too. A refused
  certificate and any other status do not flip it.
- A request that timed out is `Transient`, not `Offline`. A read falls back to
  the cache on both (see the read-through helper). On a server that passes the
  probe no reload follows, since there is no reconnect.
- A refused certificate is the rustls error `InvalidCertificate`, found by
  type in the causes of the failed request, whatever its reason (unknown
  issuer, another name, expired, not valid yet, revoked, bad signature, or a
  reason of the platform verifier); it is the `Tls` error code. The text of an
  error decides nothing (#659). Every other TLS failure follows the rule of
  the first bullet: `Offline` when it happens while connecting, `Transient`
  once the connection has opened. While connecting: a server of plain HTTP at
  an https address, no common TLS version, an alert of the server during the
  handshake (also one that names a certificate), or a verifier that could not
  run. After: a TLS 1.3 server that demands a client certificate, whose
  `certificate_required` alert arrives when the answer is read (with TLS 1.2
  the same server refuses during the handshake, so `Offline`). The app has no
  client certificate and no code for "this server requires one": the user
  reads "could not reach the server" or "try again", a known imprecise
  message.
- The probe is `GET /health/liveness` with no credentials, and only a 2xx
  passes. It runs at start, when the server address is set, on "network changed" and
  on "resumed".
- While unreachable it runs after 2, 4, 8 and 16 s, then every 30 s. "Network
  changed" and "resumed" probe at once and restart these steps.
- The stable period is 2 s. A passed probe, or any answer to a request other
  than 502, 503 or 504, starts it, and a second probe at its end must pass. A
  failure to connect inside it cancels it; a timeout or a break leaves the
  answer to that second probe.
- `http` spawns the probe task when it is built, so `build()` is called inside
  the tokio runtime; the task stops when the object is dropped.

## Startup

`Core` is built once per process, off the main thread, behind one accessor
that initialises once even when an Activity and a Worker start together. The
Rust side owns the async runtime (d56).

**Proposed** order, which fixes a contradiction in #331 (recovery ran after
the store was already open):

1. The shell builds a config record (#384). It carries the directory of the
   bootstrap file, the settings file path, the store directory, the cover,
   page-cache and download directories, the log directory, the trash sibling
   of each wiped root, a candidate device id, the secret-store port (#383),
   and the biometric prompt port with the start values of `device` (#544). It
   carries no server address, no marker and no stored device id.
2. **Recovery** (#552), a function of the config record only, runs first. It
   reads the bootstrap file, opens no database and builds no crate. If a
   marker exists it performs step 8 of the server change. When it cannot
   finish, the marker and the old address stay and start fails with a typed init
   error, so the next start runs recovery again.
3. **The bootstrap entry** (#402), a filesystem-only function of the config
   record, reads the bootstrap file and returns the server address or none, the
   device id, the value of the "clear session pending" field and the landing
   input (none, sign-in or home). It opens no database and builds no crate.
4. **A pending session clear** (#555, called by the start order of #380). When
   step 3 returned "clear session pending" as pending, the session entries
   (tokens, cookies) are cleared in the secret store and the field is reset,
   before `gatuno-session` is built. The session then starts signed out. When
   that clear fails, the field stays pending and start fails with the typed
   init error "secret store unavailable", so no start restores the old
   tokens.
5. Capability crates are built, then domains, then features, then the app
   crate. `ffi` hands the address and the device id of step 3 to the `build()` of
   `gatuno-http`, and the landing input to the `build()` of the app crate,
   which holds it in memory for the process (#380; case (d) of
   [The app tier](#the-app-tier)). No domain task starts before recovery has
   returned.

**The start in `ffi`** (#380). `Core::new()` takes the config record and returns
the `Core` or a typed init error. The error is `ffi`'s own, not a shared code,
and has one variant per cause: recovery failed (with recovery's cause: storage
full, I/O error or secret store), bootstrap file unreadable, storage
unavailable, migration failed, secret store unavailable, and network
unavailable (the async runtime or the TLS client cannot be set up).

- The runtime, with its time driver, is created before step 2 and the crates are
  built inside it, so a `build()` may spawn: `session` starts its refresh
  schedule there and `http` its reachability probe. When a step fails, what was built is dropped and the
  runtime is stopped, with a 5 s bound, before the error returns.
- The log sinks are installed right after step 2, because recovery moves the log
  directory: Info, or Debug in a debug build. A recovery failure is therefore
  not in the log file.
- `gatuno-session` needs the refresh call, which `gatuno-http` implements and is
  built after it. `ffi` gives the session a port with an empty slot that answers
  "transient" (the tokens are kept) until `Core` fills it (#563).
- **What recovery does and refuses** (#552). With no marker it changes nothing
  except the trash sweep. With a marker it moves the store, cover, page-cache,
  download and log directories, each whole, to their trash siblings (a trash
  left by an interrupted wipe is deleted first; a rename that fails deletes in
  place), syncs the parent, clears the session secrets, and last rewrites the
  bootstrap file once (URL, marker cleared, the marker's landing copied to the
  landing field, "shell clean-up pending" set, "clear session pending" kept).
  Every step is idempotent, so a stop at any point is finished by the next
  start, and the new URL is never active while old data or secrets remain. A
  link is unlinked, never followed. A config record whose wiped roots are not
  absolute, not distinct from their trash, not siblings of it, or that would
  contain the bootstrap file or the settings file is refused before any
  change. A file that cannot be read, or is newer than the build, is never
  rewritten and holds no marker for recovery: step 3 reports it.
- **Recovery's failure is typed.** When a step cannot finish (storage full, an
  I/O error, the secret store unavailable) the marker and the old URL stay and
  `Core::new()` returns the init error with that cause; the next start runs
  recovery again.
- **The trash sweep** runs on a background thread after every start and never
  delays or fails recovery; what it leaves, the next start sweeps.
- **The shell clean-up value** is the "shell clean-up pending" field, read once
  after recovery and held by the app crate. The acknowledge command rewrites
  the file once (landing and shell fields cleared) and changes nothing in
  memory, so a start before the acknowledge reads the landing again.
- **One gate.** `Core` hands every `ffi` object the same gate, and every exported
  command and subscription passes it; a source-scan test fails an export that
  does not. The "changing server" state of #554 is added to the gate. The
  accessors of `Core`, `version`, the value setters of `device`, the log file
  list and the `cancel` of a subscription never refuse.

**The config record** lives in the app crate (`gatuno-app`), in its `config`
module. It cannot live in `gatuno-core`, because it holds ports whose traits are
in `gatuno-session` and `gatuno-device`. It holds no logic: each directory is a
newtype over a path, and the device id candidate is a `DeviceId`. The record
that crosses the FFI is declared in `ffi` (`crates/ffi/src/app_config.rs`) and
converted to the app crate's record. Every interface that Kotlin implements is
declared in `ffi` too, with an adapter to the Rust trait. The crates below the
app crate never see the record: `ffi` passes each `build()` the fields it
needs. On the Kotlin side `StoragePaths` (package `com.gatuno.core.config`)
builds the paths under `Context.noBackupFilesDir/gatuno`, and
`DeviceIdCandidate` derives the candidate from `ANDROID_ID`.

**Ports.** An interface that Kotlin implements is declared in `ffi`, with an
adapter to the Rust trait. The biometric prompt port is an async interface. It
travels in the config record with the start values of `device`; a later change
of a value is a call on the object of `crates/ffi/src/device.rs`. `Core` can
be built first by a Worker, with no Activity. So a port implementation never
keeps an Activity: it asks the shell's one holder of the resumed Activity at
call time and returns the outcome "no UI" when there is none (`ResumedActivityHolder`
in `:core`, registered by the application class).

The biometric prompt of the shell (#430, `SystemBiometricPrompt` in `:core`) is
the framework's `BiometricPrompt`, with strong biometrics and, when the call
allows it, the screen lock. The system draws the sheet in a window of its own,
so the shell gives it the application context: no Activity is kept, and a
rotation neither ends the sheet nor loses its answer. Each call ends with the
first outcome that comes, and only an authentication the system reports is a
success. The system ends the sheet when the user leaves the app. If it loses
one without an answer, the call fails after the app had the focus for 30
seconds, so the gate is never held for good.

How the implementations reach Rust: the shell builds the implementation (the
Keystore secret store and the biometric prompt of the shell) and puts them
in the config record, and `ffi` wraps each in an adapter and hands the Rust trait
to the crate. An implementation never calls the `Core` accessor, because it can
run while `Core` is still being built. The values `device` watches go the other
way: the shell's `DeviceValues` (lifecycle from the started Activities with the
elapsed realtime it read, the network from the connectivity callback, "device
can authenticate" again on every resume) calls the setters of the `Device`
object, which `Core` holds, and `device` counts every network change itself so
a change between two networks of the same kind is a new value. `DeviceValues`
starts in two steps (#652), because an Activity that asks for `Core` is already
started while `Core` is being built. The application class registers the count
of started Activities before any Activity starts. The accessor builds `Core`
with the lifecycle and the default network of that moment as its start values (a
network that cannot be read counts as metered, #864) and then hands the `Device`
object to `DeviceValues`, once per process, on the thread that built
`Core` and whoever asked first, a Worker or an Activity. A change that happened
during the build is reported then, with the time it happened at. An Activity
the system recreates for a configuration change (a rotation, the dark theme)
is no change of the lifecycle: the stop of its old instance is held back and
the start of its new one takes its place, and a held stop whose start never
comes counts once the main thread has handled the events of that moment. The
gate spawns
the port call on the Rust runtime, so a prompt finishes whatever happens to the
caller that asked for it.

**The bootstrap file** has one reader and one writer, the Rust app crate. The
shell never opens it. It is read once per process, in step 3. Every write is a
write to a temporary file followed by an atomic rename. Several tasks rewrite
the file, and some can run at any time. So every rewrite goes through one
in-process lock of the `bootstrap` module, held from the read to the rename,
and no caller writes the file another way. Its fields (#402):

- a version, an integer, 1 in v1.0.0;
- the server address (see below), or none;
- the device id;
- the pending-change marker: none, or the new address with the landing after
  recovery (sign-in or home);
- the landing field: none, sign-in or home. #554 writes the landing in the
  marker at confirm, and the write of recovery that clears the marker copies
  it to the landing field (#552). Step 3 reads the field once and returns it
  as the landing input;
- "shell clean-up pending": none or pending. Recovery sets it (#552) and the
  shell clears it with an acknowledge command after its clean-up (#573). It is
  in the file because recovery can run in a Worker process that dies before
  any Activity starts;
- "clear session pending": none or pending. The sign-out sequence sets it when
  the clear of the persisted tokens fails (#555). The next start honours it
  in step 4 and resets it. So does a later sign-in whose tokens are saved
  (see [Sign-in and sign-out](#sign-in-and-sign-out)).

**The acknowledge** is one call of the `bootstrap` module (#402): one atomic rewrite
sets the landing field and the "shell clean-up pending" field to none and
changes no other field. The acknowledge command of #552 is its only caller,
and the shell calls that command in #573. The call changes the file only. It
does not change the landing input that the entry returned at start, so the
screen shown is left alone.

A missing file means first start: no server and no marker. An unreadable file,
or a version above the one the app knows, fails start with a typed init error
and leaves the file untouched. A field the app does not know is kept unchanged
by every rewrite. A missing known field reads as its default.

*Format (#402).* The file is `bootstrap.json` in the directory of the config
record, one JSON object. Every field is a string, a number or `null`; there is
no Boolean field. `version` is `1` (a missing one reads as 1; `0` or anything
that is not an integer is unreadable). `server` is the address as text or
`null`. `device_id` is the id, written by the first write. `marker` is `null`
or `{"server": ..., "landing": "sign_in" | "home"}`. `landing` is `null`,
`"sign_in"` or `"home"`. `shell_cleanup` and `clear_session` are `null` or
`"pending"`. A field of the wrong type, an address that is not a server
address, or a malformed object is an unreadable file. A rewrite reads the file
first and writes nothing when it cannot: an unreadable or newer file is never
replaced (the rule of the settings file, #692). The write goes to
`bootstrap.json.tmp` beside it, is synced and renamed over it; a failure before
the rename removes the temporary file and leaves the old one. The device id is
stored by the first write and has no setter, so no rewrite changes it. The call
to read the file once is the filesystem-only entry; the typed calls are the set
and the reset of "clear session pending" (#555), the acknowledge (#552, #573)
and a general `update` that the marker write (#554) and the write of recovery
(#552) use, so all of them hold the one lock.

The higher-version rule is stricter than the settings file's (see
[Open questions](#open-questions)): the app fails start on a version above 1,
because the file holds the server address and the pending change, and
guessing them from a newer layout could send credentials to the wrong server.

**The device id.** Rust cannot read `ANDROID_ID`, so the shell supplies a
candidate, derived as v0.4.1 does: SHA-256 of `ANDROID_ID` into a UUID, or a
random v4 UUID when it is unavailable. Rust stores the candidate at the first
write of the bootstrap file. From then on it uses the stored id and ignores
the candidate.

**The server address** is the server's origin and an optional base path, such
as `https://host/api` (`ServerAddress` in `gatuno-core`). A trailing slash is
removed; a query, a fragment and user information are refused, and so is a
path segment that is empty, `.`, `..` or holds anything but letters, digits
and `-` `.` `_` `~`. `http` puts the base path before every path that starts
with `/` (an endpoint, the refresh call, the liveness probe, a relative file
path) and never adds `/api` on its own. A full URL is sent as it is.
Credentials and the device id are bound to the origin alone, so two base paths
on one origin are the same server to them. The URLs that get no bearer token
or no retry are matched on the path after the base path, which is taken off
only at a segment boundary; a URL of the origin outside the base path is
matched on its whole path.

**No server yet.** When the bootstrap file holds no address, `http` starts in a
typed "no server" state: a request fails with that state as its error and
nothing is sent. `http` has a setter for the address. First set-up calls it
after a successful probe, in the same process, and writes the address to the
bootstrap file. A later server change does not use the setter: it restarts (see
[Server change](#server-change)).

**The probe** is a function of the app crate (#402). The welcome screen
reaches it through the first set-up command, which validates, probes and
saves. The change-server form reaches it through the server-change commands
(#572). An empty or malformed URL fails with a typed "invalid URL" error
before any request is sent. It calls the liveness endpoint of the candidate
URL without changing
the server address of `http` and without credentials, and passes only on HTTP 200.
It reads the api version from the answer and refuses a server below one stated
minimum with a typed "server too old" error. The minimum is the first api
release that contains api#183, which puts the version in the liveness answer: a
number above v2.7.0. Everything else the app needs is older: the TLS broker
(api#176, v2.0.0), the broker fields, the stamps and the result per row
(api#177 and api#178, v2.6.0), and live sync that survives a refusal by the
broker (v2.6.1). Until api#183 is released the probe refuses every server, since
none tells its version. The minimum is one named constant in the `bootstrap`
module. #402 names it, with a provisional value, and #496 sets the final value
and checks the release notes against it. Device verification (#490) needs a
server of that release. The probe with the final value is checked once
on the release candidate (#497). The probe takes the minimum as an argument,
so its rule is tested for any value.

*What the probe reads (#402).* The liveness answer is a JSON object whose
`version` field is the api version as text, `major.minor.patch` with an optional
leading `v`; a pre-release or build suffix after `-` or `+` is ignored, so a
release candidate counts as its release. The answer passes only on HTTP 200 (a
204 does not). A 200 that is not a JSON object is "not a Gatuno server"; a JSON
object with no readable `version` predates the field and is "server too old".
The typed failures are: invalid URL (before any request), unreachable (no
route, refused connection, timeout, a 502, 503 or 504), not a Gatuno server
(any other status, or an answer that is not the liveness object), TLS (the
platform verifier refused the certificate) and server too old. If the api does
not carry the field yet, the author files an api issue and it blocks #496, not
#402: it does not (v2.7.0), and the issue is api#183. The probe sends the full-URL request of `http` to
`<address>/health/liveness`, so the base path is kept, and it works while
`http` has no server. It adds no credentials of its own: the origin rule of
`http` gives them only to the configured server's origin, so while `http` has
no server none are sent, and a probe of another path on the origin of the
configured server (the server change, #572) carries what the app already holds
for that origin.

*When it runs.* The api version is checked at first set-up and at a server
change only, as the risks list accepts; the minimum is not checked again at a
later start. The value of the constant is provisional (1.0.0, not above the
newest release when #402 landed) and #496 sets the final one.

Later code assumes
what that release gives (server stamps, a result per pushed row, the cursor,
the broker fields) and has no path for a server without them.

**Proposed** init contract, built in #564:

- The accessor is one suspend function, `awaitCore(context)` in `:core`
  (package `com.gatuno.core.start`). The first call builds `Core` on the IO
  dispatcher; every caller of the process gets the same answer: ready with the
  `Core`, or the typed init error. Its file is the one place outside `:testing`
  that calls `Core(...)`. Blocking on it is banned by the detekt rule
  `NoBlockingOnCoreAccessor`.
- A failed init is retried only on an explicit Retry (`retryCoreInit`, which
  the Retry button of the init-error screen calls) or in a new process. A
  failure that is not an init error (the library cannot be loaded, a Rust
  panic) is thrown to every caller and is never retried.
- The Activity keeps the system splash until the accessor answers, then shows
  the app or the init-error screen. The splash is held with no timeout: a
  start that takes long (a migration) shows the splash for as long, and only
  the accessor's answer ends it. The screen shows one string per cause and
  offers, in this order, Retry, the log export and "clear app data". It works
  with no `Core`: the export reads the log directory, whose path the shell
  built, and "clear app data" asks the system to clear the app's storage after
  a confirmation that lists what is lost.
- A Worker extends `CoreWorker` and a foreground service
  `CoreForegroundService` (both in `:app`). A Worker that gets an init error
  returns "retry with backoff". A foreground service calls `startForeground`
  before it waits.
- **Downloads in the background** (#569). `Core` builds the download `Engine`
  with the downloads object, and the `downloads` object of `ffi` holds both.
  Its commands are `run_queue` (runs until no chapter is queued or running, or
  until a stop; answers `Drained`, `Stopped`, `Busy` or `SessionChanged`, and
  what the notification it leaves says),
  `stop`, `stop_and_wait` (the shell's step 6 of the server change: it returns
  when no transfer is left), `pause_all` (the notification's Cancel), and two
  watchable values: whether the queue has work, and the counts and file
  progress of the queue for the one notification. The shell watches the first:
  when it becomes true it enqueues one unique, input-free Worker, and, while an
  Activity is visible, starts the `dataSync` foreground service and asks for
  the notification permission once per process (`DOWN-C11`). The Worker (with
  WorkManager's foreground service, typed `dataSync` in the manifest) and the
  service both call `run_queue`; one run at a time makes the second `Busy`: a
  `Busy` service leaves the shared notification to the live run. A `dataSync`
  timeout stops the run. Whoever ends a run hands over what is still `Pending`
  once the run is over, so nobody finds it busy, except after a stop by a
  sign-out or a server change. The Worker is appended to one that is finishing.
  It is enqueued as expedited work (falling back to ordinary work when the
  quota is out) so that it starts soon. It gets its foreground service only
  while the app is visible: from the background the system refuses it, expedited
  or not, and the run is an ordinary Worker with an ordinary notification, which
  it removes itself (#762). The service start from the Activity is caught when
  the system refuses it, in which case the Worker runs. The queue value is
  `Pending` (a
  chapter ready or running: run now), `HeldByConnection` or `HeldByNetwork` (no
  chapter ready, one waits for the server or for the unmetered network its rule
  asks for) or `Idle`. Held chapters do not keep a foreground service up; who
  lets them go is the next item. Every `QueueEnd` is mapped in the
  Worker: after `SessionChanged` it runs the queue of whoever is there now, at
  once, and the rest succeed. `:device-tests` checks this against the system.
- **What the downloads notice with no run live** (#852). A run gates the queue
  while it lives; `Engine::follow`, which `ffi` starts with the object, does what
  is left, under the same rules (`application/gate.rs`). It never runs the queue:
  it only changes records, and the queue value then asks the shell for a run.
  - *Held chapters, process alive* (`DOWN-C13`, `DOWN-O3`). It wakes on a change
    of the server, the rules, the network or the user, and lets go of what may
    go; the only probe is the one of `http`, and the only timer is that of the
    pauses below. A chapter whose rule is relaxed while the server is away
    changes its cause and is not ready in between. With no network at all the
    rule lets nothing go (`Verdict::Undecided`), or a chapter would start each
    time mobile data drops.
  - *Held chapters, process gone.* The shell keeps one unique work per cause:
    `downloads-held` waits for a connection (`CONNECTED`, roaming included, since
    the rules know only metered and unmetered) and `downloads-held-unmetered` for
    an unmetered network (`UNMETERED`, the same capability `device` reads). No
    constraint stands for the server, so the Worker of a held work that finds
    the queue still held for its cause leaves a new work behind it: after 30
    seconds, then twice as long each time, up to 5 hours. It does not answer
    "retry": WorkManager can then cancel the next job of the work and count it as
    scheduled, when anything else is enqueued or cancelled as the run ends, and
    the chapters stayed held until the app was opened (#864). A failed init and
    a queue that keeps filling up leave a later work too, under the name
    `downloads-queue-again`, so that nothing enqueued to run now waits behind it.
    These are the earliest times: the system may leave a work that is due waiting
    for others, up to half an hour. A work that waits is kept when the queue goes
    on and is held again, and is cancelled when the queue is idle. At most one
    more waits behind one that runs. A held work that finds another run live
    learned nothing of its cause and leaves the notification alone. It comes back
    with waits that grow too, and gives way to one with the first wait when the
    queue is next held (#864).
  - *No loop between held and starting, when the server is away.* The server
    seems to answer in a new process until the first check, so with every
    chapter held both the run and `follow` wait for that check
    (`Reach::settled`, one timeout at most), and the reconcile of a run leaves a
    held chapter held. A short run that lets nothing go changes no value,
    enqueues nothing and shows no notification: the summary says how many
    chapters are held, and those do not count as active.
  - *A pause when another host is away* (#864). Images can be on a host that is
    not the server. Its failures say nothing of the server and do not feed the
    reachability, so a chapter that waits for such a host would be let go at
    once, plan and fail again, without end. It is held by the connection too,
    and goes on after a pause: 30 seconds, then twice as long each time in a
    row, up to one hour (`Limits::host_pause`). A file that arrives starts them
    over. The pauses are of a chapter of a user and live in memory
    (`application/pauses.rs`); `follow` waits for the next one to pass, so no
    run, no service and no notification is kept up for it. A failure while the
    server is away gives no pause, and any change of the reachability lifts them
    all, so a chapter that waited for its own server goes on as soon as that is
    back. A chapter the user resumes starts at once. With the process gone the
    held work above does the same with its waits.
  - *A hold after "too many requests"* (`DOWN-C22`, #945). A limit counts all
    requests of the device, so one that is refused, of a manifest or of a file,
    holds the whole engine (`application/hold.rs`): nothing is asked for until
    the wait the server named is over, or 10 s, and what is in transfer goes on.
    Requests that were on their way together count as one refusal, with the
    longest of their waits. A wait that follows another with nothing let through
    in between is twice as long at least. None is over 60 s, whatever the server
    names (`Limits::hold`). An answer that is no 429, also an error, ends the
    growth; no answer says nothing. Neither does a wait that ended more than a
    minute ago. The request then goes out again inside the
    same try, after the session and the network rule were asked again, so no try
    is spent and no chapter fails for it.
  - *What a hold shows.* No state and no reason is added. A chapter that did not
    start stays queued, and one that did stays running with its percent. They are
    not held by the connection: that would end the run and its foreground service,
    which the system may not let start again from the background, for a wait of a
    minute at most. A pause, a delete, a cancel and a sign-out act at once.
  - *A server that never lets through* is given up after 10 waits in a row
    (`Limits::hold_waits`), which is about 8 minutes. At the next refusal the
    whole queue, not only the four chapters that asked, waits for the connection
    with the pauses of a host that is away (30 seconds, doubling up to one hour,
    and never shorter than the wait). The run and the service end, and no chapter
    fails. Each later run asks with four chapters at most and ends again at the
    first refusal, until an answer is no 429. The count of the waits is forgotten
    two hours after the last one.
  - *Where a hold lives.* In memory, with the engine and not with a run: the next
    run sits the rest out. A new process finds the limit out with its first
    requests. The list of a check of new chapters or of a whole book is not of the
    engine and keeps the rule of `http`.
  - *Lost files* (`DOWN-C21`). `Downloads::check_files` compares every done record
    of every owner with the disk at each start, on a blocking thread, in pages of
    50 records; it holds no lock while it reads the files, deletes nothing, and
    looks at a record again under the lock of the writers before it pauses it, so
    it can run beside a run, a delete or a download. Nothing waits for it: until
    it is over each read of a done record checks the files of that record
    (`application/seen.rs`), and a request acts on what the read showed.
- **A file that was cut off** (`DOWN-G2`, #897). A run that starts with the app
  closed has the time of an ordinary Worker, so a large file ends only when each
  run goes on from the bytes the last one saved.
  - *What is saved.* A file of 1 MiB or more keeps its bytes in
    `.partial/<chapter>.part` of the download directory, with a note beside it
    (`<chapter>.json`) of the version they are of: the name of the file, a hash of
    its address, its length, and a strong `ETag`, or a `Last-Modified` older than
    the `Date` of the answer when there is no `ETag`. With none of them, with a
    compressed answer or with no `Content-Length` nothing is saved. A smaller file
    starts again: a page takes about as long as the request for its rest. The
    store has no part in it.
  - *What counts as saved.* Only the bytes the note counts, never the length of the
    file: after a power cut a file system may have the length and not the blocks,
    which read as zeros. The bytes are synced first and noted then, every 4 MiB and
    when the transfer lets go of the file, so a killed process loses at most what
    came after the last note. The note is replaced by a rename and its directory
    synced. A deleted note may come back with a power cut, so the directory is
    synced before a file that may be gone on from starts, and any other file has a
    name no note gives; a delete syncs nothing. A finished file is synced before its rename and so before the record
    says anything of it, small ones too: one sync for a page.
  - *Never a mix.* The rest is asked for with `Range` and `If-Range`, and the
    answer is used only when it repeats the validator, starts where the bytes end
    and names the same total. The check is ours and not only the storage's:
    RustFS before 1.1.0 answers with the range of whatever version it has now. A
    whole answer that names another version is written from the start; one of the
    same version, or that names none, is written beside the saved bytes and only
    counts when it is longer. After any other answer the whole file is asked for,
    in the same try.
  - *A page in place of the file.* A captive portal or a proxy answers 200 with a
    page of its own. `text/html` and `application/xhtml+xml` are never a file, nor
    is another text, JSON, XML or a PDF for an image; no type, or
    `application/octet-stream`, which the api stores documents with, is accepted.
    The first bytes of a document must be those of a PDF or an EPUB, as the reader
    asks, since it has no size in the manifest. What is refused is not written and
    the saved bytes stay. After the tries of a file the chapter fails as a server
    error, so nothing loops, and a retry goes on once the portal is gone. An image
    with no size and no type that tells is taken as it comes.
  - *A server that fails on ranges.* After two error statuses in a row in answer to
    the request for the rest, the next try asks for the whole file, so the chapter
    can end. A 429, a time-out, a cut or a refused connection says nothing of ranges and
    is not counted, and a valid 206 sets the count back: a host that hangs on
    ranges fails the chapter with its bytes kept. The whole file is written beside
    the saved bytes (`<chapter>.next`), which stay until it is longer: the note
    names its file, so its rename puts the new one in the place of the old. Until
    then both are on the disk and the free space must hold both, or the try fails
    and the saved bytes stay.
  - *Tries.* A file has three. One that brings 1 MiB more than any before it
    gives it three more, so a file ends over a connection that keeps breaking and
    a server that cuts every answer after a few bytes is given up on. Any saved
    progress also starts the pauses of a host that is away over (#864).
  - *Whose it is.* The bytes are the chapter's, as its files are: every user who has
    the chapter goes on from them, a delete by the last one takes them, and the
    start of a run deletes those of a chapter nobody has or that is done, and
    a file its note does not name. The free space must hold only what is missing.
- **What the result notification counts** (`DOWN-C10`, #826). Rust counts the
  chapters that ended, done or failed, each once with its last end, and
  `run_queue` answers the text to show: nothing, N downloaded, or N of M
  failed. For these counts a run lasts until the queue ends, which is when no
  chapter is queued, held or running; v0.4.1 grouped its files the same way.
  - The Worker, the service and the short runs of a held queue are parts of one
    run: a part that ends with chapters left, by the time limit or a hold,
    leaves nothing to tell, and the one that ends the queue counts for all.
  - A chapter added before the queue ends is counted with the rest. One queued
    after it ended is of a new run, also when no part was live as it ended.
  - A Cancel ends the queue by pausing it. What ended before it is told; when
    nothing did, no notification is left (v0.4.1 counted the cancelled files as
    downloaded). A paused chapter is counted by the run that ends it.
  - A failed chapter that is tried again in the run counts with its new end. A
    chapter deleted during the run still counts: the run did download it.
  - A change of session drops the counts and tells nothing: they are of the user
    who left. The next user, and the same one signed in again, start from none.
  - The counts are in memory. After a process death the run that goes on counts
    what ends from then on, as v0.4.1 did.
- **Automatic download of new chapters** (#570). The `downloads` object holds
  one more crate object, `AutoDownload`. The per-book value (`DOWN-C14`) is a
  row of `downloads_auto` of the owner (migration 3), with the chapters seen in
  `downloads_seen`; both are in the store directory, so a sign-out keeps them
  and a server change wipes them with it: the new process starts with no book
  on, and the shell, which applies the periodic value at every start, cancels
  the work. A turn-on has a number that is never reused, so a check that read a
  book before it was turned off, or off and on again, finds the book stale and
  writes nothing. A check lists up to 50 books per GraphQL request, the least
  recently checked first, through `Http::graphql_partial`, which returns the
  `data` beside `errors`: a book whose `chapters` did not resolve is left out
  like a book the server did not return, and the others are used. A new ready
  chapter is queued with its book given (its rows may not be in `content` yet)
  and then recorded, so a failure in between leaves it new; a chapter with a
  record is only recorded. The crate follows the lifecycle of `device` and the
  reachability of `http` itself: it checks at start, on foreground and when the
  server is reachable again, unless a check started in the last hour; an
  unreachable server does nothing and does not count as tried. The periodic
  Worker calls `check_new_chapters` (8 minute budget, no hour rule, nothing when
  signed out or with no server); `stop` and `stop_check` end a check before its
  next book. One full check runs at a time, but it holds the others off for one
  request only, so a book turned on meanwhile takes its baseline after the
  request that runs, not after the check (#772). A check notes an `Intent` for
  each of its books as it starts, as "Download all" does (below): the cancel of
  the notification, or a pause or a delete of the book, stops what it has not
  queued yet, and those chapters stay new for the next check (#864). The shell
  follows the value `subscribe_periodic_check` and schedules one unique periodic work every 6
  hours on a connected network while it is `Needed`, and cancels it when it is
  `NotNeeded`. WorkManager can lose the job of that work, so each time the app is
  opened the shell updates the work, which makes the job anew and keeps its time
  (#888). The rule of a book type is read from the cache of `content`, or
  from the record of the chapter when `content` does not have it.
- **Download actions of the book details** (#464). They are commands of the
  screen object of `book-details`, which stores nothing of them. A command names
  the action it showed (download, pause, resume, retry, delete), so a repeated
  tap does nothing and never the opposite; it changes memory and hands an order
  to one task of the screen, which carries the orders out one after the other on
  a blocking thread. An order that was given is the user's: it is carried out
  also when the screen closes, and it stops at the first chapter it reaches
  after the session it was given in ended; the chapter it has reached is read
  and written as the owner that asked. "Download all" lists the chapters of the
  server beside that task, so a pause does not wait for the pages. What starts
  downloads carries an `Intent`, kept in `Downloads` for the whole process: a
  delete or a pause of the book, from any screen, and the cancel of the
  notification stop every one about it at the moment they are asked for, whether
  its list is still being read or its records are being written, and a chapter
  deleted meanwhile is left out. The other way round, what starts downloads
  waits until every pause and delete asked for before it, from any screen, is
  carried out (`Intent::after_stops`, #864): a book deleted and downloaded again
  right away ends up downloaded. `Downloads::apply_each` goes on past a chapter
  that fails and tells the watchers once. A chapter that is ready is shown as
  waiting for the connection while the server is out of reach, also before a run
  of the queue has stored that. A delete is described (chapters and bytes) and
  never confirmed by the core; the bytes are those of the user's records, and
  files another account holds too stay on the disk.
- **A queue is of a user** (#761). A record of `gatuno-downloads` has an `owner`
  column (the word `guest` or the user id, as the progress crate keys its rows;
  migration 2, rows from before it are the guest's). New records take the user
  of the session; `get`, `of_book`, `all`, `remove`, the summaries, the totals,
  the reading side and the engine see the records of the current user only, so
  another user's queue is neither run nor counted nor read, and is there again
  when that user is back. The reconcile of the start reads every owner's
  records, so it does not sweep their files as left over. A chapter has one
  record per owner (#765, migration 4: `UNIQUE (owner, chapter_id)`, the files
  of a record hang off its `seq`); the files on disk are the chapter's, shared
  by those records, and a delete removes them only when no owner has a record
  left. An owner who queues a chapter another one finished takes those files
  when the manifest the server gives them now names the same files and states
  the same size for each, and the disk still has them (#776); with a size
  missing or different every file is fetched. When a record of another owner has
  a finished file under a name of the plan that is not the same file (another
  path of the address, or another stated size), the whole plan goes into a folder
  of its own (`v2/`, `v3/`) inside the directory of the chapter, so that no
  download overwrites another's, and a delete removes the files only its record
  named (#983). The manifest is always asked for
  under the session of the owner of the record, so a chapter the server refuses
  to one user is not given to them from the files of another. The cover of a
  book is pinned with the key `download:<owner>` (#766), and the reconcile lets
  the one `download` key of the releases before go, for the books that have a
  record (a book with none keeps its old pin: the pin port has no way to list
  the books of a key). The engine wakes on a change of the authentication state
  (`Scopes::watch`) and ends a run whose user left (`SessionChanged` for the
  shell); the watchable values of the ffi follow the same change.
- Callbacks passed in the config record never call the accessor. A test in
  `:core` finds every Kotlin implementation of an interface of the record and
  fails when a file of its package names the accessor.

**Log files leave the app through one provider** (#564): `LogFileProvider` in
the manifest of `:app`, a `FileProvider` subclass with the authority
`<applicationId>.logs`, not exported, whose paths file names the log directory
only. `LogFileIntents` in `:core` (package `com.gatuno.core.logs`) builds the
content URI of a log file, the share intent and the view intent, each with the
read grant and no write grant, and refuses a file outside the log directory
with a typed result. The init-error screen and the log export of settings
(#425) both use it, so no second provider for log files exists.

## Storage and wipe

| Location | Holds | On a server change | On sign-out |
| --- | --- | --- | --- |
| Bootstrap file (app tier) | server address, marker, device id | kept, rewritten | kept |
| Settings file (`preferences`) | reader, theme, sensitive-content flag, download rules | kept | kept |
| Protected settings (`preferences`, in the secret store) | app lock: enabled, grace period, device-credential fallback | kept | kept |
| Store directory | every SQLite file | wiped | kept, except the cached profile row, the cached tag and author lists, the cached books no download pins and the saved book requests |
| Cover, page cache and download directories | images and chapters | wiped | kept |
| Log directory | the log files | wiped | kept |
| Session secrets (`session`, in the secret store) | tokens, cookies | cleared | cleared |

- **The wipe moves whole directories** to a trash directory and deletes them
  in the background. There are no wipe hooks and no Rust `Feature` trait
  (d55, d65).
- **Server-scoped data lives only in the wiped locations** and the secret
  store. One test seeds data in every crate, changes server and asserts that
  only the two kept files survive.
- **Sign-out keeps the data**, as v0.4.1 does (d9b). Rows are keyed by
  (user, chapter), so a second user does not see the first user's progress.
  The cached profile row, the cached tag and author lists and the cached books no
  download pins are the parts of the store that sign-out removes: the sequence
  calls the clear of `account` (`USER-C14`) and of the lists and the unreferenced
  books of `content` (#555).
- **The saved book requests are deleted by their own crate** (#457), not by the
  sequence: `book-requests` follows the session, and every read and write of its
  table first deletes the rows of a session that is over, under the lock of the
  store. So a read that comes before the task that follows the session has run
  finds nothing of the user before. A start with no user, or another one, deletes
  what a sign-out cut short left.
- **The log directory is a wiped root** (#552). It moves to the trash with the
  others, so a log export after a server change carries no line about the old
  server. `logging` is built after recovery and starts a new file.
- **The settings file has a version** (#420): an integer `version` field, 1 in
  v1.0.0. A field or a value that the build does not know reads as the default
  and is kept unchanged when the file is rewritten. A file with a higher
  version than the build knows is read by the same rule, and its version is
  not lowered. The bootstrap file treats a higher version differently (see
  [Startup](#startup)); whether the two files keep two rules is in
  [Open questions](#open-questions).
- **A settings file that cannot be read is never overwritten** (#692). A
  missing file is an empty document. A file that exists but cannot be read
  (not "not found") also gives the defaults, but the first write reads it again
  first: if it still fails, the write is refused with `FileUnreadable` (crossing
  as `PreferencesError.FileUnreadable`, shown as a message on the screen that
  wrote, never as a code), and once it reads, its values are loaded and
  published and the write is applied on top of them. A file that reads but is
  not a JSON object is corrupt: it gives the defaults, and its text is copied
  to `settings.json.corrupt` (one copy, replaced by the next) before the first
  write replaces it; a failure of that copy refuses the write.
- **The reader values are the `reader` group of the settings file** (#483):
  the reader theme, font family, alignment, font size, line height, letter and
  word spacing, line width, "suppress italics" and the reading ruler. A choice
  is a name and a number is an integer in the unit of its type, since the
  workspace lints forbid floats: the font size in dp, the line height in
  tenths (18 is 1.8), the two spacings in hundredths of an em, and the line
  width as `"off"` or a width in `ch`. The limits, the step and the default of
  each number are in one place, `domain/reader.rs` of the crate. A read never
  fails: a missing key, a name the build does not know and a value of the wrong
  JSON type read as the default, an integer out of range reads as the nearest
  limit, and one between two steps as the step below it. A write stores only
  the keys whose value changed, so a value the build reads as something else
  stays in the file until the user changes that setting. A step at a limit
  and a command for the state the value already has write nothing.
- **The dyslexia preset keeps a snapshot in the file** (`READ-C21`): the
  `dyslexia_snapshot` object of the `reader` group holds the values the preset
  replaced, and is present exactly while the preset is on. The font size is
  not in it, because the preset never touches the font size. Turning the
  preset off restores the snapshot and removes the object, in the same write.
- **Kotlin gets the reader values as one record** and never holds a limit:
  each stepped number crosses as a `StepperValue`, a plain integer with its
  unit (a closed enum) and "at the lower limit", "between" or "at the upper
  limit", and every write of a number is a step command. The numbers are not
  value classes: they only travel outbound, which is the exception recorded
  in the addendum of ADR 0002. The types Kotlin would confuse with its own
  cross under a longer name: `AppTheme` for the theme choice, and
  `ReaderFontFamily` and `ReaderTextAlignment`. A write command answers
  `PreferencesError`, the crate's own error, which wraps a shared code when
  the gate refuses.
- **The write commands apply in the order they were called.** A command is
  queued when it is called, before its first await, and one task of the
  runtime of `Core` runs the queue one write at a time on a blocking thread.
  Two quick taps are therefore never stored the other way round, and a
  caller that leaves does not undo its write.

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
amends `LOCK-C9`: v0.4.1 falls back to "off". The way out is decided (#420,
#429). After a Keystore invalidation followed by a passed device
authentication, recover rewrites under a fresh key the values the user had
where they are readable, and otherwise lock on with the default grace period
(60 s) and the default fallback (allowed). That path never writes the lock as
off. When the prompt cannot run, the Reset of the cover signs out and writes
the lock as off (see [The app tier](#the-app-tier)). Reset is the only path
that writes "off" without authentication.

`preferences` reports a read of a protected value as one of four results: the
value, missing (the default), unreadable for now (the store failed in a way
that may pass: nothing is rewritten or deleted and the next read asks again)
and key gone (the key is invalidated, or the stored bytes cannot be parsed).
For the lock, both unreadable results read as "still locked", a state apart
from "on", so the app tier keeps the app locked and can tell the cause. After a
key is gone each of the three values is read by itself. The recover call
replaces the three values with the values its caller gives; the crate never
calls it by itself and holds no rule for the values. It is all or nothing for
whoever reads: a mark file beside the settings file is made before the first
entry is touched and removed after the last one is stored, and while it is
there the switch reads as "key gone", in a later process too. The values are
written over; the entries are deleted, with their key, only when that fails and
the key is gone, the replacement before did not end either, or the lock is
turned off. So one failure that passes costs an unlock nothing that could be
read, and a key that never works again holds up neither the unlock nor the
reset. While the mark is there a write of one value is refused as with a lost
key.

## Server change

A server change restarts the process, and the wipe runs only in startup
recovery, with nothing else running (d49). Owner per step:

| Step | What | Owner |
| --- | --- | --- |
| 1 | Probe the new server; a wrong URL or a server below the minimum api changes nothing | app crate |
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
  restart: after a successful probe the app crate writes the address to the
  bootstrap file and calls the address setter of `http`.
- A guest lands on home after a change, not on sign-in.

A deliberate parity break: v0.4.1 keeps the session and the progress rows
across a server change. `SET-C6` is amended.

### Addendum: the relaunch spike (#553)

Run on 2026-12-25. **Pass**: the app relaunches and exits in one process, with
the downloads service running and Workers running and pending, and the result of
the cancel awaited before the exit. Step 7 (#573) therefore relaunches and
exits; exit without relaunch stays the fallback, not the rule. The relaunch
works while the app is on screen. In the background the system blocks it and
only the exit happens.

| API level | Result | Image |
| --- | --- | --- |
| 34 (minSdk) | pass | emulator, Android 14, `google_apis`, x86_64 |
| 35 | pass | emulator, Android 15, `google_apis`, x86_64 (the shared AVD, not asked for by the rule) |
| 37.2, the newest non-preview level in the pinned nixpkgs | pass | emulator, Android 17, `google_apis_ps16k`, x86_64, 16 KB pages |

Levels 36, 36.1, 37.0 and 37.1 and physical devices were not run. The app
targets API 36; a higher target can bring other rules.

**The calls.** Step 6 is `cancelDownloads` of the shell as it is today:
`cancelUniqueWork(name).await()` for each unique work, `stopService`, then
`Downloads.stopAndWait()`. The spike put it in a `withTimeoutOrNull` of 5 s.
Step 7 is one block on the main thread, with nothing that suspends in it:

```kotlin
context.startActivity(
    Intent.makeRestartActivityTask(ComponentName(context, MainActivity::class.java)),
)
Runtime.getRuntime().exit(0)
```

`context` is the application context. `Process.killProcess(Process.myPid())` in
place of `exit(0)` gave the same result at 34 and 37.2; `exit(0)` is preferred because the
system records it as `EXIT_SELF` and not as a signal. No alarm, `PendingIntent`,
helper process or delay is needed.

**What was observed**, 5 runs of each case per level, the same on every level
unless a level is named. The debug build of the app ran, with the real `Core`,
a real download held by a fake server in `DownloadsForegroundService`, one
Worker running, one Worker pending and a second Activity on the back stack:

| Case | Relaunch | Notes |
| --- | --- | --- |
| Activity on screen | yes, in every run | `BAL_ALLOW_VISIBLE_WINDOW`; the new Activity is resumed 0.4 to 1.4 s after the call |
| Activity on screen, no cancel before the exit (what a step 6 that reaches its bound leaves) | yes, in every run | see "Without the cancel" |
| App sent to the background with Home, 2 s before the call, and 25 s before it (25 s at 34 and 37.2 only) | no, blocked in every run | `BAL_BLOCK`; `startActivity` returns normally and throws nothing, so the app cannot tell; the process exits and stays gone |
| Screen turned off, about 7 s before the call | blocked, but the app starts by itself when the device is unlocked | the task is still the top one |
| Screen turned off, about 5 s before the call (a Worker, no service) | yes, behind the lock screen | `BAL_ALLOW_GRACE_PERIOD`: the system allows it for some seconds after an Activity started |

- **Process.** The event log has one `am_proc_died` of the old pid and, after
  it, one `am_proc_start` with a new pid under the same process name. Sampling
  the process list through each run never showed two. No Activity was created
  in the old process after the call, and the app logged no crash.
- **Service and notification.** Both are gone before the exit. Neither comes
  back.
- **Workers.** The running one is cancelled and the pending one is removed;
  no job is left in the JobScheduler, and none comes back. The whole of step 6
  took 20 to 250 ms, far below its bound.
- **Back stack and saved state.** The new task holds `MainActivity` alone, and
  its saved state is null. A blocked relaunch clears the old stack too: the
  next start from the launcher icon had one `MainActivity` and no saved state,
  while the same start after a plain process kill (compared at 34 and 35)
  restored the second Activity with its state. So `startActivity` is called also when the app is not on
  screen.
- **Without the cancel.** The system removes the service and its notification
  with the process, but the unfinished Workers survive: WorkManager schedules
  them again in the new process ("Found unfinished work, scheduling it"). A
  step 6 that reaches its bound therefore relies on the clean-up at the next
  Activity start (#573).

**Not covered.** `Core` was not in the "changing server" state, which does not
exist yet. `Downloads.stopAndWait()` passes the gate that the state closes, so
as it is written it would be refused in step 6; #554 and #573 have to let it
through or stop the engine another way. The wipe of step 8 was imitated by
deleting the data of `Core` at the start of the new process.

## Sign-in and sign-out

**Sign-in** stores the tokens and changes the auth state. Nothing else is
ordered: `progress` reacts to the state and pulls (d70).

**The MFA challenge.** A pending challenge does not outlive its screen. The
screen-state handle closes the challenge object when its back-stack entry is
removed, and closing it clears the pending challenge. A configuration change
does not close the object, so a rotation keeps the challenge (#411). On an
expired challenge the challenge screen asks the shell for back once and shows
no message itself. The sign-in screen under it shows the message once, from a
one-shot notice that `gatuno-authentication` holds in memory (#411, #412).

**Guest rows** are adopted inside the pull, in the same transaction that
stores the pulled rows. A guest row is adopted only for a chapter where the
account has no row, on the server or locally; otherwise it is dropped. Until
the first successful pull, a signed-in user reads through to a guest row when
they have no row of their own. A failed pull leaves the guest rows for the
next one (d51, d70).

**Sign-out** is a direct, ordered sequence in the app crate. Every request
captures (generation, user id) when it starts, and the HTTP and MQTT adapters
drop a result from an older generation. No write falls back to "the current
user" (d50).

The order (#555). The stored tokens are cleared and the generation is bumped
before any network teardown, so a late token refresh, a teardown that hangs or
a process stop cannot sign the user back in. Before step 1 the sequence reads
the scope of every domain that cancels work (`progress`, and the download
engine when `Core` builds one) and holds the values: a scope read after the
bump is already the new one, and a cancel with it stops nothing.

1. Set the auth state to signed out, so no new authenticated request starts.
2. In one step: take the tokens out of the session, clear the persisted copy
   and bump the generation. Steps 1 and 2 run with no await between them and
   wait on no network and no other crate. A failed clear of the persisted copy
   is tried once more. When it fails again, the sequence sets the "clear
   session pending" field of the bootstrap file (see [Startup](#startup)) and
   goes on: the session in memory stays signed out, steps 3 and 4 still run,
   and the command returns "marked pending" after them. When the write of the
   field fails as well, steps 3 and 4 still run and the command returns "may
   remain".
3. Disconnect realtime, cancel sync with the scopes held from before the bump
   and clear the cached profile, the cached tag and author lists and the cached
   books that no download pins. Each of the calls waits 2 s at most, all at the
   same time, and the sequence goes on when one fails or runs out of time. Each
   wipe is tried twice inside its bound; one that still fails, or runs out of
   time, sets the wipe-pending marker (a file beside the bootstrap file), and
   the next start runs the three wipes again, once the stores are open and
   before anything reads them. The marker is best effort: it is a plain file, and if it cannot be written the next start has nothing to honour. The start order is recovery, then the sign-out start step (which clears the session entries a pending field names, whatever recovery did), then the wipes the marker names.
4. Call logout (`GET /auth/logout`) with the detached tokens, 5 s at most, best
   effort. Only the access token and the refresh token the session held are sent,
   and only to the server that issued them. The api refuses an expired access
   token here (gatuno-manga/api#168), which most sign-outs after a pause would
   have, so on that 401 the detached refresh token is exchanged once and logout
   is sent with the new pair, which is stored nowhere. All of it is inside the
   5 s (#977; before it, nothing was refreshed and the session stayed open on the
   server).

The sequence runs from any auth state, because the lock reset of #429 can run
it for a guest and again after a reset that failed. On a session already
signed out, step 2 still clears the persisted session entries, with the same
second try and the same "clear session pending" rule. Step 3 runs as usual.
Step 4 sends no logout request, because there is no detached token. Two runs
at once are serialised: the second starts step 1 after the first has
returned.

The command returns one result of a closed type, after step 4: "cleared" (no
session entry is stored), "marked pending" (the clear failed and the bootstrap
field is set) or "may remain" (the clear failed and the field could not be
set). The secret-store error behind the last two is logged with its typed code
and is not shown to the user: the session is signed out in memory and the next
start clears. So the Logout button of #574 shows nothing for any of the three.

A later sign-in overwrites the old entries. When `session` reports the tokens
of a sign-in as saved while the field is pending in this process, the
`sign_out` module resets the field, so the next cold start does not clear the
new session; when that write fails it is logged and the field stays pending. A
run that ends "cleared" resets a field this process had set. At start, with the
field pending, the start step of the module clears the session entries of the
secret store and resets the field before `session` is built, so the session
starts signed out; when the clear fails the field stays pending and the start
fails with the typed init error (secret store unavailable), so no start
restores the old tokens. A field that is none clears nothing.

An operation that began at the old generation can register in `progress` just
after the cancel, because `begin()` reads the scope and registers in two steps.
Its writes are `Stale` and its requests carry the old scope, so nothing it does
is stored or shown; it may read a late response.

**The cached lists and books.** The server filters the tag and author lists, and
the books it returns, by the sensitive-content weight of the signed-in user, so
sign-out and a change of user (another user's tokens saved with no sign-out
between) delete the `content_tag_list`, `content_author_list` and
`content_list_loads` rows, and the cached books with their chapters and
manifests, except the books whose cover a download pins (the user saved those on
purpose). Pins are per book: a book pinned by one user stays for every user who
has it, and only each of them reads their own copy. The books go as the eviction of stale books does: the cover first
through `images`, which refuses a pinned one, then the row, with the chapters
following through their foreign keys (`BOOK-G4`, `BOOK-O6`). A book that is not
pinned and cannot be removed fails the wipe, so the marker is set. The wipes of
the lists and of the books spare the user of the session at that moment (the guest
after a sign-out), so a wipe that is owed start after start does not empty the
cache of whoever signed in since. The cover file is shared, so one of a book both
had is downloaded again.

**The wipe is not what keeps a cache private** (#804). It runs after the auth
state changed, it may be slow or fail, and it leaves the books a download pins.
So every cached row of `content` has an `owner` (the word `guest` or the user id,
as in `progress` and `downloads`), and every read, by list or by id, answers with
the rows of the user of the session only. A request answered from the cache after
its user left is the typed offline miss. The owner is stored, so a restart changes
nothing; it is the user and not the generation, so the same user reads offline
after a restart and after a token refresh. The reads take the user from the auth
state, never from `Session::scope()`, whose lock can wait on a Keystore write.
Migration 5 of the crate dropped the rows from before, which did not say whose
they were.

When `Core` builds the download engine its cancel joins step 3 with the scope
held from before the bump; `Engine::run` returns only after its transfer tasks
are gone, so once a cancelled run has returned no transfer writes, and the books
wipe cannot race one.

A refresh token rotated by a refresh that answers after the sign-out is dropped
with that answer, so logout sends the old refresh cookie and the server session
may live until it expires. This limit is accepted.

A "session ended" report from `session` runs the same sequence. So does the
Reset of the lock cover (#429; see [The app tier](#the-app-tier)). It is the
one sign-out path of the app.

**Cancel and generation capture in `progress`** (#592). The crate has one
scope value, (generation, user id), read from `session` when an operation
starts; a guest gets a scope with the guest key. Every write takes a scope and
writes only rows of that user id. A write whose scope has an older generation
than the session's stores nothing and returns a typed "stale" result; the
check and the write are one store transaction. An operation registers under
its scope. One cancel call for a scope stops every operation registered under
it and returns without waiting for the network or for the operations to end.
The sign-out during a pull is tested in #548.

**Proposed:** the sync single-flight is keyed by that scope, so a second user
cannot join the first user's cancelled run (#568).

**After sign-out** the app lands as #551 states. While the auth state is
signed out, the app crate's state says so and names the settings hub as the
landing. The shell removes every signed-in-only destination from every tab's
stack. When the destination shown was one of them, the shell replaces it with
the settings hub in the current tab. A signed-in-only destination left in
another tab's stack is removed without a landing, so that tab shows what was
under it. The same rule covers the Logout button, a "session ended" report and
a stack restored after process death. A user on a destination open to guests
stays there. None of the three cases answers sign-in.

**Scheduled refresh** (#561). `Session::build` starts one task on the runtime it
is given. It refreshes 1 minute before expiry, backs off from 30 s to 5 min after
a failure, and never starts a timed refresh less than 30 s after the one before.
A token restored already expired is refreshed by that task as soon as it runs
(`AUTH-C12`): the session has no separate startup refresh. The task may be
paused before it first runs, as when the process starts in the background
(the wiring that calls the pause entry is planned, #588); nothing fixes that
order. The token is then refreshed on resume
(`a_start_in_the_background_refreshes_the_expired_token_on_resume`), on "server
is reachable again"
(`reachable_again_while_paused_refreshes_once_and_starts_no_backoff`), or after
a 401 to a request (`a_401_is_refreshed_once_and_the_request_retried_once` in
`http`). A refresh already in flight when the pause arrives completes
(`pause_does_not_abort_a_refresh_in_flight`).
The delay is computed from the wall clock when it is planned: on new tokens and
on resume, not when the clock changes. Sign-out leaves it idle. After a refused
refresh the timer, the resume entry and the "server is reachable again" entry do
nothing until the tokens change. That last entry also refreshes an expired token
while paused, once, and starts no timer.

**Session and account.** `session` exposes identity (user id and roles,
decoded from the token) as part of the auth state; `account` owns everything
fetched from the profile endpoint. When a refresh is refused, `session` only
reports "session ended"; the app tier runs the sign-out flow.

**The profile** (#415). `account` watches the auth state itself, on a task it
starts when it is built. Its watched value is the guest until a user is signed
in, then that user with their cached profile, then each refresh or upload
(`USER-C6`). A user with no cached profile shows as signed in with no profile
until the first fetch answers.

- Each change of the auth state to signed in, the state found at start
  included, starts one `GET /users/me` (`USER-C5`); no screen starts it. A
  failed fetch keeps what is shown. A later change stops a fetch still
  running, so a sign-out never waits for the server.
- The fetch goes through the read-through helper: the network first, the
  cached profile of that user when the server cannot be reached, and the typed
  offline error when nothing is cached.
- The last profile is one row of the `account_profile` table, with the user
  it belongs to. It is read only for that user (`USER-C4`). The clear call
  deletes the row; the sign-out sequence calls it (#555).
- Every fetch and upload reads the session's (generation, user id) when it
  starts. The row is written only while that pair is still the session's, and
  the check and the write hold the lock of the store, as the clear does: a
  clear that follows the detach step also removes a row written just before
  it. The watched value is set under the same check. So a result that arrives
  after a sign-out, or for another generation or user, is neither cached nor
  shown.
- An upload takes the path of a file. Its type is read from its first bytes
  (PNG, JPEG or WebP, `USER-G2`) and its size is checked (5 MB for an avatar,
  10 MB for a banner) before anything is sent; then the file goes to
  `PATCH /users/me/avatar` or `/users/me/banner` as one multipart part named
  `file`, named after its kind and its type, never after the file on the
  device. The failures are a closed type: unsupported type, too large with
  the limit, forbidden, network, unknown, signed out (`USER-C9`, `USER-C11`).

**Session rules** (d45): credentials are attached only to the origin that
issued them. Only a refused refresh ends the session: a 401, or a 403 with the
api's JSON error body, from the refresh endpoint (the `http` side decides this
and answers `session` through a port with four outcomes: new tokens, refused,
untrusted, transient). A timeout, network error, 429, 5xx or a 403 without the
api's error body keeps the tokens and fails the waiting requests with a typed
transient error (#560). The transport failures of the refresh call map as
follows (#686): a refused certificate is `untrusted`, the waiting requests
fail with the TLS error code, and the scheduled refresh does not retry on a
timer (resume, "reachable again", new tokens or a 401 on a request try
again); offline, a broken connection or timeout, and an answer over the size
limit are `transient`, with the backoff. New tokens are saved before the
waiting requests are released. `realtime` gets its token through the same
single-flight entry.

## Progress sync

Sync is part of `progress`: push, pull, single-flight, the cursor and
the MQTT handling. A save triggers its sync by a plain call (d61).

The app and the website share one row per user and chapter on the server, so
both follow the same rules (decided 2027-01-02, see
[Decisions on the released api](#decisions-on-the-released-api)). With
different ones each would undo the progress of the other.

**What a save is** (#941).

- The newest save wins, as a whole row. Going back is saved and sent like going
  forward. There is no "highest page", on the device or on the server; this
  replaces that part of d43.
- `completed` is not taken back by a local save, as the api keeps it when a
  client leaves it out. A newer row of the server replaces it like every other
  field.
- Only a move of the reader is saved. Opening a chapter that has a row saves
  nothing, and neither does a page passed on the way to the kept one. The first
  opening of a chapter saves its first page.
- An image chapter is *finished* when its kept page is the last one. A page of
  text is a part of it, so a text chapter is finished only when its kept page is
  the last one **and** it is `completed`, which its end sets and not that page.
  A finished chapter reopens at the top, and that does not overwrite the last
  page until the reader has moved on to another page. "Next chapter" finishes
  the chapter it leaves: last page, `completed` and the read mark. The row does
  not say the kind of its chapter, so whoever judges it says it to `progress`,
  which has the one rule (#942).
- Images count as read at 80% of the pages or at their end. A text counts as
  read at 80% of the text or at its end while it is read, and afterwards when it
  is `completed` or has a read mark: its pages say nothing of it.

**Text position** (#942). A text chapter has pages of 300 words, counted over
the raw text as the website counts them, and its row has that page and total.
Going back and the text position are released together: no progress is pushed
(#487) before both are in, because a text chapter that reported page 0 on open
would erase the position saved on the website. For the same reason a document
chapter, which v1.0.0 cannot show, saves no page; its pages are defined for
v1.1.0 in #759.

**One run** (#487) pushes and pulls in one request:
`POST /users/me/reading-progress/sync` with rows to send, at most 500 at a
time, and `POST /sync` with none. `GET /sync/pull` is not used: it always sends
the favorites, the collections and the comments too.

- **Stamps.** The server stamps a row when it writes it. The app stores the
  stamp as the text it received and sends it back as `baseUpdatedAt`. No device
  clock takes part (`SYNC-G1`). A row without a stamp fails the run with a typed
  error and nothing of that answer is stored.
- **Cursor.** The app keeps the `cursor` of the answer per user and sends it as
  `lastSyncAt`. It is not `syncedAt`, and an answer with none leaves the stored
  one. The row with the highest stamp comes back once more; that changes
  nothing.
- **Merge.** A pulled row replaces a synced local row when its stamp is newer.
  It does not replace an unsent one, and it does not change the base of that
  one: the server decides when the row is pushed.
- **Results.** The answer has one result per pushed row, by index:
  - `accepted`: the stamp is stored, and "unsynced" is cleared only if the
    revision is the one that was pushed (d52).
  - `conflict`, with the row of the server. When that row has the page, the
    total and the `completed` of this push, or of one whose answer never came,
    it is the app's own save: it is handled as accepted. When the chapter is
    being read and the reader started from the server's position, the row is
    sent once more on the new stamp. In every other case the server's row is
    stored and the local one is gone; so an old queued save gives way to what
    another device saved later.
  - A push says `completed` only when the row is: `false` would take back an
    end another device reached. An accepted row takes the end the server has.
  - Only a live row of the server can be the app's own save, so that a delete
    stands. A move made after a delete this device had not heard of is removed
    with the row, also when the push before it was the one that was lost.
  - While a row never had a stamp, the push of its opening (a first page, not
    completed) matches only a live first page of the server that is not
    completed, of the total sent or none. A lost answer is then no lost
    reading. The first page another device wrote by opening the same chapter
    can be taken for ours and written over, which loses nobody a place.
  - A row that has no base is never sent again on the stamp of a conflict: it
    is a chapter opened before the first pull, and its page 0 would replace the
    real position.
  - A reader registers the chapter it has open. It is told of every position of
    the server it does not have. Until it says it has seen it, nothing of that
    chapter is sent and a move of it is held, not stored, so nothing of it is
    sent over the position if the reader is closed or the process dies then.
    When the reader says it has seen it and did not go there, the place it is at
    now is saved (#943).
  - A reader left for another chapter (Next, Previous) counts for the one run
    that leaving asks for, and for none when no run can be made then or it
    fails: what it left behind is not written over a position saved later on
    another device. It counts again once the user is back on it. It holds no
    move of another reader.
  - "The reader started from the server's position" is said of an opened
    chapter when the server answered for it before the reader's first saved
    move, or accepted a save of it.
  - `rejected` with `chapter_not_found` (a 404 for the row): the row is dropped
    if its revision is unchanged. `rejected` with `invalid`: the row is kept and
    is not sent again until it changes or the app starts again.
- A failure of the whole request drops no row. A 401 takes the path of a
  refresh; any other ends the run as failed, and every row stays unsynced. An
  answer with no result for a row it was sent fails the run with a typed error.
  The content of a push that got no answer is kept; that of a push that never
  left, or that was refused whole with a 4xx, is not.
- **Deleted rows.** A pulled row with `deleted: true` removes the synced local
  row and leaves its stamp as the base for writing again. In conflicts it is a
  row like any other. A guest row does not replace it (default).
- **Opening a chapter** (#943) shows the local position at once. A run starts
  beside it, and a newer row that arrives within 5 s of the chapter being shown,
  before the reader moved, moves the open chapter; a finished row moves it to
  the top. After that nothing moves it, a live message included; its next page
  is then a save on the newest base. A scroll or zoom is a move, also inside one
  page, and so is leaving the chapter for another. A user who reads on before
  the server's first answer keeps their place, and the next page they turn
  wins. The move may reach the screen of a text chapter while a scroll runs,
  which keeps the screen where it is: what the user reads then wins. A chapter
  that opens at a
  given page, as one restored after process death does, is never moved. A guest
  who signs in while reading is followed as the new user.

**Guest rows** are adopted in the transaction that stores the first pull, only
for a chapter where the account has no row (d51, d70); guest progress never
replaces the account's. The read marks of a guest are adopted too (`READ-G5`):
a mark says nothing but "read", and sending one twice is harmless.

**Read marks** go as a batch of ids after a run that succeeded
(`POST /chapters/batch/read`, 100 at a time). They have no stamp. With
gatuno-manga/api#256 the answer gives a refused id a `reason`:
`chapter_not_found`, `chapter_forbidden` and `invalid` drop the mark. A mark
refused with `temporary_failure`, with no reason or with an unknown one is kept
and sent with the next run, and so is every mark of a batch refused with a 4xx
other than 401, 403, 408 and 429; a 403 says the account lacks the permission,
so it ends the run and counts against no mark. After 5 refusals a mark stays on
the device and is not sent until the chapter is marked again. A mark, or a
batch, that the server fails on with a 5xx does not stop the others and is sent
after them from then on. Up to api v2.7.0 the batch route
answers 404, because the single-chapter route takes "batch" for an id: that
says nothing of any mark, costs no refusal, and the run sends each mark on
`POST /chapters/:id/read` instead, 400 ms apart to stay under the limits of the
api, at most 50 in a run.

The chapter list of a book says `read` per chapter to a signed-in user, and
`content` keeps it with the chapter row (#950). A chapter shows as read when its
progress says so, when this device has a mark of it, or when the last list that
said anything said so. A mark that waits to be sent wins over the list. A mark
that was sent gives way to it: when the book page asked for a list after the
mark was sent and the list says "unread", the mark is removed. A list asked for
before, a saved one, and one without `read` (a guest's) remove nothing. So a push
only sets the mark to synced, and needs no order of its own with the lists.

**When a run starts** (#568). The `progress` crate watches the auth state, the
reachability and the lifecycle itself; the numbers are constants of the crate.

- A save starts one 10 s after the last change of a page, and reading on
  without a pause still sends once per minute. Changing the chapter,
  closing the reader and the app going to the background start it at once, when
  something waits. One request per page would meet the limit of the api, 3 per
  second.
- A transition into "signed in and reachable", including at start, starts one
  at most once per 30 s. A save made while the server was unreachable is not
  held back by that interval.
- An opened chapter with pages starts one beside it, also with nothing to send.
  A document chapter asks nothing. This run goes before the read marks that an
  active run has still to send, which the run after it sends.
- One run is active per (generation, user). What is asked for meanwhile starts
  one that follows it; an opened chapter gets its run also when the active one
  fails. A run that ends abnormally counts as failed.
- A failed run is tried again after 30 s, then 60 s, doubling up to 5 min, or
  after the wait of a 429 when that is longer. Nothing starts a run before the
  wait of a 429 is over. A run that succeeds, and a sign-out, reset the delays.
  No retry runs while the server is unreachable, or while the app is in the
  background: the next start of the app, or the return to it, begins the
  delays again.
- A guest is never synced, and no timer runs for a guest.

**Page numbers that no longer fit.** The server moves the rows itself when an
administrator replaces the pages of a chapter, and a pull brings them; it sends
no live message for it. When lost parts of a tall page are put back, later pages
shift and nothing moves the rows, so a kept page can point a little early. The
app does not correct it. A kept page past the end opens the last page.

**Minimum api.** The probe of [Startup](#startup) refuses a server below the
minimum api, so sync assumes the stamps, the result per row and the cursor.
There is no fallback: no sync and no merge path exists for a server without
them.

## Live sync and the broker

- The api advertises only the broker port and a TLS flag. The app always
  connects to the server address's own host (d54).
- An https server that advertises a non-TLS broker is refused. A server that
  runs no broker leaves the fields out: that is the "no broker" status, a
  normal case, and progress still syncs over HTTP (d33).
- `progress` fetches the two fields from the api through `http` and passes
  them to `realtime` on connect: a port and a TLS flag, or "no broker". They
  are `data.broker: {port, tls}` of `GET /interactions/mqtt-topics`, for a
  signed-in user; the api leaves `broker` out when it advertises none.
  `realtime` has no edge to `http`. `progress` asks for a connect only while
  the auth state is signed in and the lifecycle value is foreground
  (`SYNC-C10`, #549).
- `realtime` is built and tested against the broker of `testkit` and waits on
  no api release (#378). What #549 and the spike on real servers (#434) need is
  released: api#176 in v2.0.0 and api#177 in v2.6.0.
- The topic `users/<id>/reading-progress` carries three messages (#549), each
  `{event, payload}`: `progress:synced` with a row, `progress:deleted` with
  `{chapterId, updatedAt}` and `progress:book:deleted` with
  `{bookId, updatedAt}`. Each is merged by the rules of a pull, so an unsent
  local row stays, and none moves an open reader. A message that is missed is
  not sent again: a run follows each connect.
- **What authenticates to the broker** (#378). The connect sends the user's
  access token as the password, as v0.4.1 does (`SYNC-C10`). The access token
  is the only credential. The username is the user id, which is the `sub` of
  the token: the api's `mqtt-auth.controller.ts` denies a connect with any
  other username and reads it to authorise each topic. v0.4.1 sent `jwt`. The
  client id is `gatuno_app_<user id>_<device id>`, so a new connection of a
  device takes over its old one.
- `realtime` reads the token from `session` for every attempt and keeps no
  copy between attempts. `session` hands a token out only for the origin that
  issued it, so the token goes only to the broker on the server's host (d45).
  When the broker rejects the connect, `realtime` has `session` refresh the
  token through its single-flight entry before the attempt answers, unless a
  refresh has already replaced it. The next attempt then sends the new token,
  and a rejected token is not sent twice. No other failure refreshes.
- `realtime` never connects on its own. One attempt (`connect_once`) answers
  with one value of a closed set: connected, insecure broker refused, no
  broker, TLS failed, connection refused, rejected, network error, timed out
  (#597). Two more values say that no connection was kept because none was
  wanted any more: "no session" (no server is set, nobody is signed in on it,
  or the session ended or changed user while the attempt ran) and
  "disconnected" (disconnect was called while the attempt ran). Both are the
  "idle" status of #597. No credentials are sent for "no broker", "insecure
  broker refused" and a missing session. The connect call that `progress`
  makes (`connect`) starts a run of such attempts and returns at once; the
  status below tells how it goes (#597).
- A connection captures (generation, user id) when it starts. When the
  session ends or changes user, `realtime` drops an attempt that is running
  where it stands, closes a connection that is up at once, and delivers no
  message any more (d50); it does not wait for a disconnect call or for a
  message. A disconnect call drops a running attempt in the same way. Such an
  attempt answers "no session" or "disconnected" whatever it had come to, and
  refreshes nothing. A caller subscribes to a topic with a decode function and
  reads the decoded messages as a stream; the stream ends with its
  connection.
- The log line of a connect names the host and the port the client uses
  (`SYNC-G8`). No log line holds the token.
- TLS trust is the platform verifier, for HTTP and MQTT alike. On Android it
  reads the CAs of the device once per process, so a CA the user installs or
  removes counts after a restart of the app (#921): the error for an untrusted
  certificate offers that restart (#924), and a CA that was removed counts from
  the next start of the app. This is
  the whole of the app's TLS trust: it keeps no trust list and has no
  certificates feature, so a self-hosted server with its own certificate needs
  that certificate installed in the Android settings
  ([ADR 0005](../decisions/0005-server-certificate-trust.md), d9, d28).
- When live sync cannot run, progress still syncs over HTTP. After a refusal
  the client tries again on the next foreground or reconnect (d9a).

**Where the status shows.** The status is an indicator in the shared reader
overlay bar, so it covers every chapter type. The indicator shows only when
sync failed or live sync is off. It opens a sheet with the status text and
Retry. The open sheet always shows the text of the current status, and it has
no Retry button for a status whose Retry does nothing. The indicator is in the
top bar. There is no banner, no snackbar and no notification. A guest is never
synced, so a guest sees no indicator. This amends d34, `SYNC-C12`, `SYNC-A1`
and `READ-C10`. `READ-G2` stays deferred: the image reader gets no settings
sheet.
Task #596 owns the indicator, the sheet and the strings.

**The statuses** are one closed table. The rows from "idle" to "rejected" are
values of `realtime`, and task #597 owns them, the precedence rule, the
timeouts and the reconnect rule. `progress` (#549) adds the last two rows,
which only it can know, applies the precedence rule and owns the Retry call.
The sync status of `progress` is one watchable value. It exports the one
resulting status, chosen by the precedence rule, with what Retry does for it;
the reader reads only those. It also carries the two raw parts, for tests and
for the log: the outcome of the last HTTP run and the live-sync status of
`realtime`, unchanged. Each status has its own en and pt string (d34). The
"Text says" column fixes what each string must tell the user, not its wording.

| Status | Cause | Text says | The crate retries by itself | What Retry does | Indicator |
| --- | --- | --- | --- | --- | --- |
| idle | no connect call yet, or disconnect was called | live sync is not running | no | connect | hidden (open) |
| connecting | an attempt is running, or the crate waits to retry after a lost connection, a network error or a first or second timeout | live sync is connecting | yes, with backoff | nothing | hidden (open) |
| live | the broker accepted the connect and the subscriptions | progress syncs live | n/a | nothing | hidden |
| no broker | the caller passed "no broker": the api advertises none | this server has no live sync; progress still syncs | no | fetch the fields again, connect | shown |
| insecure broker refused | an https server with the TLS flag off; no attempt is made (d33, d54) | the server offers live sync without encryption, so it is off; progress still syncs | no | fetch the fields again, connect | shown |
| broker unreachable | the third consecutive connect timeout (d26) | the live-sync service does not answer; progress still syncs | open | connect, count reset | shown |
| connection refused | the host refused the connection on the port | the live-sync service refused the connection; progress still syncs | no | connect | shown |
| TLS failed | the TLS handshake failed | the certificate of the live-sync service is not trusted; progress still syncs | no | connect | shown |
| rejected | the broker refused the connect: bad credentials or not authorised | the live-sync service did not accept the session; progress still syncs | no | connect with a token taken again from the session | shown |
| offline (#549) | the reachability of `http` is "unreachable" | the server cannot be reached; progress is saved on the device | n/a | probe the server; sync and connect when it answers | hidden (open) |
| sync failed (#549) | the last HTTP push or pull failed while the server is reachable | progress could not be synced | `progress` retries with its own backoff (#568) | run the HTTP sync now | shown |

**Precedence.** The reader gets one status at a time. "Offline" comes first:
it replaces every other row while it holds. Then "sync failed": it replaces
every live-sync row, "live" included, until an HTTP run succeeds. Otherwise
the status is the live-sync row of `realtime`. The text, the Retry action and
the indicator are those of the row that wins. `progress` applies the rule
(#549); `realtime` reports its own rows only.

"No broker" is shown: live sync is off. The three cells marked "hidden (open)"
stay hidden until the author decides.

There is no "api too old" status: the probe refuses such a server, and the
minimum api carries the fields. There is no host check: the api advertises no
host (d54).

"Connect" in the Retry column is a connect call of `realtime` with the
advertised fields that `progress` holds. A connect call starts a fresh attempt
from "idle" and from every row whose Retry connects. From "connecting" and
"live" it does nothing. Besides Retry, `progress` calls connect on the next
foreground and when the server is reachable again (d9a).

`realtime` cannot see `http`. So while the server is unreachable `progress`
shows "offline" in place of "broker unreachable", which d26 reports only while
HTTP works.

**Timeouts and reconnect.** One connect attempt has one connect timeout, a
named constant of `realtime`: 15 s (`CONNECT_TIMEOUT`). v0.4.1 sets none; 15 s
covers a TLS handshake on a slow mobile network, and three timeouts with their
delays take 48 s. The third consecutive timeout gives "broker unreachable"
(d26). A successful connect, any other failure and a new connect call reset
the count. A lost connection, a network error and a first or second timeout
are retried with backoff, and the status is "connecting" meanwhile. The delays
are named constants: 1 s first (`BACKOFF_FIRST`), times 2 each step
(`BACKOFF_FACTOR`), capped at 60 s (`BACKOFF_CAP`): 1, 2, 4, 8, 16, 32, 60, 60
s. A connection that stayed up for 30 s (`STABLE_AFTER`) starts the delays again
from the first when it is lost; a shorter one carries the step on, so a broker that
accepts and drops at once is retried at growing delays and not every second
(#700). A reconnect
subscribes again to the topics of the lost connection, and the status is
"live" only once they are granted; the streams of the caller stay open across
the reconnect, and end with a disconnect or the end of the session. "No
broker", "insecure broker refused", "connection refused", "TLS failed" and
"rejected" make no further attempt until the next connect call. After "broker
unreachable" the crate also stops until the next connect call (decided in
#597): a service that did not answer three times is not worth a radio wake-up
every minute, and `progress` connects again on the next foreground and when the
server is reachable again. Disconnect moves any status to "idle", cancels a
pending retry and ends the streams. A retry belongs to the session that was
current at the connect call: after a sign-out no attempt is made for the
previous user. Every attempt takes the token again from the session. A message
on a topic nobody subscribed to, and a payload the decode function rejects, are
dropped and logged with the topic, never the payload. Every status change is
logged with the host, the port and the new status, never the token.

Still open, with its owner in [Open questions](#open-questions): the cells
marked open in the "Indicator" column. The username of the connect is answered
above (#378).

## Images

- Rust downloads into a Rust-owned location and returns a file path; a Coil
  fetcher decodes it. No image bytes cross the FFI (d22).
- `images` owns the cover store and the page cache with one eviction
  implementation. `content` pins a cover by calling it (d41).
- The cover store is capped at 200 MB, the v0.4.1 value. Past the cap,
  unpinned covers are evicted, least recently used first. A pinned cover is
  never evicted.
- `content` evicts once at start, as v0.4.1 does (#547). A book whose row was
  not read or written for 90 days and whose cover is not pinned is removed
  with its chapters and manifests, and its cover is removed through the
  cover-removal entry of `images`. A book whose cover is pinned is kept,
  whatever its age. A cover stays pinned until every owner has unpinned it,
  and pins survive a restart.
  The age is counted in whole seconds from the time the caller gives, and a
  book of exactly 90 days is evicted. `images` keeps the pins by cover key, so
  `content` stores none of its own, and its eviction asks `images` to remove
  the cover first: a pinned cover refuses, and its book row stays.
- The download path of `images` checks what it stores, because an image URL
  can point at another host (#375). A response whose `Content-Type` is not
  `image/*` is refused with a typed error. A response that declares, or
  reaches, more than the maximum size per file is aborted with a typed error.
  Nothing of a refused, aborted or failed download is stored. Covers, pages,
  avatars and banners go through this path (#545).
- Images, downloaded files and documents are in public storage, so they need no
  credentials and none is sent: their requests are bare on every hop, on the
  server too, and a 401 refreshes nothing. The session is for the routes the
  app builds itself.
- The maximum size per file is 20 MiB (`MAX_FILE_BYTES`), and `http` stops
  reading a body at it. A response with no `Content-Type`, or with
  `application/octet-stream` (a raw upload the server has not processed), is
  stored when its first bytes are those of a JPEG, PNG, GIF, WebP or AVIF file.
- A cover has one file and one width, 600 px (`COVER_WIDTH`, a default; #947).
  The lists of the api offer 600, 300, 150 and 75 px, and `content` stores as
  the source of a cover the widest that is at most 600, else the cover of the
  list. A cover whose original is at most 600 px wide is stored as it is, not
  as one of its narrower renditions. At 3x a list row needs 210 px, a home card
  420, a card of the two-column grid about 510 and the book page 480, so one
  file is sharp in all of them; the phone carousel (about 1170) scales it up.
  The details of a book answer the original and no renditions, so they do not
  replace a source the row has. Two sources for one book were the reason a
  cover was downloaded again on the way from a list to the details and back.
  300 px would be a quarter of the pixels and soft in the grid and on the book
  page.
- The path request takes a cover (book id and source), kept as one file per
  book, or any other image by its source. A cover whose new source fails to
  load answers with the old file. A request fails only when nothing is stored:
  too large, not an image, unreachable, or a miss for every other cause.
- Requests for one image in one session share one download; a user who signs in
  starts their own. A cancelled call stops it only
  when no other call waits for it: the request runs through
  `Gate::run_cancellable`, while every other command finishes whatever happens
  to its caller.
- An image that got no answer loads again after a reconnection or a change of
  network, on the screen that stayed open (#865, #878). `images` notes each such
  download, at most `MAX_UNANSWERED`, with the reachability and the session it
  had, and the `mayAskAgain` command waits on them: it answers true once per
  reconnection, and once per change of network when the server answers on the
  new one. It answers true at once when another slot of the image stored the
  file meanwhile, and false at once for an image that was answered (refused, too
  large, not an image), and after a change of user. A 502, 503 or 504 counts as
  no answer. One whose slot left the screen gives up its wait. The image atoms
  make the new request when told, keep their error tile or fallback until the
  picture is there, and hold no timer, count or reachability.
- What one reconnection or change of network lets through is a round. A timeout
  on a server that still passes the health check brings no reconnection, and so
  no round. When the requests of a round overload the server or the link until
  the health check misses too, the round brings the next reconnection itself:
  that is a loop, and only the pause between rounds slows it. A round fails when
  an image of it got no answer and the check that this starts misses, whatever
  the others got. The next round starts 10 s after the last such failure, then
  20 s and so on to 5 min (`ROUND_PAUSES`). A round that succeeds, 10 min with
  no failure or another user ends the pauses, and the first round never waits.
- An image that gets no answer while the check passes is its own problem: it
  waits by the same steps by itself and puts no other image off. From then on
  its failures count for it alone, until it is answered. This also slows the
  images of a phone that hops between networks. The clock of all pauses stops
  while the device is in deep sleep.
- At most `MAX_LIMITED_DOWNLOADS` images asked for again download at once. Those
  of other hosts, together, have as many places and one pause between rounds of
  their own, so a host that is down holds up no cover, but can hold up the
  images of another such host. Such a host has no reachability of its own: its
  images wait for the server's.
- `images` keeps the pin owners of each cover. Only unpinned files count toward
  the 200 MB.
- The page request takes a page (resource id and source) and answers with a
  file of the page-cache directory, downloaded by the path above (#545). The
  page cache has its own table in the migration set of `images`, and the same
  index, and so the same eviction, as the cover store. No page is pinned.
- A hit and an eviction read a few rows, whatever the store holds (#668).
  Each table has an index on its recency column, so the next value of the
  recency counter is one seek and an eviction walks from the least recently
  used file and stops at the first one it keeps. The bytes of each table are
  a running total, one row per table in `image_totals`, kept by triggers on
  every insert and delete of a row and every update of its bytes, so an
  eviction sums no table. The triggers add to the row and do not create it:
  when the row is not there, the eviction counts the files once and writes
  it again. The pinned covers are summed only when the total is over the
  bound, by the pins and not by the files; the page cache is declared as a
  store with no pins, and its eviction reads none. The statements are
  compiled once per connection (`prepare_cached`). Every statement of the
  index is in one list, and a test compares the plan `SQLite` gives each of
  them, so a change that brings a scan back fails it.
- The page cache is bounded at the smaller of 512 MB (`PAGE_CAP_BYTES`) and
  one tenth of the free space of its filesystem, in integer bytes, evaluated
  on each write. When the filesystem does not say how much is free, the 512 MB
  alone bound it. Eviction never removes the file just written: the older
  files leave first, and a page that alone is over the bound stays until the
  next write, so the cache holds at most the larger of the bound and one file
  of the maximum size. Otherwise a device with little free space would delete
  every page as it arrived, and online reading would fail and download each
  page again on every request. The cover store shares this rule and never
  meets it, because its 200 MB are above one file. Its key is the SHA-256 of
  (server origin, resource id), so a new source for the same id is still a
  hit, requests for one page at once share one download whatever their
  sources, and with no server set a request is a miss. A file missing at
  decode time is a miss and is fetched again once: the caller reports it, the
  row is dropped when the file is indeed gone or broken, and the next request
  downloads it (d47).
- A stored file is a hit only while it has the bytes its row says (#655). A
  file is written under another name and renamed, with no `fsync`, and its
  row is committed after it in a store that is WAL with `synchronous=NORMAL`,
  so a power loss can leave the row of a file that is empty or cut short. A
  read of the cover store or of the page cache, and the report of a missing
  page, compare the length of the file with the row: on a difference the row
  and the file are dropped and the image is downloaded again. The pins of a
  cover are kept by its key, so a pinned cover recovers the same way and
  stays pinned. There is no `fsync`: the files can be downloaded again, a
  sync does not heal the other ways a file loses bytes, and the check is
  needed either way. A file of the right length with the wrong bytes is not
  detected (#663).
- A downloaded page reaches the image pipeline by identity and not by path
  (#469). `downloads` opens a done chapter (`Reading::open`): the manifest
  and a typed file for every page or document, each built from the
  download directory, the chapter id and a validated `FileName`, after a
  metadata check of every stored length. A damaged chapter is paused and the
  reader falls back to the online path. The `reader` crate holds that handle
  and serves a downloaded page by chapter id and position: the references in
  a manifest stay opaque URLs. The answer is the absolute path of the file,
  which the Coil fetcher opens at once; UniFFI has no open-file type, and a
  download is never evicted, so the eviction race that makes a path unsafe to
  hand out for the page cache does not apply. The fetcher (#474) therefore has
  two ports, not one: `Images.path` for covers and `ReaderScreen.page_file` for
  pages (a downloaded or a cached one). "File gone at open" means the reader calls
  `Reading::open` again: it returns `Damaged` (a missing, short, symlinked or
  non-regular file, or a manifest `content` no longer stores) and pauses the
  record, and the reader falls back online. The manifest is kept alive by the
  cover pin of the owner `download:<owner>`, which keeps the book row past the 90 days;
  without that pin the eviction takes the manifest too (tested against the real
  cache).
- A finished download keeps its own content (#983). The cache of `content` has
  one manifest per chapter and replaces it when the server answers with other
  pages, so the plan of a download writes what the chapter holds and its credits
  on the record (`downloads` migration 8), and a delete takes it with the row.
  The copy opens with that; the title and the neighbours are those of the cached
  manifest. **The reader shows a finished download online and offline, whatever
  the server has now.** The new pages are read once the download is deleted;
  telling the user that there are newer ones is #161. So a position that the
  sync brings may belong to other pages: the copy opens at it as far as it has
  pages, and showing it saves no move. A download from before has nothing on its
  record: its first open takes the cached manifest when it agrees with the files
  (their number, every stated size, the format of a document), else it describes
  the files alone (pages with no metadata). A text chapter has no file, so one
  whose text was replaced by pages before that open is damaged.
- A resumed or retried download never mixes two versions (#951). It asks for the
  manifest again, and a finished file keeps its length only when the new plan
  has the same path of the address under its name, which says its place in the
  chapter, and states no other size. The path (no host, query or fragment) is
  read from the addresses the record kept with the plan before; with none kept,
  the file is fetched again. The length goes before the new addresses are
  written, so a stop in between leaves no old file under a new address. Files
  the new plan does not name are removed. A finished chapter is not checked,
  and a file replaced under the same address is not noticed (#161).
- A document chapter (PDF or EPUB) gives its file the way a page does, with its
  own port (#753): `ReaderScreen.document_file` answers the downloaded
  `document.<fmt>`, else a copy fetched through the one HTTP client into a
  Rust-owned `documents` directory beside the page cache (not in it: the page
  cache sweeps what it does not know, and refuses what is not an image). The
  fetch is streamed to a part file, refused above 128 MiB (declared or reached),
  checked against the first bytes of the format (`%PDF-`, ZIP header) and
  renamed into place; at most four files stay (a `.part` file is removed when its download ends or is dropped, and swept at start), least recently used first. It is
  read only while the server answers (d53), and a file gone when it is answered
  is fetched once more and then fails (d47). A text chapter needs no file: the
  session parses its text (limits of #477) and the loaded state carries the
  document, or the typed `TooLarge` refusal.
- An image of a text chapter is asked for by the reference its text shows
  (`ReaderScreen.image_file`, #785), and goes through the page cache like an
  online page, for a downloaded chapter too. The reference is resolved as a
  URL against `<server address>/chapters/<chapter id>/`, never decoded and
  never a path. The api sends the text as it was uploaded, with no base, in
  the answer of `GET /chapters/<chapter id>`; it rewrites the images it
  mirrors to full URLs and serves nothing for a relative one. So the base is
  the address the text came from, taken as a directory. At most four download
  at once (`MAX_LIMITED_DOWNLOADS`), each within 60 seconds. A reference the
  open chapter does not show, one with a user name or password, and one over 8
  KiB are refused with no request. The bitmap is bounded by Coil, which
  samples a picture down to 4096 by 4096.
- The reader loads the pages within about two screens of the one shown, in both
  directions, and not the next chapter (#584).
- The page list of the image reader (#584) draws a page with the second port of
  the image pipeline: `PageTileImage` of `:design-system` over
  `ReaderScreen.page_file`, with the same miss-once rule and a report of a file
  that does not decode. A page that decodes taller than 3072 px is cut into
  parts of 2048 rows, each its own item of the list and its own entry of the
  memory cache. No picture is wider than twice the column, which is what 200%
  shows, or over 4096 px on a side. A page that failed waits on
  `ReaderScreen.may_ask_page_again`, as a cover does on `may_ask_again`, so it
  loads by itself when the server is back. Where the reader is,
  is kept as a page and a fraction of it, never as a scroll offset, so a late
  size, a turn or a zoom moves nothing under the reader's eyes.
- A chapter whose status is `process` or `error` and that has its content is a
  ready chapter (#949): the server scrapes again what could be read before.
- The page cache is read only while the server answers: while `http` says
  "unreachable", a page request fails as unreachable, reads no file and sends
  no request. Offline reading means downloads, as in v0.4.1 (d53).
- The image atom of `:design-system` (`AppImage`, #396) is the caller of the
  path request. Its Coil fetcher asks the path through one port, opens the
  file and hands it, open, to Coil's decoder, so an eviction cannot take the
  file from under the decoder. A file that is gone when it is opened is the
  miss of d47: the fetcher asks the path once more, the path request drops the
  row of a file that is gone and downloads it again, and a file gone a second
  time is a failure. A typed failure is never asked again; the atom draws the
  error placeholder for every failure. The fetcher starts no coroutine: it
  suspends in the one of the Coil request, so cancelling the request cancels
  the call and drops the Rust future.
  The open file has a price: Coil decodes a stream with `BitmapFactory` and
  not with `ImageDecoder`, and the bytes read stay in memory for the time of
  the decode, at most one file of the maximum size. Handing the path is not
  safe: the decoder opens it again, after an eviction may have removed it.
- Coil has no network artifact and no disk cache. Its memory cache is keyed by
  the resource (kind, book id, source) and not by the server, which Kotlin
  does not know. It belongs to the one image loader of the process, which is
  built over the one `Core`, so it dies with the process, and a
  [server change](#server-change) exits the process before the address is
  switched. The first set-up of a server needs no restart and has nothing to
  leak: before it there is no server whose images could have been loaded, and
  a failure is not cached.

## What the parity test found

All 416 rows of `docs/parity/` were run through the rules: 249 land in a
feature, 72 in a domain, 46 in the app tier, 31 in a capability and 18 in the
platform shell. Most placed without argument. The ones that did not are
listed, with their row IDs, in
[parity-placement.md](parity-placement.md#rows-that-tested-the-rules). The
author decided each one; the decisions are worked into the sections above.

| Finding | Decision |
| --- | --- |
| A feature's accessibility and layout rows exist only in Compose code | A feature is its Rust crate plus its Compose screen. The shell is what is left |
| The biometric prompt, intents, the file picker, the camera and the share sheet need the OS | Rust owns a port only when a Rust rule decides when it fires. `device` has the biometric prompt port and the shell implements it. A screen starts intents, the share sheet, the file picker and the camera itself and passes Rust the result |
| Two callers prompt (the cover and the lock settings page), and v0.4.1 allows one prompt at a time | `device` has one prompt gate with a watchable "prompt showing" value. Both callers use it |
| The lock entry in settings is hidden by a rule about the device (`LOCK-C11`), and features cannot depend on each other | `device` exposes "device can authenticate", supplied by the shell. `settings` reads it |
| App lock settings were in secure storage; `preferences` is a plain file | `preferences` stores protected values through the secret-store port. Today those are the three app lock values |
| The app lock is a settings page and a global cover with a re-lock rule | The lock state machine is app-tier logic. `app-lock` is the settings page and the cover screen |
| Screens start app-tier flows (log out, change server, probe) | The app crate exposes flows as commands; a screen may call them |
| On wide windows, settings shows other features' pages beside its list | List-detail is a rendering mode of the shell. No feature hosts another |
| Route rows mix a screen's inputs, where it is mounted and its guard | The app crate owns the destination table with mounting and guards. Inputs belong to the feature and travel in the destination of `open(destination)` |
| Nothing said who ends a screen's state when it leaves the back stack (`HOME-G1`, `REQ-G5`) | One object per screen, closed by its ViewModel in `onCleared` (#587) |
| Shared components and the theme had no home (the loading button, the avatar, the reader controls) | They belong to the design-system module (#586) |
| Start, resume and reconnect triggers had no stated source (`AUTH-C14`, `AUTH-C20`, `SYNC-C1`, `DOWN-C16`) | The app crate calls the `session` and `http` entries. Domains watch the values themselves |
| The server address had no owner | The app crate owns the bootstrap file. `http` takes the address from it, or starts in "no server" |
| `welcome` and `library` have a screen and no use case | They are Kotlin modules with no Rust crate; `library` has one since the downloads page (#986) |
| Visible sync status had no screen (`SYNC-C12`, `SYNC-A1`, `SYNC-G7`) | An indicator in the shared reader overlay bar, with a sheet and Retry |
| Rule 2 said "more than one screen" | Rule 2 reads "more than one feature" |
| A feature's own persisted choice (the browse layout) had no home | A feature keeps private persisted state in `store` |
| "A downloaded chapter always opens" composes `downloads` and `content` | It stays in `reader` while the reader is the only feature that opens chapters, by rule 2 |
| The sensitive-content filter was applied by the browse screen only | It is a `content` rule for every book list. Continue reading and a book opened directly are exempt. A gap fix, with new parity rows for home |
| `session` decodes the user's id and roles; `account` owns the profile | `session` exposes identity; `account` owns what the profile endpoint returns |
| A refused refresh had `session` signing the user out | `session` reports "session ended"; the app tier runs sign-out |
| `images` was described as covers and pages only | `images` is authenticated image loading and caching |
| Three rows describe go_router URLs (`REQ-R3`, `HOME-R5`, `READ-C13`) | The rows are amended: the native app has destinations, not URL paths |

The test placed a trust store in `http`, which `images` and `realtime` would
need too. v1.0.0 has none:
[ADR 0005](../decisions/0005-server-certificate-trust.md).

One fact the test found at the `v0.4.1` tag: the sync button on book details
(`BOOK-G6`) is never wired, so `SYNC-C12` ("no sync button") and `BOOK-G6`
disagree.

## Changes to the scaffold

What the first tasks change on `main`:

- **Crates:** regroup `crates/features/*`: `books` splits into `browse` and
  `book-details`, `reading` becomes `reader`, `users` becomes `profile`,
  `sync` and `downloads` are removed as features, and the `welcome` and
  `library` stubs are removed because they have no use case. Add the
  capability, domain and app crates under `crates/capabilities/`,
  `crates/domains/` and `crates/app`, each named `gatuno-<name>`. Root
  `Cargo.toml` members and the `ffi` dependencies follow. `ffi` gets one file
  per crate and none for `welcome` or `library`.
- **Removed:** `crates/core/src/feature.rs`, `crates/ffi/src/registry.rs` and
  its tests, `Core.features()` and `CoreError::InvalidFeature`, every
  feature's `feature()` function, and `FeatureParityTest.kt`. The Rust and
  Kotlin directory check moves to `tools/architecture`. It asks that every
  Rust feature crate has a Kotlin module, not the reverse.
- **Checks:** `tools/architecture` reads the crate table above (crate,
  directory, tier, same-tier edges). The 13 hand-written isolation rules in
  `arch-lint.toml` are generated from it.
- **Kotlin modules:** one module per feature of the list, with or without a
  Rust crate. Each renamed module needs its package, `META-INF/services`
  entry, strings and entry id renamed; `settings.gradle.kts` discovers
  directories, so it does not change.
- **Kotlin `:feature-api`** (#585): `FeatureEntry` becomes "the screens for
  app-crate destinations". Its `settingsRows`, `wipe()` and
  `registerRoutes(navController)` on string routes go, with
  `FeatureRegistry.wipeAll`. `PlaceholderFeature` stays, reshaped as an entry:
  `tool/check-feature-discovery.sh` builds its sample module from it.
  `:feature-api` gains the route types and the codec of
  [The app tier](#the-app-tier). The contract test, the
  start route in `MainActivity` and `tool/check-feature-discovery.sh` follow.
- **Design-system module** (#586): a new Kotlin module holds the theme, the
  shared components and the common, error and offline strings. The feature
  convention plugin adds it and `:core` to every feature module, and
  `:testing` gets the fake of `Core`.
- **Screen state handle** (#587): `ScreenViewModel` in `:feature-api`, the
  ViewModel base class that creates, bridges and closes a screen's object;
  `FakeScreenObject` in `:testing`, which a fake of a screen object is built
  on, and `assertClosesItsHandles`, the check that the object is closed; the
  detekt rule `ViewModelBaseClass`; and a probe screen object behind
  `test-probes` (`crates/ffi/src/probe_screen.rs`) with its sample ViewModel,
  since no feature crate has a screen object yet.
- **Docs:** `docs/parity/` keeps its 13 files. The "13 features" lines in
  `docs/parity/README.md` and `CONTRIBUTING.md` are reworded.
- **`Core::new()`** takes the config record of [Startup](#startup).

## Non-goals and done bar for v1.0.0

These come from #331 and from the second plan review. An entry of #331 that a
later decision replaced is left out.

**The done bar:**

- **Parity.** v1.0.0 matches the v0.4.1 release row by row: capabilities,
  routes, offline behaviour and accessibility including TalkBack. The rows
  are the checklists in `docs/parity/`, as amended. Visuals follow the refined
  Figma frames, not the Flutter look (d13).
- **Checklist rows.** The task that cites a row ticks it when its tests pass.
  Device verification has its own record, the "device-verified" mark of
  [Parity](#parity). The release gates on that mark, not on the tick.
- **Gap rows.** Every gap row is `done`, or is a confirmed `keep` or `defer`.
  The triage (#543) records, for every row it marks `fix`, what the fixed
  behaviour is. Five gap rows are decided `fix` before the triage, because
  groundwork tasks implement them first: `AUTH-G1`, `SYNC-G2`, `SYNC-G4`,
  `SYNC-G5` and `SYNC-G8`. `CERT-G1` stays `drop` (d9).
- **Soak.** A v1.0.0-rc prerelease soaks for two weeks. It exits with every
  row device-verified or waived and no open P0. A P0 is a crash, data loss, a
  security or credential leak, or a parity row that fails on a device. An rc
  that fixes a P0 restarts the two weeks; an rc with lesser fixes keeps the
  clock (d15a, d16a).
- **After the release** fixes go forward only, as v1.0.x. The v0.4.x APK stays
  on GitHub releases as the documented way back (d15a).

**The non-goals**, by topic.

Scope:

- iOS, desktop and web.
- New features beyond the refined design. The v0.5 to v0.7 feature work waits
  for v1.1.0. Three are in, decided 2027-01-02: the chapter on the "Continue"
  button with "N of M read", the reading position on the book cards, and the
  credits of the scan groups at the end of a chapter.
- Migrating v0.x data, or an in-place upgrade from v0.x (d15).
- A Flutter and Rust hybrid build, and any Flutter change after v0.4.1,
  security fixes included (d11, d12).
- The lists of the library (reading, saved, finished) wait for v1.1.0 (d24).
  Its tab is the page of every download until then, and that page becomes its
  part "Baixados" (#985). A limit on the storage waits for v1.1.0 too (#198).
- Rendering PDF and EPUB chapters. v1.0.0 keeps the placeholder.
- Full HTML in the text reader (d10).
- A settings sheet for the image reader (`READ-G2`).
- Branch protection on `main` before the cutover (d29).

Structure:

- A crate added because a list says so, with no placement rule behind it
  (d66). A Rust crate for a feature without a use case.
- A feature that depends on another feature, and port traits between Rust
  crates of different tiers (d59, d63).
- A Rust port for intents, share, the file picker or the camera.
- A generic HTTP or storage abstraction in `gatuno-core`, and a single
  platform crate or handle that reaches every capability (d19).
- Joining domains in `ffi` or in a Kotlin ViewModel. A joined screen is a
  feature (d59).
- Logic in `ffi` or in the Kotlin `:app` module (d67).
- A route stack, tab state, screen registry or saved screen state in Rust, and
  start-destination or redirect rules written in Kotlin (d67).
- An event bus, a shared event enum, or events that carry data (d64).
- Keeping the Flutter folder names as the feature list (d62).
- An ARB pipeline, or any string source other than Android resources after the
  one-time conversion (d25).

Network and trust:

- Accepting a server certificate whose hostname does not match (d9).
- An in-app trust hook in the HTTP or MQTT adapter before the spike decides,
  and a runtime way to add trusted roots or swap the verifier (d28, d35).
- Plain MQTT against an https server (d9a).
- A fixed broker port, a plain 8883 fallback, or any broker port the api did
  not advertise (d26, d33).
- A broker on any host other than the server's own, a subdomain included
  (d54).
- Image bytes over the FFI, or a loopback image server (d22).
- A cover store or page cache inside a feature crate or inside `store` (d41).

Sync and data:

- A sync or merge path for a server below the minimum api.
- A `sync` feature, or a generic sync mechanism for data other than progress
  (d61).
- A merge or a save that keeps the highest page, and a sticky completed flag on
  the pull path (d43 as amended 2027-01-02).
- Correcting a kept page after the pages of a chapter changed on the server.
- Guest progress overwriting an account's row (d51).
- A banner, snackbar or notification for live-sync status. The status is the
  indicator in the reader overlay bar.
- Reading a chapter that is not downloaded from the page cache while offline
  (d53).
- Blocking a server change until progress is synced, and carrying progress or
  read marks over to the new server (d32, d44).
- An in-process server change: gates in the capability crates, or rebuilding
  `Core` without a restart (d49). The first set-up is not a server change.
- Restarting the process on sign-out (d50).
- Per-crate wipe hooks and selective deletion on a server change (d65).

## Decisions of the second plan review

Taken on 2026-12-04, after the first review round of the rewritten issues.
Items 13 to 15 were taken on 2026-12-05, after the second round.
The sections above state them. This list says where.

### Decisions

1. **Ports.** Only the biometric prompt has a Rust port. #558 and #559 are not
   built. See [Tiers and crates](#tiers-and-crates).
2. **One prompt gate** in `device`. See [Tiers and crates](#tiers-and-crates)
   and [The app tier](#the-app-tier).
3. **`LOCK-C11`.** `device` exposes "device can authenticate". See
   [Tiers and crates](#tiers-and-crates).
4. **Bootstrap file.** Rust is its only reader and writer. See
   [Startup](#startup).
5. **Kotlin-only features.** `welcome` has no Rust crate, nor had `library`
   before #986. See
   [Tiers and crates](#tiers-and-crates) and
   [Changes to the scaffold](#changes-to-the-scaffold).
6. **Sync status** is an indicator in the reader overlay bar. See
   [Live sync and the broker](#live-sync-and-the-broker).
7. **Startable tasks.** A task may start only when it and every ancestor
   (story, epic) have no open blocker. The rule goes in `CONTRIBUTING.md`, and
   `tools issues` gains a "ready" query (#590). This is a rule for the plan,
   so no section above holds it.
8. **Lifecycle wiring.** See [Signals](#signals).
9. **Navigation** is `open(destination)`. See [The app tier](#the-app-tier).
10. **Screen state.** One object per screen. See
    [Tiers and crates](#tiers-and-crates) and
    [Changes to the scaffold](#changes-to-the-scaffold).
11. **Minimum api.** See [Startup](#startup) and
    [Progress sync](#progress-sync).
12. **Design tasks.** A `type:design` task does not inherit its ancestors'
    blockers; it may start when its own blockers are closed. This refines
    decision 7. It was made during the issue revision (#590), and the author
    has not confirmed it yet.
13. **Lock Reset** (2026-12-05). Reset is available whenever the app is locked
    and the gate of `device` answers that the prompt cannot run, whatever the
    stored lock values. It signs out, then writes the lock values as "off".
    Downloads, cache, progress rows and settings stay. After a Keystore
    invalidation and a passed device authentication, recover rewrites the
    values the user had where they are readable, and otherwise lock on with
    the default grace period. `LOCK-C6` and `LOCK-C9` are amended. See
    [The app tier](#the-app-tier) and [Storage and wipe](#storage-and-wipe).
14. **Sign-in with no return target** (2026-12-05) closes the authentication
    screens and shows what was under them. `AUTH-C1` is amended. See
    [The app tier](#the-app-tier).
15. **MFA challenge token** (2026-12-05). It is kept in memory in
    `gatuno-authentication` only and is never a destination input. After
    process death the user lands on sign-in. `AUTH-G4` is `keep`; `AUTH-R3`
    is amended. See [The app tier](#the-app-tier).

### Non-goals

- No Rust port for intents, share, the file picker or the camera.
- No Rust crate for a feature without a use case.
- No route stack, screen registry or saved screen state in Rust.
- No sync or merge path for a server below the minimum api.
- No settings sheet for the image reader in v1.0.0.

### Risks

- The probe runs at set-up and at a server change. A server downgraded or
  restored from an old backup afterwards is below the minimum with no check.
- The minimum api is a release that does not exist yet: until api#183 ships, no
  server passes the first set-up.
- The list of books can be 3 minutes old: the api caches it per user and query,
  also for a pull to refresh. The reading position in it is current. No rule of
  the app may take a book missing from a list, or an old field in one, as news.
- `open(destination)` adds a call across the boundary to every tap. It must
  stay synchronous and never wait on the network or the store.
- Screens now hold platform code (intents, pickers). The detekt bans cover
  ViewModels only, so review keeps rules out of that code.

## Decisions on the released api

Taken on 2027-01-02, after api v2.7.0 and website v1.12.0. Where they differ
from a numbered decision of #331 or from the list above, they are current.

1. **Reading progress works as on the website**, because both share one row on
   the server: going back is saved, the newest save wins, an old queued save
   gives way, a conflict while reading is settled by one resend, text has a
   position, a finished chapter reopens at the top, "next chapter" finishes the
   one it leaves. Amends d43 and d52. See [Progress sync](#progress-sync).
2. **Push and pull are one request**, 10 s after the last change or at once on a
   chapter change, a close and the background (#487, #568).
3. **One rule for "too many requests"**, in `http`: three repeats and 10 s of
   waiting in all for one request; downloads hold and spend no try (#944, #945).
   See [Tiers and crates](#tiers-and-crates).
4. **The server's cursor**, its deleted rows, its result per row and its three
   live messages replace `syncedAt` and the status codes (#548, #487, #549).
5. **One cover file per book, 600 px wide** (#947). See [Images](#images).
6. **Fewer requests.** The recent books come in one (#948), the read marks of
   the server with the chapter list (#950).
7. **Three features of the website are in v1.0.0**: the chapter on the
   "Continue" button and "N of M read" (#955), the position on the book cards
   (#954), and the credits at the end of a chapter (#956, #957). They need
   frames (#953, #472, #476). The reading history (#132) is in v1.0.0 too,
   decided by the owner on 2027-01-02.
8. **"No access" is typed**, and a 403 with a token at its end refreshes once
   (#946).
9. **A chapter that changes on the server** stays readable while it is scraped
   again (#949), and a resumed download does not mix two versions (#951).
   Comparing versions needs api#160 and is v1.1.0 (#161).
10. **The reader keeps its place** when the screen turns, an image gets its real
    size or the text settings change (#584, #478).
11. **The minimum api** is the first release with api#183. See
    [Startup](#startup).
12. **Later.** v1.1.0: PDF and EPUB first (#19, #759), then partly downloaded
    chapters offline (#959), the library and collections (#452, #453, #35),
    `ETag` (#958), the home hero (#960), the other tabs
    of the book page (#961), hidden tags (#962) and the random book (#963).
    Backlog: reviews and saved pages (#964), comments (#965), upload progress
    (#966), public profiles and collections (#131), notifications (#97).

Defaults of this list that the author may change: a deleted row of the account
counts as a row for a guest's progress; the cover width; 5 refusals of a read
mark; 100 marks per request; 5 s for the position of another device; 10 s of
waiting in all for a request that gets a 429; a push at least once per minute of
reading without a pause.

## Open questions

A task that answers a question writes the answer in the section it concerns.
It does not edit this table: #494 removes the answered rows.

| Question | Decided by | Blocks |
| --- | --- | --- |
| Whether the liveness answer of the api already carries its version. It does not, up to v2.7.0; api#183 adds it | open until api#183 is released | the release notes (#496), device verification (#490) |
| The final value of the minimum api version constant; #402 names it with a provisional value. It is the first release with api#183, above v2.7.0 | #496, once that release exists | the release notes (#496) |
| Whether the bootstrap file and the settings file keep two rules for a higher version: the bootstrap file fails start (#402), the settings file is read (#420) | the author, on #420, in the review of the later task | the first release after v1.0.0 |
| Whether `gatuno-lifecycle` is the app crate or a crate inside the app tier, and the package name of the app crate | the scaffold task (#539) | the app crate |
| Relaunch-and-exit on Android with a foreground service running and a Worker pending, at minSdk and the latest API, single process | a spike with that pass rule | the server-change task |
| The watch type for the state streams and the tokio features it needs | the `session` task (#370) | `session`, `http` |
| Whether rotated tokens that could not be written stay in memory until the process ends, or are thrown away | the author, on #370 | the `session` task (#370) |
| The reachability value while `http` is in the "no server" state | the author, on #377, with #571 | the offline state (#571) |
| Which api response carries the broker port and TLS flag. **Answered:** `GET /interactions/mqtt-topics`, `data.broker` (api v2.6.0) | gatuno-manga/api#177 | nothing |
| The username of the broker connect: `jwt`, as v0.4.1 and api#176 say, or the token's `sub`, which the api's `mqtt-auth.controller.ts` requires | the author, on #378 | the `realtime` task (#378) |
| Length of the connect timeout to the broker | the author, on #597 | "broker unreachable" |
| The reconnect backoff of `realtime`: first delay, factor and cap | the author, on #597 | the live-sync statuses task (#597) |
| Whether `realtime` keeps retrying after it reports "broker unreachable", or stops until the next connect call | the author, on #597 | the live-sync statuses task (#597) |
| Whether the sync indicator shows for "offline" and for "idle" and "connecting"; the table marks the three hidden until then | the author, on #597; #596 and #549 follow | the indicator and its sheet (#596) |
| Which gatuno-manga/api issue gives the status per pushed row. **Answered:** it is part of gatuno-manga/api#178 (api v2.6.0) | nobody | nothing |
| The minimum interval between two sync runs and the retry backoff; #568 proposes 30 s, and 30 s doubling up to 5 min | the author, in the review of #568 | the sync triggers (#568) |
| The maximum size per image file; v0.4.1 has no limit | the author, on #375; #545 uses the same value | the cover store (#375), the page cache (#545) |
| What raises the fatal error state after start | the author, on #571, written in "The app tier" | the global states (#571) |
| Whether the fatal error screen needs Retry or a log export. Decided in #593: it shows the message only, with no button to home (the state never clears, so home would reveal nothing) and no back arrow; system Back is not swallowed and leaves the app, so the user is never trapped. Retry and log export stay open | the author, on #571 and #593 | the error screen (#593) |
| Whether system and user CAs replace the certificates feature. **Answered:** they do (ADR 0005) | nobody | nothing |
| Where the one global trust prompt at a time (`CERT-C11`, `CERT-O3`) goes, if the feature is kept. **Answered:** there is no prompt (ADR 0005) | nobody | nothing |
| Whether the certificate trust list survives a server change, as it does in v0.4.1. **Answered:** there is no trust list (ADR 0005) | nobody | nothing |
| Where the profile image is resized: in the screen with the limits of `profile`, or in Rust with an image codec | the author, on #416 | the profile use cases (#416) |
| Whether the long-press quick actions and the row actions of the book card are dropped from v1.0.0 | the author, on #437 | the book card frames (#437) |
| Whether the page long-press menu of the image reader is dropped from v1.0.0 | the author, on #472 | the image reader frames (#472) |
| The minimum number of devices and of days of real use per device for the soak to exit | the author, on #497, before the first release candidate is tagged | the soak exit (#497) |
| Where the ready query is implemented: a `tools issues ready` subcommand in the `tools` repository, or a `just` recipe over `gh` | the author, on #590 | the ready query (#590) |
| How `area:*` labels follow the feature list | the issue rewrite | nothing |

## Parity

`docs/parity/` stays the definition of done: behaviour parity with v0.4.1,
row by row (d13). Two things connect it to this design:

- [parity-placement.md](parity-placement.md) gives every row its home. When
  that table and an issue disagree on a row's home, the issue that cites the
  row is the authority.
- A row has two records. The task that cites a row ticks it when its tests
  pass. Device verification is a separate "device-verified" mark. #542 defines
  the mark and its waiver and writes both in `docs/parity/README.md`:
  - The mark on a checklist row is the suffix `(device: <build>)` at the end
    of the row's line. `<build>` names the build that was checked: a tag, for
    example `v1.0.0-rc.1`, or the short commit hash of `main` when no tag
    exists yet (7 to 12 lower-case hexadecimal digits, for example
    `05c0ba7`). One regular expression accepts both forms. On a gap row it is
    the same text after the status,
    in the Status cell: `done (device: <build>)`.
  - A waiver is `(device: waived, #N)` in the same place. #N is the issue that
    records the reason and the author's agreement. A waiver with no issue
    number is invalid.
  - Only #490 sets a mark or a waiver. A task that changes a marked row's
    behaviour removes the mark in the same pull request.
  - The soak exit (#497) and the release checks (#504) need every row marked
    or waived. The tick alone does not pass the gate.
- A decision that changes a row must amend the row in the same pull request
  as the code. The rows this design changes, by topic:

| Topic | Rows |
| --- | --- |
| Server change restarts, signs out and wipes | `SET-C5`, `SET-C6`, `SET-C7`, `WELC-C5`, `DOWN-C18` |
| Sign-out sequence | `AUTH-C18`, `USER-C14` |
| Guest rows at sign-in | `SYNC-C4`, `SYNC-C5`, `READ-C26` |
| Newest save wins, stamps, cursor, results per row | `SYNC-C2`, `SYNC-C5`, `SYNC-C6`, `SYNC-C8`, `SYNC-G1`, `SYNC-G3`, `READ-C23`, `READ-C24`, `READ-C25`, `READ-O7`, `READ-G6`, `BOOK-C13`, `BOOK-C15`; new: `READ-C29` to `READ-C31`, `SYNC-C13` to `SYNC-C15` |
| Previous and Next push the chapter | `READ-C12`, `READ-G3` |
| Covers, chapter list, recent books and throttling | new: `BOOK-C25`, `BOOK-C26`, `HOME-C22`, `DOWN-C22`, `DOWN-C23`, `READ-C33`, `READ-C34` |
| Features of the website in v1.0.0 | new: `BOOK-C22` to `BOOK-C24`, `HOME-C21`, `READ-C32` |
| Broker port and TLS flag from the api | `SYNC-C9`, `SYNC-C10`, `SYNC-G4`, `SYNC-G5`, `SYNC-G6`, `SYNC-G8` |
| Sync status indicator in the reader overlay bar, with a sheet and Retry | `SYNC-C12`, `SYNC-A1`, `SYNC-G7`; `READ-C10`, the top bar that holds the indicator |
| Minimum api at the probe | `WELC-C3`, `WELC-G3`, `SET-C5` |
| Unreadable lock value means locked; the recover values; Reset on the cover | `LOCK-C9`, `LOCK-C6` |
| Sign-in with no return target closes the authentication screens | `AUTH-C1` |
| A verified challenge with no return target closes the authentication screens (#412) | `AUTH-C9` |
| MFA challenge token in memory only, not a destination input | `AUTH-R3` |
| Only the return target is pushed with the challenge (#407) | `AUTH-C8` |
| Destinations, not URL paths | `REQ-R3`, `HOME-R5`, `READ-C13` |
| Refresh failure policy | `AUTH-C12`, `AUTH-C13`, `AUTH-C15`, `AUTH-C16` |
| Clean slate, no v0.x data | `SET-C15`, `DOWN-C21` |

The list comes from the fifth plan-review round and the second plan review,
and is a starting point: the task that implements a topic checks each row's
text before amending it.

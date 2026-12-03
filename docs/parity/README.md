# Parity checklists

Gatuno v1.0.0 is a rewrite as an Android-only app (Rust core, Kotlin Compose
screens). Its definition of done is behaviour parity with the Flutter release
**v0.4.1** for all 13 features: capabilities, routes, offline behaviour and
accessibility including TalkBack. Visuals follow the refined Figma frames, not
the Flutter look. Context and decisions: epic #331 (decisions 12 and 13),
checklists #360, this skeleton #361.

Every file here was written from the `v0.4.1` tag, not from `main`.

## Features

| Feature | Checklist | Row prefix |
| --- | --- | --- |
| App lock | [app_lock.md](app_lock.md) | `LOCK` |
| Authentication | [authentication.md](authentication.md) | `AUTH` |
| Book requests | [book_requests.md](book_requests.md) | `REQ` |
| Books | [books.md](books.md) | `BOOK` |
| Certificates | [certificates.md](certificates.md) | `CERT` |
| Downloads | [downloads.md](downloads.md) | `DOWN` |
| Home | [home.md](home.md) | `HOME` |
| Library | [library.md](library.md) | `LIB` |
| Reading | [reading.md](reading.md) | `READ` |
| Settings | [settings.md](settings.md) | `SET` |
| Sync | [sync.md](sync.md) | `SYNC` |
| Users | [users.md](users.md) | `USER` |
| Welcome | [welcome.md](welcome.md) | `WELC` |

## How a file is laid out

Each file has four checklists and a gap table:

- **Capabilities**: what a user can do, with limits, defaults and persistence.
- **Routes and guards**: the routes the feature defines (counted where they are
  defined, not where they are mounted; settings, requests and book details are
  mounted again in every tab branch) and any redirect or guard.
- **Offline behaviour**: what works with the server unreachable and what fails.
- **Accessibility**: the semantics and TalkBack behaviour the app implements.
- **Known gaps**: behaviour that was wrong or missing in v0.4.1.

Capability, route, offline and accessibility rows are checkboxes with stable
IDs (`AUTH-C1`, `-R`, `-O`, `-A`). Gap rows (`-G`) are table rows whose Status
is their tick, see "Known gaps". A feature story ticks a row when the Compose
implementation matches it. IDs are never renumbered or reused, so issues and
#488 can cite them. All checkboxes start unticked: the release soak (#331
decision 15a) needs every checkbox ticked, except a row that is not a
checkbox (it records behaviour v1 drops, such as `CERT-C10`) and rows marked
conditional on a spike (the certificates rows and `SET-C13`, conditional on
`CERT-G2`), which are waived if spike #426 drops the feature.

## Known gaps

The v0.4.1 release validation (issue #501) found only release-pipeline
problems, listed below, and none belongs to one feature. The per-feature gap
tables therefore come from three other sources, each cited in the row:

- the Flutter bugs closed as superseded in the v0.5 to v0.7 retriage (#334):
  #137, #150, #167, #174, #179, #181, #189, #199, #200, #201 and #274, each in
  exactly one feature;
- behaviour changes already decided in #331 (for example the dropped
  hostname-mismatch certificate acceptance, MQTT over TLS, document
  chapters staying a placeholder);
- user-observable limits visible in the v0.4.1 code, cited as `path:line`.

The superseded bugs are known bugs v1 must not repeat, not behaviour to copy.

The **v1 decision** column follows one policy:

- defects and accessibility or localization fixes default to `fix in v1`;
- features v0.4.1 never had are non-goals for v1.0.0 (#331), so the default is
  `defer to v1.1.0 (non-goal, #331)`;
- security behaviour such as blocking screenshots defaults to
  `keep as v0.4.1`;
- iOS-only behaviour is `drop (iOS dropped)`;
- a behaviour #331 already settled uses its own value
  (`keep placeholder (non-goal, #331)`, `drop (decision #331 9)`), and one that
  waits on a spike is `open (spike #426)`.

The **Status** column moves `default` (a proposal), then `confirmed` (the
author settled the replicate-or-fix question for the row, the open question in
#331), then `done` (implemented and verified). Rows #331 already decided start
as `confirmed` and cite the decision; the `defer to v1.1.0` rows are this
policy applied by default, not a #331 decision, so they start as `default`. A feature story closes only when its gap
rows are `confirmed` and, for `fix` and `drop` decisions, `done`. Gap rows are
not checkboxes: the `done` status is their tick, and the release soak (#331
decision 15a) needs every checklist row ticked and every gap row `done` or a
confirmed keep or defer.

The accessibility checklist holds the positive requirements v1 must meet, and
deficiencies of v0.4.1 are gap rows, so TalkBack parity is not a row that is
satisfied by reproducing a defect.

### Release-pipeline gaps (issue #501)

Recorded, not fixed in Flutter app code, and not parity rows:

1. `release.yml` had no JDK pin, so the first v0.4.1 Android build failed on
   the runner's JDK 25 with the Gradle 8.14 wrapper. Fixed as release
   infrastructure in #507; the tag was force-moved once (9ac1ce3 to 26bab0e).
2. TRIG-02 (invalid tag fails early) and TRIG-04 (quality gate blocks) were not
   exercised, TRIG-03 was only partly seen, and no `v*` tag protection ruleset
   was found.
3. Release signing uses a throwaway key on a fresh runner, so no v0.x release
   upgrades in place (stated in the release notes).

## Amending a row

A design or decision that changes a parity row edits the matching file in the
same issue, with the reason in the row or its gap entry (#331 decision 13).
#488 verifies the app against the amended checklists. Keep this directory in
step with the code only through those edits: do not regenerate a file from
`main`.

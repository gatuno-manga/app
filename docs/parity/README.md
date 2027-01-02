# Parity checklists

Gatuno v1.0.0 is a rewrite as an Android-only app (Rust core, Kotlin Compose
screens). Its definition of done is behaviour parity with the Flutter release
**v0.4.1** for all 13 parity areas: capabilities, routes, offline behaviour and
accessibility including TalkBack. The checklists are grouped by v0.4.1 feature
folder and describe behaviour, not structure: they do not say which crate or
Kotlin module implements a row. Visuals follow the refined Figma frames, not
the Flutter look. Context and decisions: epic #331 (decisions 12 and 13),
checklists #360, this skeleton #361.

The design of the app is [docs/architecture/README.md](../architecture/README.md).
[parity-placement.md](../architecture/parity-placement.md) is the record of the
first placement run, which gave each row a home. It predates later decisions
(it still places `LOCK-C1`, `LOCK-C4`, `LOCK-C10` and `LOCK-C15` in `app-lock`
and has no `device` rows), so it is not the authority: when it disagrees with
the open issue that cites a row, that issue decides the row's home and its
implementer.

Every file here was written from the `v0.4.1` tag, not from `main`.

## Texts that differ from v0.4.1 on purpose

The owner approved one word for one thing on 2027-01-02 (#1004; the list is in
[figma.md](../figma.md), "Brand"). Where v0.4.1 used another word, the native app
differs on purpose, and no row is failed for it. A row that says "Retry" names the
control, whose label is **Try again** / **Tentar novamente**.

| Rule | v0.4.1 | Native app | Rows of |
| --- | --- | --- | --- |
| Try again | Retry; Tentar (selection bar) | Try again; Tentar novamente | every error view, `DOWN-C4` |
| Entrar | Faça Login para Solicitar (Sign In to Request) | Entrar para pedir (Sign in to request) | Home |
| Pedido, pedir | Solicitar livro; Solicitado em; Solicite a adição | Pedir livro; Pedido em; Peça a adição | Settings, Book requests, Home |
| aparelho | neste dispositivo (logs) | neste aparelho | Settings |
| Excluir | apagado, limpa, Trocar e apagar (server change) | excluídos, Trocar e excluir; English "will be deleted" | Settings |
| Capital on the first word only | Sign In, Sign Up, Sign Out, Go Back, My Profile, Latest Updates, Next Chapter, Book Requests, Sensitive Content, Confirm Password, the sort and year filter names, the certificate titles, API Base URL, and their Portuguese forms | Sign in, Sign up, Sign out, Go back and so on | every feature |
| Decimal separator | a chapter "10.5" in both languages | "10,5" in Portuguese | Books, Reading |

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
is their tick, see "Known gaps". The task that cites a row ticks it when its tests
pass, whatever tier the task is in. The tick is not device verification, see
"Device verification". IDs are never renumbered or reused, so issues and
#488 can cite them. All checkboxes start unticked: the release soak (#331
decision 15a) needs every checkbox ticked, except a row that is not a
checkbox (it records behaviour v1 drops, such as `CERT-C10`) and rows marked
conditional on a spike (the certificates rows and `SET-C13`, conditional on
`CERT-G2`), which are waived if spikes #433 and #434 drop the feature.

## Device verification

A row has two records with two owners. The tick says the tests of the task that
cites the row pass. The **device-verified mark** says the row was seen on a
device against a real server.

- **Mark.** On a checklist row it is the suffix `(device: <build>)` at the end
  of the row's line. `<build>` names the build that was checked: a tag, or the
  short commit hash of `main` when no tag exists yet (7 to 12 lower-case
  hexadecimal digits). On a gap row it is the same text after the status, in the
  Status cell.
- **Waiver.** `(device: waived, #N)` in the same place, where `#N` is the issue
  that records the reason and the author's agreement. A waiver with no issue
  number is invalid. A row carries at most one suffix, a mark or a waiver.
- **Who writes it.** Only #490 sets a mark or a waiver. A story or a task never
  sets, edits or removes one, except that a task that changes a marked row's
  behaviour removes the mark in the same pull request.
- **Who reads it.** The release gate: #497 and #504 need every row marked or
  waived, except the rows they already exempt (rows that are not checkboxes,
  rows waived by a spike, confirmed `keep` and `defer` gap rows). The tick alone
  does not pass the gate. `just parity-check` (added by #504) lists the rows that
  are ticked and neither marked nor waived.

#490, #497 and #504 parse the suffix with these regular expressions. The mark
has one expression that accepts both forms of `<build>`:

```text
mark:   \(device: (v\d+\.\d+\.\d+(-rc\.\d+)?|[0-9a-f]{7,12})\)
waiver: \(device: waived, #[1-9]\d*\)
```

Examples:

```text
- [x] **AUTH-C1** Sign-in works. (device: v1.0.0-rc.1)
- [x] **AUTH-C2** Sign-in works. (device: 05c0ba7)
- [ ] **CERT-C1** The list opens. (device: waived, #433)
| AUTH-G1 | ... | ... | fix in v1 | done (device: 05c0ba7) | ... |
```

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
  waits on a spike is `open (spikes #433, #434)`.

After the triage (#543) no gap row of the per-feature tables reads `fix in v1`
with status `default`: each is one of three values, set by the author, with
status `confirmed`:

- `fix`: v1 does not repeat the defect. The Notes cell states the fixed
  behaviour in one sentence a test or a device check can decide, and names the
  open issue that implements it. The story's "Done when" needs the row `done`.
- `keep`: v1 keeps the v0.4.1 behaviour on purpose. The Notes cell gives the
  reason. The story's "Done when" needs only `confirmed`, and its tests assert
  the kept behaviour.
- `defer to v1.1.0`: the row is outside v1.0.0. The Notes cell gives the
  reason. The story's "Done when" needs only `confirmed`.

The certificates rows (`CERT-G3` to `CERT-G5`) are `fix` conditional on
`CERT-G2`: they are waived if spikes #433 and #434 drop the feature.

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

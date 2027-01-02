# Parity placement

This file gives every row of the [parity checklists](../parity/README.md) one
home in the new architecture described in [README.md](README.md). It is a test
of the placement rules, not a design of its own: if the rules are good, every
behaviour of Flutter v0.4.1 lands in exactly one place without argument. The
rows that did not are listed in "Rows that tested the rules".

When this table and an issue disagree on a row's home, the issue that cites
the row is the authority. The table was brought in line with the design on
2026-12-04, after the second plan review; an issue written later may move a
row again.

The four rules, asked in order, stopping at the first yes:

1. It talks to the outside world and has no app meaning: a **capability**.
2. It owns data or rules that more than one feature needs: a **domain**.
3. It is one place the user navigates to, with its own use cases: a
   **feature**.
4. It spans or hosts features: the **app** tier, rendered by the **platform
   shell**.

The crate lists are the current output of those rules, not a fixed input:

- Capabilities: `http`, `session`, `store`, `realtime`, `images`, `logging`,
  `device` (the biometric prompt gate, "device can authenticate", the
  lifecycle and network values).
- Domains: `content`, `progress`, `downloads`, `preferences`, `account`.
- Features: `welcome`, `authentication`, `profile`, `settings`, `app-lock`,
  `home`, `browse`, `book-details`, `reader`, `library`, `book-requests`,
  `certificates` (conditional on spike #433/#434). `welcome` is a
  Kotlin module with no Rust crate: a row placed there is implemented by
  the Compose screen, and its rule, if it has one, is in a row placed in
  `app`.
- App tier: the Rust app crate (`app`) and the Kotlin `platform shell`.

How to read the tables:

- **Home** is the one tier and crate that must implement the behaviour the
  row describes. A row about what a screen shows or does goes to that
  feature; a row about a rule that holds whatever screen is open goes to the
  domain or capability.
- A feature is its Rust crate plus its Compose screen. A row whose note says
  "the screen starts" is done by the screen with the platform's own APIs (an
  intent, the share sheet, a picker, the camera), and Rust gets the result.
  There is no port for it.
- **Uses** lists the other crates the row needs.
- **Note** is filled only where the placement is not obvious. "See tests"
  points at the section "Rows that tested the rules".
- Rows that v1 drops (iOS rows, `CERT-C10`) are still placed, at the home
  they would have had, so the coverage check stays simple.

## App lock

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| LOCK-C1 | feature: app-lock | preferences, device | Proves the user through the prompt gate of `device`; see tests |
| LOCK-C2 | app | preferences, device | Lock state machine; start locked is a forced redirect |
| LOCK-C3 | feature: app-lock | preferences | Values and default live in `preferences` |
| LOCK-C4 | app | preferences, device | Lock state machine; a pause while "prompt showing" is true is ignored; see tests |
| LOCK-C5 | feature: app-lock | preferences, device | Default lives in `preferences`; the biometric proof goes through the gate |
| LOCK-C6 | feature: app-lock | app | Cover screen; Unlock is an `app` command |
| LOCK-C7 | feature: app-lock | device | The outcomes are the port's |
| LOCK-C8 | platform shell | preferences | Window flag, driven by the enabled value |
| LOCK-C9 | domain: preferences | | Protected values in the secret store; amended: unreadable means locked; see tests |
| LOCK-C10 | capability: device | | "Device can authenticate"; the shell supplies it again on each resume; see tests |
| LOCK-C11 | feature: settings | device, preferences | The hub reads "device can authenticate"; the notice on the page is `app-lock`; see tests |
| LOCK-C12 | feature: app-lock | preferences | |
| LOCK-C13 | platform shell | device | The shell implements the prompt port |
| LOCK-C14 | platform shell | app | Keeps the back stack under the cover |
| LOCK-C15 | capability: device | | The prompt gate; `app` and `app-lock` both call it; see tests |
| LOCK-R1 | app | app-lock | Global cover, not a destination |
| LOCK-R2 | feature: app-lock | | Linked from `settings`; mounted by `app` |
| LOCK-O1 | feature: app-lock | preferences, device | The lock rules of the row are `app` (LOCK-C2, LOCK-C4) |
| LOCK-A1 | feature: app-lock | | |
| LOCK-A2 | feature: app-lock | | |
| LOCK-A3 | platform shell | | Hides the app under the cover |
| LOCK-A4 | feature: app-lock | | Shared button; see tests |
| LOCK-G1 | platform shell | preferences | Same as LOCK-C8 |
| LOCK-G2 | feature: app-lock | | Shared button; see tests |
| LOCK-G3 | platform shell | | iOS, dropped |

## Authentication

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| AUTH-C1 | feature: authentication | session, http | `app` resolves the destination after success |
| AUTH-C2 | feature: authentication | | |
| AUTH-C3 | feature: authentication | session, http | |
| AUTH-C4 | feature: authentication | | |
| AUTH-C5 | feature: authentication | | |
| AUTH-C6 | feature: authentication | | Shared button; see tests |
| AUTH-C7 | feature: authentication | | Autofill is Compose-side; see tests |
| AUTH-C8 | feature: authentication | session | |
| AUTH-C9 | feature: authentication | session, http | |
| AUTH-C10 | feature: authentication | | |
| AUTH-C11 | capability: session | | |
| AUTH-C12 | capability: session | http | Local sign-out overlaps the `app` flow; see tests |
| AUTH-C13 | capability: session | http | When to refresh; see tests |
| AUTH-C14 | capability: session | | `app` calls the pause and resume entries from the `device` lifecycle value |
| AUTH-C15 | capability: http | session | The refresh call itself; see tests |
| AUTH-C16 | capability: http | session | |
| AUTH-C17 | capability: http | | |
| AUTH-C18 | app | session, http | Sign-out flow |
| AUTH-C19 | capability: session | | Identity has app meaning; see tests |
| AUTH-C20 | capability: session | | `app` calls the entry when `http` reports the server reachable |
| AUTH-C21 | feature: authentication | | Fallback destination comes from `app` |
| AUTH-C22 | feature: authentication | | |
| AUTH-R1 | feature: authentication | | Entry contract; `app` mounts it outside tabs |
| AUTH-R2 | feature: authentication | | Same as AUTH-R1 |
| AUTH-R3 | feature: authentication | | |
| AUTH-R4 | app | session | Guards are forced redirects |
| AUTH-O1 | feature: authentication | http | |
| AUTH-O2 | capability: session | http | |
| AUTH-O3 | app | session, http | Sign-out flow |
| AUTH-A1 | feature: authentication | | |
| AUTH-A2 | feature: authentication | | Shared button; see tests |
| AUTH-A3 | feature: authentication | | |
| AUTH-A4 | feature: authentication | | |
| AUTH-G1 | capability: logging | http | Redaction rule belongs to the logger |
| AUTH-G2 | feature: authentication | | Shared button; see tests |
| AUTH-G3 | feature: authentication | | |
| AUTH-G4 | feature: authentication | | `keep`: the challenge token stays in memory, so the screen is not rebuilt after process death |
| AUTH-G5 | feature: authentication | | |

## Book requests

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| REQ-C1 | feature: book-requests | http | No domain: one feature owns the data |
| REQ-C2 | feature: book-requests | http | |
| REQ-C3 | feature: book-requests | | |
| REQ-C4 | feature: book-requests | | The screen starts the intent; see tests |
| REQ-C5 | feature: book-requests | | |
| REQ-C6 | feature: book-requests | | |
| REQ-C7 | feature: book-requests | http | |
| REQ-C8 | feature: book-requests | | |
| REQ-C9 | feature: home | session | Split with `settings` (SET-C10); see tests |
| REQ-R1 | app | book-requests | Mounting under every tab |
| REQ-R2 | app | book-requests | Mounting under every tab |
| REQ-R3 | app | | Legacy paths; may not exist in v1 |
| REQ-R4 | app | session | A missing guard is still a guard decision |
| REQ-O1 | feature: book-requests | store, http | |
| REQ-O2 | feature: book-requests | http | |
| REQ-O3 | feature: home | http | The disabled button is on home |
| REQ-A1 | feature: book-requests | | |
| REQ-A2 | feature: book-requests | | |
| REQ-A3 | feature: book-requests | | |
| REQ-G1 | feature: book-requests | | |
| REQ-G2 | feature: book-requests | store, http | A queue would need a domain; see tests |
| REQ-G3 | app | session | Guard |
| REQ-G4 | feature: book-requests | | |
| REQ-G5 | feature: book-requests | | Screen-state lifetime; see tests |
| REQ-G6 | feature: book-requests | | |

## Books

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| BOOK-C1 | feature: browse | content | |
| BOOK-C2 | feature: browse | content | |
| BOOK-C3 | feature: browse | content | |
| BOOK-C4 | feature: browse | | |
| BOOK-C5 | feature: browse | content | |
| BOOK-C6 | feature: browse | content | |
| BOOK-C7 | feature: browse | | |
| BOOK-C8 | feature: browse | preferences | One-screen setting; see tests |
| BOOK-C9 | domain: content | preferences | A `content` rule for every book list; see tests |
| BOOK-C10 | feature: browse | | Entry contract; callers go through `app` |
| BOOK-C11 | feature: browse | | Opens `book-details` in the current tab |
| BOOK-C12 | feature: book-details | content, images | |
| BOOK-C13 | feature: book-details | progress, content | Opens `reader` |
| BOOK-C14 | feature: book-details | content | |
| BOOK-C15 | feature: book-details | progress, content | |
| BOOK-C16 | feature: book-details | downloads | |
| BOOK-C17 | feature: book-details | downloads | |
| BOOK-C18 | feature: book-details | downloads | |
| BOOK-C19 | feature: book-details | downloads | |
| BOOK-C20 | feature: book-details | downloads, session | The message; the rule is DOWN-G6 |
| BOOK-C21 | feature: book-details | downloads | |
| BOOK-R1 | app | browse | Tab root is a top-level destination |
| BOOK-R2 | app | book-details | Mounting under every tab |
| BOOK-R3 | feature: book-details | content | |
| BOOK-R4 | feature: reader | | |
| BOOK-O1 | domain: content | store, http | Read-through rule; the notice is `browse`; see tests |
| BOOK-O2 | feature: browse | http | |
| BOOK-O3 | feature: browse | http | |
| BOOK-O4 | feature: browse | content | |
| BOOK-O5 | feature: browse | http | |
| BOOK-O6 | feature: browse | content | |
| BOOK-O7 | domain: content | store, http | Read-through rule |
| BOOK-O8 | feature: book-details | downloads, http | |
| BOOK-A1 | feature: book-details | downloads | |
| BOOK-A2 | feature: browse | | |
| BOOK-A3 | feature: browse | | |
| BOOK-A4 | feature: browse | | |
| BOOK-A5 | feature: book-details | | |
| BOOK-A6 | feature: book-details | | |
| BOOK-G1 | feature: book-details | http | |
| BOOK-G2 | feature: browse | | |
| BOOK-G3 | feature: browse | | |
| BOOK-G4 | domain: content | store | The fix is caching tag and author lists |
| BOOK-G5 | feature: book-details | | |
| BOOK-G6 | feature: book-details | | Button is unwired in v0.4.1; see tests |

## Certificates

Every row here is conditional on spike #433/#434 (`CERT-G2`). Since then the
feature was dropped ([ADR 0005](../decisions/0005-server-certificate-trust.md)): no row here has a home.

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| CERT-C1 | feature: certificates | http | Dialog content; `app` raises it; see tests |
| CERT-C2 | capability: http | | Trust store and retry; see tests |
| CERT-C3 | capability: http | | |
| CERT-C4 | capability: http | | |
| CERT-C5 | feature: certificates | http | |
| CERT-C6 | feature: certificates | http | The screen starts the file picker and passes Rust the file; see tests |
| CERT-C7 | feature: certificates | | |
| CERT-C8 | feature: certificates | http | |
| CERT-C9 | capability: http | | Trust store persistence; see tests |
| CERT-C10 | capability: http | | Dropped in v1 |
| CERT-C11 | app | certificates, http | One global prompt at a time |
| CERT-C12 | capability: http | | Scope is wider in v1; see tests |
| CERT-R1 | feature: certificates | | Split: the dialog part is `app` |
| CERT-O1 | feature: certificates | http | |
| CERT-O2 | capability: http | | Error classification |
| CERT-O3 | app | | Moot once `app` owns the prompt state |
| CERT-A1 | feature: certificates | | |
| CERT-A2 | feature: certificates | | Same home as CERT-C1 |
| CERT-G1 | capability: http | | |
| CERT-G2 | feature: certificates | http | Decides the whole feature and the trust store |
| CERT-G3 | capability: http | | Certificate parsing |
| CERT-G4 | capability: http | | The message is `certificates` |
| CERT-G5 | feature: certificates | | |

## Downloads

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| DOWN-C1 | feature: book-details | downloads | |
| DOWN-C2 | domain: downloads | | States; labels are rendered by `book-details` |
| DOWN-C3 | domain: downloads | content | |
| DOWN-C4 | feature: book-details | downloads | |
| DOWN-C5 | feature: book-details | downloads | |
| DOWN-C6 | feature: book-details | downloads | Reasons come from `downloads` |
| DOWN-C7 | feature: book-details | downloads | |
| DOWN-C8 | domain: downloads | content, http, store | |
| DOWN-C9 | domain: downloads | content | |
| DOWN-C10 | domain: downloads | | Shell hosts the Worker and shows the notification |
| DOWN-C11 | platform shell | | Permission request |
| DOWN-C12 | domain: downloads | http | |
| DOWN-C13 | domain: downloads | preferences, device | Split: value in `preferences`; the network value is `device`; see tests |
| DOWN-C14 | domain: downloads | content | |
| DOWN-C15 | domain: downloads | content | |
| DOWN-C16 | domain: downloads | http, device | Watches the `device` lifecycle and `http` reachability itself |
| DOWN-C17 | domain: downloads | session | Shell hosts the Worker |
| DOWN-C18 | app | downloads | Server change and sign-out flows |
| DOWN-C19 | domain: downloads | content, images | Composition with `content`; see tests |
| DOWN-C20 | domain: downloads | | |
| DOWN-C21 | domain: downloads | store | |
| DOWN-R1 | domain: downloads | | No feature by design; surfaces listed elsewhere |
| DOWN-R2 | feature: book-details | downloads, session | Message and action; the rule is DOWN-G6 |
| DOWN-O1 | feature: reader | downloads, content | Composition; see tests |
| DOWN-O2 | feature: book-details | downloads, http | |
| DOWN-O3 | domain: downloads | http | |
| DOWN-O4 | domain: downloads | store | `app` startup recovery calls it |
| DOWN-O5 | domain: downloads | http | |
| DOWN-A1 | feature: book-details | downloads | |
| DOWN-A2 | feature: settings | | |
| DOWN-A3 | platform shell | downloads | Notification display |
| DOWN-G1 | domain: downloads | | iOS, dropped |
| DOWN-G2 | domain: downloads | | |
| DOWN-G3 | domain: downloads | | Rule meaning; the label follows it |
| DOWN-G4 | domain: downloads | preferences | |
| DOWN-G5 | feature: library | downloads, content | The page of every download (#986) |
| DOWN-G6 | domain: downloads | session | |
| DOWN-G7 | feature: reader | downloads | Placeholder is the reader's |

## Home

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| HOME-C1 | feature: home | account | Action opens `settings` |
| HOME-C2 | feature: home | content, images | Opens `book-details` |
| HOME-C3 | feature: home | | |
| HOME-C4 | feature: home | | |
| HOME-C5 | feature: home | | |
| HOME-C6 | feature: home | content | Opens `browse` with a launch intent |
| HOME-C7 | feature: home | content | Opens `browse` with a launch intent |
| HOME-C8 | feature: home | progress, session, content | |
| HOME-C9 | feature: home | | |
| HOME-C10 | feature: home | | |
| HOME-C11 | feature: home | session | Opens `book-requests` or `authentication` |
| HOME-C12 | feature: home | http, content | |
| HOME-C13 | app | | Which tabs; bar or rail is the shell; see tests |
| HOME-C14 | platform shell | | Tab state |
| HOME-C15 | platform shell | | Back stack; scroll to top is the screen's |
| HOME-C16 | app | | Pushed-route mounting |
| HOME-C17 | app | | Start destination |
| HOME-C18 | app | logging | Error screen, rendered by the shell |
| HOME-R1 | app | home | Tab root |
| HOME-R2 | app | | Pushed-route mounting |
| HOME-R3 | app | | |
| HOME-R4 | app | | |
| HOME-R5 | app | | Legacy paths; may not exist in v1 |
| HOME-R6 | app | | |
| HOME-O1 | feature: home | content, progress | |
| HOME-O2 | feature: home | content, http | |
| HOME-O3 | feature: home | http | |
| HOME-O4 | feature: home | http | |
| HOME-O5 | app | http | Banner state; the shell renders it |
| HOME-A1 | feature: home | | |
| HOME-A2 | feature: home | | |
| HOME-A3 | feature: home | | Shared components; see tests |
| HOME-A4 | platform shell | | Tab item rendering |
| HOME-A5 | platform shell | | Tab item rendering |
| HOME-A6 | platform shell | | Banner rendering |
| HOME-G1 | feature: home | | Screen-state lifetime; see tests |
| HOME-G2 | feature: home | | |
| HOME-G3 | feature: home | | |
| HOME-G4 | feature: home | progress, content | Opens the reading history, `HOME-C23` to `HOME-C26` |
| HOME-G5 | feature: home | | |
| HOME-G6 | platform shell | | Error screen rendering |

## Library

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| LIB-C1 | feature: library | account, downloads, content | Profile action as on home; the downloads page (#986) |
| LIB-C2 | feature: library | | |
| LIB-R1 | app | library | Tab root |
| LIB-R2 | app | | Pushed-route mounting |
| LIB-O1 | feature: library | | |
| LIB-A1 | feature: library | | |
| LIB-G1 | feature: library | | |
| LIB-G2 | feature: library | | |

## Reading

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| READ-C1 | feature: reader | content | |
| READ-C2 | feature: reader | | |
| READ-C3 | feature: reader | | |
| READ-C4 | feature: reader | content | |
| READ-C5 | feature: reader | | |
| READ-C6 | feature: reader | images | |
| READ-C7 | feature: reader | | |
| READ-C8 | feature: reader | | |
| READ-C9 | feature: reader | | |
| READ-C10 | feature: reader | | |
| READ-C11 | feature: reader | | |
| READ-C12 | feature: reader | | Back stack effect is the shell's |
| READ-C13 | feature: reader | | No URL in v1; becomes the saved position |
| READ-C14 | feature: reader | preferences | |
| READ-C15 | feature: reader | preferences | Same controls as SET-C4; see tests |
| READ-C16 | domain: preferences | | Values and defaults |
| READ-C17 | domain: preferences | | Values and default |
| READ-C18 | domain: preferences | | Limits and defaults |
| READ-C19 | domain: preferences | | Limits |
| READ-C20 | feature: reader | preferences | The ruler is drawn by the reader |
| READ-C21 | domain: preferences | | Preset rule; the chips are the screens' |
| READ-C22 | domain: preferences | store | |
| READ-C23 | domain: progress | store | The reader reports pages |
| READ-C24 | domain: progress | | Rule lived in the view model |
| READ-C25 | domain: progress | session, http | Once-per-session guard stays in `reader`; see tests |
| READ-C26 | domain: progress | session, realtime | Sign-in fan-out; see tests |
| READ-C27 | domain: progress | | |
| READ-C28 | feature: reader | downloads, content | Composition; see tests |
| READ-R1 | feature: reader | | Entry contract; `app` mounts it outside tabs |
| READ-R2 | feature: reader | | Entry contract |
| READ-R3 | feature: reader | | |
| READ-R4 | app | | Shell pops; `app` gives the fallback destination |
| READ-O1 | feature: reader | downloads, content | Composition; see tests |
| READ-O2 | feature: reader | http | |
| READ-O3 | feature: reader | http | |
| READ-O4 | feature: reader | http | |
| READ-O5 | feature: reader | downloads, http | |
| READ-O6 | domain: progress | store | |
| READ-O7 | domain: progress | store, http | |
| READ-O8 | domain: preferences | store | |
| READ-A1 | feature: reader | | |
| READ-A2 | feature: reader | | |
| READ-A3 | feature: reader | | Shared with `settings`; see tests |
| READ-A4 | feature: reader | | |
| READ-A5 | feature: reader | | Status bar icons are set through the shell |
| READ-A6 | feature: reader | | |
| READ-G1 | feature: reader | | |
| READ-G2 | feature: reader | preferences | Deferred |
| READ-G3 | feature: reader | | Back stack effect is the shell's |
| READ-G4 | feature: reader | | Deferred |
| READ-G5 | domain: progress | session | |
| READ-G6 | domain: progress | http | |
| READ-G7 | feature: reader | downloads | |
| READ-G8 | feature: reader | | |

## Settings

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| SET-C1 | feature: settings | preferences | Palettes are drawn by the shell; see tests |
| SET-C2 | domain: preferences | store | |
| SET-C3 | domain: preferences | store | Default and persistence; the switch is `settings` |
| SET-C4 | feature: settings | preferences | Same controls as READ-C15; see tests |
| SET-C5 | app | http | Probe and save; the form is `settings`; see tests |
| SET-C6 | feature: settings | downloads | Confirmation; the change is the `app` flow |
| SET-C7 | app | | Server change flow |
| SET-C8 | feature: settings | preferences | `downloads` applies the rule |
| SET-C9 | feature: settings | account, session | Opens `profile` or `authentication` |
| SET-C10 | feature: settings | session | Opens `book-requests` |
| SET-C11 | feature: authentication | session, http | Split: the entry is `settings`; the screen starts the authenticator and the share sheet; see tests |
| SET-C12 | feature: settings | | Opens `app-lock` |
| SET-C13 | feature: settings | | Opens `certificates`; conditional |
| SET-C14 | feature: settings | logging | The screen starts the share sheet and the viewer; see tests |
| SET-C15 | app | preferences, progress | Three owners; may not apply to v1; see tests |
| SET-C16 | platform shell | | Settings hosts other features; see tests |
| SET-C17 | app | session | Default detail destination; see tests |
| SET-C18 | feature: settings | | |
| SET-R1 | feature: settings | | |
| SET-R2 | feature: settings | | |
| SET-R3 | feature: app-lock | | Same as LOCK-R2 |
| SET-R4 | app | session, authentication | Guard |
| SET-R5 | app | session, profile | Guard |
| SET-R6 | feature: certificates | | Conditional |
| SET-R7 | platform shell | | Back stack; see tests |
| SET-O1 | feature: settings | preferences, logging | |
| SET-O2 | app | http | Server change flow |
| SET-O3 | feature: authentication | http | Split with `profile`; MFA retry is the content |
| SET-A1 | feature: settings | | |
| SET-A2 | feature: settings | | |
| SET-A3 | feature: authentication | | MFA page |
| SET-A4 | feature: settings | | |
| SET-G1 | platform shell | | Theme tokens have no tier; see tests |
| SET-G2 | feature: settings | preferences | Same as SET-C1 |
| SET-G3 | feature: settings | preferences | |
| SET-G4 | feature: settings | logging | |
| SET-G5 | feature: authentication | | MFA page |

## Sync

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| SYNC-C1 | domain: progress | session, http | Watches the `session` and `http` values itself; see tests |
| SYNC-C2 | domain: progress | http, store | |
| SYNC-C3 | domain: progress | store | |
| SYNC-C4 | domain: progress | session | |
| SYNC-C5 | domain: progress | | |
| SYNC-C6 | domain: progress | | |
| SYNC-C7 | domain: progress | | |
| SYNC-C8 | domain: progress | http | |
| SYNC-C9 | domain: progress | realtime, session, device | |
| SYNC-C10 | domain: progress | realtime, session, device | Connection policy has app meaning; watches the `device` lifecycle itself |
| SYNC-C11 | domain: progress | | |
| SYNC-C12 | feature: reader | progress | Indicator and sheet in the reader overlay bar; see tests |
| SYNC-R1 | domain: progress | | |
| SYNC-O1 | domain: progress | store | |
| SYNC-O2 | domain: progress | http | The 2 s debounce is `http`'s reconnect event |
| SYNC-O3 | capability: http | | Reachability, not sync; `app` calls the network-changed and resumed entries; see tests |
| SYNC-O4 | capability: http | | Reachability, not sync |
| SYNC-O5 | domain: progress | | |
| SYNC-O6 | capability: http | | Timeouts |
| SYNC-A1 | feature: reader | progress | Amended: the indicator is announced; the offline banner is HOME-A6; see tests |
| SYNC-G1 | domain: progress | | |
| SYNC-G2 | capability: http | | Suppressed reconnect event |
| SYNC-G3 | domain: progress | http | |
| SYNC-G4 | capability: realtime | | |
| SYNC-G5 | capability: realtime | | Needs the trust store too; see tests |
| SYNC-G6 | domain: progress | realtime | Fallback is a sync rule |
| SYNC-G7 | feature: reader | progress | The sheet's status text and Retry; see tests |
| SYNC-G8 | capability: realtime | logging | |

## Users

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| USER-C1 | feature: profile | account | |
| USER-C2 | domain: account | | Also used by the settings card |
| USER-C3 | feature: profile | account, session | |
| USER-C4 | domain: account | store | `app` sign-out flow clears it |
| USER-C5 | domain: account | session, http | Sign-in fan-out; see tests |
| USER-C6 | domain: account | session | |
| USER-C7 | feature: profile | | The screen starts the gallery picker and the camera; see tests |
| USER-C8 | feature: profile | | Done by the platform picker |
| USER-C9 | domain: account | | Upload rule; `account` owns the upload |
| USER-C10 | domain: account | http | |
| USER-C11 | feature: profile | account | |
| USER-C12 | feature: profile | account | |
| USER-C13 | feature: profile | session | |
| USER-C14 | app | account, session | Sign-out flow; the button is `profile` |
| USER-C15 | domain: account | | |
| USER-C16 | capability: images | account | Avatars are not covers or pages; see tests |
| USER-R1 | feature: profile | | Linked from `settings`; mounted by `app` |
| USER-R2 | app | session | Guard; the card is SET-C9 |
| USER-R3 | platform shell | | Settings hosts other features; see tests |
| USER-O1 | feature: profile | account | |
| USER-O2 | feature: profile | images | |
| USER-O3 | feature: profile | account, http | Sign-out part is the `app` flow |
| USER-A1 | feature: profile | | Shared avatar; see tests |
| USER-A2 | feature: profile | | |
| USER-A3 | feature: profile | | |
| USER-A4 | feature: profile | | |
| USER-G1 | feature: profile | account | Deferred |
| USER-G2 | domain: account | | Same rule as USER-C9 |
| USER-G3 | feature: profile | images | |
| USER-G4 | feature: profile | account | Deferred; a ban could be an `app` state |
| USER-G5 | feature: profile | | |
| USER-G6 | feature: profile | | iOS, dropped |

## Welcome

| Row | Home | Uses | Note |
| --- | --- | --- | --- |
| WELC-C1 | feature: welcome | | |
| WELC-C2 | feature: welcome | | |
| WELC-C3 | app | http | Probe and save, shared with `settings`; amended by the minimum api |
| WELC-C4 | app | | Same normalisation as SET-C5 |
| WELC-C5 | app | | First server set-up flow |
| WELC-C6 | feature: welcome | | |
| WELC-C7 | feature: welcome | | |
| WELC-C8 | feature: welcome | | |
| WELC-C9 | app | | Start destination |
| WELC-C10 | feature: welcome | | |
| WELC-R1 | app | welcome | Start destination |
| WELC-R2 | app | | No forced redirect back |
| WELC-O1 | feature: welcome | app | Shows the typed failure of the `app` probe |
| WELC-A1 | feature: welcome | | |
| WELC-A2 | feature: welcome | | |
| WELC-A3 | feature: welcome | | |
| WELC-G1 | feature: welcome | | |
| WELC-G2 | feature: welcome | | |
| WELC-G3 | app | http, certificates | The probe must return a typed failure |
| WELC-G4 | feature: welcome | | |
| WELC-G5 | feature: welcome | | |
| WELC-G6 | feature: welcome | | |

## Rows that tested the rules

Most rows placed without argument. The ones below did not. They are grouped
by the question they raise, because the same question usually came from
several rows. Each group keeps the text of the test. Where the author then
decided, the group ends with a "Decided" line, and the tables above follow
the decision, not the text of the test.

### 1. Things that talk to the OS and are not in the capability list

Rule 1 says "talks to the outside world and has no app meaning", but the
list covers only network, storage and logs. Three groups of rows need the
OS and found no capability:

- **Device authentication** (`LOCK-C1`, `LOCK-C5`, `LOCK-C10`, `LOCK-C13`,
  `LOCK-C15`): the biometric or credential prompt and the "does this device
  have a screen lock" probe. Placed in `feature: app-lock` or `platform
  shell`, but the feature cannot call the shell under the stated tiers.
  This suggests either a `device-auth` capability implemented on the Kotlin
  side, or a stated rule that the shell may implement a port a Rust crate
  defines.
- **External intents** (`REQ-C4` open a URL, `SET-C11` open an
  authenticator app and share backup codes, `SET-C14` share and open the
  log file, `CERT-C6` file picker, `USER-C7` and `USER-C8` camera, gallery
  and downscaling). Placed at the feature each time. The shell's list
  (render, back stack, tabs, back gesture, permissions, notifications) does
  not mention them. The same port question as above.
- **Secure storage** (`LOCK-C9`, `CERT-C9`, `AUTH-C11`): `session` holds
  secrets for tokens, but app lock settings and certificates were also in
  secure storage in v0.4.1. `LOCK-C9` went to `preferences` over `store`,
  which silently drops the "secure" part. The rules should say whether
  `store` has a protected area or whether only `session` may hold secrets.

Decided: Rust owns a port only when a Rust rule decides when it fires. That
is the biometric prompt, in the `device` capability, with one prompt gate
(`LOCK-C15`) and the "device can authenticate" value (`LOCK-C10`). A screen
starts intents, the share sheet, the file picker and the camera itself and
passes Rust the result, so those rows stay at their feature. `preferences`
keeps protected values through the secret-store port (`LOCK-C9`).

### 2. The app lock is two things

`LOCK-C2`, `LOCK-C4`, `LOCK-C14`, `LOCK-R1` and `LOCK-A3` describe a global
cover with a lock state machine (start locked, re-lock after the grace
period, keep the stack). `LOCK-C3`, `LOCK-C5`, `LOCK-C11`, `LOCK-C12` and
`LOCK-R2` describe a settings page. Rule 3 ("a place the user navigates
to") fits the page only; nobody navigates to the cover. Rule 4 gives the
redirect to `app`, but the re-lock rule (`LOCK-C4`) is neither a redirect
nor a screen. It was placed in `feature: app-lock` with `app` consuming its
state, and `LOCK-C2` in `app`, which splits one state machine over two
tiers. Either the lock state machine is named as app-tier logic, leaving
`app-lock` as a settings page plus a cover screen, or the rules allow a
feature to export a state the app tier reads.

Decided: the lock state machine is app-tier logic, so `LOCK-C2` and `LOCK-C4`
are in `app`. `app-lock` is the settings page and the cover screen.

### 3. Settings hosts other features

`SET-C16`, `SET-C17`, `SET-R7` and `USER-R3`: on wide windows the settings
list shows the profile, app lock, MFA, certificates and download rules
pages beside it. By rule 4 anything that hosts features is app tier, so the
settings feature would be only its list and its own sections, and the
two-pane frame belongs to `app` (which page is the default detail,
`SET-C17`) and the shell (layout and back behaviour, `SET-C16`, `SET-R7`,
`USER-R3`). That is how they are placed, but it means "settings" as the
user sees it is partly an app-tier container. The rules should say so, or
say that list-detail is a rendering mode of the shell and no feature hosts
another.

The same shape gave three split rows where one row names both the entry in
settings and the page it opens: `SET-C11` (MFA: placed in `authentication`,
the entry is `settings`), `LOCK-C11` (placed in `app-lock`, the hidden tile
is `settings`) and `SET-O3` (MFA and profile in one row, placed in
`authentication`). `REQ-C9` is the same with two entries (`home` and
`settings`) and was placed in `home`.

Decided: list-detail is a rendering mode of the shell, and no feature hosts
another. `LOCK-C11` moves to `settings`: the hub reads "device can
authenticate" from `device`.

### 4. Route rows and who owns a route

The "Routes and guards" rows mix three things: a screen's inputs (a
`redirect` query, a chapter id and page), where it is mounted (inside or
outside tabs, under every tab) and its guard. The rules give mounting and
forced redirects to `app` but do not say who owns the entry contract. The
line used here: inputs go to the feature (`AUTH-R1` to `AUTH-R3`,
`READ-R1`, `READ-R2`, `BOOK-R3`), mounting and guards go to `app`
(`REQ-R1` to `REQ-R4`, `BOOK-R1`, `BOOK-R2`, `HOME-R1` to `HOME-R6`,
`LIB-R1`, `LIB-R2`, `SET-R4`, `SET-R5`, `USER-R2`, `AUTH-R4`, `WELC-R1`,
`WELC-R2`). `AUTH-R1`, `AUTH-R2`, `READ-R1` and `BOOK-R1` carry both and
could have gone either way. Per-route guards (`SET-R4`, `SET-R5`,
`USER-R2`, `REQ-G3`) are placed in `app` as forced redirects, although in
v0.4.1 each feature declared its own; the rules should state that a feature
declares "needs a signed-in user" and `app` enforces it.

Related: "back pops, else go home" (`READ-R4`, `AUTH-C21`, `HOME-C18`)
needs the shell to pop and `app` to supply the fallback. `READ-R4` went to
`app` and `AUTH-C21` stayed in its feature because the rest of the row is
the screen; the behaviour is the same in both.

`REQ-R3` and `HOME-R5` (legacy path redirects) and `READ-C13` (rewriting
the URL on each page) describe go_router URLs. A Compose app with a Rust
app crate may have no URL paths at all; these rows probably need a parity
amendment, not a home.

Decided: the app crate owns the destination table with mounting and guards.
A screen's inputs travel in the destination of `open(destination)`. The three
URL rows are amended.

### 5. Shell tabs: which part is app and which is shell

`HOME-C13` to `HOME-C16`, `HOME-A4` to `HOME-A6`, `HOME-G6`. The guidance
says tabs, banner and error screen are app tier, rendered by the shell.
Read row by row, most of these rows are rendering: bar or rail by width,
keeping every tab alive, re-tap behaviour, tab item semantics and size,
banner announcement. Only "which tabs, in what order" (`HOME-C13`), pushed
mounting (`HOME-C16`), the banner's state (`HOME-O5`) and the error
destination (`HOME-C18`) are decisions. So six of these rows went to
`platform shell`, and `HOME-C13` is a split row. That is consistent with
the shell's stated job, but it means the shell carries real parity rows
with accessibility requirements, not "only renders". Also, all of them sit
in `home.md` although none belongs to the home feature: the parity file is
grouped by Flutter folder, the architecture is not.

### 6. Per-screen Compose behaviour: feature or shell?

Every accessibility row and several capability rows (`AUTH-C7` autofill,
`AUTH-C22`, `WELC-C10`, `HOME-C9`, `BOOK-C7`, `READ-A5`) describe
behaviour that exists only in Compose code: semantics, tooltips, 48 dp
targets, live regions, adaptive widths. They were placed at the feature,
reading "feature" as the Rust crate plus its Compose screen. If "feature"
means only the Rust crate, at least the 42 accessibility rows placed at
features have no Rust home and would move to `platform shell`, which
contradicts "the shell only renders and keeps the back stack". The rules
need one sentence: a feature's Compose screen is part of the feature, and
the shell is what is left.

The same gap covers shared UI. `AUTH-C6`, `AUTH-A2`, `AUTH-G2`, `LOCK-A4`,
`LOCK-G2` (the loading button), `USER-A1` (the avatar), `HOME-A3` (cards),
`SET-C4` with `READ-C15`, `READ-A3` (the same reader controls on two
screens) and `SET-G1`, `SET-C1` (theme palettes and tokens) all describe
components or tokens that several features draw. No tier holds a shared
Compose kit or the theme. Each was placed at the feature whose file listed
it, and `SET-G1` at `platform shell`, but one defect (`AUTH-G2`, `LOCK-G2`,
`WELC-G4`) then appears to have three homes. A named UI kit module on the
Kotlin side would give these one home.

`HOME-G1` and `REQ-G5` (screen state not disposed) are the same question
from the lifetime side: placed at the feature, but who ends a feature's
state when its screen leaves the back stack is a shell and app contract the
rules do not describe.

Decided: a feature is its Rust crate plus its Compose screen. Shared
components and the theme belong to the design-system module. A screen's state
is one object that its ViewModel closes in `onCleared`.

### 7. The `http` and `session` boundary

`AUTH-C12` to `AUTH-C17`, `AUTH-C19`, `AUTH-C20`. The lists give `http` the
"token attach and refresh call" and `session` the "tokens and auth state",
but the rows are about policy: when to refresh, backoff, single flight, the
409 retry, which URLs are excluded. The line used: when to refresh is
`session` (`AUTH-C12`, `AUTH-C13`, `AUTH-C14`, `AUTH-C20`), how the call
and the retry behave is `http` (`AUTH-C15`, `AUTH-C16`, `AUTH-C17`).
`AUTH-C15` could equally be `session`. The two crates also need each other
(`session` asks `http` to refresh, `http` asks `session` for the token and
for reachability-driven refresh), so the dependency direction must be
stated, probably `http` defining a token-source port that `session`
implements.

Two rows strain "no app meaning". `AUTH-C19` decodes the user's id, email,
roles and name from the token: that is app meaning, and `account` also owns
"the current user". It stayed in `session` because the guest-or-user answer
is auth state, but the split between `session` identity and `account`
profile (`USER-C3` merges them on screen) should be written down.
`AUTH-C12` has `session` signing the user out locally on a refused refresh,
while sign-out is an `app` flow: a capability starts a cross-feature flow.
`session` should emit "session ended" and `app` should run the flow.

### 8. No app-tier sign-in flow

The app tier lists sign-out, server change, first set-up and startup
recovery, but several rows hang off sign-in: migrate guest progress and
sync (`READ-C26`, `SYNC-C1`, `SYNC-C4`), fetch `/me` (`USER-C5`), connect
MQTT (`SYNC-C10`), reload continue reading (`HOME-C8`). Each was placed in
its domain or feature as a reaction to `session` auth state, which works,
but the order matters (migrate before the first sync, `SYNC-C4`) and
sign-out is orchestrated while sign-in is not. Either add a sign-in flow to
the app tier or state that domains subscribe to `session` and order
themselves.

The same applies to app start, resume and reconnect triggers (`SYNC-C1`,
`DOWN-C16`, `AUTH-C14`, `AUTH-C20`, `SYNC-O2`): domains need lifecycle and
reachability events, and the rules do not say whether `app` pushes them or
the domains subscribe.

Decided: there is no sign-in flow. Domains watch the `device`, `session` and
`http` values themselves. `session` and `http` cannot watch `device`, so the
app crate calls their entries (`AUTH-C14`, `AUTH-C20`, `SYNC-O3`).

### 9. The server URL has no owner

`SET-C5`, `SET-C7`, `SET-O2`, `WELC-C3` to `WELC-C5`, `WELC-G3`,
`DOWN-C18`. Probe and save are app tier by guidance, and that worked. But
the value itself has no home: `preferences` is defined as what survives a
server change, `http` needs it as its base URL, and `content`, `downloads`
and `progress` are scoped by it. It ended up as unnamed app-tier state.
`SET-C5` and `SET-C6` are also split rows: the form and the confirmation
are `settings`, the probe, the save and the wipe are `app`.

`SET-C15` (one-time move of old settings) touches the server URL, a
preference and the last sync times, so three owners; it went to `app` as
startup recovery. Since no v0.x build upgrades in place (parity README,
release-pipeline gap 3), the row may not apply to v1 at all.

Decided: the app crate owns the bootstrap file that holds the URL, and is its
only reader and writer. `welcome` has no Rust crate: its screen calls the
probe and first set-up commands of `app`.

### 10. Certificates are three things, and the trust store is not only HTTP

The `CERT` rows fall into a trust store (`CERT-C2` to `CERT-C4`, `CERT-C9`,
`CERT-C10`, `CERT-C12`, `CERT-O2`, `CERT-G1`, `CERT-G3`, `CERT-G4`), a
global prompt (`CERT-C1`, `CERT-C11`, `CERT-O3`, `CERT-A2`) and a list page
(`CERT-C5` to `CERT-C8`). The list page is a clean feature. The prompt is
raised from any screen, so by rule 4 it is an app-tier global state like
offline; its content was left in `feature: certificates` and only "when and
how many" in `app`, which is a judgement call. The trust store went to
`capability: http` because the list says TLS belongs there, but `images`
loads through it (`CERT-C12`, `USER-G3`) and v1 adds MQTT over TLS
(`SYNC-G5`), so `realtime` needs it too. This suggests a separate `tls`
(or `trust`) capability that `http`, `images` and `realtime` share, and it
makes `CERT-C12` ("HTTP only") a row to amend.

### 11. Domain rows whose rule lived in a screen

- `BOOK-C9`: "only safe books unless the setting is on" is applied by the
  browse view model only. Placed in `browse` to match the row, but the
  home rows (`HOME-C2`, `HOME-C6`, `HOME-C7`) say nothing about it. If the
  rule is meant to hold everywhere it belongs in `content`, and the parity
  rows for home are incomplete.
- `BOOK-O1`, `BOOK-O7`, `HOME-O1`: the read-through rule is `content`, the
  notice and the empty view are the screen. `BOOK-O1` and `BOOK-O7` went to
  `content`, `HOME-O1` to `home`, on which half of the row carried more
  text. Rows written per screen about a domain rule will keep doing this.
- `READ-C24`, `READ-C25`: completion and the 80% read threshold are
  `progress` rules, but "once per opened session" is reader state. Split
  rows, placed in `progress`.
- `DOWN-C13`: the rule's value and default are `preferences`, applying and
  requeueing is `downloads`, editing is `settings` (`SET-C8`). Three homes
  for one setting is what the guidance prescribes; it works, but
  `downloads` then depends on `preferences`, and so do `browse` and the
  reader. `preferences` is close to a capability with app-shaped keys.
- `BOOK-C8`: the browse layout choice persists but only one screen needs
  it, so rule 2 says it is not a domain, and `preferences` does not list
  it. Placed in `browse` using `preferences`. The rules should say where a
  single feature keeps private persisted state: a slot in `preferences`, or
  direct use of `store`.
- `REQ-C1`, `REQ-G2`: book requests have no domain because one feature
  owns them, although that feature has two screens; rule 2's "more than one
  screen" should read "more than one feature". If `REQ-G2` is fixed with an
  offline queue, the flush on reconnect runs with no screen open, and the
  data would then need a domain.

Decided: the sensitive-content filter is a `content` rule for every book
list, so `BOOK-C9` is in `content`. Rule 2 reads "more than one feature". A
feature keeps private persisted state in `store`.

### 12. Reading a chapter composes two domains

`READ-O1`, `READ-C28`, `DOWN-O1`, `DOWN-C19`, `READ-O5`: "downloaded copy
first, else read-through, else offline miss; refresh the neighbours when
online; keep the cover and book row pinned". `downloads` needs `content`
(manifest, paged chapter list, pinning), so `content` cannot also consult
`downloads` without a cycle. The composition was placed in `feature:
reader`, and `DOWN-C19` in `downloads`. That makes a rule that holds
regardless of screen (a downloaded chapter always opens) live in a feature.
Either `content` defines a "local chapter source" port that `downloads`
implements, or the rules must allow domain-to-domain dependencies and name
their direction.

### 13. Visible sync status has no screen

`SYNC-C12`, `SYNC-G7`, `SYNC-A1`, `BOOK-G6`. The guidance sends visible
sync status to `reader`. `SYNC-C12` and `SYNC-G7` were placed there, but
nothing in the rows ties the status to the reader: `SYNC-A1` names the
shell's offline banner as the only visible state (placed in `app`), and the
one sync control v0.4.1 draws is an unwired button on book details
(`BOOK-G6`: `onSyncPressed` is never passed, so `SYNC-C12` and `BOOK-G6`
disagree about whether a button exists). A failed-sync message with a
retry (`SYNC-G7`) is closer to a global state like offline, which is app
tier. Where the status goes is a design decision that the rules cannot
make. #331 decision 34 made it for v1.0.0 as a row in the reader settings
sheet, and the second plan review moved it: the status is an indicator in the
shared reader overlay bar, shown when sync failed or live sync is off, with a
sheet that has the status text and Retry. `SYNC-C12`, `SYNC-G7` and `SYNC-A1`
are placed in `reader` on that basis and must be amended to say so.

`SYNC-O3`, `SYNC-O4`, `SYNC-O6` and `SYNC-G2` are reachability rows filed
under sync. They went to `capability: http` by rule 1, against the
"SYNC rows go to `progress`" guidance. `SYNC-G4`, `SYNC-G5` and `SYNC-G8`
(port and TLS) went to `capability: realtime` for the same reason, while
`SYNC-C10` (connect only when signed in and in the foreground) stayed in
`progress` because that policy has app meaning.

### 14. Smaller cases

- `DOWN-G5`: a global downloads screen was deferred, and was the one row
  that would create the `downloads` feature the lists say does not exist.
  It is the tab of `library` since #986, so no such feature is needed.
- `DOWN-R1`, `SYNC-R1`, `LOCK-R1`, `CERT-R1`, `USER-R1`: "no routes" rows.
  They describe an absence, so the home is whichever crate the absence is
  about; `CERT-R1` also mentions the dialog and is split with `app`.
- `USER-C16`, `USER-O2`, `USER-G3`: avatars and banners load through the
  image pipeline, but `images` is defined as the cover store and page
  cache. Its description should be "authenticated, trusted image loading
  and caching", with covers and pages as two users.
- `USER-C9`, `USER-C10`, `USER-G2`: upload rules were placed in `account`
  because an upload updates the profile every screen reads, although only
  the profile page starts one. `USER-C8` (downscaling) stayed in `profile`
  because the platform picker does it.
- `DOWN-C10`, `DOWN-C17`, `DOWN-A3`, `DOWN-C11`: the Worker and the
  notification are `downloads` behaviour hosted and displayed by the shell.
  `DOWN-A3` (localized notification text) and `DOWN-C11` (permission) went
  to the shell, the rest to the domain; where notification strings live is
  not settled.
- `USER-G4`: a banned account is deferred, but if shown it is a forced
  global state (app tier), not a profile detail.
- `AUTH-G4`: surviving process death needs saved state, which only the
  shell can keep; the rules do not mention state restoration.

## Counts

416 rows are placed: every checklist row and every gap row of the 13
parity files, once each.

| Tier | Rows |
| --- | --- |
| Capability | 31 |
| Domain | 72 |
| Feature | 249 |
| App | 46 |
| Platform shell | 18 |
| Total | 416 |

| Home | Rows |
| --- | --- |
| capability: http | 17 |
| capability: session | 7 |
| capability: realtime | 3 |
| capability: device | 2 |
| capability: images | 1 |
| capability: logging | 1 |
| capability: store | 0 |
| domain: progress | 27 |
| domain: downloads | 23 |
| domain: preferences | 10 |
| domain: account | 8 |
| domain: content | 4 |
| feature: reader | 43 |
| feature: authentication | 28 |
| feature: book-details | 26 |
| feature: home | 26 |
| feature: settings | 21 |
| feature: browse | 20 |
| feature: profile | 20 |
| feature: book-requests | 18 |
| feature: welcome | 15 |
| feature: app-lock | 13 |
| feature: certificates | 12 |
| feature: library | 7 |
| app | 46 |
| platform shell | 18 |

The 15 rows of `welcome` are implemented in Kotlin only: it has no Rust crate.

Four things the counts show. `store` is nobody's primary home (it appears
only under Uses), which is right for a capability no parity row describes
directly. `device` is the home of 2 rows and is used by 12 more. `content`
has only 4 rows although 30 rows use it: v0.4.1 wrote its cache behaviour per
screen, so the domain's rules are spread over `browse`, `home` and
`book-details` rows. And 10 of the 17 `http` rows are the certificate trust
store, which is the case for a separate capability made in "Rows that tested
the rules".

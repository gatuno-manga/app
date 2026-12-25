# Welcome parity (v0.4.1)

First-run screen where the user enters the server (API) URL before anything else works. Code lives in `lib/features/welcome/`. The baseline is tag v0.4.1.

## Capabilities

- [x] **WELC-C1** Shows the logo icon, title, instructions, a server URL field and a Connect button. Amended by #403: the field starts empty and shows a hint, not the localhost URL (`WELC-G2`). Source: `lib/features/welcome/presentation/views/welcome_screen.dart:16` Ticked by #403.
- [x] **WELC-C2** An empty URL shows the inline error "Please enter a URL" (English, not localized) without a request. Source: `lib/features/welcome/presentation/view_models/welcome_view_model.dart:33` Amended by #403: the empty text goes to the first set-up command like any other and the screen shows the localized "invalid URL" message, because Rust owns validation (#402) and the screen holds no rule of its own. Ticked by #403.
- [ ] **WELC-C3** Connect checks the server with `GET <url>` + the liveness health endpoint and requires HTTP 200; only a 200 saves the URL. Source: `lib/features/settings/domain/use_cases/settings_service.dart:156` Amended by #402: a server that answers 200 with an api version below the minimum is refused with "server too old" and its URL is not saved; the reason is the minimum api rule (decision 11 of the second plan review).
- [ ] **WELC-C4** A trailing slash on the URL is removed before checking and saving. Source: `lib/features/welcome/presentation/view_models/welcome_view_model.dart:44`
- [ ] **WELC-C5** On success the URL is saved in settings and the app goes to `/home`. Source: `lib/features/welcome/presentation/views/welcome_screen.dart:86` Amended by #402: the URL is saved in the bootstrap file, not in settings; the reason is that the HTTP client needs the server address before the preferences are built.
- [x] **WELC-C6** A failed check shows the inline error "Could not connect to the server. Please check the URL and certificate." (English); an unexpected error shows "An unexpected error occurred while saving the URL." Source: `lib/features/welcome/presentation/view_models/welcome_view_model.dart:50` Amended by #403: each typed failure (invalid URL, unreachable, not a Gatuno server, certificate, redirect, server too old, could not save) has its own localized message instead of one text, as WELC-G3 decides. Ticked by #403.
- [x] **WELC-C7** While connecting, the field is disabled and the button shows a spinner and is disabled. Source: `lib/features/welcome/presentation/views/welcome_screen.dart:73` Ticked by #403.
- [ ] **WELC-C8** The URL field uses the URL keyboard; the URL is not trimmed or scheme-checked client-side. Source: `lib/features/welcome/presentation/views/welcome_screen.dart:72` The text is sent untrimmed (tested); the URI keyboard type is not observable in a JVM test and is left to the device check of #490 (the Go IME action is tested).
- [x] **WELC-C9** The app opens on this screen only when no server URL is saved; otherwise it opens on `/home`. Source: `lib/main.dart:24` Ticked by #742.
- [x] **WELC-C10** Content is capped to a max width, centred and scrollable. Source: `lib/features/welcome/presentation/views/welcome_screen.dart:41` Max width and scrolling are covered by a Compose test. Ticked by #403.

## Routes and guards

- [x] **WELC-R1** `/welcome`, top-level (outside the tab shell, defined once), no redirect or guard; the initial location is chosen in `main.dart` by whether a server URL exists. Source: `lib/features/welcome/welcome_router.dart:10` Ticked by #732, #742.
- [x] **WELC-R2** Nothing forces the user back to `/welcome` later; the server URL is changed afterwards in settings. Source: `lib/router.dart:31` Ticked by #742.

## Offline behaviour

- [x] **WELC-O1** Needs the server: with it unreachable the check fails and the user sees the "Could not connect" inline error; there is no offline path and nothing is saved. Source: `lib/features/welcome/presentation/view_models/welcome_view_model.dart:50` Ticked by #403.

## Accessibility

- [x] **WELC-A1** The URL field is a `TextField` with a visible label, hint and inline error text, which TalkBack reads as the field's name and error. Source: `lib/features/welcome/presentation/views/welcome_screen.dart:64` Ticked by #403.
- [x] **WELC-A2** v1 keeps an accessible name and a busy state on the Connect button while it connects (v0.4.1 does not: see WELC-G4). Source: `lib/features/welcome/presentation/views/welcome_screen.dart:93` Ticked by #403.
- [x] **WELC-A3** The connection error is shown as the URL field's error text. Source: `lib/features/welcome/presentation/views/welcome_screen.dart:69` Ticked by #403.

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| WELC-G1 | Error messages are hardcoded English strings, not localized. | `lib/features/welcome/presentation/view_models/welcome_view_model.dart:34` | fix | confirmed | Welcome errors are localized (en, pt) strings. Implemented by #403. Portuguese users see English errors. |
| WELC-G2 | The URL field is prefilled with a localhost development URL, which is useless on a phone. | `lib/features/welcome/presentation/views/welcome_screen.dart:16` | fix | confirmed | The URL field starts empty with a hint, not a localhost URL. Implemented by #403. A real server URL must be typed. |
| WELC-G3 | The failure message does not say whether the URL, the network or the certificate failed, and there is no way to trust a self-signed certificate from this screen. | `lib/features/welcome/presentation/view_models/welcome_view_model.dart:52` | fix | confirmed | The failure message says whether the URL, the network or the certificate failed, and offers the certificate trust path. Implemented by #538. The error only hints at the certificate. |
| WELC-G4 | This screen builds its own `ElevatedButton` (not `AppButton`) and swaps the label for an unlabelled `CircularProgressIndicator` while loading, so a screen reader loses the action name. | `lib/features/welcome/presentation/views/welcome_screen.dart:78` | fix | confirmed | The connect button uses the shared button and keeps its label with a busy state announced while loading. Implemented by #394. Same cause as issue #181, with no `Semantics` at all. |
| WELC-G5 | The title is not marked as a header. | `lib/features/welcome/presentation/views/welcome_screen.dart:53` | fix | confirmed | The title is marked as a header. Implemented by #403. TalkBack heading navigation skips it. |
| WELC-G6 | The connection error is only the field's error text, not a live region. | `lib/features/welcome/presentation/views/welcome_screen.dart:69` | fix | confirmed | A connection error is a live region that TalkBack announces. Implemented by #403. A failed connect may not be announced. |
| WELC-G7 | Every request, the server check and the image requests included, goes through Dio with `followRedirects` true and `maxRedirects` 5, no origin pin: a redirect to any host is followed, https to http too, and the check follows an `http` address that a proxy sends to `https`. | `lib/core/network/dio_client.dart` | fix | confirmed | A request follows a redirect except one from https to http, which fails (a downgrade would send what was fetched in clear); the server check (WELC-C3) and the later server change also stay on the origin typed and send no credentials, so a redirect to another host or to https ends the check with a typed "redirected" failure, and an `http` address that redirects to the https of the same host is offered with https for the user to confirm: an address saved after a hop would be one the user never typed. Implemented by #738. A plain-http LAN server still works when `http://` is typed: the native app allows cleartext traffic (`network_security_config.xml`, `cleartextTrafficPermitted="true"`). |

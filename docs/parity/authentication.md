# Authentication parity (v0.4.1)

Email and password sign-in, sign-up with automatic sign-in, the TOTP/backup-code MFA challenge, silent access-token refresh and sign-out. Code lives in `lib/features/authentication/` (plus `lib/core/network/interceptors/auth_interceptor.dart` and `lib/shared/components/atoms/app_button.dart`). The baseline is tag v0.4.1.

## Capabilities

- [ ] **AUTH-C1** Sign in with email and password; on success go to `redirect` if given, else `/home`. Source: `lib/features/authentication/presentation/views/signin_screen.dart:65`
- [ ] **AUTH-C2** Sign-in form validates before sending: email required and a valid format, password required. Source: `lib/features/authentication/presentation/components/organisms/signin_form.dart:57`
- [ ] **AUTH-C3** Sign up with email, password and confirm password, then the app signs in automatically with the same credentials. Source: `lib/features/authentication/domain/use_cases/auth_service.dart:163`
- [ ] **AUTH-C4** Sign-up password rules: at least 8 characters, one uppercase letter, one digit, one symbol from `!@#$%^&*(),.?":{}|<>`; confirm must match. Source: `lib/features/authentication/presentation/components/organisms/signup_form.dart:76`
- [ ] **AUTH-C5** Sign-in and sign-up errors show as a red SnackBar with the server message text (not localized); the form keeps its input. Amended (#405): a failure that belongs to no field is a message in the form, between the fields and the submit button, not a SnackBar, so it stays until the next attempt, is not covered by the keyboard and is the live region of `AUTH-G5`; a field failure is shown under its field. Source: `lib/features/authentication/presentation/views/signin_screen.dart:54`
- [ ] **AUTH-C6** Sign-in and sign-up buttons show a loader and are disabled while the request runs. Source: `lib/shared/components/atoms/app_button.dart:28`
- [ ] **AUTH-C7** The system autofill/password manager is offered (email, password, new-password hints) and asked to save credentials after a successful sign-in or sign-up. Source: `lib/features/authentication/presentation/views/signin_screen.dart:69`
- [ ] **AUTH-C8** When sign-in answers `mfaRequired`, the app pushes the MFA challenge with the challenge token and the same `redirect`. Source: `lib/features/authentication/data/repositories/auth_repository_impl.dart:30`
- [ ] **AUTH-C9** MFA challenge accepts a TOTP or backup code (trimmed, required, one-time-code autofill), submits on keyboard Done, then goes to `redirect` or `/home`. Source: `lib/features/authentication/presentation/views/mfa_challenge_screen.dart:64`
- [ ] **AUTH-C10** MFA errors are classified: wrong code (401/400, code text is selected for retyping), too many attempts (429), expired challenge (SnackBar and return to sign-in), network, unknown. Source: `lib/features/authentication/presentation/view_models/mfa_error.dart:12`
- [x] **AUTH-C11** The access token is stored in secure storage (readable while the device is locked, after the first unlock, for the background new-chapter check) and restored on cold start. Amended (#672): "after the first unlock" is added, because the entries are in credential-protected storage and no component is direct-boot aware, so before the first unlock after a restart the process does not run and the token is not readable. Source: `lib/features/authentication/data/data_sources/auth_local_data_source.dart:5`
- [x] **AUTH-C12** An expired stored token is refreshed at startup; a refresh refused with 401, or with 403 that carries the api's JSON error body, ends the session (the app tier then signs the user out locally), while network, 429, 5xx and a 403 without that body keep the session. Amended: v0.4.1 kept the session on a CSRF 403; a 403 with the api's error body now ends it, and a 403 without it (a proxy, firewall or captive portal) is transient (#560). Source: `lib/features/authentication/domain/use_cases/token_manager.dart:114`
- [x] **AUTH-C13** Access token is refreshed proactively 1 minute before expiry; failed scheduled refreshes retry with backoff from 30 s doubling up to 5 min. Amended (#561): the timer never starts a refresh less than 30 s after the one before, so a token born within 1 minute of its expiry (a device clock ahead of the server) is not refreshed in a loop; resume and reconnect are not delayed. Source: `lib/features/authentication/domain/use_cases/token_manager.dart:155`
- [x] **AUTH-C14** Refresh pauses when the app is backgrounded and re-evaluates on resume (refresh if expired or within 1 minute of expiry). Source: `lib/features/authentication/domain/use_cases/auth_service.dart:61`
- [x] **AUTH-C15** Concurrent refreshes share one request; a `409 REFRESH_IN_PROGRESS` is retried once after the server `Retry-After` (capped at 5 s, default 1 s). The retry happens once; a second 409, and any other 409, is a transient failure (#563). Source: `lib/features/authentication/domain/use_cases/token_manager.dart:98`
- [x] **AUTH-C16** Authenticated requests carry the bearer token; a 401 triggers one forced refresh and one retry; sign-in, sign-up, refresh, MFA verify and storage URLs are excluded. Amended (#563): the excluded URLs get no bearer either; the retry happens only when the request carried the session's token, and uses a token already replaced meanwhile without a second refresh. A refused refresh fails the request as session ended, and a transient one (the policy of `AUTH-C12`) as a transient error. Source: `lib/core/network/interceptors/auth_interceptor.dart:20`
- [x] **AUTH-C17** MFA TOTP verify-setup and disable are never retried after a 401 (a 401 means wrong code). Source: `lib/core/network/interceptors/auth_interceptor.dart:30`
- [ ] **AUTH-C18** Sign-out calls the backend, then always clears the local token and reports signed-out, even if the backend call fails. Source: `lib/features/authentication/domain/use_cases/auth_service.dart:185`
- [x] **AUTH-C19** Current user identity is decoded from the access token. **Amended (#370):** `session` gives the user id and the roles only; email, username and name come from `account`. A malformed token yields the guest user; an expired access token does not, because the refresh token can renew it (#560), so the user stays signed in until a refresh is refused. Source: `lib/features/authentication/domain/use_cases/auth_service.dart:83`
- [x] **AUTH-C20** Reconnecting with an expired token triggers a refresh immediately. Source: `lib/features/authentication/domain/use_cases/auth_service.dart:38`
- [ ] **AUTH-C21** Sign-in and sign-up screens have a back arrow (pop, else `/home`) and a link to the other screen that keeps `redirect`. Source: `lib/features/authentication/presentation/views/signin_screen.dart:89`
- [ ] **AUTH-C22** Form content is capped to a max width and scrolls, so it fits small and wide screens. Source: `lib/features/authentication/presentation/components/templates/auth_template.dart:35`

## Routes and guards

- [ ] **AUTH-R1** `/auth/signin` with optional `redirect` query; root navigator (full screen, outside the tab shell), no guard, defined once and not per tab. Source: `lib/features/authentication/auth_router.dart:8`
- [ ] **AUTH-R2** `/auth/signup` with optional `redirect` query; root navigator, no guard. Source: `lib/features/authentication/auth_router.dart:16`
- [ ] **AUTH-R3** `/auth/mfa` takes the challenge token and redirect via `extra` (not the URL); redirects to `/auth/signin` when `extra` is missing, e.g. after process death or a deep link. Source: `lib/features/authentication/auth_router.dart:24`
- [ ] **AUTH-R4** There is no global redirect: guests browse freely; other routes (settings MFA and profile) bounce unauthenticated users to `/auth/signin` and callers push sign-in with `redirect` (e.g. `/requests`). Source: `lib/features/settings/settings_router.dart:85`

## Offline behaviour

- [ ] **AUTH-O1** Sign-in, sign-up and MFA verify need the server; with it unreachable the user sees the "No internet connection or server unreachable" SnackBar (or MFA network message). Source: `lib/core/network/exceptions.dart:38`
- [x] **AUTH-O2** An existing session survives offline: the stored token is kept when a refresh fails for network reasons, and the user stays authenticated. Source: `lib/features/authentication/domain/use_cases/auth_service.dart:217`
- [ ] **AUTH-O3** Sign-out works offline: the backend failure is swallowed and the local token is cleared. Source: `lib/features/authentication/data/repositories/auth_repository_impl.dart:172`

## Accessibility

- [ ] **AUTH-A1** MFA error text is a live region so TalkBack announces it. Source: `lib/features/authentication/presentation/views/mfa_challenge_screen.dart:125`
- [ ] **AUTH-A2** `AppButton` keeps the label as a disabled button semantics node while loading. Source: `lib/shared/components/atoms/app_button.dart:54`
- [ ] **AUTH-A3** The email, password and code fields keep their visible labels as accessible names, and the create-account and already-have-an-account links are Material `TextButton`s with text. Source: `lib/features/authentication/presentation/components/organisms/signin_form.dart:51`
- [ ] **AUTH-A4** The MFA code field takes autofocus when the challenge opens. Source: `lib/features/authentication/presentation/views/mfa_challenge_screen.dart:115`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| AUTH-G1 | Debug-build HTTP logs print `Authorization`, `Cookie`/`Set-Cookie` values, sign-in/sign-up bodies (email, password) and `accessToken`, and the log export can share them (release builds are not affected). | issue #199 | fix | confirmed | Logs never contain `Authorization`, cookies, sign-in or sign-up bodies or tokens, so a shared log hands over no session. Implemented by #367. |
| AUTH-G2 | `AppButton` while loading replaces its label with a spinner; the label is kept for screen readers but the busy state is not announced (no "loading" hint or live region). | issue #181 | fix | confirmed | A loading button announces a busy state to TalkBack and keeps its label. Implemented by #394. Screen reader users get no feedback that sign-in is in progress. |
| AUTH-G3 | Sign-in and sign-up failures show the raw server message in English, not a localized string. | `lib/features/authentication/presentation/view_models/signin_view_model.dart:72` | fix | confirmed | Sign-in and sign-up failures show a localized (en, pt) message mapped from the typed error code, never the raw server text. Implemented by #406. Portuguese users see English errors. |
| AUTH-G4 | The MFA challenge is lost on process death (token only in route `extra`); the user falls back to sign-in. | `lib/features/authentication/auth_router.dart:27` | keep | confirmed | The MFA challenge token is kept in memory only, so no secret is written to disk; after process death the challenge screen cannot be rebuilt and the user lands on sign-in. #412 implements and tests it. |
| AUTH-G5 | Sign-in and sign-up errors appear only in a SnackBar: no inline field error and no live region, and the auth forms add no `Semantics` beyond the field labels. | `lib/features/authentication/presentation/views/signup_screen.dart:41` | fix | confirmed | A sign-in or sign-up failure shows an inline field error in a live region that TalkBack announces. Implemented by #407. Screen reader users may miss why sign-in or sign-up failed. |

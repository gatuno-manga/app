# App lock parity (v0.4.1)

An optional lock that covers the app with the OS biometric or device-credential prompt when it returns from the background. Code lives in `lib/features/app_lock/` plus the native privacy screen in `android/.../MainActivity.kt` and `ios/Runner/AppDelegate.swift`. The baseline is tag v0.4.1.

## Capabilities

- [ ] **LOCK-C1** The user can turn the lock on or off with a switch, after passing the OS prompt; a dismissed prompt leaves the switch unchanged. Source: `lib/features/app_lock/domain/use_cases/app_lock_service.dart:169`
- [x] **LOCK-C2** When enabled, the app starts locked and the OS prompt opens automatically. Source: `lib/features/app_lock/domain/use_cases/app_lock_service.dart:131` Ticked by #780 (lock state machine; the cover screen is #431).
- [ ] **LOCK-C3** Grace period before re-locking after the app is backgrounded: immediately, 30 s, 1 min (default), 5 min or 15 min; chosen in a radio list shown only while the lock is on. Source: `lib/features/app_lock/domain/value_objects/app_lock_grace.dart:2` Amended by #595: a grace period longer than the stored one, and any one while the stored one cannot be read, is written only after a prompt that accepts what unlocks the app now. v0.4.1 wrote every choice with no prompt; a longer one weakens the lock, so it needs the same proof as turning it off. A shorter one still has no prompt.
- [x] **LOCK-C4** The app re-locks on resume when time away is at least the grace period, and opens the OS prompt; an OS sheet or credential screen that pauses the app does not re-open another prompt. Source: `lib/features/app_lock/domain/use_cases/app_lock_service.dart:240` Ticked by #780.
- [ ] **LOCK-C5** The device PIN/pattern/passcode fallback is a switch, on by default; turning it off makes prompts biometric-only and first proves a biometric works so the user cannot lock themselves out. Source: `lib/features/app_lock/domain/use_cases/app_lock_service.dart:197` Amended by #595: turning it on is written only after a prompt that accepts a biometric or the screen lock. v0.4.1 turned it on with no prompt; it weakens the lock, so it needs a proof like turning it off, and the screen lock is accepted so that a person whose biometric is gone or locked out has a way out.
- [ ] **LOCK-C6** The locked cover shows the logo, "locked" title, a description (PIN or biometric-only wording), an error line for the last failed outcome and an Unlock button (Retry after a failure). Source: `lib/features/app_lock/presentation/views/app_lock_screen.dart:39`
- [ ] **LOCK-C7** Prompt outcomes map to messages: cancelled, locked out, no screen lock, no biometrics enrolled, no sensor, unavailable, failed; a user cancel is shown in a neutral colour, others in the error colour. Source: `lib/features/app_lock/presentation/app_lock_texts.dart:7`
- [ ] **LOCK-C8** While the lock is on, Android blocks screenshots and blanks the app-switcher thumbnail (`FLAG_SECURE`). Source: `android/app/src/main/kotlin/com/gatuno/app/MainActivity.kt:37`
- [ ] **LOCK-C9** The preferences (enabled, grace seconds, device-credential allowed) persist in secure storage; a missing value gives its default (off, 1 minute, fallback on) without discarding the others. **Amended (#420, design decision):** a value that cannot be read keeps the app locked instead of falling back to off, and the others are kept. After a passed device authentication, recover rewrites under a fresh key the values the user had where they are readable, and otherwise lock on, 1 minute, fallback allowed. When the prompt cannot run, the Reset of the cover (#429, #431) signs out and writes the lock as off; it is the only path that writes off without authentication. The reason: falling back to off lets a Keystore reset unlock the app. Source: `lib/features/app_lock/data/data_sources/app_lock_local_data_source.dart:5`
- [ ] **LOCK-C10** Device support is re-probed on each resume, so adding or removing a screen lock updates the page while it is open. Source: `lib/features/app_lock/domain/use_cases/app_lock_service.dart:157`
- [ ] **LOCK-C11** The settings entry and page are hidden on devices without a screen lock, unless the lock is already on (so it can be turned off); the page then explains the device has no screen lock. Source: `lib/features/app_lock/presentation/components/molecules/app_lock_settings_tile.dart:9` Amended by #575: the entry also shows when the switch of the lock cannot be read, because the app stays locked then (`LOCK-C9`) and the page is where the user turns the lock off. Not ticked: when the entry shows is done (#886, `crates/features/settings/tests/hub/entries.rs`: `the_app_lock_shows_when_the_device_can_authenticate_or_the_lock_is_on`, `the_app_lock_shows_while_its_switch_cannot_be_read`, `the_app_lock_follows_the_device_after_a_return_to_the_app`, `the_app_lock_follows_its_switch_while_the_hub_is_open`; #903, `SettingsHubPageTest.the app lock row comes and goes with the state`). The page, and with it the row in the list, is #595, which ticks this row.
- [ ] **LOCK-C12** A failed preference save shows a "could not save" SnackBar and leaves the state unchanged. Source: `lib/features/app_lock/presentation/views/app_lock_settings_screen.dart:100`
- [ ] **LOCK-C13** The OS prompt is localized (reason, title, hint, cancel). Source: `lib/features/app_lock/data/local_auth_device_authenticator.dart:24`
- [ ] **LOCK-C14** While locked the route stack is kept (the user returns to the same screen) and the hardware back button is swallowed; focus and the keyboard are dropped. Source: `lib/features/app_lock/presentation/components/organisms/app_lock_gate.dart:87`
- [x] **LOCK-C15** Only one OS prompt runs at a time: concurrent unlock requests share it and settings changes are ignored while a prompt is open. Source: `lib/features/app_lock/domain/use_cases/app_lock_service.dart:257` Ticked by #780.

## Routes and guards

- [x] **LOCK-R1** No routes of its own: `AppLockGate` wraps the whole app in `MaterialApp.builder`, above the router, so the cover shows over every route and tab. Source: `lib/main.dart:64` Ticked by #742 (locked is a cover over every destination), #770 (cover slot in the shell).
- [ ] **LOCK-R2** The settings page is the `appLock` sub-page of settings (`/settings/<app lock segment>`, defined by the settings router, no auth guard, exists under each tab). Source: `lib/features/settings/settings_router.dart:78`

## Offline behaviour

- [ ] **LOCK-O1** Fully local: the lock, grace, prompts and preferences need no network and work with the server unreachable. Source: `lib/features/app_lock/domain/use_cases/app_lock_service.dart:109`

## Accessibility

- [ ] **LOCK-A1** The locked title is a header and live region, so TalkBack announces the lock; the logo is excluded from semantics. Source: `lib/features/app_lock/presentation/views/app_lock_screen.dart:50`
- [ ] **LOCK-A2** The error line and the "device has no screen lock" notice are live regions. Source: `lib/features/app_lock/presentation/views/app_lock_screen.dart:71`
- [ ] **LOCK-A3** The locked content is offstage, excluded from focus and dropped from semantics, so TalkBack cannot reach the hidden app. Source: `lib/features/app_lock/presentation/components/organisms/app_lock_gate.dart:97`
- [ ] **LOCK-A4** The unlock button keeps its label as an accessible name (disabled button node) while the prompt is open and the loader shows. Source: `lib/shared/components/atoms/app_button.dart:54`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| LOCK-G1 | Note: while the lock is on, screenshots and screen recording are blocked on Android and there is no separate setting for it. | `android/app/src/main/kotlin/com/gatuno/app/MainActivity.kt:37` | keep as v0.4.1 | default | Security behaviour of the lock; kept as is. |
| LOCK-G2 | The unlock button shows a spinner while the prompt is open but the busy state is not announced (no loading hint or live region). | `lib/shared/components/atoms/app_button.dart:54` | fix | confirmed | Unlocking announces the busy state to TalkBack (loading hint or live region) while the prompt opens. Implemented by #394. Same cause as AUTH-G2 (#181). Screen reader users get no feedback that the prompt is opening. |
| LOCK-G3 | On iOS an app-switcher cover hid the app while locked, and biometric-only hid the "Enter Password" fallback button. | `ios/Runner/AppDelegate.swift:40` | drop (iOS dropped) | confirmed | iOS is dropped for v1.0.0 (#331 decision 1). |

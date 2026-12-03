# Settings parity (v0.4.1)

The merged profile and settings screen: appearance, sensitive content, reading preferences, download network rules, server URL, app lock, MFA, profile, certificates, diagnostics. Code lives in `lib/features/settings/` (the sub-pages reuse `users`, `app_lock`, `certificates` and `reading` widgets). The baseline is tag v0.4.1.

## Capabilities

- [ ] **SET-C1** The user picks one of six themes from a swatch grid: system, light, dark, true dark, dracula, slate; system follows the OS light/dark. Source: `lib/core/theme/app_theme_choice.dart`
- [ ] **SET-C2** The theme choice persists across launches and falls back to system when the stored value is missing or unknown. Source: `lib/features/settings/data/data_sources/settings_local_data_source.dart:35`
- [ ] **SET-C3** A sensitive-content switch (default off) persists across launches. Source: `lib/features/settings/data/data_sources/settings_local_data_source.dart:23`
- [ ] **SET-C4** Reading preferences (reading theme and text reader controls) are edited inline in a Reading section. Source: `lib/features/settings/presentation/views/settings_screen.dart:150`
- [ ] **SET-C5** The server URL is edited in a form; saving first checks the liveness endpoint and shows a success or error snackbar; a trailing slash is stripped. Source: `lib/features/settings/presentation/view_models/settings_view_model.dart:128`
- [ ] **SET-C6** Switching to a different server asks for confirmation (with chapter count and size of downloads, or without numbers when counting fails) because it deletes downloads and the offline cache; cancelling keeps the current server. Source: `lib/features/settings/presentation/views/settings_screen.dart:53`
- [ ] **SET-C7** Re-saving the same URL, with or without a trailing slash, or the first setup is not a server change and asks nothing. Source: `lib/features/settings/domain/use_cases/settings_service.dart:123`
- [ ] **SET-C8** Download network rule per book type (manga, manhwa, manhua, book, other): Wi-Fi only or Wi-Fi and mobile data; the choice shows at once and reverts with a message when saving fails; choices are disabled until saved rules load. Source: `lib/features/settings/presentation/view_models/download_settings_view_model.dart:63`
- [ ] **SET-C9** The profile card shows the user's name, email and picture, or "Guest"; tapping opens the profile when signed in and the sign-in screen when a guest. Source: `lib/features/settings/presentation/views/settings_screen.dart:107`
- [ ] **SET-C10** A Book requests entry shows only when signed in and opens `/requests`. Source: `lib/features/settings/presentation/views/settings_screen.dart:121`
- [ ] **SET-C11** A Security entry (MFA) shows only when signed in; the MFA page enables, reconfigures and disables TOTP, copies the secret, opens an authenticator app, and shows, copies and shares backup codes (the user must confirm saving them). Source: `lib/features/settings/presentation/views/mfa_settings_screen.dart`
- [ ] **SET-C12** The app lock entry opens the app lock settings sub-page (feature `app_lock`). Source: `lib/features/settings/settings_router.dart:30`
- [ ] **SET-C13** A Certificates entry opens the in-app certificates list. Source: `lib/features/settings/presentation/views/settings_screen.dart:196`
- [ ] **SET-C14** Diagnostics: export the log file through the share sheet, and open the log file in an external viewer. Source: `lib/features/settings/presentation/views/settings_screen.dart:76`
- [ ] **SET-C15** Settings stored in secure storage by older versions (server URL, sensitive content, last sync times) are moved once to shared preferences so users keep them. Source: `lib/features/settings/data/data_sources/settings_migration.dart`
- [ ] **SET-C16** On expanded width the list and the open sub-page show side by side (list 400 dp, detail up to 720 dp); the detail keeps form input when the width changes. Source: `lib/features/settings/presentation/views/settings_route_frame.dart`
- [ ] **SET-C17** On open, the detail pane shows the profile when signed in and Downloads for guests. Source: `lib/features/settings/domain/entities/settings_destination.dart:19`
- [ ] **SET-C18** Limit: the settings screen has no language picker, notification options or sign-out button inside the list (logout lives on the profile page). Source: `lib/features/settings/presentation/components/organisms/me_settings_list.dart`

## Routes and guards

All routes are relative to a tab root and mounted in every tab branch (pushed through `shellPushedRoutes`). The legacy `/settings` redirect belongs to book_requests.

- [ ] **SET-R1** `settings`: the list (no guard, guests allowed). Source: `lib/features/settings/settings_router.dart:75`
- [ ] **SET-R2** `settings/download`: download network rules, no guard so guests keep access (downloads outlive a sign-out). Source: `lib/features/settings/settings_router.dart:80`
- [ ] **SET-R3** `settings/app-lock`: app lock settings, no guard. Source: `lib/features/settings/settings_router.dart:87`
- [ ] **SET-R4** `settings/mfa`: redirects to `/auth/signin` when unauthenticated. Source: `lib/features/settings/settings_router.dart:92`
- [ ] **SET-R5** `settings/profile`: edit own profile, redirects to `/auth/signin` when unauthenticated. Source: `lib/features/settings/settings_router.dart:99`
- [ ] **SET-R6** `settings/certificates`: certificates list, no guard. Source: `lib/features/settings/settings_router.dart:108`
- [ ] **SET-R7** On expanded width a sub-page row replaces the route (back leaves for the originating tab); on phone it pushes. Source: `lib/features/settings/presentation/views/settings_screen.dart:41`

## Offline behaviour

- [ ] **SET-O1** Theme, sensitive content, reading preferences, download rules, app lock and logs work with the server unreachable (all local). Source: `lib/features/settings/data/data_sources/settings_local_data_source.dart`
- [ ] **SET-O2** Saving the server URL needs the new server to answer; offline it fails with the error snackbar and the old URL stays. Source: `lib/features/settings/domain/use_cases/settings_service.dart:132`
- [ ] **SET-O3** MFA and profile sub-pages need the server; the MFA page shows a retry button when loading fails. Source: `lib/features/settings/presentation/views/mfa_settings_screen.dart:176`

## Accessibility

- [ ] **SET-A1** Each theme swatch card is one semantic node with its label and selected state; the grid has a semantic label. Source: `lib/features/settings/presentation/components/molecules/theme_swatch_card.dart:30`
- [ ] **SET-A2** Section captions are excluded from semantics; the download network group and the notices have Semantics wrappers. Source: `lib/features/settings/presentation/components/organisms/download_network_rules_form.dart:36`
- [ ] **SET-A3** The MFA page marks its headings (status and backup codes) with Semantics. Source: `lib/features/settings/presentation/views/mfa_settings_screen.dart:152`
- [ ] **SET-A4** No dedicated TalkBack announcements for save success or errors beyond the snackbars; rows rely on list item defaults. Source: `lib/features/settings/presentation/views/settings_screen.dart:67`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| SET-G1 | In the light theme, primary and danger action text on context menu surfaces is below AA contrast. | issue #174 | fix in v1 | default | |
| SET-G2 | The theme picker offers six choices but only system, light and dark are the baseline set; dracula, slate and true dark have no contrast audit. | `lib/core/theme/app_theme_choice.dart:6` | fix in v1 | default | |
| SET-G3 | A failed theme write is only logged; the user gets no message and the selection just does not change. | `lib/features/settings/presentation/view_models/settings_view_model.dart:117` | fix in v1 | default | |
| SET-G4 | Export and open logs fail silently when no app can open the file. | `lib/features/settings/presentation/views/settings_screen.dart:76` | fix in v1 | default | |

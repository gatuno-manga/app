# Settings parity (v0.4.1)

The merged profile and settings screen: appearance, sensitive content, reading preferences, download network rules, server URL, app lock, MFA, profile, certificates, diagnostics. Code lives in `lib/features/settings/` (the sub-pages reuse `users`, `app_lock`, `certificates` and `reading` widgets). The baseline is tag v0.4.1.

## Capabilities

- [ ] **SET-C1** The user picks one of six themes from a swatch grid: system, light, dark, true dark, dracula, slate; system follows the OS light/dark. Source: `lib/core/theme/app_theme_choice.dart:7` Amended by #419: the grid is on the Appearance sub-page (`settings/appearance`), opened from a row that shows the current choice, not inline in the list; the list holds rows only, so it fits the 400 dp list pane.
- [ ] **SET-C2** The theme choice persists across launches and falls back to system when the stored value is missing or unknown. Source: `lib/core/theme/app_theme_choice.dart:16` (fallback), `lib/features/settings/data/data_sources/settings_local_data_source.dart:36`
- [ ] **SET-C3** A sensitive-content switch (default off) persists across launches. Source: `lib/features/settings/data/data_sources/settings_local_data_source.dart:26`
- [ ] **SET-C4** Reading preferences (reading theme and text reader controls) are edited inline in a Reading section. Source: `lib/features/settings/presentation/views/settings_screen.dart:161` Amended by #419: they are edited on a Reading sub-page (`settings/reading`) opened from a row, not inline, for the same reason.
- [ ] **SET-C5** The server URL is edited in a form; saving first checks the liveness endpoint and shows a success or error snackbar; a trailing slash is stripped. Source: `lib/features/settings/presentation/view_models/settings_view_model.dart:163`, `lib/features/settings/domain/use_cases/settings_service.dart:156` Amended by #419: the form is the Server sub-page (`settings/server`), opened from a row that shows the current host; a failed check is the error text of the URL field, which stays next to the URL (as on welcome), not a snackbar; saving the URL already in use shows a snackbar; a different server opens the confirmation of `SET-C6`.
- [ ] **SET-C6** Switching to a different server asks for confirmation (with chapter count and size of downloads, or without numbers when counting fails) because it deletes downloads and the offline cache; cancelling keeps the current server. Source: `lib/features/settings/presentation/views/settings_screen.dart:58`, `lib/features/settings/presentation/view_models/settings_view_model.dart:176`
- [ ] **SET-C7** Re-saving the same URL, with or without a trailing slash, or the first setup is not a server change and asks nothing. Source: `lib/features/settings/domain/use_cases/settings_service.dart:148`
- [ ] **SET-C8** Download network rule per book type (manga, manhwa, manhua, book, other): Wi-Fi only or Wi-Fi and mobile data; the choice shows at once and reverts with a message when saving fails; choices are disabled until saved rules load. Source: `lib/features/settings/presentation/view_models/download_settings_view_model.dart:69`
- [ ] **SET-C9** The profile card shows the user's name, email and picture, or "Guest"; tapping opens the profile when signed in and the sign-in screen when a guest. Source: `lib/features/settings/presentation/views/settings_screen.dart:114`
- [ ] **SET-C10** A Book requests entry shows only when signed in and opens `/requests`. Source: `lib/features/settings/presentation/views/settings_screen.dart:127`
- [ ] **SET-C11** A Security entry (MFA) shows only when signed in; the MFA page enables, reconfigures and disables TOTP, copies the secret, opens an authenticator app, and shows, copies and shares backup codes (the user must confirm saving them). Source: `lib/features/settings/presentation/views/mfa_settings_screen.dart`
- [ ] **SET-C12** The app lock entry opens the app lock settings sub-page (feature `app_lock`). Source: `lib/features/settings/settings_router.dart:78`
- [ ] **SET-C13** A Certificates entry opens the in-app certificates list (conditional on CERT-G2: waived if spikes #433 and #434 drop the feature). Source: `lib/features/settings/presentation/views/settings_screen.dart:196`
- [ ] **SET-C14** Diagnostics: export the log file through the share sheet, and open the log file in an external viewer. Source: `lib/features/settings/presentation/views/settings_screen.dart:87` Amended by #419: the two actions are rows of the About sub-page (`settings/about`), which also shows the app version, the open-source licences and the source link (#241).
- [ ] **SET-C15** Settings stored in secure storage by older versions (server URL, sensitive content, last sync times) are moved once to shared preferences so users keep them. Source: `lib/features/settings/data/data_sources/settings_migration.dart` Amended by #552: v1 starts clean and reads no v0.x data, so there is no one-time move of old settings ("Clean slate, no v0.x data" in the design document).
- [x] **SET-C16** On expanded width the list and the open sub-page show side by side (list 400 dp, detail up to 720 dp); the detail keeps form input when the width changes. Source: `lib/features/settings/presentation/views/settings_route_frame.dart:51` Ticked by #594.
- [x] **SET-C17** On open, the detail pane shows the profile when signed in and Downloads for guests. Source: `lib/features/settings/domain/entities/settings_destination.dart:16` Ticked by #750.
- [ ] **SET-C18** Limit: the settings screen has no language picker, notification options or sign-out button inside the list (logout lives on the profile page). Source: `lib/features/settings/presentation/components/organisms/me_settings_list.dart`

## Routes and guards

All routes are relative to a tab root and mounted in every tab branch (pushed through `shellPushedRoutes`). The legacy `/settings` and `/requests` redirects belong to the root router (`lib/router.dart:15`, `redirectLegacyShellPath`; see REQ-R3).

- [ ] **SET-R1** `settings`: the list (no guard, guests allowed). Source: `lib/features/settings/settings_router.dart:67` Amended by #419: the list also opens `settings/appearance`, `settings/reading`, `settings/server` and `settings/about`, none with a guard; on expanded width they open in the detail pane like the other sub-pages (`SET-R7`).
- [ ] **SET-R2** `settings/download`: download network rules, no guard so guests keep access (downloads outlive a sign-out). Source: `lib/features/settings/settings_router.dart:71`
- [ ] **SET-R3** `settings/app-lock`: app lock settings, no guard. Source: `lib/features/settings/settings_router.dart:78`
- [x] **SET-R4** `settings/mfa`: redirects to `/auth/signin` when unauthenticated. Source: `lib/features/settings/settings_router.dart:83` Ticked by #732.
- [x] **SET-R5** `settings/profile`: edit own profile, redirects to `/auth/signin` when unauthenticated. Source: `lib/features/settings/settings_router.dart:90` Ticked by #732.
- [ ] **SET-R6** `settings/certificates`: certificates list, no guard. Source: `lib/features/settings/settings_router.dart:99`
- [x] **SET-R7** On expanded width a sub-page row replaces the route (back leaves for the originating tab); on phone it pushes. Amended by #788, in two cases where the window changed width in between: a tap on another row on expanded width also drops the settings pages pushed before the window widened, so back leaves for the originating tab (v0.4.1 replaces the top page only and goes back to the list), and a tap on the row already shown changes nothing; below 840 dp, back from a page chosen in the list on expanded width shows the list (v0.4.1 leaves for the tab). Reason: the usual list-detail behaviour of Android, where back leaves the list only while the list is on screen. Source: `lib/features/settings/presentation/views/settings_screen.dart:40` Ticked by #594.

## Offline behaviour

- [ ] **SET-O1** Theme, sensitive content, reading preferences, download rules, app lock and logs work with the server unreachable (all local). Source: `lib/features/settings/data/data_sources/settings_local_data_source.dart`
- [ ] **SET-O2** Saving the server URL needs the new server to answer; offline it fails with the error snackbar and the old URL stays. Source: `lib/features/settings/domain/use_cases/settings_service.dart:156`, `lib/features/settings/presentation/view_models/settings_view_model.dart:170`
- [ ] **SET-O3** MFA and profile sub-pages need the server; the MFA page shows a retry button when loading fails. Source: `lib/features/settings/presentation/views/mfa_settings_screen.dart:176`

## Accessibility

- [ ] **SET-A1** Each theme swatch card is one semantic node with its label and selected state (button, mutually exclusive group); the grid has a semantic label. Source: `lib/features/settings/presentation/components/molecules/theme_swatch_card.dart:30`, `lib/features/settings/presentation/components/organisms/theme_swatch_grid.dart:31`
- [ ] **SET-A2** Section captions are excluded from semantics because the group they caption already names it; the download network group heading is a semantic header container and the notices are wrapped in Semantics. Source: `lib/features/settings/presentation/components/molecules/settings_caption.dart:14`, `lib/features/settings/presentation/components/organisms/download_network_rules_form.dart:36`, `lib/features/settings/presentation/components/molecules/settings_notice.dart:18`
- [ ] **SET-A3** The MFA backup codes title is a semantic header and live region, and MFA errors are announced as a live region. Source: `lib/features/settings/presentation/views/mfa_settings_screen.dart:261`, `lib/features/settings/presentation/views/mfa_settings_screen.dart:152`
- [ ] **SET-A4** The result of saving the server URL is reported in a SnackBar, which TalkBack announces. Source: `lib/features/settings/presentation/views/settings_screen.dart:76` Amended by #419: a failed check is announced as the error of the URL field (a live region); the snackbar remains for the save of the URL already in use.

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| SET-G1 | In the light theme, primary and danger action text on context menu surfaces is below AA contrast. | issue #174 | fix | confirmed | Light `color/primary` and `color/danger` text reach 4.6:1 on `color/context-menu-bg`; #387 changed the Figma tokens (`#cc5e00` to `#b65400`, `#ff0000` to `#e30000`; v0.4.1: 3.8:1 and 3.7:1) and #390 checks it in code. Implemented by #390. |
| SET-G2 | The theme picker offers six choices but only system, light and dark are the baseline set; dracula, slate and true dark have no contrast audit. | `lib/core/theme/app_theme_choice.dart:7` | keep as v0.4.1 | default | Keep the six choices until the author decides whether to audit or drop the extra three (a scope call). |
| SET-G3 | A failed theme write is only logged; the user gets no message and the selection just does not change. | `lib/features/settings/presentation/view_models/settings_view_model.dart:147` | fix | confirmed | A failed theme write shows a message (a SnackBar, #419) and the selection reverts visibly. Implemented by #576. |
| SET-G4 | Export and open logs fail silently when no app can open the file. | `lib/features/settings/presentation/views/settings_screen.dart:87` | fix | confirmed | Export and open logs show a message when no app can open the file. Implemented by #425. |
| SET-G5 | The MFA status line ("enabled" or "disabled") is plain text, not marked as a header like the backup codes title. | `lib/features/settings/presentation/views/mfa_settings_screen.dart:181` | fix | confirmed | The MFA status line is marked as a header. Implemented by #412. |

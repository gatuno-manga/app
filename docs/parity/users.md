# Users parity (v0.4.1)

The signed-in user's profile: the profile page with avatar and banner upload, the cached `/me` profile that feeds avatars elsewhere, and sign-out from the profile page. Code lives in `lib/features/users/`. The baseline is tag v0.4.1.

## Capabilities

- [ ] **USER-C1** The profile page shows banner, avatar, display name and email of the signed-in user, with skeleton lines and a full-page loader while loading. Amended (#414): while loading, the banner, avatar, name and email are a skeleton and there is no full-page loader over it, because both say the same thing; Sair stays enabled. Source: `lib/features/users/presentation/components/molecules/user_profile_header.dart:90`
- [x] **USER-C2** Display name falls back in order: profile name, username, email local part; a guest is the guest user. Amended (#415): a name or username that is empty or only spaces counts as missing, so the next one in the order is shown instead of a blank. Source: `lib/features/users/data/models/user_model.dart:166`
- [ ] **USER-C3** Opening the page shows the JWT user (enriched with the cached `/me` profile for the same account), then refreshes from `GET /users/me` and updates the view. Source: `lib/features/users/presentation/view_models/me_view_model.dart:47`
- [x] **USER-C4** The last `/me` profile is cached in `user_profile.json`; it is reused only when its id matches the token user, and deleted on sign-out. Amended (#415): the cache is one row of the `account_profile` table of the store, owned by the `account` crate, not `user_profile.json`, so it is wiped with the store on a server change and follows the store's migrations; `account` itself deletes the row of the user who signed out, or was replaced by another, when the auth state changes; the clear call of `account` stays for the sign-out sequence (#555). Source: `lib/features/users/data/data_sources/user_local_data_source.dart:10`
- [x] **USER-C5** One `/me` fetch runs on every sign-in so avatars elsewhere stay current; a failed fetch keeps the cached user. Source: `lib/features/users/domain/use_cases/user_service.dart:52`
- [x] **USER-C6** A profile stream publishes guest until sign-in, then cached user, then each refresh or upload; results arriving after a sign-out are dropped. Source: `lib/features/users/domain/use_cases/user_service.dart:31`
- [ ] **USER-C7** Change avatar and banner with an edit button on each; on Android a sheet offers gallery or camera. Source: `lib/features/users/presentation/views/me_screen.dart:40`
- [ ] **USER-C8** Picked images are downscaled (avatar max width 1024, banner 2048) at JPEG quality 85 before upload. Source: `lib/features/users/presentation/views/me_screen.dart:71`
- [x] **USER-C9** Upload accepts only png, jpg, jpeg and webp (by file extension); avatar is limited to 5 MB and banner to 10 MB, checked client-side before sending. Amended (#415, `USER-G2`): the type is read from the first bytes of the file, not from its extension, and the upload takes the path of a file. Source: `lib/features/users/domain/value_objects/profile_image_failure.dart:26`
- [x] **USER-C10** Avatar uploads `PATCH /users/me/avatar` and banner `PATCH /users/me/banner` as multipart `file`, with 60 s send and 30 s receive timeouts. Amended (#415): the Rust client cannot tell when the request has gone out, so the answer must start within the sum of the two (90 s) and each later part of it within 30 s; the part is named after its kind and the type of its bytes (`avatar.jpg`), not after the file on the device. Source: `lib/features/users/data/data_sources/user_remote_data_source.dart:20`
- [ ] **USER-C11** Upload failures show a SnackBar by reason: unsupported type (also 400), too large with the MB limit (413), forbidden (401/403), network (no response), unknown; sign-out during upload is silent. Amended (#414): the failure is a message on the page, between the name and email and the Logout button, not a SnackBar, so it stays until the next upload starts (an upload can take a minute and a SnackBar is gone by the time the person looks back) and is the live region TalkBack announces. Source: `lib/features/users/presentation/views/me_screen.dart:96`
- [ ] **USER-C12** While an image uploads, its avatar or banner is dimmed with a spinner, its edit button is hidden, and a second upload of the same kind is ignored; the old image stays on failure. Source: `lib/features/users/presentation/view_models/me_view_model.dart:74`
- [ ] **USER-C13** Edit buttons are disabled for a guest. Source: `lib/features/users/presentation/views/me_screen.dart:137`
- [ ] **USER-C14** A red Logout button on the profile clears the cached profile, drops the avatar immediately, signs out and navigates to `/settings` in the current tab. **Amended (#551):** after sign-out the profile is replaced by the settings hub in the current tab, as in v0.4.1; a session ended by the server does the same when a signed-in-only destination is shown and otherwise leaves the user where they are (v0.4.1 has no rule for that case). Source: `lib/features/users/domain/use_cases/user_service.dart:186`
- [x] **USER-C15** The profile model also carries roles, max sensitive-content weight, ban status and created/updated dates; none of these are shown on the profile page. Source: `lib/features/users/data/models/user_model.dart:11`
- [ ] **USER-C16** Avatar and banner images come from absolute URLs in `/me` (`profileImageUrl`, `profileBannerUrl`); avatars load through the app image pipeline (trusted certificates), and a failed or missing image falls back to a generic icon or a gray block. Source: `lib/shared/components/atoms/app_avatar.dart:80`

## Routes and guards

- [ ] **USER-R1** No routes of its own: the profile page is the `profile` sub-page of settings (`/settings/<profile segment>`, defined by the settings router, pushed from a tab root, so it exists under each tab). Source: `lib/features/settings/settings_router.dart:90`
- [ ] **USER-R2** The profile route redirects unauthenticated users to `/auth/signin`; the settings profile card sends guests to `/auth/signin` and signed-in users to the profile. Source: `lib/features/settings/settings_router.dart:93`
- [ ] **USER-R3** On expanded widths the profile shows beside the settings list; below, it is its own screen. Source: `lib/features/settings/settings_router.dart:58`

## Offline behaviour

- [ ] **USER-O1** Offline, the profile page still shows the JWT user and the cached `/me` profile; the refresh failure is logged and ignored. Source: `lib/features/users/domain/use_cases/user_service.dart:148`
- [ ] **USER-O2** Cached avatar and banner URLs may not render offline (the banner uses a plain network image, the avatar the app image pipeline); there is no offline view for the profile. Source: `lib/features/users/presentation/components/molecules/user_banner.dart:36`
- [ ] **USER-O3** Image upload and sign-out backend call need the server; an upload offline reports the network error SnackBar, sign-out still clears locally. Amended (#414): the network error is the message on the page of `USER-C11`, not a SnackBar. Source: `lib/features/users/data/data_sources/user_remote_data_source.dart:54`

## Accessibility

- [ ] **USER-A1** The avatar is a button with the "edit avatar" label while editable, and becomes a live region while uploading. Source: `lib/shared/components/atoms/app_avatar.dart:112`
- [ ] **USER-A2** The banner edit button is an icon button with a tooltip (the "edit banner" label); the banner image itself is excluded from semantics. Source: `lib/features/users/presentation/components/molecules/user_banner.dart:53`
- [ ] **USER-A3** While the banner uploads, a scrim with a spinner covers it and its edit button is hidden. Source: `lib/features/users/presentation/components/molecules/user_banner.dart:44`
- [ ] **USER-A4** The Logout button is a Material button whose visible text label (and icon) gives it its accessible name. Source: `lib/features/users/presentation/views/me_screen.dart:147`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| USER-G1 | No way to edit display name, username, email or password, nor to delete the account; only avatar and banner are editable. | `lib/features/users/presentation/views/me_screen.dart:125` | defer to v1.1.0 (non-goal, #331) | default | v0.4.1 never had it; a feature addition outside #331 scope. |
| USER-G2 | Image type is judged by file name extension only, so a renamed file passes the client check. | `lib/features/users/domain/value_objects/profile_image_failure.dart:34` | fix | done | The image type is judged from the file content, so a renamed file is rejected by the client check. Implemented by #536 (#415). The API still rejects it (400), with a generic type error. |
| USER-G3 | The banner loads with a plain network image (no certificate or header handling), unlike the avatar. | `lib/features/users/presentation/components/molecules/user_banner.dart:36` | fix | confirmed | The banner loads through the Rust client with the server's certificate and header handling, like the avatar. Implemented by #574. A banner on a self-signed server may not load. |
| USER-G4 | Ban/suspension status is parsed but never shown to the user. | `lib/features/users/domain/value_objects/user_ban_status.dart:23` | defer to v1.1.0 (non-goal, #331) | default | v0.4.1 never showed it; a feature addition outside #331 scope. |
| USER-G5 | The banner upload spinner has no label and is not a live region (the avatar's is), so TalkBack does not announce the upload. | `lib/features/users/presentation/components/molecules/user_banner.dart:44` | fix | confirmed | The banner upload progress has a label and is a live region that TalkBack announces. Implemented by #574. Screen reader users get no feedback while a banner uploads. |
| USER-G6 | The iOS branch of the image sheet (camera and gallery) is not carried to v1; v0.4.1 offers both on Android and iOS alike. | `lib/features/users/presentation/views/me_screen.dart:40` | drop (iOS dropped) | confirmed | iOS is dropped for v1.0.0 (#331 decision 1). |

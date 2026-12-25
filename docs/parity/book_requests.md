# Book requests parity (v0.4.1)

The book requests feature lets a signed-in user list the books they asked the server admins to add and submit a new request (title, source URL, optional reason). Code lives in `lib/features/book_requests/`; the baseline is tag v0.4.1.

## Capabilities

- [ ] **REQ-C1** The list shows the user's own requests (`GET /book-requests/me`), 20 per page, with infinite scroll that loads the next page within 200 px of the end. Source: `lib/features/book_requests/presentation/views/book_requests_list_page.dart:37-42`, `lib/features/book_requests/data/repositories/book_requests_repository_impl.dart:23-26`
- [ ] **REQ-C2** The list reloads from page 1 when the page opens and on pull to refresh; another page is assumed to exist only when the last page returned 20 items. Source: `lib/features/book_requests/presentation/views/book_requests_list_page.dart:26-28`, `lib/features/book_requests/presentation/view_models/book_requests_list_view_model.dart:85`
- [ ] **REQ-C3** Each request card shows title, a status badge (pending, approved, rejected), the source URL, the optional reason, the rejection message when present and the creation date. Source: `lib/features/book_requests/presentation/components/molecules/book_request_card.dart:57-71`
- [ ] **REQ-C4** Tapping the URL on a card opens it in an external app; an unparsable or unlaunchable URL does nothing. Source: `lib/features/book_requests/presentation/components/molecules/book_request_card.dart:15-20`
- [ ] **REQ-C5** The list has a loading spinner, an error state with a Retry button, and an empty state with a "create request" button; the top bar has an add action. Source: `lib/features/book_requests/presentation/views/book_requests_list_page.dart:82-153`
- [ ] **REQ-C6** The create form has title (required), URL (required, must have a scheme and host) and reason (optional); validation runs on interaction and the submit button stays disabled until title and URL are valid. Source: `lib/features/book_requests/presentation/components/organisms/create_book_request_form.dart:44-52`, `:97-126`, `:130`
- [ ] **REQ-C7** Submitting posts to `/book-requests` with the trimmed title and URL, shows a loading state, and on success shows a "request sent" snackbar and goes back to the list. Source: `lib/features/book_requests/presentation/views/create_book_request_page.dart:22-27`, `lib/features/book_requests/data/repositories/book_requests_repository_impl.dart:60-65`
- [ ] **REQ-C8** Submit errors (validation or server) appear as text above the form and keep the entered values; a second tap while submitting is ignored. Source: `lib/features/book_requests/presentation/view_models/create_book_request_view_model.dart:50-52`, `:67-78`; `lib/features/book_requests/presentation/components/organisms/create_book_request_form.dart:84-93`
- [ ] **REQ-C9** There are two entry points: the home call to action, which sends signed-in users to the list and guests to sign-in, and the settings book requests tile, shown to signed-in users only. Source: `lib/features/home/presentation/views/home_screen.dart:66-70`, `lib/features/settings/presentation/views/settings_screen.dart:127-132`

## Routes and guards

- [x] **REQ-R1** `requests` is the requests list route, defined once in `bookRequestsRoutes` and mounted under every tab branch by `shellPushedRoutes`: `/home/requests`, `/library/requests`, `/books/requests`. Source: `lib/features/book_requests/book_requests_router.dart:12-18`, `lib/core/router/shell_pushed_routes.dart:14-18` Ticked by #732.
- [x] **REQ-R2** `requests/create` is the create form route, mounted the same way (`/home/requests/create` and the other tabs). Source: `lib/features/book_requests/book_requests_router.dart:19-25` Ticked by #732.
- [x] **REQ-R3** The root router's redirect (`redirectLegacyShellPath`) sends both legacy top-level paths, `/requests` and `/requests/...` (and likewise `/settings` and `/settings/...`), to the Home copy (`/home/requests`, keeping the rest of the URI), so old links still land on the list. **Amended (#408, design decision):** the native app has destinations, not URL paths, so there are no legacy path redirects and nothing to keep: no old link exists to land on the list. Source: `lib/router.dart:15-22`, `:31` Ticked by #732.
- [x] **REQ-R4** The routes have no auth redirect of their own; only the home call to action sends guests to `/auth/signin?redirect=/requests`, so a guest who opens the URL directly reaches the page and gets a server error. **Amended (#408, `REQ-G3`):** the requests destinations are guarded (signed-in only), so a guest no longer reaches the page and gets a server error: the guard answers sign-in with the asked destination as the return target. Source: `lib/features/home/presentation/views/home_screen.dart:70`, `lib/features/book_requests/book_requests_router.dart:11-26` Ticked by #732.

## Offline behaviour

- [ ] **REQ-O1** The list is not cached: the repository calls the server directly without `ReadThrough`, so with the server unreachable it shows the error state with Retry. Source: `lib/features/book_requests/data/repositories/book_requests_repository_impl.dart:23-26`, `lib/features/book_requests/presentation/views/book_requests_list_page.dart:88-117`
- [ ] **REQ-O2** Creating a request offline fails with an error message above the form; there is no pending queue. Source: `lib/features/book_requests/presentation/view_models/create_book_request_view_model.dart:75-78`
- [ ] **REQ-O3** The home call to action is disabled offline, so the screens are normally not reached without a connection (the settings tile has no offline check). Source: `lib/features/home/presentation/views/home_screen.dart:66-67`

## Accessibility

- [ ] **REQ-A1** The add action in the list top bar has a tooltip, and the form fields have labels. Source: `lib/features/book_requests/presentation/views/book_requests_list_page.dart:60-64`, `lib/features/book_requests/presentation/components/organisms/create_book_request_form.dart:94-126`
- [ ] **REQ-A2** The URL row on a card is a tappable `InkWell` whose visible text is the URL, so TalkBack can read it and activate it to open the external app. Source: `lib/features/book_requests/presentation/components/molecules/book_request_card.dart:74-101`
- [ ] **REQ-A3** Request status is conveyed by a text badge as well as color. Source: `lib/features/book_requests/presentation/components/molecules/book_request_card.dart:29-42`, `:66-70`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| REQ-G1 | The list is not updated after submitting a new request: the list page stays mounted and is not reloaded when the form pops back. | issue #274 | fix | confirmed | After a request is submitted the list reloads and shows it. Implemented by #457. |
| REQ-G2 | The list and creation have no offline behaviour (no cache, no queue). | `lib/features/book_requests/data/repositories/book_requests_repository_impl.dart:23-26` | fix | confirmed | The list reads through a cache and shows saved requests offline with the offline indicator; a request created offline is queued and sent on reconnect. Implemented by #457. |
| REQ-G3 | The routes are not guarded against guests. | `lib/features/book_requests/book_requests_router.dart:11-26` | fix | done | A guest opening a book request route is redirected to sign-in. Implemented by #408 (#732). |
| REQ-G4 | Error text for unexpected failures is hardcoded English ("An unexpected error occurred"), not localized. | `lib/features/book_requests/presentation/view_models/book_requests_list_view_model.dart:112`, `lib/features/book_requests/presentation/view_models/create_book_request_view_model.dart:89` | fix | confirmed | Unexpected failures show a localized (en, pt) message. Implemented by #458. |
| REQ-G5 | The list view model and create view model are provided without disposal (same defect as HOME-G1). | `lib/features/book_requests/book_requests_router.dart:14-17`, `:21-24` | fix | confirmed | Leaving the list or create screen cancels its subscriptions. Implemented by #458. Same defect as HOME-G1 (#137). |
| REQ-G6 | The card URL row is a plain `InkWell` with 4 dp vertical padding around a 16 dp icon and one text line (no 48 dp minimum) and has no semantic label or link hint. | `lib/features/book_requests/presentation/components/molecules/book_request_card.dart:74-80` | fix | confirmed | The card URL row has a 48 dp minimum target, a semantic label and a link hint. Implemented by #458. |

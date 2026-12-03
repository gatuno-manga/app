# Book requests parity (v0.4.1)

The book requests feature lets a signed-in user list the books they asked the server admins to add and submit a new request (title, source URL, optional reason). Code lives in `lib/features/book_requests/`; the baseline is tag v0.4.1.

## Capabilities

- [ ] **REQ-C1** The list shows the user's own requests (`GET /book-requests/me`), 20 per page, with infinite scroll that loads the next page within 200 px of the end. Source: `lib/features/book_requests/presentation/view_models/book_requests_list_view_model.dart`
- [ ] **REQ-C2** The list reloads from page 1 when the page opens and on pull to refresh; another page is assumed to exist only when the last page returned 20 items. Source: `lib/features/book_requests/presentation/views/book_requests_list_page.dart`
- [ ] **REQ-C3** Each request card shows title, a status badge (pending, approved, rejected), the source URL, the optional reason, the rejection message when present and the creation date. Source: `lib/features/book_requests/presentation/components/molecules/book_request_card.dart`
- [ ] **REQ-C4** Tapping the URL on a card opens it in an external app; an unparsable or unlaunchable URL does nothing. Source: `lib/features/book_requests/presentation/components/molecules/book_request_card.dart`
- [ ] **REQ-C5** The list has a loading spinner, an error state with a Retry button, and an empty state with a "create request" button; the top bar has an add action. Source: `lib/features/book_requests/presentation/views/book_requests_list_page.dart`
- [ ] **REQ-C6** The create form has title (required), URL (required, must have a scheme and host) and reason (optional); validation runs on interaction and the submit button stays disabled until title and URL are valid. Source: `lib/features/book_requests/presentation/components/organisms/create_book_request_form.dart`
- [ ] **REQ-C7** Submitting posts to `/book-requests` with the trimmed title and URL, shows a loading state, and on success shows a "request sent" snackbar and goes back to the list. Source: `lib/features/book_requests/presentation/views/create_book_request_page.dart`
- [ ] **REQ-C8** Submit errors (validation or server) appear as text above the form and keep the entered values; a second tap while submitting is ignored. Source: `lib/features/book_requests/presentation/view_models/create_book_request_view_model.dart`
- [ ] **REQ-C9** The entry point is the home call to action, which sends signed-in users to the list and guests to sign-in. Source: `lib/features/home/presentation/views/home_screen.dart`

## Routes and guards

- [ ] **REQ-R1** `requests` is the requests list route, defined once in `bookRequestsRoutes` and mounted under every tab branch by `shellPushedRoutes`: `/home/requests`, `/library/requests`, `/books/requests`. Source: `lib/features/book_requests/book_requests_router.dart:12`
- [ ] **REQ-R2** `requests/create` is the create form route, mounted the same way (`/home/requests/create` and the other tabs). Source: `lib/features/book_requests/book_requests_router.dart:20`
- [ ] **REQ-R3** The legacy top-level `/requests` (and `/requests/...`) redirects to the Home copy, `/home/requests`, keeping the rest of the URI, so old links still land on the list. Source: `lib/router.dart:15`
- [ ] **REQ-R4** The routes have no auth redirect of their own; only the home call to action sends guests to `/auth/signin?redirect=/requests`, so a guest who opens the URL directly reaches the page and gets a server error. Source: `lib/features/home/presentation/views/home_screen.dart`

## Offline behaviour

- [ ] **REQ-O1** The list is not cached: the repository calls the server directly without `ReadThrough`, so with the server unreachable it shows the error state with Retry. Source: `lib/features/book_requests/data/repositories/book_requests_repository_impl.dart`
- [ ] **REQ-O2** Creating a request offline fails with an error message above the form; there is no pending queue. Source: `lib/features/book_requests/presentation/view_models/create_book_request_view_model.dart`
- [ ] **REQ-O3** The home call to action is disabled offline, so the screens are normally not reached without a connection. Source: `lib/features/home/presentation/views/home_screen.dart`

## Accessibility

- [ ] **REQ-A1** The add action in the list top bar has a tooltip, and the form fields have labels. Source: `lib/features/book_requests/presentation/views/book_requests_list_page.dart`
- [ ] **REQ-A2** The URL row on a card is a plain `InkWell` with no extra semantics and a small padded tap target (about 24 dp high). Source: `lib/features/book_requests/presentation/components/molecules/book_request_card.dart`
- [ ] **REQ-A3** Request status is conveyed by a text badge as well as color. Source: `lib/features/book_requests/presentation/components/molecules/book_request_card.dart`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| REQ-G1 | The list is not updated after submitting a new request: the list page stays mounted and is not reloaded when the form pops back. | issue #274 | fix in v1 | default | |
| REQ-G2 | The list and creation have no offline behaviour (no cache, no queue). | `lib/features/book_requests/data/repositories/book_requests_repository_impl.dart` | fix in v1 | default | |
| REQ-G3 | The routes are not guarded against guests. | `lib/features/book_requests/book_requests_router.dart` | fix in v1 | default | |
| REQ-G4 | Error text for unexpected failures is hardcoded English ("An unexpected error occurred"), not localized. | `lib/features/book_requests/presentation/view_models/book_requests_list_view_model.dart` | fix in v1 | default | |
| REQ-G5 | The list view model and create view model are provided without disposal. | `lib/features/book_requests/book_requests_router.dart:14` | fix in v1 | default | |

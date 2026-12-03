# Books parity (v0.4.1)

The books feature is the Livros tab (searchable, filterable, sortable catalogue of books) and the book details page (cover, metadata, chapter list, reading entry point and per-book downloads). Code lives in `lib/features/books/`; the baseline is tag v0.4.1.

## Capabilities

- [ ] **BOOK-C1** The Livros tab lists books from the server 20 per page, newest added first by default, with infinite scroll that appends the next page. Source: `lib/features/books/domain/entities/book_page_options.dart:50`
- [ ] **BOOK-C2** Pull to refresh reloads the list from page 1; a failed append shows an inline footer with a Retry button and is not auto-retried on scroll. Source: `lib/features/books/presentation/components/organisms/books_content.dart:96-97`, `:143-145`
- [ ] **BOOK-C3** A search field under the top bar (hint, clear button, search keyboard action) filters the list as the user types, with no debounce, restarting from page 1. Source: `lib/features/books/presentation/components/molecules/books_search_field.dart:63`, `lib/features/books/presentation/view_models/books_view_model.dart:481-497`
- [ ] **BOOK-C4** The sort sheet offers eight radio choices: added (newest, oldest), title (A-Z, Z-A), updated (newest, oldest), published (newest, oldest); picking one applies and closes the sheet. Source: `lib/features/books/presentation/components/organisms/books_sort_sheet.dart:76-84`
- [ ] **BOOK-C5** The filter sheet offers publication year with an operator (before, after, equal, before or equal, after or equal), book types, included tags, excluded tags, authors (each with all/any logic) and sensitive content; filters apply only on Apply and Clear resets them. Source: `lib/features/books/presentation/components/organisms/books_filter_sheet.dart:125`, `:145`
- [ ] **BOOK-C6** Active filters appear as removable chips under the controls row, with the count shown on the filter action; tag and author chips show names resolved from ids. Source: `lib/features/books/presentation/components/molecules/books_active_filters.dart:13`, `:57`
- [ ] **BOOK-C7** Filters open as a bottom sheet on phones and a side sheet on expanded windows; an unapplied draft survives a rotation that swaps one for the other, and focus returns to the previous control on close. Source: `lib/features/books/presentation/views/books_screen.dart:39-44`, `:102-122`, `:258-261`
- [ ] **BOOK-C8** The view options sheet switches between grid, list and cover-only layouts and, on windows below medium width, the column count (1 to 4, default 2); the choice is persisted per device. Source: `lib/features/books/domain/entities/books_view_preferences.dart:3`, `:15-16`; `lib/features/books/presentation/view_models/books_view_model.dart:376-383`
- [ ] **BOOK-C9** Sensitive content is hidden unless the sensitive content setting is on; when off the list always requests only "Safe" books whatever the filter says. Source: `lib/features/books/presentation/view_models/books_view_model.dart:301-309`
- [ ] **BOOK-C10** Other screens can open Livros with a launch intent (focus search, preset sort) via query parameters `n`, `focus`, `orderBy`, `order`; each new `n` is applied once, also when the page is already open. Source: `lib/features/books/books_launch_intent.dart:6-25`, `lib/features/books/presentation/views/books_screen.dart:74-76`
- [ ] **BOOK-C11** Tapping a book card or cover opens its details page inside the current tab, so the bottom bar stays visible. Source: `lib/features/books/presentation/components/molecules/book_card.dart:35`
- [ ] **BOOK-C12** Book details show cover, title, authors, type badge, chapter count, publication year, description and tags, with a hero transition from the cover. Source: `lib/features/books/presentation/components/molecules/book_details_header.dart`
- [ ] **BOOK-C13** The primary button reads "Start reading" or "Continue reading" and opens the first chapter, or the last read chapter at its saved page (the next chapter when the last one was completed). Source: `lib/features/books/presentation/view_models/book_details_view_model.dart:370-400`, `lib/features/books/presentation/components/organisms/book_details_content.dart:107`
- [ ] **BOOK-C14** The chapter list loads by cursor and appends more when scrolled within 200 px of the end; the order (ascending or descending) can be switched and refetches. Source: `lib/features/books/presentation/views/book_details_screen.dart:69`
- [ ] **BOOK-C15** Chapter tiles show read and completed state merged from local reading progress; tapping a ready chapter opens it at its last page, and a chapter the server has not finished processing cannot be opened. Source: `lib/features/books/presentation/components/molecules/chapter_tile.dart:51`, `:83-106`
- [ ] **BOOK-C16** Each ready chapter has a download indicator (none, queued, running with percent, waiting for Wi-Fi, waiting for connection, paused, failed, done); a tap downloads, pauses, resumes or opens a sheet with retry or delete. Source: `lib/features/books/presentation/view_models/book_downloads_view_model.dart`
- [ ] **BOOK-C17** Long-press (or the Select button) starts chapter selection; Select all picks every loaded chapter, and the bar offers download, pause, resume, retry and delete for the picked chapters; deleting more than one asks for confirmation with the size freed. Source: `lib/features/books/presentation/views/book_downloads_flows.dart`
- [ ] **BOOK-C18** A downloads summary strip shows the book-wide phase and progress with one action (pause, resume or retry). Source: `lib/features/books/presentation/components/molecules/book_downloads_summary.dart`
- [ ] **BOOK-C19** The book options sheet offers Download all, Delete all downloads (with count and size, confirmed) and an Auto download new chapters switch. Source: `lib/features/books/presentation/components/organisms/book_options_sheet.dart:50-92`
- [ ] **BOOK-C20** A guest who tries to start a download gets a snackbar asking to sign in; guests can still pause and delete. Source: `lib/features/books/presentation/view_models/book_downloads_view_model.dart`
- [ ] **BOOK-C21** Download failures map to messages for sign-in required, storage full, not found, timed out, server error and unknown. Source: `lib/features/books/presentation/views/book_downloads_flows.dart:26-29`

## Routes and guards

- [ ] **BOOK-R1** `/books` is the Livros tab root (shell branch `booksBranch`); it accepts the launch intent query parameters and has no auth guard, so guests can browse. Source: `lib/features/books/books_router.dart:17-25`
- [ ] **BOOK-R2** The book details route is defined once in `bookDetailsRoute` and mounted under every tab branch through `shellPushedRoutes`: `/books/:bookId` under Livros, `/home/books/:bookId` under Home and `/library/books/:bookId` under Library, so the bar stays and the opener's tab stays selected. Source: `lib/features/books/book_details_route.dart`
- [ ] **BOOK-R3** The book details route has no guard and takes the `bookId` path parameter; an unknown id ends in the details error view with Retry. Source: `lib/features/books/book_details_route.dart:8`
- [ ] **BOOK-R4** The chapter readers opened from details (`/chapters/:id` and `/chapters/:id/page/:n`) are owned by the reading feature, not this one. Source: `lib/features/books/presentation/views/book_details_screen.dart`, `lib/features/reading/reading_router.dart`

## Offline behaviour

- [ ] **BOOK-O1** The list reads through the offline cache: with the server unreachable it shows only books this device has seen, with local totals, under an offline notice. Source: `lib/features/books/data/repositories/books_repository_impl.dart`
- [ ] **BOOK-O2** Going offline never reloads the list on its own; the user switches to saved books with pull to refresh, which first probes the server. Source: `lib/features/books/presentation/view_models/books_view_model.dart`
- [ ] **BOOK-O3** A server list that stays on screen when the link drops pauses paging and shows a note whose action refreshes it (also offered to screen readers). Source: `lib/features/books/presentation/components/organisms/books_content.dart`
- [ ] **BOOK-O4** Offline with nothing saved shows the offline empty view with Retry; a cache list with no match shows "no match offline" and reaching its end shows an end-of-list note. Source: `lib/features/books/presentation/components/organisms/books_content.dart`
- [ ] **BOOK-O5** Reconnecting reloads from page 1 when the screen showed the cache or the empty view, and keeps a server list otherwise. Source: `lib/features/books/presentation/view_models/books_view_model.dart`
- [ ] **BOOK-O6** Offline, the tag and author pickers in the filter sheet say they are not saved (or fail to load), the year, type and sensitive filters still work on the cache, and a notice explains the limits. Source: `lib/features/books/presentation/components/molecules/books_option_filter.dart`
- [ ] **BOOK-O7** Book details and the chapter list are read through the cache; a book never opened has no offline copy and shows the error view. Source: `lib/features/books/data/repositories/books_repository_impl.dart`
- [ ] **BOOK-O8** Offline, chapter downloads queue and show "waiting for connection", while Download all is disabled because it needs the server to page the chapter list. Source: `lib/features/books/presentation/view_models/book_downloads_view_model.dart`

## Accessibility

- [ ] **BOOK-A1** Download indicators sit in a 48 dp touch area with a semantic label naming the state (and percent) and a hint naming what a tap does. Source: `lib/features/books/presentation/components/atoms/chapter_download_indicator.dart:32`
- [ ] **BOOK-A2** The search field is 48 dp high and its clear button has a tooltip. Source: `lib/features/books/presentation/components/molecules/books_search_field.dart:8`, `:71`, `:86`
- [ ] **BOOK-A3** The list notes (offline, paging paused, no books) are announced as semantics, and the paused note exposes the refresh as an action because pull to refresh has none. Source: `lib/features/books/presentation/components/atoms/books_list_note.dart:33`
- [ ] **BOOK-A4** While the filter side sheet is open the list behind it is excluded from semantics and the sheet carries a semantic label. Source: `lib/features/books/presentation/views/books_screen.dart:258-261`
- [ ] **BOOK-A5** The details "more options" button has a tooltip, option rows merge their semantics, and selection action buttons have semantics. Source: `lib/features/books/presentation/components/organisms/book_details_content.dart:121`, `lib/features/books/presentation/components/molecules/book_option_row.dart:38`, `lib/features/books/presentation/components/atoms/selection_action_button.dart:36`
- [ ] **BOOK-A6** The hero cover is excluded from semantics so the title is not read twice. Source: `lib/features/books/presentation/components/atoms/book_cover_hero.dart:40`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| BOOK-G1 | The book details page shows no offline indicator, so a user cannot tell they are reading cached data. | issue #189 | fix in v1 | default | |
| BOOK-G2 | The list error (no list on screen) is raw exception text in a plain centered label with no Retry button. | `lib/features/books/presentation/components/organisms/books_content.dart:116-118`, `lib/features/books/presentation/view_models/books_view_model.dart:383` | fix in v1 | default | |
| BOOK-G3 | Search fires a request on every keystroke (no debounce); fast typing relies on the queued-fetch logic. | `lib/features/books/presentation/view_models/books_view_model.dart:481` | fix in v1 | default | |
| BOOK-G4 | The tag and author filter pickers are unavailable offline when those lists were never cached. | `lib/features/books/presentation/components/molecules/books_option_filter.dart:66-67` | fix in v1 | default | |
| BOOK-G5 | Details-page load errors show raw exception text (`e.toString()`) in the error view (Retry is offered). | `lib/features/books/presentation/view_models/book_details_view_model.dart:166`, `lib/features/books/presentation/views/book_details_screen.dart:144-148` | fix in v1 | default | |
| BOOK-G6 | The details sync button (Icons.sync) has no tooltip or semantic label, so TalkBack announces it without a name. | `lib/features/books/presentation/components/molecules/book_action_buttons.dart:44` | fix in v1 | default | |

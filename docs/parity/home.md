# Home parity (v0.4.1)

The home feature is the Home tab: a featured hero carousel, "continue reading", "latest updates" and "recently added" rows, and a call to action for book requests. Code lives in `lib/features/home/`; the baseline is tag v0.4.1.

## Capabilities

- [ ] **HOME-C1** The top bar shows the Gatuno logo and the profile action. Source: `lib/features/home/presentation/views/home_screen.dart:30-33`
- [ ] **HOME-C2** The featured carousel shows the first 5 books of the latest updated list as full-bleed slides with cover, title, description and a "Read now" button that opens the book details. Source: `lib/features/home/presentation/view_models/home_view_model.dart:67`, `:91-92`
- [ ] **HOME-C3** The carousel auto-advances every 8 seconds with an 800 ms animation and wraps around; a manual page change restarts the interval. Source: `lib/features/home/presentation/components/organisms/featured_carousel.dart:21`, `:69-85`, `:116-119`
- [ ] **HOME-C4** Auto-advance stays off when animations are disabled, with a screen reader (accessible navigation), while a finger is on the carousel, and while the home is hidden behind another tab or route. Source: `lib/features/home/presentation/components/organisms/featured_carousel.dart:48-51`, `:72`, `:87-95`
- [ ] **HOME-C5** A carousel indicator (8 dp high dots, the current one 24 dp wide, hidden for a single slide) shows the current slide, and the hero height adapts to the window size class. Source: `lib/features/home/presentation/components/molecules/carousel_indicator.dart:16-33`, `lib/features/home/presentation/components/organisms/featured_carousel.dart:107`
- [ ] **HOME-C6** "Latest updates" lists 12 books ordered by update date, newest first, with a "View all" link that opens Livros sorted the same way. Source: `lib/features/home/presentation/view_models/home_view_model.dart:156-160`, `lib/features/home/presentation/views/home_screen.dart:49-52`
- [ ] **HOME-C7** "Recently added" lists 12 books ordered by creation date, newest first, with a "View all" link that opens Livros sorted the same way. Source: `lib/features/home/presentation/view_models/home_view_model.dart:162-166`, `lib/features/home/presentation/views/home_screen.dart:55-58`
- [ ] **HOME-C8** "Continue reading" appears only for signed-in users and lists up to 10 books taken from reading progress; it reloads when sign-in state changes. Source: `lib/features/home/presentation/view_models/home_view_model.dart:174-176`, `:243-246`, `:279-294`
- [ ] **HOME-C9** Book rows scroll horizontally: phone cards have a fixed width, and from medium up the width is derived so a set number of cards fit the viewport. Source: `lib/features/home/presentation/components/organisms/horizontal_book_list.dart:13`, `:30-37`
- [ ] **HOME-C10** A row, header included, is hidden when it has no books and is not loading; rows show skeletons on first load only, and refreshes are silent and keep the old books on failure. Amended (#440): v0.4.1 drew the request call to action alone when every row was hidden. The native home says why: when the server answered and has no book, an empty message sits above the call to action, and when the first load of latest updates and of recently added both failed with nothing to show, the home shows the error view with Retry (the pair of lists `HOME-O2` already uses for offline). A person is never left on a blank page with no reason. Source: `lib/features/home/presentation/components/organisms/home_sections.dart:123`, `lib/features/home/presentation/view_models/home_view_model.dart:260-276`
- [ ] **HOME-C11** The request call to action opens the requests list for signed-in users and the sign-in screen (returning to requests) for guests. Source: `lib/features/home/presentation/views/home_screen.dart:59-70`
- [ ] **HOME-C12** The home loads on creation and reloads on reconnect; a reload in flight is joined, or followed by a fresh one when it only read the cache. Source: `lib/features/home/presentation/view_models/home_view_model.dart:182`, `:188-211`
- [ ] **HOME-C13** The shell shows a bottom bar with three tabs (Início, Biblioteca, Livros, in that order) on windows below the medium size class, and an 80 dp navigation rail with the same tabs from medium up (600 dp); crossing the width keeps each tab's navigation state. Source: `lib/shared/components/molecules/app_nav_destination.dart:28-32`, `lib/shared/components/organisms/navigation_shell.dart:86-136`
- [ ] **HOME-C14** Switching tabs keeps every tab's stack and scroll alive (all branches stay mounted in an indexed stack, hidden ones offstage with tickers off). Source: `lib/shared/components/organisms/navigation_shell.dart:15-39`, `lib/router.dart:33-38`
- [ ] **HOME-C15** Re-tapping the current tab pops it to its root when it has pushed screens, and otherwise scrolls the root to the top (Início and Livros; Biblioteca has no scroll scope). Source: `lib/shared/components/organisms/navigation_shell.dart:59-72`, `lib/features/home/home_router.dart:17`, `lib/features/library/library_router.dart:14`
- [ ] **HOME-C16** Screens pushed from a tab (settings, requests, book details) open under that tab so the bar stays visible and the opener's tab stays selected. Source: `lib/core/router/shell_pushed_routes.dart:14-18`, `lib/core/router/shell_navigation.dart:21-27`
- [ ] **HOME-C17** The app starts on `/welcome` when no server URL is saved and on `/home` otherwise. Source: `lib/main.dart:24`
- [ ] **HOME-C18** An unknown route shows an error screen (title, message, a back arrow that pops or goes to `/home`, and a button to `/home`) and logs the location. Source: `lib/router.dart:44-47`, `lib/shared/presentation/error_screen.dart:15-27`, `:52-55`

## Routes and guards

- [ ] **HOME-R1** `/home` is the Home tab root (shell branch `homeBranch`, the initial tab), with no guard so guests can browse. Source: `lib/features/home/home_router.dart:16`
- [ ] **HOME-R2** The branch mounts the shared pushed routes (settings, requests, book details) under `/home/...` with the book at `books/:bookId`; the routes themselves are owned by their features. Source: `lib/features/home/home_router.dart:24`
- [ ] **HOME-R3** The root `StatefulShellRoute` holds the three tab branches (`homeBranch`, `libraryBranch`, `booksBranch`) inside `NavigationShell`, with no guard. Source: `lib/router.dart:33-39`
- [ ] **HOME-R4** Auth, welcome and reading routes are mounted outside the shell, so they have no bottom bar. Source: `lib/router.dart:40-42`
- [ ] **HOME-R5** The root router's `redirect` (`redirectLegacyShellPath`) maps legacy `/settings` and `/requests` paths to their `/home` copies (see REQ-R3). Source: `lib/router.dart:15-22`, `:31`
- [ ] **HOME-R6** The router `errorBuilder` renders the error screen for any unmatched location. Source: `lib/router.dart:44-47`

## Offline behaviour

- [ ] **HOME-O1** The rows read through the offline cache; offline they show saved books, and a continue reading book that is not saved is left out instead of hiding the row. Source: `lib/features/home/presentation/view_models/home_view_model.dart`
- [ ] **HOME-O2** When neither the latest updated nor the recently added list has anything saved offline, the home shows only the offline empty view with a Retry that probes the server and reloads. Source: `lib/features/home/presentation/views/home_screen.dart:35-41`, `lib/features/home/presentation/view_models/home_view_model.dart:96-97`, `:215-226`
- [ ] **HOME-O3** Offline, the request call to action is disabled and shows a note saying it needs a connection. Source: `lib/features/home/presentation/views/home_screen.dart:65-71`
- [ ] **HOME-O4** A reconnect reloads the home, with guards so the retry and the reconnect event do not fetch twice. Source: `lib/features/home/presentation/view_models/home_view_model.dart:141-152`, `:178-180`
- [ ] **HOME-O5** The shell shows an offline banner above the bottom bar (or above the content beside the rail) while the server is unreachable. Source: `lib/shared/components/organisms/navigation_shell.dart:93-95`, `:114`, `:129`, `lib/shared/presentation/view_models/navigation_view_model.dart:68-71`

## Accessibility

- [ ] **HOME-A1** The carousel stops auto-advancing for screen reader users so the focused slide does not scroll away. Source: `lib/features/home/presentation/components/organisms/featured_carousel.dart:48-51`
- [ ] **HOME-A2** The carousel also honours the system reduce-motion setting. Source: `lib/features/home/presentation/components/organisms/featured_carousel.dart:49`
- [ ] **HOME-A3** Book cards, the "View all" links and the request call to action stay reachable and activatable through the shared components they are built from. Source: `lib/features/home/presentation/components/organisms/home_sections.dart:64-96`
- [ ] **HOME-A4** Each tab item in the bottom bar and rail is a semantic button with its label, a selected state and a tap action, and its visual children are excluded from semantics. Source: `lib/shared/components/atoms/app_nav_bar_item.dart:36-41`
- [ ] **HOME-A5** Tab items fill an 80 dp bar height (80 dp rail item), well above the 48 dp target. Source: `lib/shared/components/molecules/app_bottom_nav_bar.dart:9`, `:41-42`, `lib/shared/components/molecules/app_navigation_rail.dart:11`
- [ ] **HOME-A6** The offline banner is announced to screen readers when it appears and is excluded from semantics while collapsing. Source: `lib/shared/components/molecules/app_offline_banner.dart:6-10`, `:29-31`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| HOME-G1 | Route-provided view models are not disposed (existing routes omit `dispose`), so the Home view model keeps its subscriptions after leaving the tab. | issue #137 | fix | confirmed | Leaving the Home tab cancels the screen's subscriptions. Implemented by #442. |
| HOME-G2 | The featured carousel auto-advance has unresolved edge cases (timer, pause and resume behaviour). | issue #150 | fix | confirmed | The featured carousel auto-advance pauses on touch and when off screen and resumes afterwards. Implemented by #442. |
| HOME-G3 | A failed section load keeps the old books silently; the user gets no error or retry for a failed refresh. | `lib/features/home/presentation/view_models/home_view_model.dart:268-276` | fix | confirmed | A failed section refresh shows an error with a retry control and keeps the old books visible. Implemented by #441. Drawn by #440: the error is one line under the section header with a "Try again" action, the row stays below it, and a section that failed with no book to keep stays hidden (`HOME-C10`). |
| HOME-G4 | "Continue reading" is limited to 10 books and has no "View all". | `lib/features/home/presentation/view_models/home_view_model.dart:292-294` | defer to v1.1.0 (non-goal, #331) | default | A "View all" for continue reading is an addition v0.4.1 never had. |
| HOME-G5 | The carousel slides, dots and indicator have no explicit `Semantics` of their own: no slide position or count is announced and the dots are unlabelled. | `lib/features/home/presentation/components/molecules/carousel_indicator.dart:16-33` | fix | confirmed | The carousel announces the slide position and count and the dots are labelled. Implemented by #442. |
| HOME-G6 | The error screen back arrow is a bare `IconButton` with no tooltip or semantic label. | `lib/shared/presentation/error_screen.dart:17-19` | fix | confirmed | The error screen back button has a tooltip and a semantic label. Implemented by #593. |

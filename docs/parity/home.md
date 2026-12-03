# Home parity (v0.4.1)

The home feature is the Home tab: a featured hero carousel, "continue reading", "latest updates" and "recently added" rows, and a call to action for book requests. Code lives in `lib/features/home/`; the baseline is tag v0.4.1.

## Capabilities

- [ ] **HOME-C1** The top bar shows the Gatuno logo and the profile action. Source: `lib/features/home/presentation/views/home_screen.dart`
- [ ] **HOME-C2** The featured carousel shows the first 5 books of the latest updated list as full-bleed slides with cover, title, description and a "Read now" button that opens the book details. Source: `lib/features/home/presentation/view_models/home_view_model.dart`
- [ ] **HOME-C3** The carousel auto-advances every 8 seconds with an 800 ms animation and wraps around; a manual page change restarts the interval. Source: `lib/features/home/presentation/components/organisms/featured_carousel.dart`
- [ ] **HOME-C4** Auto-advance stays off when animations are disabled, with a screen reader (accessible navigation), while a finger is on the carousel, and while the home is hidden behind another tab or route. Source: `lib/features/home/presentation/components/organisms/featured_carousel.dart`
- [ ] **HOME-C5** A carousel indicator (8 dp dots) shows the current slide, and the layout adapts the hero height and content (bottom edge on phones, centered glass panel from medium up). Source: `lib/features/home/presentation/components/molecules/carousel_indicator.dart`
- [ ] **HOME-C6** "Latest updates" lists 12 books ordered by update date, newest first, with a "View all" link that opens Livros sorted the same way. Source: `lib/features/home/presentation/view_models/home_view_model.dart`
- [ ] **HOME-C7** "Recently added" lists 12 books ordered by creation date, newest first, with a "View all" link that opens Livros sorted the same way. Source: `lib/features/home/presentation/view_models/home_view_model.dart`
- [ ] **HOME-C8** "Continue reading" appears only for signed-in users and lists up to 10 books taken from reading progress; it reloads when sign-in state changes. Source: `lib/features/home/presentation/view_models/home_view_model.dart`
- [ ] **HOME-C9** Book rows scroll horizontally: phone cards have a fixed width, and from medium up the width is derived so a set number of cards fit the viewport. Source: `lib/features/home/presentation/components/organisms/horizontal_book_list.dart`
- [ ] **HOME-C10** A row, header included, is hidden when it has no books and is not loading; rows show skeletons on first load only, and refreshes are silent and keep the old books on failure. Source: `lib/features/home/presentation/components/organisms/home_sections.dart`
- [ ] **HOME-C11** The request call to action opens the requests list for signed-in users and the sign-in screen (returning to requests) for guests. Source: `lib/features/home/presentation/views/home_screen.dart`
- [ ] **HOME-C12** The home loads on creation and reloads on reconnect; a reload in flight is joined, or followed by a fresh one when it only read the cache. Source: `lib/features/home/presentation/view_models/home_view_model.dart`

## Routes and guards

- [ ] **HOME-R1** `/home` is the Home tab root (shell branch `homeBranch`, the initial tab), with no guard so guests can browse. Source: `lib/features/home/home_router.dart:16`
- [ ] **HOME-R2** The branch mounts the shared pushed routes (settings, requests, book details) under `/home/...` with the book at `books/:bookId`; the routes themselves are owned by their features. Source: `lib/features/home/home_router.dart:25`

## Offline behaviour

- [ ] **HOME-O1** The rows read through the offline cache; offline they show saved books, and a continue reading book that is not saved is left out instead of hiding the row. Source: `lib/features/home/presentation/view_models/home_view_model.dart`
- [ ] **HOME-O2** When neither the latest updated nor the recently added list has anything saved offline, the home shows only the offline empty view with a Retry that probes the server and reloads. Source: `lib/features/home/presentation/views/home_screen.dart`
- [ ] **HOME-O3** Offline, the request call to action is disabled and shows a note saying it needs a connection. Source: `lib/features/home/presentation/views/home_screen.dart`
- [ ] **HOME-O4** A reconnect reloads the home, with guards so the retry and the reconnect event do not fetch twice. Source: `lib/features/home/presentation/view_models/home_view_model.dart`

## Accessibility

- [ ] **HOME-A1** The carousel stops auto-advancing for screen reader users so the focused slide does not scroll away. Source: `lib/features/home/presentation/components/organisms/featured_carousel.dart`
- [ ] **HOME-A2** The carousel also honours the system reduce-motion setting. Source: `lib/features/home/presentation/components/organisms/featured_carousel.dart`
- [ ] **HOME-A3** The home code adds no explicit `Semantics` labels of its own beyond the shared components it composes. Source: `lib/features/home/presentation/views/home_screen.dart`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| HOME-G1 | Route-provided view models are not disposed (existing routes omit `dispose`), so the Home view model keeps its subscriptions after leaving the tab. | issue #137 | fix in v1 | default | |
| HOME-G2 | The featured carousel auto-advance has unresolved edge cases (timer, pause and resume behaviour). | issue #150 | fix in v1 | default | |
| HOME-G3 | A failed section load keeps the old books silently; the user gets no error or retry for a failed refresh. | `lib/features/home/presentation/view_models/home_view_model.dart` | fix in v1 | default | |
| HOME-G4 | "Continue reading" is limited to 10 books and has no "View all". | `lib/features/home/presentation/view_models/home_view_model.dart` | fix in v1 | default | |

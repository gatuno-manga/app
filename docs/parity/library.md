# Library parity (v0.4.1)

The library feature is the Biblioteca tab. In v0.4.1 it is a placeholder screen ("coming soon") shown identically to guests and signed-in users, pending issue #130. Code lives in `lib/features/library/`; the baseline is tag v0.4.1.

## Capabilities

- [ ] **LIB-C1** The Biblioteca tab shows a title bar with the profile action and a centered empty view (bookmark icon, "coming soon" title and body); it has no data, no list and no actions. Source: `lib/features/library/presentation/views/library_screen.dart:18-31`
- [ ] **LIB-C2** The screen is identical for guests and signed-in users and does not depend on connectivity. Source: `lib/features/library/presentation/views/library_screen.dart:11-33`

## Routes and guards

- [x] **LIB-R1** `/library` is the Biblioteca tab root (shell branch `libraryBranch`), with no guard and no view model. Source: `lib/features/library/library_router.dart:14` Ticked by #732.
- [x] **LIB-R2** The branch mounts the shared pushed routes (settings, requests, book details) under `/library/...` with the book at `books/:bookId`; the routes themselves are owned by their features. Source: `lib/features/library/library_router.dart:16` Ticked by #732.

## Offline behaviour

- [ ] **LIB-O1** Nothing to load: the placeholder renders the same with the server unreachable, and no cache, queue or offline view is involved. Source: `lib/features/library/presentation/views/library_screen.dart:24-30`

## Accessibility

- [ ] **LIB-A1** The placeholder title and body stay readable by TalkBack as plain text, and the profile action in the top bar stays focusable. Source: `lib/features/library/presentation/views/library_screen.dart:19-29`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| LIB-G1 | The Biblioteca tab is only a "coming soon" placeholder; there is no library content. | issue #130; `lib/features/library/presentation/views/library_screen.dart` | defer to v1.1.0 (non-goal, #331) | default | Building library content is an addition v0.4.1 never had. |
| LIB-G2 | The placeholder code adds no `Semantics` of its own (no heading role on the title, none on the empty view), relying on the shared widgets. | `lib/features/library/presentation/views/library_screen.dart:18-31` | fix | confirmed | The placeholder title has a heading role and the empty view is described to TalkBack. Implemented by #454. |

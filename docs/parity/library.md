# Library parity (v0.4.1)

The library feature is the Biblioteca tab. In v0.4.1 it is a placeholder screen ("coming soon") shown identically to guests and signed-in users, pending issue #130. Code lives in `lib/features/library/`; the baseline is tag v0.4.1.

## Capabilities

- [x] **LIB-C1** The Biblioteca tab shows a title bar with the profile action and a centered empty view (bookmark icon, "coming soon" title and body); it has no data, no list and no actions. Source: `lib/features/library/presentation/views/library_screen.dart:18-31` Ticked by #805 (`LibraryScreenTest.a guest sees the placeholder and a sign-in action`: both titles, the body, one action and no list). The bookmark icon is decorative and has no semantics to assert; it is seen in the emulator screenshots of #831.
- [x] **LIB-C2** The screen is identical for guests and signed-in users and does not depend on connectivity. Source: `lib/features/library/presentation/views/library_screen.dart:11-33` Ticked by #805 (`LibraryScreenTest`: `a guest sees the placeholder and a sign-in action`, `a signed-in user sees the same placeholder with their name and avatar in the action`). The screen reads the profile summary and no connection.

## Routes and guards

- [x] **LIB-R1** `/library` is the Biblioteca tab root (shell branch `libraryBranch`), with no guard and no view model. Source: `lib/features/library/library_router.dart:14` Ticked by #732.
- [x] **LIB-R2** The branch mounts the shared pushed routes (settings, requests, book details) under `/library/...` with the book at `books/:bookId`; the routes themselves are owned by their features. Source: `lib/features/library/library_router.dart:16` Ticked by #732.

## Offline behaviour

- [x] **LIB-O1** Nothing to load: the placeholder renders the same with the server unreachable, and no cache, queue or offline view is involved. Source: `lib/features/library/presentation/views/library_screen.dart:24-30` Ticked by #805 (`LibraryScreenTest`: every test runs over a core where a call of anything but the account and the images fails; `the placeholder does not wait for the summary`).

## Accessibility

- [x] **LIB-A1** The placeholder title and body stay readable by TalkBack as plain text, and the profile action in the top bar stays focusable. Source: `lib/features/library/presentation/views/library_screen.dart:19-29` Ticked by #805 (`LibraryScreenTest.a guest sees the placeholder and a sign-in action`: the title and the body are text, and the profile action is a focusable button).

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| LIB-G1 | The Biblioteca tab is only a "coming soon" placeholder; there is no library content. | issue #130; `lib/features/library/presentation/views/library_screen.dart` | defer to v1.1.0 (non-goal, #331) | confirmed | Building library content is an addition v0.4.1 never had. Confirmed by #331 decision 24: v1.0.0 ships the placeholder only, and the lists are in v1.1.0. |
| LIB-G2 | The placeholder code adds no `Semantics` of its own (no heading role on the title, none on the empty view), relying on the shared widgets. | `lib/features/library/presentation/views/library_screen.dart:18-31` | fix | done | The placeholder title has a heading role and the empty view is described to TalkBack. Implemented by #454. Ticked by #805 (`LibraryScreenTest.a guest sees the placeholder and a sign-in action`: the title is a heading and the body is text). |

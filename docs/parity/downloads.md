# Downloads parity (v0.4.1)

Downloads let a signed-in user save chapters for offline reading, with a native background queue, per-book-type network rules and an optional automatic download of new chapters. Code lives in `lib/features/downloads/`; the baseline is tag v0.4.1. The feature has no screens of its own: the controls live in the book detail screen (`lib/features/books/`) and the network rules in settings (`lib/features/settings/`).

## Capabilities

- [ ] **DOWN-C1** Download a single chapter from its row indicator; tapping cycles: download, pause (queued or running), resume (paused), open options (failed or done). Source: `lib/features/books/presentation/view_models/book_downloads_view_model.dart:136`
- [ ] **DOWN-C2** Chapter states are queued, running, paused, failed and done; status labels are Not downloaded, Queued, Downloading N%, Waiting for Wi-Fi, Waiting for connection, Paused, Failed, Downloaded. Source: `lib/features/downloads/domain/entities/download_state.dart:2`
- [ ] **DOWN-C3** Download all: queues every chapter of the book, including chapters not loaded yet (the chapter list is paged). Source: `lib/features/downloads/domain/repositories/download_service.dart:11`
- [ ] **DOWN-C4** Selection mode (long press or Select button): select chapters, Select all (loaded), then Download, Pause, Resume, Retry or Delete the selection. Source: `lib/features/books/presentation/view_models/book_downloads_view_model.dart:187`
- [ ] **DOWN-C5** Book download summary strip: "N of M chapters downloaded, size", phase (downloading N, waiting for Wi-Fi, waiting for connection, paused, failed), a progress bar over active files, and one action (Pause all, Resume, Try again with count). Source: `lib/features/books/presentation/view_models/book_downloads_view_model.dart:151`
- [ ] **DOWN-C6** Failed chapter sheet shows the reason with Try again and Delete download; reasons: sign in again, storage full, not found on server, file timed out, server error, unknown. Source: `lib/features/downloads/domain/entities/download_state.dart:12`
- [ ] **DOWN-C7** Done chapter sheet shows "Downloaded, size" with Delete download; Delete all removes every chapter of the book and asks for confirmation with the size. Source: `lib/features/books/presentation/view_models/book_downloads_view_model.dart:123`
- [ ] **DOWN-C8** A download saves the chapter manifest plus every file: page images (`pages/0001.ext`), the document file (PDF or EPUB), nothing extra for text chapters. Source: `lib/features/downloads/domain/use_cases/chapter_file_plan.dart`
- [ ] **DOWN-C9** A chapter with no content yet (still scraping, no pages) fails as not found. Source: `lib/features/downloads/domain/use_cases/chapter_file_plan.dart:42`
- [ ] **DOWN-C10** Downloads keep running with the app closed (native queue); one grouped system notification shows "N of M files", finished and failed; cancelling it pauses all active chapters. Source: `lib/features/downloads/data/data_sources/background_downloader_transfer_queue.dart`
- [ ] **DOWN-C11** Asks for notification permission when the manager starts. Source: `lib/features/downloads/data/repositories/download_manager.dart`
- [ ] **DOWN-C12** Limits: manifests planned 4 at a time; a manifest retries up to 3 times on timeout or 429/502/503/504 then fails; manifest receive timeout 30 s; each file retries up to 3 tries in all; a file fails when less than 200 MB would remain free. v0.4.1 on Android gave a file 9 minutes per try; v1 has no time limit on a file, only a limit on how long the server may stay silent in the middle of one (DOWN-G2, #463). Amended in #463: a manifest makes 3 retries after its first try (4 requests; v0.4.1 made 3 tries in all), a file keeps 3 tries in all, and at most 4 chapters run at once, one file at a time each. Source: `lib/features/downloads/data/repositories/download_manager.dart:56`
- [ ] **DOWN-C13** Network rule per book type (manga, manhwa, manhua, book, other incl. untyped): Wi-Fi only (default) or Wi-Fi and data; applies right away and requeues affected queued files. Source: `lib/features/downloads/domain/repositories/download_network_rules.dart`
- [ ] **DOWN-C14** Per-book automatic download of new chapters (toggle in book options): turning it on downloads nothing now; chapters that exist at that moment are recorded as already seen. Source: `lib/features/downloads/domain/use_cases/new_chapter_detection.dart`
- [ ] **DOWN-C15** New-chapter check queues chapters not yet seen once they are ready; a new chapter that already has a download is only recorded, never resumed; chapters still scraping wait for the next check. Source: `lib/features/downloads/domain/use_cases/new_chapter_detection.dart:21`
- [ ] **DOWN-C16** New-chapter check limits: up to 50 books per request, least recently checked first; foreground triggers are app start, app resume and server reachable again, skipped when a check ran in the last 1 hour. Source: `lib/features/downloads/domain/use_cases/new_chapter_check_triggers.dart:9`
- [ ] **DOWN-C17** Android background check through WorkManager every 6 hours, only while some book has automatic download on, needs a connected network, run budget 8 minutes; skipped when signed out or no server. Source: `lib/features/downloads/data/data_sources/workmanager_check_scheduler.dart:31`
- [ ] **DOWN-C18** Downloads belong to the configured server and are all deleted when the server URL changes; they survive sign-out. Source: `lib/features/downloads/domain/repositories/download_service.dart` Amended by #552: the download directory is a wiped root that startup recovery moves whole to a trash and deletes; sign-out never touches it.
- [ ] **DOWN-C19** Downloaded chapters are read from disk; page images load from the local file; a downloaded book keeps its cover and cached book row pinned. Source: `lib/features/downloads/data/repositories/downloaded_content_impl.dart`
- [ ] **DOWN-C20** Total downloaded count and size is available for display. Source: `lib/features/downloads/domain/repositories/download_service.dart:40`
- [ ] **DOWN-C21** At start, a done record whose file is missing, or whose length on disk differs from the length stored in the record, is detected as lost: done becomes paused, active ones are planned again. The cause is any missing or short file (a kill during a write, a full disk, a cleared directory), not only a backup restore, which the native app does not have (#462). Source: `lib/features/downloads/data/repositories/download_manager.dart`

## Routes and guards

- [ ] **DOWN-R1** No routes in the downloads feature. It surfaces in the book detail screen (indicators, strip, selection, options) and in the settings sub-page `/settings/download` (owned by settings, no auth guard because downloads outlive sign-out). Source: `lib/features/settings/settings_router.dart:72`
- [ ] **DOWN-R2** Guests can pause and delete, but any action that starts a download (download, resume, retry, enable automatic download) shows "Sign in to download chapters" with a Sign in action. Source: `lib/features/books/presentation/view_models/book_downloads_view_model.dart:231`

## Offline behaviour

- [ ] **DOWN-O1** Done chapters open offline in the reader; chapters not downloaded show the offline empty view. Source: `lib/features/reading/data/repositories/reading_repository_impl.dart:20`
- [ ] **DOWN-O2** Offline, chapters can still be queued but wait ("Waiting for connection"); Download all is disabled with "Needs a connection to the server" because it must page the chapter list. Source: `lib/features/books/presentation/view_models/book_downloads_view_model.dart:107`
- [ ] **DOWN-O3** Planning stops when the server is unreachable and resumes on reconnect or after a retry delay. Source: `lib/features/downloads/data/repositories/download_manager.dart`
- [ ] **DOWN-O4** Download records live in a local drift database; state is reconciled with files on disk and the native queue on app start. Source: `lib/features/downloads/data/data_sources/download_records.dart`
- [ ] **DOWN-O5** The new-chapter check does nothing offline; an unreachable server does not count as tried, so it reruns on reconnect. Source: `lib/features/downloads/domain/use_cases/new_chapter_check.dart:119`

## Accessibility

- [ ] **DOWN-A1** Chapter download indicator exposes a status label (for example "Downloading, 40%") and a tap hint (download, pause, resume, options). Source: `lib/features/books/presentation/components/atoms/chapter_download_indicator.dart`
- [ ] **DOWN-A2** Network rule form: section heading is a semantic header; each book type is a labelled segmented button; controls are disabled while rules load. Source: `lib/features/settings/presentation/components/organisms/download_network_rules_form.dart`
- [ ] **DOWN-A3** Download notifications are localized (en, pt). Source: `lib/features/downloads/data/data_sources/background_downloader_transfer_queue.dart`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| DOWN-G1 | Decision: iOS BGAppRefreshTask scheduling (20 s budget) and iOS background URLSession behaviour are not carried over | issue #331 decision 1 | drop (iOS dropped) | confirmed | iOS is dropped in v1 |
| DOWN-G2 | The native queue is a temporary third-party adapter; an Android file running over 9 minutes fails and restarts from scratch (no pause or resume) | `lib/features/downloads/data/data_sources/background_downloader_transfer_queue.dart` | fix | confirmed | The queue is the Rust engine, with no third-party adapter, and a file has no time limit: a large file is not failed and restarted after 9 minutes. A file that fails a try (a body that stops short, a timeout, a server error) is written again from the start on its next try, three tries in all. The bytes of a transfer that a process kill stopped are not kept: the temporary files are deleted at start (DOWN-C21), and the files of the chapter that were finished stay and are not fetched again. Resuming a file from the bytes already saved is not done (amended from the first wording of this row, which promised it). Implemented by #463. |
| DOWN-G3 | "Waiting for Wi-Fi" label assumes Wi-Fi; on older Android the rule is any unmetered network | `lib/features/downloads/data/data_sources/background_downloader_transfer_queue.dart` | fix | confirmed | The waiting label names the actual rule (unmetered network or Wi-Fi) for the device's Android version. Implemented by #466. |
| DOWN-G4 | Switching a type to Wi-Fi only restarts half-downloaded files on mobile data | `lib/l10n/app_en.arb` (settingsDownloadNetworkNotice) | fix | confirmed | Switching a type to Wi-Fi only changes the files of that type, and the notice states which downloads restart. Implemented by #466. |
| DOWN-G5 | No global downloads screen (a per-book view only); no storage limit or "delete all downloads" setting | `lib/features/settings/presentation/views/download_settings_screen.dart` | defer to v1.1.0 (non-goal, #331) | default | feature addition v0.4.1 never had |
| DOWN-G6 | Guests cannot download | `lib/features/books/presentation/view_models/book_downloads_view_model.dart:231` | fix | confirmed | A guest can download chapters with the same queue and network rules as a signed-in user. Implemented by #464. |
| DOWN-G7 | Decision: document (PDF, EPUB) chapters download but the reader shows a placeholder | issue #331 non-goals | keep placeholder (non-goal, #331) | confirmed | see READ-G1 |

# Reading parity (v0.4.1)

The reading feature opens a chapter and renders it in an image reader (manga, manhwa, manhua), a text reader (Markdown, HTML, plain) or a document placeholder (PDF, EPUB). It also owns reader preferences, the accessibility sheet, reading progress and pending read marks. Code lives in `lib/features/reading/`; the baseline is tag v0.4.1.

## Capabilities

- [ ] **READ-C1** Open a chapter by id and render it by content type: image, text or document. Source: `lib/features/reading/presentation/views/reading_screen.dart:105` Document branch: the placeholder is built and verified by #778 (#480); the row stays unticked until the image and text branches land.
- [ ] **READ-C2** Show a full-screen spinner while the chapter loads. Source: `lib/features/reading/presentation/components/templates/reading_template.dart`
- [ ] **READ-C3** Show an error view with Retry and Back when loading fails for any non-offline reason. Source: `lib/features/reading/presentation/components/templates/reading_template.dart`
- [ ] **READ-C4** Show an error view with Retry and Back when the chapter's scraping status is not ready (separate "processing" and "error" messages). Source: `lib/features/reading/presentation/components/templates/reading_template.dart`
- [ ] **READ-C5** Image reader is one continuous vertical scrolling list of pages, starting at the page given by the route. Source: `lib/features/reading/presentation/components/organisms/image_reader.dart`
- [ ] **READ-C6** Image page size comes from a session aspect-ratio cache, else the API width and height, else 0.7; it corrects itself when the image loads. Blurhash placeholder and loading indicator while a page loads. Source: `lib/features/reading/presentation/components/molecules/image_reader_item.dart`
- [ ] **READ-C7** Pinch zoom from 0.5x to 4x, snaps to 1x when released within 0.1 of it, with horizontal pan while zoomed. Source: `lib/features/reading/presentation/view_models/reader_zoom_controller.dart:11`
- [ ] **READ-C8** Double tap toggles zoom between 1x and 2x at the tap point; zoom resets when the chapter changes. Source: `lib/features/reading/presentation/view_models/reader_zoom_controller.dart:13`
- [ ] **READ-C9** A single tap toggles the top and bottom overlay bars (hidden on open); with double tap enabled a single tap is confirmed after about 300 ms. Source: `lib/features/reading/presentation/components/organisms/reader_overlay_wrapper.dart`
- [ ] **READ-C10** Top bar: back button, book title, chapter title (fallback "Chapter N"), settings button (text reader only), page progress line (image reader only). Source: `lib/features/reading/presentation/components/molecules/reading_top_bar.dart`
- [ ] **READ-C11** Bottom bar: "page X of N (P%)" pill, Previous chapter, Settings (text reader only), Next chapter. Previous and Next are disabled when the chapter has no neighbour. Source: `lib/features/reading/presentation/components/molecules/reading_bottom_bar.dart:51`
- [ ] **READ-C12** Previous and Next replace the current route (`pushReplacement` to `/chapters/<id>`), so Back returns to where the reader was opened, not to the previous chapter. Source: `lib/features/reading/presentation/components/molecules/reading_bottom_bar.dart:77`
- [ ] **READ-C13** There is no URL to rewrite on a page change (amended, #582): the reader reports every visible page change to progress, and the screen keeps the current chapter id and page with its saved inputs; after the process is recreated the reader reopens at that page. Source: `lib/features/reading/presentation/components/organisms/image_reader.dart:55`
- [ ] **READ-C14** Text reader renders Markdown, HTML or plain text in a scrollable column with the chapter title above, max width 680 dp (or the line-width preference). Source: `lib/features/reading/presentation/components/organisms/text_reader.dart`
- [ ] **READ-C15** Text reader settings sheet (bottom sheet): theme picker, font family, font size, line height, alignment, and a row opening the accessibility sheet; changes apply live. Source: `lib/features/reading/presentation/components/organisms/text_reader_settings_section.dart`
- [ ] **READ-C16** Font families: serif (default), sans, Lexend, Atkinson, OpenDyslexic. Alignment: left (default), center, justify. Source: `lib/features/reading/domain/entities/reader_preferences.dart:3`
- [ ] **READ-C17** Reader themes: standard (follows the app theme, default), sepia, cream, high contrast; the theme is shared by all readers. Source: `lib/features/reading/domain/entities/reader_preferences.dart:27`
- [ ] **READ-C18** Limits: font size 14-28 dp step 1 (default 19); line height 1.2-2.2 step 0.1 (default 1.8). Source: `lib/features/reading/domain/entities/reader_preferences.dart:55`
- [ ] **READ-C19** Accessibility sheet limits: letter spacing 0-0.10 em step 0.01; word spacing 0-0.32 em step 0.02; line width 40-100 ch step 5, one step below 40 turns the limit off. Source: `lib/features/reading/domain/entities/reader_preferences.dart:59`
- [ ] **READ-C20** Accessibility sheet toggles: suppress italics and reading ruler (a dimmed page with one draggable line-height band). Source: `lib/features/reading/presentation/components/organisms/reader_accessibility_section.dart`
- [ ] **READ-C21** Dyslexia preset switch: snapshots current values, then applies cream theme, Lexend, left, line 1.8, letters +5%, words +16%, 60 ch, no italics, ruler on, keeping the font size; turning it off restores the snapshot and keeps the current font size. A chip summary shows the active values. Source: `lib/features/reading/domain/entities/reader_preferences.dart:74`
- [ ] **READ-C22** Reader preferences persist across restarts in the settings file of `preferences` (its `reader` group), not in SharedPreferences `reader.*` keys; unknown or missing values fall back to defaults and numbers are clamped; a failed write restores the previous value. Amended by #483: the native app keeps every setting in the one settings file, which survives a server change and a sign-out ("Storage and wipe" in `docs/architecture/README.md`), and the v0.4.1 keys are not migrated (#331 decision 15: v1.0.0 starts from a clean slate, with no in-app migration). Source: `lib/features/reading/data/data_sources/reader_preferences_storage.dart`
- [ ] **READ-C23** Reading progress is saved on open and on every page change, locally for guests and signed-in users; the highest page wins and `completed` is not regressed; text chapters save as completed on open. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:79`
- [ ] **READ-C24** The last page of an image chapter counts as completed. Source: `lib/features/reading/presentation/view_models/reading_view_model.dart:357`
- [ ] **READ-C25** A chapter is marked read once, per opened session, when completed or at 80% of pages (`(page+1)/total >= 0.8`); only for signed-in non-guest users (POST `chapters/<id>/read`). Source: `lib/features/reading/domain/entities/reading_read_threshold.dart:2`
- [ ] **READ-C26** On login, guest progress is migrated to the user and a sync runs; progress also syncs after each save when online and signed in, and arrives live over MQTT. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:36`
- [ ] **READ-C27** "Continue reading" data: the last-read chapter of a book, all progress of a book, and up to 10 most recent books (signed-in users only). Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:110`
- [ ] **READ-C28** A downloaded chapter opens from disk and its previous/next links are refreshed from the server when online. Source: `lib/features/reading/data/repositories/reading_repository_impl.dart:43`

## Routes and guards

- [ ] **READ-R1** The reader is a destination built from a chapter id and a page, not a URL path (amended by #473: the native app has no URL to open at, so there is no `/chapters/:id` route). With no page it opens at page 0. No guard: a guest can open a chapter. Source: `lib/features/reading/reading_router.dart:5`
- [ ] **READ-R2** The destination carries the page as an unsigned integer, so there is no non-numeric index to turn into 0 (amended by #473, with `READ-R1`): a page past the end of the chapter opens at its last page. No guard. Source: `lib/features/reading/reading_router.dart:13`
- [ ] **READ-R3** The reader view model is created per route and disposed with it; changing the chapter id on the same route reloads the chapter. Source: `lib/features/reading/presentation/views/reading_screen.dart:22`
- [x] **READ-R4** Back pops, or goes to `/home` when nothing can pop. Source: `lib/features/reading/presentation/components/molecules/reading_top_bar.dart:51` Ticked by #750 (fallback value), #779 (shell applies it).

## Offline behaviour

- [ ] **READ-O1** A downloaded chapter always opens, online or offline; a broken download falls back to the server. Source: `lib/features/reading/data/repositories/reading_repository_impl.dart:20`
- [ ] **READ-O2** Offline and not downloaded: shows the offline empty view with Retry (and a Back arrow) instead of an error. A network failure when online is treated the same way. Source: `lib/features/reading/presentation/components/templates/reading_template.dart`
- [ ] **READ-O3** Offline Retry probes the server first, reloads only if it answers, and otherwise announces "Still offline." (live region, once per failed try, layout space kept). Source: `lib/features/reading/presentation/view_models/reading_view_model.dart:230`
- [ ] **READ-O4** On reconnect an offline-miss chapter loads automatically. Source: `lib/features/reading/presentation/view_models/reading_view_model.dart:263`
- [ ] **READ-O5** Offline, the Previous and Next buttons are disabled with a "not downloaded" spoken label when that neighbour is not downloaded. Source: `lib/features/reading/presentation/view_models/reading_view_model.dart:80`
- [ ] **READ-O6** Offline reading still saves progress locally; syncing waits for reconnect. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:97`
- [ ] **READ-O7** Offline read marks are queued in a local table (one row per user and chapter) and flushed as a batch POST on later sync; network and 5xx errors queue, other 4xx drop. Source: `lib/features/reading/domain/use_cases/chapter_read_mark_coordinator.dart:33`
- [ ] **READ-O8** Reader preferences are local and work offline. Source: `lib/features/reading/data/data_sources/reader_preferences_storage.dart`

## Accessibility

- [ ] **READ-A1** Bottom bar items are buttons with a 48x48 minimum target and a semantic label; disabled neighbours speak "not downloaded". Source: `lib/features/reading/presentation/components/atoms/reader_bar_item.dart`
- [ ] **READ-A2** Back and settings buttons in the top bar have tooltips. Source: `lib/features/reading/presentation/components/molecules/reading_top_bar.dart:50`
- [ ] **READ-A3** Stepper rows have increment and decrement tooltips and a live title; the dyslexia switch has a semantic label. Source: `lib/features/reading/presentation/components/molecules/reader_stepper_row.dart`
- [ ] **READ-A4** The reading ruler exposes a semantic label and increase/decrease actions that move it one line. Source: `lib/features/reading/presentation/components/molecules/reading_ruler.dart`
- [ ] **READ-A5** Text reader scales with the system text size (ruler band included) and sets status bar icon brightness from the reader surface. Source: `lib/features/reading/presentation/components/organisms/text_reader.dart`
- [ ] **READ-A6** The page progress line and the "page X of N" pill are plain text that TalkBack reads while the overlay bars are shown. Source: `lib/features/reading/presentation/components/organisms/reader_page_progress.dart`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| READ-G1 | Decision: PDF and EPUB document chapters show a placeholder ("deferred" message, format name, Back button) instead of a reader | issue #331 non-goals | keep placeholder (non-goal, #331) | confirmed | #331 non-goals keep the placeholder in v1.0.0; built by #480 |
| READ-G2 | Image reader has no reader settings (reading direction, page mode, theme); only text chapters have the settings sheet | `lib/features/reading/presentation/components/organisms/image_reader.dart` | defer to v1.1.0 (non-goal, #331) | default | feature addition v0.4.1 never had |
| READ-G3 | Previous and Next replace the route, so Back skips chapters already read in the session | `lib/features/reading/presentation/components/molecules/reading_bottom_bar.dart:77` | fix | confirmed | Previous and Next push the chapter on the back stack, so Back returns to the chapter read just before and Back from the first opened chapter returns to the book details. Implemented by #583. |
| READ-G4 | No tap-zone or volume-key page navigation; the only navigation inside a chapter is scrolling | `lib/features/reading/presentation/components/organisms/image_reader.dart` | defer to v1.1.0 (non-goal, #331) | default | feature addition v0.4.1 never had |
| READ-G5 | Read marks for guests are never sent (progress stays local) | `lib/features/reading/domain/use_cases/chapter_read_mark_coordinator.dart:33` | fix | confirmed | A guest's read marks stay local while signed out and are adopted and pushed on sign-in. Implemented by #582. |
| READ-G6 | A 4xx answer to a read mark is dropped, never retried | `lib/features/reading/domain/use_cases/chapter_read_mark_coordinator.dart:55` | keep | confirmed | A 4xx answer is a permanent rejection, so retrying cannot succeed and would loop; network failures and 5xx answers are retried. #487 tests it as kept. |
| READ-G7 | Decision: document download and offline open exist for PDF/EPUB files but the placeholder cannot show them | issue #331 non-goals | keep placeholder (non-goal, #331) | confirmed | depends on READ-G1; the placeholder of #480 opens no file |
| READ-G8 | Image pages have no alt text or semantic label, so TalkBack cannot describe a page | `lib/features/reading/presentation/components/molecules/image_reader_item.dart:73` | keep | confirmed | "Page N of M" is not a real alt text for an image and no meaningful one exists, so pages stay unlabelled. |

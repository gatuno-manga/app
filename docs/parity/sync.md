# Sync parity (v0.4.1)

Keeps reading progress in step between devices and the server for signed-in users, over HTTP push and pull plus live MQTT updates, and flushes work saved offline when the server answers again. Code lives in `lib/features/sync/`, with `lib/core/network/app_mqtt_service.dart`, `lib/core/connectivity/` and `lib/features/reading/` for the pieces it drives. The baseline is tag v0.4.1.

## Capabilities

- [ ] **SYNC-C1** A sync runs on sign-in, on app start when already signed in, after each saved reading progress while online, and when the server becomes reachable again. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:36`
- [ ] **SYNC-C2** A sync pulls server changes since the last sync, merges them, pushes local changes since the last sync (everything on the first sync), then stores the server's `syncedAt` as the new last sync time. Source: `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:36`
- [ ] **SYNC-C3** The last sync time is kept per user. Source: `lib/features/sync/data/data_sources/sync_local_data_source.dart:9`
- [ ] **SYNC-C4** Guests are never synced; their local progress moves to the account on sign-in before the first sync. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:57`
- [ ] **SYNC-C5** A pulled progress replaces the local one only when it is newer than the local timestamp. Source: `lib/features/reading/data/repositories/reading_progress_sync_provider_impl.dart:37`
- [ ] **SYNC-C6** Saving progress keeps the highest page and completed state, so reading back never lowers progress. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:90`
- [ ] **SYNC-C7** Only one sync runs at a time; a request while one runs is skipped. Source: `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:30`
- [ ] **SYNC-C8** After a successful sync, queued offline chapter-read marks are sent. Source: `lib/features/sync/domain/use_cases/pending_read_marks_flusher.dart`
- [ ] **SYNC-C9** While signed in and the app is in the foreground, an MQTT connection receives reading progress from other devices on `users/<id>/reading-progress` and applies it live. Source: `lib/core/network/app_mqtt_service.dart:97`
- [ ] **SYNC-C10** MQTT disconnects when the app is paused or the user signs out, and reconnects on resume or sign-in; it authenticates with the user's token. Source: `lib/core/network/app_mqtt_service.dart:34`
- [ ] **SYNC-C11** The push and pull payload covers reading progress only; saved pages and comments have feature keys but no provider is registered. Source: `lib/features/sync/sync_injection.dart:19`
- [ ] **SYNC-C12** Sync is silent: there is no sync button, status or "last synced" display, and a failure is only logged. Source: `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:77`

## Routes and guards

- [ ] **SYNC-R1** No routes. Sync has no screen; it runs in the background from DI-registered services, with no user setting to turn it off. Source: `lib/features/sync/sync_injection.dart`

## Offline behaviour

- [ ] **SYNC-O1** Reading progress is always saved locally first, so reading works offline. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:97`
- [ ] **SYNC-O2** While offline no sync is attempted after a save; the reconnect trigger syncs once the server has stayed reachable for 2 seconds. Source: `lib/features/sync/domain/use_cases/reconnect_sync_trigger.dart:17`
- [ ] **SYNC-O3** Reachability means the health endpoint answers (2xx); it is probed on start, on network change and app resume, and every 30 seconds while offline. Source: `lib/core/connectivity/server_connectivity_service.dart:11`
- [ ] **SYNC-O4** A failed request flips the app to offline at once, then a probe confirms; when the probe finds the server up, the app returns online without announcing a reconnect. Source: `lib/core/connectivity/server_connectivity_service.dart:80`
- [ ] **SYNC-O5** A failed sync leaves the last sync time unchanged, so the next sync retries the same window. Source: `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:48`
- [ ] **SYNC-O6** Requests use a 5 second connect and 3 second receive timeout, so a slow server counts as unreachable. Source: `lib/core/network/dio_client.dart:19`

## Accessibility

- [ ] **SYNC-A1** Nothing implemented: sync has no UI. The shared offline banner, mounted by the navigation shell, is the only visible state. Source: `lib/features/sync/sync_injection.dart`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| SYNC-G1 | Reading progress sync compares server time with device time, so a skewed device clock picks the wrong winner. | issue #167 | fix in v1 | default | |
| SYNC-G2 | A slow request shows the offline view without reloading when the server answers again. | issue #179 | fix in v1 | default | v0.4.1 suppresses the reconnect event after a false alarm (SYNC-O4), which is what leaves screens without a reload. |
| SYNC-G3 | Sync pull fails with "Invalid timestamp format: null" when the response has no `syncedAt`, so sync never completes. | issue #200 | fix in v1 | default | |
| SYNC-G4 | MQTT connection is refused: the port is hardcoded to 8883 and the client uses no TLS. | issue #201 | fix in v1 | default | |
| SYNC-G5 | v1 uses MQTT over TLS for https servers on a new port; plain 8883 stays for http servers. | issue #331 | fix in v1 | default | Decision #331. |
| SYNC-G6 | v1 falls back to HTTP-only sync with a typed "broker TLS unavailable" result when the TLS broker cannot be reached. | issue #331 | fix in v1 | default | Decision #331. |
| SYNC-G7 | A failed sync gives no user feedback and no retry control; only the log shows it. | `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:77` | fix in v1 | default | |
| SYNC-G8 | The log and the connect call mention broker port 1883 while the client uses 8883. | `lib/core/network/app_mqtt_service.dart:89` | fix in v1 | default | Folded into SYNC-G4. |

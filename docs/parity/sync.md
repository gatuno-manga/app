# Sync parity (v0.4.1)

Keeps reading progress in step between devices and the server for signed-in users, over HTTP push and pull plus live MQTT updates, and flushes work saved offline when the server answers again. Code lives in `lib/features/sync/`, with `lib/core/network/app_mqtt_service.dart`, `lib/core/connectivity/` and `lib/features/reading/` for the pieces it drives. The baseline is tag v0.4.1.

## Capabilities

- [ ] **SYNC-C1** A sync runs on sign-in, on app start when already signed in, after each saved reading progress while online, and when the server becomes reachable again. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:33`, `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:104`, `lib/features/sync/domain/use_cases/reconnect_sync_trigger.dart:16`
- [ ] **SYNC-C2** A sync pulls server changes since the last sync, merges them, pushes local changes since the last sync (everything on the first sync), then stores the server's `syncedAt` as the new last sync time. Source: `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:45`
- [ ] **SYNC-C3** The last sync time is kept per user. Source: `lib/features/sync/data/data_sources/sync_local_data_source.dart:10`
- [ ] **SYNC-C4** Guests are never synced; their local progress moves to the account on sign-in before the first sync. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:55`
- [ ] **SYNC-C5** A pulled progress replaces the local one only when it is newer than the local timestamp. Source: `lib/features/reading/data/repositories/reading_progress_sync_provider_impl.dart:47`
- [ ] **SYNC-C6** Saving progress keeps the highest page and completed state, so reading back never lowers progress. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:84`
- [ ] **SYNC-C7** Only one sync runs at a time; a request while one runs is skipped. Source: `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:30`
- [ ] **SYNC-C8** After a successful sync, queued offline chapter-read marks are sent. Source: `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:83`, `lib/features/sync/domain/use_cases/pending_read_marks_flusher.dart`
- [ ] **SYNC-C9** While signed in and the app is in the foreground, an MQTT connection receives reading progress from other devices on `users/<id>/reading-progress` and applies it live. Source: `lib/core/network/app_mqtt_service.dart:99`
- [ ] **SYNC-C10** MQTT disconnects when the app is paused or the user signs out, and reconnects on resume or sign-in; it authenticates with the user's token. Source: `lib/core/network/app_mqtt_service.dart:25`, `lib/core/network/app_mqtt_service.dart:39`, `lib/core/network/app_mqtt_service.dart:81`
- [ ] **SYNC-C11** The push and pull payload covers reading progress only; saved pages and comments have feature keys but no provider is registered. Source: `lib/features/sync/sync_injection.dart:19`
- [ ] **SYNC-C12** Sync is silent: there is no sync button, status or "last synced" display, and a failure is only logged. Source: `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:87`

## Routes and guards

- [ ] **SYNC-R1** No routes. Sync has no screen; it runs in the background from DI-registered services, with no user setting to turn it off. Source: `lib/features/sync/sync_injection.dart`

## Offline behaviour

- [ ] **SYNC-O1** Reading progress is always saved locally first, so reading works offline. Source: `lib/features/reading/domain/use_cases/reading_progress_coordinator.dart:100`
- [ ] **SYNC-O2** While offline no sync is attempted after a save; the reconnect trigger syncs once the server has stayed reachable for 2 seconds (`reconnectDebounce`). Source: `lib/core/connectivity/server_connectivity_service.dart:46`, `lib/features/sync/domain/use_cases/reconnect_sync_trigger.dart:16`
- [x] **SYNC-O3** Reachability means the health endpoint answers (2xx); it is probed on start, on network change and app resume, and while offline with a backoff of 2, 4, 8, 16 and then every 30 seconds. **Amended (#377):** v0.4.1 probed every 30 seconds; the backoff finds a short outage over sooner and is never slower later. Source: `lib/core/connectivity/server_connectivity_service.dart:14`, `lib/core/connectivity/dio_server_probe.dart:12`
- [x] **SYNC-O4** A failed request flips the app to offline at once, then a probe confirms; when the probe finds the server up, the app returns online once the server has stayed reachable for 2 seconds, and whatever watches the value sees that return. **Amended (#377):** v0.4.1 announced no reconnect after such a false alarm, which left screens without a reload (`SYNC-G2`); no return to reachable is suppressed. **Amended (#814):** only a failure to connect flips the app at once; after a timeout or a broken connection the probe decides, so a server that hangs is offline up to 3 seconds later, and one slow endpoint of a server that answers no longer flips the app offline and online and reloads the open screen in a loop. Source: `lib/core/connectivity/server_connectivity_service.dart:78`
- [ ] **SYNC-O5** A failed sync leaves the last sync time unchanged, so the next sync retries the same window. Source: `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:81`
- [x] **SYNC-O6** Requests use a 5 second connect and 3 second receive timeout, so a slow server counts as unreachable. **Amended (#814):** it does when the health endpoint is slow too; a request that times out while the server answers its probe fails alone (`SYNC-O4`). **Amended (#829):** a read that times out shows what this device has saved, as v0.4.1 did; while the server is known to be away it shows that at once, and only a refresh by the user asks the server. Source: `lib/core/network/dio_client.dart:19`

## Accessibility

- [ ] **SYNC-A1** Sync is silent and has no controls of its own; the only visible state is the shared offline banner mounted by the navigation shell, which must stay announced to TalkBack. Source: `lib/features/sync/sync_injection.dart`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| SYNC-G1 | Reading progress sync compares server time with device time, so a skewed device clock picks the wrong winner. | issue #167 | fix | confirmed | Reading progress is compared on server-assigned times only, so a skewed device clock cannot pick the winner. Implemented by #548. |
| SYNC-G2 | A slow request shows the offline view without reloading when the server answers again. | issue #179 | fix | done | When the server answers again after a slow request, screens that showed the offline view reload. Implemented by #377. v0.4.1 suppresses the reconnect event after a false alarm (SYNC-O4), which is what leaves screens without a reload. Since #814 a slow request to a server that passes the probe raises no false alarm: the app stays online and nothing reloads by itself: a list of the home keeps its saved books and says that the refresh failed, with Retry (`HOME-G3`), and with none saved that request fails. |
| SYNC-G3 | Sync pull fails with "Invalid timestamp format: null" when the response has no `syncedAt`, so sync never completes. | issue #200 | fix | confirmed | A pull response without `syncedAt` is handled and sync completes. Implemented by #548. |
| SYNC-G4 | MQTT connection is refused: the port is hardcoded to 8883 and the client uses no TLS. | issue #201 | fix in v1 | confirmed | Per #331 decision 9a (MQTT follows the server scheme; see SYNC-G5). The port and the TLS flag come from the api, not a fixed 8883 or a fixed new port (#597). |
| SYNC-G5 | Decision: v1 uses MQTT over TLS for https servers on a new port; plain 8883 stays for http servers. | issue #331 decision 9a | fix in v1 | confirmed | Decision #331 9a already fixes this outcome (MQTT TLS). The port and the TLS flag are those the api advertises, not a fixed new port or a fixed 8883; an https server with the flag off is refused (#597). |
| SYNC-G6 | Decision: v1 falls back to HTTP-only sync with a typed "broker TLS unavailable" result when the TLS broker cannot be reached. | issue #331 decision 9a | fix in v1 | confirmed | Decision #331 9a already fixes this outcome (typed broker-TLS fallback). |
| SYNC-G7 | A failed sync gives no user feedback and no retry control; only the log shows it. | `lib/features/sync/domain/use_cases/app_sync_coordinator.dart:87` | fix | confirmed | A failed sync shows a message with a Retry control. Implemented by #596. |
| SYNC-G8 | The log and the connect call mention broker port 1883 while the client uses 8883. | `lib/core/network/app_mqtt_service.dart:89` | fix in v1 | confirmed | Folded into SYNC-G4, per #331 decision 9a. The log line names the port the client uses, the one the api advertises (#597). |

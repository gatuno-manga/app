---
name: api-stack
description: "Use when the app needs a running Gatuno api on this machine: starting, checking, filling with books, reaching from the Android emulator, sharing between worktrees, or stopping the local api docker stack (for emulator screenshots, manual testing or debugging against real data). Not for changing the api code itself (that lives in the gatuno-manga/api repository) or for CI."
---

# Local api stack

The app talks to a Gatuno api whose URL the user types on the welcome screen. For screenshots and manual testing, run the api's own dev docker stack on this machine. This skill is the procedure; `CONTRIBUTING.md` ("Running on an emulator", "Against a local server") is the short human version.

## Rules

- **Never print, paste or commit `.env` values** (passwords, keys, tokens). Read them in the shell into variables and refer to them by name only.
- **Never edit tracked files in the api repository.** Workarounds go in a git-ignored or out-of-tree file (below). Bugs go to gatuno-manga/api as issues.
- **One stack per machine, shared by every worktree.** Check before starting it, and do not stop it if another worktree or agent may be using it: ask the person.
- **Ask the person before** starting the stack, downloading images, or creating `.env`. Memory is tight with the stack and an emulator together (about 4 GB free on a 21 GB machine); never start the monitoring, tools or load compose files.

## 1. Find the api checkout

Use `$GATUNO_API_DIR` if set; otherwise look for a sibling checkout (`../api`, a `herdr` worktree such as `~/.herdr/worktrees/api/main`, or `~/code/gatuno/api`). If none exists, ask the person rather than cloning. Every command below runs from that directory:

```sh
cd "$GATUNO_API_DIR"
COMPOSE="docker compose -f docker-compose.common.yml -f docker-compose.dev.yml"
```

## 2. Is it already running?

```sh
$COMPOSE ps
curl -s -o /dev/null -w '%{http_code}\n' http://localhost:3000/api
```

If the api answers 200, reuse it: skip to step 5. `API_PORT` in `.env` may change 3000.

## 3. First run: `.env`

Copy `.env.example` to `.env` (git-ignored) and fill the secrets. The api refuses to boot with two example placeholders:

- `ANDROID_SHA256_FINGERPRINTS`: any SHA-256 hex fingerprint works locally.
- `VAPID_PUBLIC_KEY` / `VAPID_PRIVATE_KEY`: generate with `npx web-push generate-vapid-keys`.

`USERADMIN_EMAIL` / `USERADMIN_PASSWORD` seed the admin account on first boot.

## 4. Start

```sh
$COMPOSE up -d --build
```

Known breakages on a fresh stack, until the api issues are fixed:

- **`rustfs-init` cannot pull `minio/mc`** (gatuno-manga/api#174), so the buckets `books`, `users`, `processing` and `system` and their public-read policies are missing. Start the other services anyway (`$COMPOSE up -d --build <services...>` without `rustfs-init`), then create the buckets from inside the api container, which already ships `@aws-sdk/client-s3` and the `RUSTFS_*` settings: a short `docker compose exec api node -e '…'` with `CreateBucketCommand` and `PutBucketPolicyCommand` (`s3:GetObject` for `*`) per bucket, using `forcePathStyle: true`.
- **`meilisync` exits with "Invalid port" or loops on binlog errors** (gatuno-manga/api#173): the tracked compose folds `DB_HOST` into `MEILI_HOST` (bad indent), and `search/progress.json` holds another database's binlog position. Use an out-of-tree override that sets `MEILI_HOST=http://meilisearch:7700` and `DB_HOST=proxysql` and mounts a fresh `progress.json` built from `SHOW MASTER STATUS` on `database-master`, and add it as a third `-f` file for `meilisync`. Keep the override outside the repo (for example `/tmp/gatuno-override/`) and recreate it after a reboot. If meilisync rewrote the tracked `search/progress.json`, restore it with `git checkout -- search/progress.json` when you stop.

Search is optional for most screens: if meilisync still fails, say so and continue.

## 5. Verify

- `GET http://localhost:3000/api` and `GET /api/health/readiness` return 200.
- The full `GET /api/health` may return 503 locally for reasons that do not affect the app: its object-storage probe is unauthenticated (403), and its disk check fails when the host disk is above its threshold.
- Admin sign-in: `POST /api/auth/signin` with the `.env` admin returns 201 with an access token, a CSRF token and a session id. Report only the status code.

## 6. Content

The api has no dev seed (gatuno-manga/api#175): a fresh stack has only the admin, so library, book and reader screens are empty. To add books, sign in as the admin and use the api:

- Book: create it, then `POST /books/:id/covers/upload` for the cover.
- Image chapters: `POST /books/:id/batch/chapters`, then `POST /books/chapters/:id/pages/upload` for the pages in order.
- Text chapters: `POST /books/:id/chapters/manual-with-content`.

Copying from another Gatuno server is fine when the person asks for it: send only `GET` requests to the source, leave out `originalUrl` so nothing scrapes the internet, keep the download small (a few chapters per book), and work in a temp directory you delete afterwards. Before creating, check whether a book with the same title already exists.

Quirks to expect:

- Reads right after a write can 404 for a few seconds (read-replica lag): retry.
- Guest chapter reads are rate-limited (429): pace requests and navigation.
- `PATCH /books/:id` without `type` resets the book type to `other`: always send `type`.
- The displayed title is chosen among alternative titles; give the main title rank 1 if the wrong one shows.

## 7. From the Android emulator

Page and cover URLs are absolute and point at the object storage on `http://localhost:9000`, which the emulator resolves to itself. After `just emulator` (see `CONTRIBUTING.md`), forward both ports and use `localhost` in the app:

```sh
adb -s emulator-5554 reverse tcp:3000 tcp:3000
adb -s emulator-5554 reverse tcp:9000 tcp:9000
```

Then enter `http://localhost:3000/api` on the welcome screen. Without the reverse, `http://10.0.2.2:3000/api` reaches the api but images do not load.

## 8. Stop

Only when nobody else needs it, and after asking:

```sh
$COMPOSE down        # keeps the data volumes; never add -v unless the person asks to wipe the data
```

Report what you left running, any workaround file you created and where, and any change the stack made to tracked api files.

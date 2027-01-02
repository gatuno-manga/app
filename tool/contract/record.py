"""Records what a real api answers, for the fixtures of the crates: see run.sh.

Each file holds one call: what was asked, the status, the headers the app reads and the body as it
came. What is secret or differs in every run (tokens, the ids and the times the api makes, the ports) is replaced
by a fixed value of the same form; nothing else is touched.
"""

import base64
import hmac
import json
import os
import re
import struct
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

API = os.environ["CONTRACT_API"]
SECRET = os.environ["CONTRACT_SECRET"]
VERSION, TARGET = sys.argv[1], Path(sys.argv[2])
COMMAND = f"tool/contract/run.sh --record {VERSION}"

BOOK = "0199aaaa-0000-7000-8000-000000000001"
CLOSED = "0199aaaa-0000-7000-8000-000000000002"
CHAPTER = "0199{}-0000-7000-8000-{:012}".format
USER = "123e4567-e89b-12d3-a456-426614174000"
SEEDED = "2026-01-02T03:04:05.678Z"
MADE = "0199dddd-0000-7000-8000-0000000000{:02}".format
EMAIL, PASSWORD = "ana@example.com", "MyP@ssw0rd"
LISTING = (
    "query NewChapters($filter: BookFilterInput) { books(filter: $filter) "
    "{ data { id chapters { data { id scrapingStatus languageCode } } } } }"
)
HEADERS = ("content-type", "retry-after", "retry-after-short", "retry-after-medium", "retry-after-long")

made: dict[str, str] = {}


def uuids(text: str) -> str:
    """Fixed ids in place of the ones the api made, the same one for the same id."""

    def fixed(found: re.Match) -> str:
        known = found[0].startswith("0199") and found[0][9:13] == "0000"
        return found[0] if known else made.setdefault(found[0], MADE(len(made)))

    return re.sub(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", fixed, text)


def dated(found: re.Match) -> str:
    """The times of the seed as they are, and one fixed time for the ones of this run."""
    return found[0] if found[0] == SEEDED else "2026-02-03T04:05:06.789Z"


def cleaned(text: str) -> str:
    text = re.sub(r"eyJ[\w-]+\.[\w-]+\.[\w-]+", "<token>", text)
    text = re.sub(r"http://127\.0\.0\.1:\d+", "http://storage.example", text)
    text = re.sub(r"processing/[0-9a-f]{2}/", "processing/ab/", text)
    text = re.sub(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z", dated, text)
    text = re.sub(r'("(?:secret|otpauthUri)":\s*)"[^"]*"', r'\1"<secret>"', text)
    text = re.sub(r'("backupCodes":\s*)\[[^\]]*\]', r'\1["0A1B2-C3D4E","5F607-18293"]', text)
    return uuids(text)


def ask(call: str, body=None, token=None, kind="application/json", device="contract-1"):
    method, path = call.split(" ", 1)
    headers = {"x-client-platform": "mobile", "x-device-id": device}
    if token:
        headers["authorization"] = f"Bearer {token}"
    if body is not None:
        headers["content-type"] = kind
        body = body if isinstance(body, bytes) else json.dumps(body).encode()
    request = urllib.request.Request(API + path, body, headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=30) as answer:
            return answer.status, answer.headers, answer.read().decode()
    except urllib.error.HTTPError as answer:
        return answer.code, answer.headers, answer.read().decode()


def keep(name: str, call: str, who: str, answer) -> dict:
    status, headers, text = answer
    body = json.loads(cleaned(text)) if text else None
    if name.startswith("profile"):
        # The database gives them in another order every time.
        body.get("data", {}).get("permissions", []).sort()
    record = {
        "api": VERSION,
        "recordedBy": COMMAND,
        "call": cleaned(call),
        "as": who,
        "status": status,
        "headers": {key: headers[key] for key in HEADERS if headers[key]},
        "body": body,
    }
    (TARGET / f"{name}.json").write_text(json.dumps(record, indent=2, ensure_ascii=False) + "\n")
    print(f"{status} {call}  {name}.json")
    time.sleep(0.4)  # below the limit of three calls in a second
    return json.loads(answer[2]) if answer[2] else {}


def totp(secret: str) -> str:
    key = base64.b32decode(secret + "=" * (-len(secret) % 8))
    digest = hmac.new(key, struct.pack(">Q", int(time.time()) // 30), "sha1").digest()
    at = digest[-1] & 15
    return f"{(struct.unpack('>I', digest[at : at + 4])[0] & 0x7FFFFFFF) % 10**6:06}"


def sign_in(device="contract-1"):
    return ask("POST /auth/signin", {"email": EMAIL, "password": PASSWORD}, device=device)


def png(name: str) -> tuple[bytes, str]:
    pixel = base64.b64decode(
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="
    )
    head = f'--b\r\ncontent-disposition: form-data; name="file"; filename="{name}"\r\ncontent-type: image/png\r\n\r\n'
    return head.encode() + pixel + b"\r\n--b--\r\n", "multipart/form-data; boundary=b"


def library() -> None:
    """The library as a guest sees it, and what a guest may not see."""
    for name, call in {
        "liveness": "GET /health/liveness",
        "books": "GET /books?page=1&limit=20&orderBy=title&order=ASC",
        "books-none": "GET /books?page=1&limit=20&orderBy=title&order=ASC&search=nothing",
        "book": f"GET /books/{BOOK}",
        "book-forbidden": f"GET /books/{CLOSED}",
        "book-missing": f"GET /books/{CHAPTER('aaaa', 9)}",
        "chapters-first": f"GET /books/{BOOK}/chapters?limit=2&order=ASC",
        "chapters": f"GET /books/{BOOK}/chapters?limit=200&order=ASC",
        "chapter-images": f"GET /chapters/{CHAPTER('1111', 1)}",
        "chapter-text": f"GET /chapters/{CHAPTER('1111', 2)}",
        "chapter-pdf": f"GET /chapters/{CHAPTER('1111', 3)}",
        "chapter-epub": f"GET /chapters/{CHAPTER('1111', 4)}",
        "chapter-processing": f"GET /chapters/{CHAPTER('1111', 5)}",
        "chapter-forbidden": f"GET /chapters/{CHAPTER('1111', 6)}",
        "tags": "GET /tags",
        "authors": "GET /authors",
        "profile-guest": "GET /users/me",
    }.items():
        keep(name, call, "guest", ask(call))
    body = {"query": LISTING, "variables": {"filter": {"ids": [BOOK], "limit": 5}}}
    keep("listing", "POST /graphql", "guest", ask("POST /graphql", body))


def account() -> None:
    """A new account: its profile, requests, progress and second factor."""
    weak = {"email": EMAIL, "password": "weak"}
    keep("sign-up-refused", "POST /auth/signup", "guest", ask("POST /auth/signup", weak))
    sign_up = ask("POST /auth/signup", {"email": EMAIL, "password": PASSWORD})
    claims = json.loads(sign_up[2])["accessToken"].split(".")[1]
    made[json.loads(base64.urlsafe_b64decode(claims + "=="))["sub"]] = USER
    keep("sign-up", "POST /auth/signup", "guest", sign_up)
    wrong = ask("POST /auth/signin", {"email": EMAIL, "password": "MyP@ssw0rd-no"})
    keep("sign-in-wrong", "POST /auth/signin", "guest", wrong)
    token = keep("sign-in", "POST /auth/signin", "guest", sign_in())["accessToken"]

    def as_user(name: str, call: str, body=None, kind="application/json") -> dict:
        return keep(name, call, "user", ask(call, body, token, kind))

    chapter = CHAPTER("1111", 1)
    as_user("profile", "GET /users/me")
    as_user("profile-avatar", "PATCH /users/me/avatar", *png("a.png"))
    as_user("requests-none", "GET /book-requests/me")
    wish = {"title": "Akira", "url": "https://books.example.com/akira", "reason": "It is good"}
    as_user("request-created", "POST /book-requests", wish)
    as_user("request-refused", "POST /book-requests", {"title": "", "url": "no"})
    as_user("requests", "GET /book-requests/me")
    as_user("read-marked", f"POST /chapters/{chapter}/read")
    as_user("chapters-read", f"GET /books/{BOOK}/chapters?limit=2&order=ASC")
    as_user("read-unmarked", f"DELETE /chapters/{chapter}/read")
    as_user("read-batch", "POST /chapters/batch/read", [chapter])
    place = {"chapterId": chapter, "bookId": BOOK, "pageIndex": 1, "totalPages": 2, "completed": False}
    as_user("progress-saved", "POST /users/me/reading-progress", place)
    as_user("progress", "GET /users/me/reading-progress")
    # After the read mark and the saved page: the item of a signed-in reader has `readingProgress`.
    as_user("books-user", "GET /books?page=1&limit=20&orderBy=title&order=ASC")
    as_user("progress-sync", "POST /users/me/reading-progress/sync", {"progress": [place]})
    as_user("sync-push", "POST /sync/push", {"readingProgress": [place]})
    as_user("sync-pull", "GET /sync/pull")
    # The request of a sync run with nothing to send (#548).
    as_user("sync-run", "POST /sync", {})
    factor()


def factor() -> None:
    """The second factor, with a token of its own: the one of the account has run out by now."""
    token = json.loads(sign_in()[2])["accessToken"]
    setup = "POST /auth/mfa/totp/setup"
    verify = "POST /auth/mfa/totp/verify-setup"
    off = "POST /auth/mfa/totp/disable"

    def step(name: str, call: str, body=None) -> dict:
        return keep(name, call, "user", ask(call, body, token))

    step("mfa-status-off", "GET /auth/mfa/status")
    secret = step("mfa-setup", setup)["secret"]
    step("mfa-wrong", verify, {"code": "000000"})
    codes = step("mfa-on", verify, {"code": totp(secret)})["backupCodes"]
    step("mfa-status-on", "GET /auth/mfa/status")
    step("mfa-already-on", setup)
    challenge = keep("sign-in-mfa", "POST /auth/signin", "guest", sign_in("contract-2"))["mfaToken"]
    login = "POST /auth/mfa/verify-login"
    refused = ask(login, {"mfaToken": challenge, "code": "000000"}, device="contract-2")
    keep("mfa-login-wrong", login, "guest", refused)
    bad = ask(login, {"mfaToken": "no", "code": "000000"}, device="contract-2")
    keep("mfa-login-expired", login, "guest", bad)
    passed = ask(login, {"mfaToken": challenge, "code": codes[0]}, device="contract-2")
    keep("mfa-login", login, "guest", passed)
    step("mfa-off", off, {"code": codes[1]})


def refusals() -> None:
    """The answers of the limits and of a token nobody knows, last: they shut the routes."""
    keep("unauthorized", "GET /users/me", "a bad token", ask("GET /users/me", token="no"))
    keep("refresh-missing", "POST /auth/refresh", "guest", ask("POST /auth/refresh", {}))
    for _ in range(20):
        answer = ask("POST /auth/signup", {"email": EMAIL, "password": PASSWORD})
        if answer[0] == 429:
            break
    keep("throttled", "POST /auth/signup", "guest", answer)


if __name__ == "__main__":
    TARGET.mkdir(parents=True, exist_ok=True)
    for old in TARGET.glob("*.json"):
        old.unlink()
    library()
    account()
    refusals()

#!/usr/bin/env python3
"""
Configure and run Vahren's Mastodon push for @ericrall@mastodon.social.

Capabilities (all official Mastodon REST API v1/v2, zero scraping, zero spam):
  1. --setup-profile: Updates display name, bio, avatar (vahren-icon.png),
     header banner (og-card.png), and 4 verified profile metadata links
     (Website https://vahren.rall.digital triggers Mastodon's green rel="me" badge!).
  2. --follow-ecosystem: Follows the curated list of 14 verified Apple, Privacy,
     Security, and Rust accounts on Mastodon (idempotent).
  3. --publish-walkthrough: Publishes a 4-post technical Rust engineering walkthrough
     + Vahren v0.15.0 showcase thread with Retina app screenshots, descriptive alt text,
     and public discovery hashtags (#RustLang #LocalAI #Privacy #macOS #OpenSource),
     and pins post #1 to the profile.

Usage:
  doppler run --no-check-version -p shared-cf -c prd -- \
    python3 scripts/mastodon-push.py --all --dry-run
"""

import argparse
import hashlib
import json
import mimetypes
import os
import pathlib
import sys
import urllib.error
import urllib.parse
import urllib.request
import uuid

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_INSTANCE = "https://mastodon.social"
USER_AGENT = "vahren-mastodon-push/1.0 (+https://vahren.rall.digital/)"

ECOSYSTEM_ACCOUNTS = [
    "gruber@mastodon.social",
    "simon@simonwillison.net",
    "viticci@mastodon.macstories.net",
    "johnvoorhees@mastodon.macstories.net",
    "jsnell@zeppelin.flights",
    "dmoren@zeppelin.flights",
    "TidBITS@mastodon.social",
    "techlore@social.lol",
    "hen@social.lol",
    "thenewoil@mastodon.thenewoil.org",
    "riskybiz@infosec.exchange",
    "LWN@lwn.net",
    "thisweekinrust@mastodon.social",
    "privacytools@fosstodon.org",
]

PROFILE_CONFIG = {
    "display_name": "Eric Rall (Vahren)",
    "note": (
        "Building Vahren (Apache-2.0): sovereign local-first Private AI Chat, "
        "RAM-only Ephemeral Chat, and an XChaCha20-Poly1305 encrypted personal vault "
        "in Rust, Objective-C, and SwiftUI for macOS, iOS, and Linux. Zero cloud logs, zero telemetry."
    ),
    "fields": [
        ("Website", "https://vahren.rall.digital/"),
        ("Engineering Blog", "https://vahren.rall.digital/blog/"),
        ("Source Code", "https://github.com/ericrall/vahren"),
        ("Security Scope", "https://vahren.rall.digital/security/"),
    ],
    "avatar": ROOT / "site/assets/vahren-icon.png",
    "header": ROOT / "site/og-card.png",
}

WALKTHROUGH_THREAD = [
    {
        "text": (
            "I just published a code-level Rust engineering walkthrough from building Vahren v0.15.0 (Apache-2.0):\n\n"
            "\"RAM-Only Ephemeral AI Chat, SHA-Pinned Model Weights, and Hardware-Gated Vault Keys in Rust\"\n\n"
            "Running an LLM offline solves the cloud problem, not the local disk or supply-chain problem. Full write-up (zero trackers, RSS):\n"
            "https://vahren.rall.digital/blog/ram-only-ai-and-pinned-weights-in-rust/\n\n"
            "#RustLang #LocalAI #Privacy #macOS #OpenSource"
        ),
        "image": ROOT / "site/assets/vahren-chat-paper.png",
        "alt": "Vahren v0.15.0 macOS app running local Private AI Chat in Paper Light theme on Apple Silicon Metal",
        "pin": True,
    },
    {
        "text": (
            "1/ RAM-only Ephemeral Chat enforced by Rust's borrow checker:\n\n"
            "prepare_ephemeral_chat_turn takes &self (immutable borrow), pulls read-only RAG excerpts from already-unlocked notes or PDFs strictly in volatile memory, and never touches SQLite or iCloud sync frames. Clicking Burn Now or locking wipes the session immediately.\n\n"
            "We also state the OS boundary openly: RAM-only stops app disk persistence, not rootkits or OS swap.\n\n"
            "#RustLang #InfoSec #LocalAI"
        ),
        "image": ROOT / "site/assets/vahren-ephemeral-dark.png",
        "alt": "Vahren v0.15.0 RAM-only Ephemeral Chat mode in Obsidian Dark theme with zero-disk badge and Burn Now control",
    },
    {
        "text": (
            "2/ Supply-chain pinning for local GGUF weights + fixing the classic macOS Touch ID trap:\n\n"
            "- Every curated Hugging Face model pins an immutable 40-char commit SHA + compiled-in sha2::Sha256 digest, fetched across 8 resumable 32 MiB Range workers before llama-server (127.0.0.1:18434) starts.\n"
            "- Touch ID uses an in-process Obj-C Data Protection Keychain KEK (.biometryCurrentSet), never a login-Keychain passphrase behind a UI gate.\n\n"
            "#macOS #AppleSilicon #RustLang #Security"
        ),
        "image": ROOT / "site/assets/vahren-backup-paper.png",
        "alt": "Vahren v0.15.0 zero-cloud Automatic Local Folder Backup and encrypted vault settings in Paper Light theme",
    },
    {
        "text": (
            "3/ Everything is Apache-2.0, pre-external-audit (documented at https://vahren.rall.digital/security/), and verifiable locally:\n\n"
            "- macOS notarized DMG / Homebrew: brew install --cask ericrall/vahren/vahren\n"
            "- iOS v1.8.0 TestFlight: https://testflight.apple.com/join/2mt4f4Hs\n"
            "- Source & 89 Rust tests: https://github.com/ericrall/vahren\n\n"
            "Security teardowns welcome! cc @thisweekinrust@mastodon.social\n\n"
            "#OpenSource #Privacy #RustLang #macOS #iOS"
        ),
        "image": None,
        "alt": "",
    },
]


def _encode_multipart(fields: list[tuple[str, str]], files: list[tuple[str, pathlib.Path]]) -> tuple[bytes, str]:
    boundary = f"----VahrenMasto{uuid.uuid4().hex}"
    body = bytearray()
    for name, val in fields:
        body.extend(f"--{boundary}\r\n".encode())
        body.extend(f'Content-Disposition: form-data; name="{name}"\r\n\r\n'.encode())
        body.extend(val.encode("utf-8"))
        body.extend(b"\r\n")
    for name, path in files:
        mime = mimetypes.guess_type(path.name)[0] or "application/octet-stream"
        data = path.read_bytes()
        body.extend(f"--{boundary}\r\n".encode())
        body.extend(f'Content-Disposition: form-data; name="{name}"; filename="{path.name}"\r\n'.encode())
        body.extend(f"Content-Type: {mime}\r\n\r\n".encode())
        body.extend(data)
        body.extend(b"\r\n")
    body.extend(f"--{boundary}--\r\n".encode())
    return bytes(body), f"multipart/form-data; boundary={boundary}"


def masto_request(
    method: str,
    instance: str,
    path: str,
    token: str,
    json_body: dict | None = None,
    multipart: tuple[bytes, str] | None = None,
    extra_headers: dict | None = None,
) -> dict:
    url = instance.rstrip("/") + path
    headers = {
        "Authorization": f"Bearer {token}",
        "User-Agent": USER_AGENT,
    }
    data = None
    if multipart is not None:
        data, ctype = multipart
        headers["Content-Type"] = ctype
    elif json_body is not None:
        data = json.dumps(json_body).encode("utf-8")
        headers["Content-Type"] = "application/json"
    if extra_headers:
        headers.update(extra_headers)
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            raw = resp.read().decode("utf-8", errors="replace")
            return json.loads(raw) if raw else {}
    except urllib.error.HTTPError as e:
        raw = e.read().decode("utf-8", errors="replace")
        raise RuntimeError(f"Mastodon {method} {path} HTTP {e.code}: {raw[:400]}") from e


def verify_self_test() -> None:
    for i, post in enumerate(WALKTHROUGH_THREAD, 1):
        txt = post["text"]
        assert len(txt) <= 500, f"Mastodon post {i} exceeds 500 chars ({len(txt)})"
        assert "\u2014" not in txt, f"Em dash found in post {i}"
        img = post.get("image")
        if img:
            assert img.is_file(), f"Missing screenshot for post {i}: {img}"
            assert post.get("alt"), f"Missing alt text for post {i}"
    assert PROFILE_CONFIG["avatar"].is_file()
    assert PROFILE_CONFIG["header"].is_file()
    print(f"mastodon-push.py self-test OK ({len(WALKTHROUGH_THREAD)} posts <=500 chars, {len(ECOSYSTEM_ACCOUNTS)} ecosystem accounts)")


def setup_profile(instance: str, token: str, dry_run: bool) -> None:
    fields: list[tuple[str, str]] = [
        ("display_name", PROFILE_CONFIG["display_name"]),
        ("note", PROFILE_CONFIG["note"]),
        ("discoverable", "true"),
        ("indexable", "true"),
    ]
    for idx, (k, v) in enumerate(PROFILE_CONFIG["fields"]):
        fields.append((f"fields_attributes[{idx}][name]", k))
        fields.append((f"fields_attributes[{idx}][value]", v))
    files = [
        ("avatar", PROFILE_CONFIG["avatar"]),
        ("header", PROFILE_CONFIG["header"]),
    ]
    if dry_run:
        print(f"[dry-run] PATCH {instance}/api/v1/accounts/update_credentials display_name={PROFILE_CONFIG['display_name']!r} fields={len(PROFILE_CONFIG['fields'])}")
        return
    mp = _encode_multipart(fields, files)
    res = masto_request("PATCH", instance, "/api/v1/accounts/update_credentials", token, multipart=mp)
    verified = [(f.get("name"), f.get("verified_at")) for f in res.get("fields", [])]
    print(f"[ok] Updated profile @{res.get('acct')}: url={res.get('url')} verified_fields={verified}")


def follow_ecosystem(instance: str, token: str, dry_run: bool) -> None:
    followed = 0
    for acct in ECOSYSTEM_ACCOUNTS:
        if dry_run:
            print(f"[dry-run] Lookup & follow @{acct}")
            followed += 1
            continue
        try:
            qs = urllib.parse.urlencode({"q": acct, "type": "accounts", "resolve": "true", "limit": "1"})
            search = masto_request("GET", instance, f"/api/v2/search?{qs}", token)
            accounts = search.get("accounts", [])
            if not accounts:
                print(f"[warn] Could not resolve @{acct}", file=sys.stderr)
                continue
            aid = accounts[0]["id"]
            masto_request("POST", instance, f"/api/v1/accounts/{aid}/follow", token, json_body={})
            print(f"[ok] Following @{accounts[0].get('acct')} (id={aid})")
            followed += 1
        except Exception as e:
            print(f"[warn] Follow failed for @{acct}: {e}", file=sys.stderr)
    print(f"Ecosystem follows processed: {followed}/{len(ECOSYSTEM_ACCOUNTS)}")


def publish_walkthrough(instance: str, token: str, dry_run: bool) -> list[str]:
    urls: list[str] = []
    reply_to_id: str | None = None
    first_id: str | None = None
    for idx, post in enumerate(WALKTHROUGH_THREAD, 1):
        txt = post["text"]
        img = post.get("image")
        alt = post.get("alt", "")
        if dry_run:
            print(f"\n[dry-run] Post {idx}/{len(WALKTHROUGH_THREAD)} ({len(txt)}/500 chars, image={img.name if img else 'none'}):\n{txt}")
            continue
        media_ids: list[str] = []
        if img:
            mp = _encode_multipart([("description", alt)], [("file", img)])
            m = masto_request("POST", instance, "/api/v2/media", token, multipart=mp)
            media_ids.append(m["id"])
        payload: dict = {
            "status": txt,
            "visibility": "public",
            "language": "en",
        }
        if media_ids:
            payload["media_ids"] = media_ids
        if reply_to_id:
            payload["in_reply_to_id"] = reply_to_id
        idem = hashlib.sha256(f"vahren-walkthrough-v0.15.0-{idx}-{txt[:60]}".encode()).hexdigest()[:32]
        res = masto_request("POST", instance, "/api/v1/statuses", token, json_body=payload, extra_headers={"Idempotency-Key": idem})
        reply_to_id = res["id"]
        if idx == 1:
            first_id = res["id"]
        url = res.get("url") or res.get("uri") or res["id"]
        urls.append(url)
        print(f"[ok] Published post {idx}: {url}")

    if first_id and not dry_run:
        try:
            masto_request("POST", instance, f"/api/v1/statuses/{first_id}/pin", token, json_body={})
            print(f"[ok] Pinned lead walkthrough post (id={first_id}) to profile.")
        except Exception as e:
            print(f"[warn] Could not pin post {first_id}: {e}", file=sys.stderr)
    return urls


def main() -> int:
    ap = argparse.ArgumentParser(description="Mastodon profile setup, verified domain badge, ecosystem follows, and walkthrough thread publisher.")
    ap.add_argument("--setup-profile", action="store_true")
    ap.add_argument("--follow-ecosystem", action="store_true")
    ap.add_argument("--publish-walkthrough", action="store_true")
    ap.add_argument("--all", action="store_true", help="Run profile setup, ecosystem follows, and publish walkthrough thread")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()

    if args.self_test:
        verify_self_test()
        return 0

    verify_self_test()
    if args.all:
        args.setup_profile = True
        args.follow_ecosystem = True
        args.publish_walkthrough = True

    if not (args.setup_profile or args.follow_ecosystem or args.publish_walkthrough):
        ap.error("Specify --setup-profile, --follow-ecosystem, --publish-walkthrough, --all, or --self-test")

    instance = os.environ.get("MASTODON_INSTANCE", DEFAULT_INSTANCE).strip()
    token = os.environ.get("MASTODON_ACCESS_TOKEN", "").strip()
    if not args.dry_run and not token:
        print("ERROR: MASTODON_ACCESS_TOKEN is required (or pass --dry-run).", file=sys.stderr)
        return 2

    if not args.dry_run:
        me = masto_request("GET", instance, "/api/v1/accounts/verify_credentials", token)
        print(f"[ok] Authenticated as @{me.get('acct')} on {instance}")

    if args.setup_profile:
        setup_profile(instance, token, args.dry_run)
    if args.follow_ecosystem:
        follow_ecosystem(instance, token, args.dry_run)
    if args.publish_walkthrough:
        publish_walkthrough(instance, token, args.dry_run)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

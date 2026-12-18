#!/usr/bin/env python3
"""
Direct Bluesky (AT Protocol) + Mastodon (REST API) publisher for Vahren.
Zero third-party dependencies (pure Python 3 standard library).

Supports:
  - Single posts and chained multi-post threads
  - Automatic PNG image attachment uploads with alt text & Bluesky aspectRatio
  - Automatic UTF-8 byte-offset Bluesky link & hashtag facets
  - Mastodon Idempotency-Key protection to prevent accidental duplicate posts
  - --dry-run preview & --self-test unit verification

Environment variables:
  Bluesky:
    BLUESKY_HANDLE         e.g. vahren.rall.digital or yourname.bsky.social
    BLUESKY_APP_PASSWORD   App Password from Settings -> Privacy and Security -> App Passwords
    BLUESKY_PDS_URL        Optional (default: https://bsky.social)

  Mastodon:
    MASTODON_INSTANCE      e.g. https://mastodon.social or https://infosec.exchange
    MASTODON_ACCESS_TOKEN  Access token with `write:statuses` and `write:media` scopes

Usage:
  python3 scripts/publish-social.py --preset wave1 --targets bluesky,mastodon --dry-run
  python3 scripts/publish-social.py --preset wave1 --targets bluesky,mastodon
  python3 scripts/publish-social.py --thread-json launch/thread.json --targets bluesky
"""

import argparse
import datetime as dt
import hashlib
import json
import mimetypes
import os
import pathlib
import re
import struct
import sys
import urllib.error
import urllib.request
import uuid

ROOT = pathlib.Path(__file__).resolve().parent.parent

URL_RE = re.compile(r"https?://[^\s)\]>]+")
TAG_RE = re.compile(r"(?:^|\s)(#[A-Za-z][A-Za-z0-9_]{1,40})")


def utc_iso_now() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.000Z")


def png_dimensions(path: pathlib.Path) -> tuple[int, int] | None:
    data = path.read_bytes()
    if len(data) >= 24 and data[:8] == b"\x89PNG\r\n\x1a\n":
        w, h = struct.unpack(">II", data[16:24])
        return int(w), int(h)
    return None


def extract_bluesky_facets(text: str) -> list[dict]:
    """Compute exact UTF-8 byte-offset facets for URLs and hashtags per ATProto spec."""
    facets: list[dict] = []
    for m in URL_RE.finditer(text):
        raw_url = m.group(0).rstrip(".,;:!?")
        start_char = m.start()
        end_char = start_char + len(raw_url)
        b_start = len(text[:start_char].encode("utf-8"))
        b_end = len(text[:end_char].encode("utf-8"))
        facets.append({
            "index": {"byteStart": b_start, "byteEnd": b_end},
            "features": [{"$type": "app.bsky.richtext.facet#link", "uri": raw_url}],
        })
    for m in TAG_RE.finditer(text):
        tag_full = m.group(1)
        start_char = m.start(1)
        end_char = m.end(1)
        b_start = len(text[:start_char].encode("utf-8"))
        b_end = len(text[:end_char].encode("utf-8"))
        facets.append({
            "index": {"byteStart": b_start, "byteEnd": b_end},
            "features": [{"$type": "app.bsky.richtext.facet#tag", "tag": tag_full[1:]}],
        })
    facets.sort(key=lambda f: f["index"]["byteStart"])
    return facets


def http_json(method: str, url: str, headers: dict, body: dict | bytes | None = None) -> dict:
    data = None
    req_headers = dict(headers)
    if isinstance(body, dict):
        data = json.dumps(body).encode("utf-8")
        req_headers.setdefault("Content-Type", "application/json")
    elif isinstance(body, (bytes, bytearray)):
        data = bytes(body)
    req = urllib.request.Request(url, data=data, headers=req_headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            raw = resp.read().decode("utf-8")
            return json.loads(raw) if raw else {}
    except urllib.error.HTTPError as e:
        raw = e.read().decode("utf-8", errors="replace")
        raise RuntimeError(f"HTTP {e.code} {method} {url}: {raw[:800]}") from e


def build_multipart_form(fields: dict[str, str], file_field: str, file_path: pathlib.Path) -> tuple[bytes, str]:
    boundary = f"----VahrenBoundary{uuid.uuid4().hex}"
    mime = mimetypes.guess_type(str(file_path))[0] or "application/octet-stream"
    chunks: list[bytes] = []
    for k, v in fields.items():
        chunks.append(
            f"--{boundary}\r\n"
            f"Content-Disposition: form-data; name=\"{k}\"\r\n\r\n"
            f"{v}\r\n".encode("utf-8")
        )
    chunks.append(
        f"--{boundary}\r\n"
        f"Content-Disposition: form-data; name=\"{file_field}\"; filename=\"{file_path.name}\"\r\n"
        f"Content-Type: {mime}\r\n\r\n".encode("utf-8")
    )
    chunks.append(file_path.read_bytes())
    chunks.append(f"\r\n--{boundary}--\r\n".encode("utf-8"))
    return b"".join(chunks), f"multipart/form-data; boundary={boundary}"


def publish_bluesky_thread(posts: list[dict], dry_run: bool) -> list[dict]:
    for idx, p in enumerate(posts, 1):
        if len(p["text"]) > 300:
            raise ValueError(f"Bluesky post {idx} exceeds 300 chars ({len(p['text'])} chars)")

    if dry_run:
        preview = []
        for idx, p in enumerate(posts, 1):
            preview.append({
                "index": idx,
                "chars": len(p["text"]),
                "text": p["text"],
                "facets": extract_bluesky_facets(p["text"]),
                "images": p.get("images", []),
            })
        return preview

    handle = os.environ.get("BLUESKY_HANDLE", "").strip()
    app_pw = os.environ.get("BLUESKY_APP_PASSWORD", "").strip()
    pds = os.environ.get("BLUESKY_PDS_URL", "https://bsky.social").rstrip("/")
    if not handle or not app_pw:
        raise RuntimeError("BLUESKY_HANDLE and BLUESKY_APP_PASSWORD are required for live Bluesky publishing.")

    sess = http_json(
        "POST",
        f"{pds}/xrpc/com.atproto.server.createSession",
        {},
        {"identifier": handle, "password": app_pw},
    )
    did = sess["did"]
    jwt = sess["accessJwt"]
    auth_hdr = {"Authorization": f"Bearer {jwt}"}

    root_ref = None
    parent_ref = None
    results = []

    for p in posts:
        record: dict = {
            "$type": "app.bsky.feed.post",
            "text": p["text"],
            "createdAt": utc_iso_now(),
            "langs": ["en"],
        }
        facets = extract_bluesky_facets(p["text"])
        if facets:
            record["facets"] = facets
        if root_ref and parent_ref:
            record["reply"] = {"root": root_ref, "parent": parent_ref}

        images_spec = p.get("images", [])
        if images_spec:
            embed_images = []
            for img in images_spec[:4]:
                img_path = (ROOT / img["path"]).resolve()
                mime = mimetypes.guess_type(str(img_path))[0] or "image/png"
                up = http_json(
                    "POST",
                    f"{pds}/xrpc/com.atproto.repo.uploadBlob",
                    {**auth_hdr, "Content-Type": mime},
                    img_path.read_bytes(),
                )
                entry: dict = {"alt": img.get("alt", "Vahren screenshot"), "image": up["blob"]}
                dims = png_dimensions(img_path)
                if dims:
                    entry["aspectRatio"] = {"width": dims[0], "height": dims[1]}
                embed_images.append(entry)
            record["embed"] = {"$type": "app.bsky.embed.images", "images": embed_images}

        created = http_json(
            "POST",
            f"{pds}/xrpc/com.atproto.repo.createRecord",
            auth_hdr,
            {"repo": did, "collection": "app.bsky.feed.post", "record": record},
        )
        ref = {"uri": created["uri"], "cid": created["cid"]}
        if root_ref is None:
            root_ref = ref
        parent_ref = ref
        results.append(created)

    return results


def publish_mastodon_thread(posts: list[dict], dry_run: bool) -> list[dict]:
    for idx, p in enumerate(posts, 1):
        if len(p["text"]) > 500:
            raise ValueError(f"Mastodon post {idx} exceeds 500 chars ({len(p['text'])} chars)")

    if dry_run:
        return [
            {"index": i, "chars": len(p["text"]), "text": p["text"], "images": p.get("images", [])}
            for i, p in enumerate(posts, 1)
        ]

    instance = os.environ.get("MASTODON_INSTANCE", "").rstrip("/")
    token = os.environ.get("MASTODON_ACCESS_TOKEN", "").strip()
    if not instance or not token:
        raise RuntimeError("MASTODON_INSTANCE and MASTODON_ACCESS_TOKEN are required for live Mastodon publishing.")

    auth_hdr = {"Authorization": f"Bearer {token}"}
    reply_id = None
    results = []

    for idx, p in enumerate(posts):
        media_ids = []
        for img in p.get("images", [])[:4]:
            img_path = (ROOT / img["path"]).resolve()
            body, ctype = build_multipart_form(
                {"description": img.get("alt", "Vahren screenshot")},
                "file",
                img_path,
            )
            up = http_json("POST", f"{instance}/api/v2/media", {**auth_hdr, "Content-Type": ctype}, body)
            media_ids.append(up["id"])

        status_payload: dict = {"status": p["text"], "visibility": "public", "language": "en"}
        if reply_id:
            status_payload["in_reply_to_id"] = reply_id
        if media_ids:
            status_payload["media_ids"] = media_ids

        idem_key = hashlib.sha256(f"{idx}:{p['text']}".encode("utf-8")).hexdigest()[:32]
        created = http_json(
            "POST",
            f"{instance}/api/v1/statuses",
            {**auth_hdr, "Idempotency-Key": idem_key},
            status_payload,
        )
        reply_id = created["id"]
        results.append({"id": created["id"], "url": created.get("url")})

    return results


def get_preset_thread(preset: str) -> list[dict]:
    if preset == "wave1":
        return [
            {
                "text": (
                    "Own your AI and your archive, do not rent them. Vahren v0.15.0 (Apache-2.0, Apple-notarized Mac app + iOS TestFlight) "
                    "combines private offline AI chat, RAM-only Ephemeral Chat, and an encrypted vault wholly on your own devices. "
                    "https://vahren.rall.digital #LocalAI #Privacy #Rust"
                ),
                "images": [
                    {
                        "path": "site/assets/vahren-chat-paper.png",
                        "alt": "Vahren v0.15.0 Private AI Chat in Paper Light showing local Qwen3 8B Metal replies with clickable Vault Memory citation chips",
                    },
                    {
                        "path": "site/assets/vahren-ephemeral-dark.png",
                        "alt": "Vahren v0.15.0 Ephemeral Chat in Obsidian Dark showing zero-disk RAM-only mode with Burn Now and Exit Ephemeral controls",
                    },
                ],
            },
            {
                "text": (
                    "Why Vahren differs from cloud AI and plaintext local wrappers:\n"
                    "1. Bundled Apple Silicon Metal AI + 0-byte macOS 26 Apple AI\n"
                    "2. RAM-only Ephemeral Chat (0 SQLite writes, wipes on lock)\n"
                    "3. XChaCha20-Poly1305 vault + Touch ID\n"
                    "4. Zero-cloud Local Auto-Backup or E2EE iCloud sync"
                ),
            },
            {
                "text": (
                    "Radical honesty upfront: pre-audit open source, exact 4-row outbound network table "
                    "(zero Little Snitch surprises), active 256-bit AEAD separated from PQ protocol modules, "
                    "and a fair guide to when Standard Notes, Obsidian, or LM Studio fits better: https://vahren.rall.digital/security/"
                ),
            },
            {
                "text": (
                    "Free forever for local use, Apache-2.0, zero cookies or trackers. "
                    "Install via signed .dmg or `brew install --cask ericrall/vahren/vahren`, "
                    "join Wave 1 iOS TestFlight (https://testflight.apple.com/join/2mt4f4Hs), "
                    "or inspect the Rust & Swift source: https://github.com/ericrall/vahren"
                ),
            },
        ]
    raise ValueError(f"Unknown preset: {preset}")


def run_self_test() -> None:
    posts = get_preset_thread("wave1")
    assert len(posts) == 4
    for i, p in enumerate(posts, 1):
        assert len(p["text"]) <= 300, f"Post {i} too long for Bluesky: {len(p['text'])}"
        assert "\u2014" not in p["text"], f"Em dash found in post {i}"
    facets = extract_bluesky_facets("Check https://vahren.rall.digital/security/ for #Rust #LocalAI!")
    assert len(facets) == 3
    assert facets[0]["features"][0]["uri"] == "https://vahren.rall.digital/security/"
    assert facets[1]["features"][0]["tag"] == "Rust"
    assert facets[2]["features"][0]["tag"] == "LocalAI"
    img = ROOT / "site/assets/vahren-chat-paper.png"
    dims = png_dimensions(img)
    assert dims and dims[0] > 0 and dims[1] > 0
    body, ctype = build_multipart_form({"description": "test"}, "file", img)
    assert b"Content-Disposition: form-data" in body and "boundary=" in ctype
    print(f"publish-social.py self-test OK ({len(posts)} wave1 posts verified <=300 chars, PNG {dims[0]}x{dims[1]})")


def main() -> int:
    ap = argparse.ArgumentParser(description="Direct Bluesky & Mastodon publisher for Vahren.")
    ap.add_argument("--preset", choices=["wave1"], help="Built-in launch thread preset")
    ap.add_argument("--thread-json", help="Path to JSON file containing list of {text, images?} posts")
    ap.add_argument("--targets", default="bluesky,mastodon", help="Comma-separated targets: bluesky,mastodon")
    ap.add_argument("--dry-run", action="store_true", help="Validate and preview payloads without posting")
    ap.add_argument("--self-test", action="store_true", help="Run local unit checks without network calls")
    args = ap.parse_args()

    if args.self_test:
        run_self_test()
        return 0

    if args.thread_json:
        posts = json.loads(pathlib.Path(args.thread_json).read_text(encoding="utf-8"))
    elif args.preset:
        posts = get_preset_thread(args.preset)
    else:
        ap.error("Specify --preset wave1 or --thread-json <path> (or --self-test)")

    targets = [t.strip().lower() for t in args.targets.split(",") if t.strip()]
    out = {}
    if "bluesky" in targets:
        out["bluesky"] = publish_bluesky_thread(posts, dry_run=args.dry_run)
    if "mastodon" in targets:
        out["mastodon"] = publish_mastodon_thread(posts, dry_run=args.dry_run)
    print(json.dumps(out, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

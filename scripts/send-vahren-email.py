#!/usr/bin/env python3
"""
Send low-volume 1:1 personal outreach, tester invites, or release alerts via
Cloudflare Email Service (vahren.rall.digital).

Strictly enforces:
  - Plain-text + clean HTML multipart bodies for deliverability
  - Local deduplication log (launch/.outreach-sent.jsonl) so nobody is emailed twice
  - Daily send ceiling (default: 15/day) to protect domain reputation and comply with
    Cloudflare Email Service's transactional / non-bulk guidelines
  - Safe --dry-run preview mode and clear reporting if Cloudflare account is still in
    Workers Free `verified_only` recipient mode.

Usage:
  doppler run --no-check-version -p shared-cf -c prd -- \\
    python3 scripts/send-vahren-email.py \\
      --to eric@rall.digital \\
      --subject "Vahren v0.15.0 Wave 1" \\
      --body-file /path/to/message.txt \\
      --dry-run
"""

import argparse
import datetime as dt
import html
import json
import os
import pathlib
import sys
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
SENT_LOG = ROOT / "launch/.outreach-sent.jsonl"
DEFAULT_FROM_ADDR = "hello@vahren.rall.digital"
DEFAULT_FROM_NAME = "Eric Rall (Vahren)"
DEFAULT_REPLY_TO = "eric@rall.digital"


def text_to_clean_html(text: str) -> str:
    paragraphs = [p.strip() for p in text.strip().split("\n\n") if p.strip()]
    parts = []
    for p in paragraphs:
        escaped = html.escape(p).replace("\n", "<br/>")
        parts.append(f"<p style=\"margin:0 0 14px;line-height:1.58;\">{escaped}</p>")
    return (
        "<div style=\"font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;"
        "font-size:15px;color:#1f1c18;max-width:600px;\">"
        + "".join(parts)
        + "</div>"
    )


def load_sent_records() -> list[dict]:
    if not SENT_LOG.exists():
        return []
    out = []
    for line in SENT_LOG.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            out.append(json.loads(line))
        except json.JSONDecodeError:
            pass
    return out


def append_sent_record(rec: dict) -> None:
    SENT_LOG.parent.mkdir(parents=True, exist_ok=True)
    with SENT_LOG.open("a", encoding="utf-8") as f:
        f.write(json.dumps(rec) + "\n")


def cf_request(method: str, path: str, token: str, payload: dict | None = None) -> dict:
    url = f"https://api.cloudflare.com/client/v4{path}"
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    headers = {"Authorization": f"Bearer {token}"}
    if data is not None:
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            return json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        raw = e.read().decode("utf-8", errors="replace")
        try:
            err_json = json.loads(raw)
        except Exception:
            err_json = {"raw": raw}
        raise RuntimeError(f"Cloudflare API HTTP {e.code}: {json.dumps(err_json)}") from e


def main() -> int:
    ap = argparse.ArgumentParser(description="Send 1:1 Vahren email via Cloudflare Email Service.")
    ap.add_argument("--to", help="Recipient email address")
    ap.add_argument("--subject", help="Email subject")
    ap.add_argument("--text", help="Plain-text email body")
    ap.add_argument("--body-file", help="Path to plain-text body file")
    ap.add_argument("--from-addr", default=DEFAULT_FROM_ADDR)
    ap.add_argument("--from-name", default=DEFAULT_FROM_NAME)
    ap.add_argument("--reply-to", default=DEFAULT_REPLY_TO)
    ap.add_argument("--max-daily", type=int, default=15, help="Hard daily send limit (default 15)")
    ap.add_argument("--allow-duplicate", action="store_true", help="Allow resending to a previously contacted email")
    ap.add_argument("--dry-run", action="store_true", help="Validate payload and print preview without sending")
    ap.add_argument("--check-limits", action="store_true", help="Inspect Cloudflare Email Service sending limits")
    ap.add_argument("--self-test", action="store_true", help="Run local unit tests without calling Cloudflare")
    args = ap.parse_args()

    if args.self_test:
        html_out = text_to_clean_html("Hello there.\n\nSecond paragraph\nwith line break.")
        assert "<p " in html_out and "<br/>" in html_out
        assert "Hello there." in html_out
        print("send-vahren-email.py self-test OK")
        return 0

    account_id = os.environ.get("CLOUDFLARE_ACCOUNT_ID", "1df1deff91f6dfe943d9d202ba747a29").strip()
    api_token = (os.environ.get("CLOUDFLARE_EMAIL_TOKEN") or os.environ.get("CLOUDFLARE_API_TOKEN") or "").strip()

    if args.check_limits:
        if not account_id or not api_token:
            print("ERROR: CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_API_TOKEN are required.", file=sys.stderr)
            return 2
        res = cf_request("GET", f"/accounts/{account_id}/email/sending/limits", api_token)
        print(json.dumps(res.get("result", res), indent=2))
        return 0

    if not args.to or not args.subject:
        ap.error("--to and --subject are required unless using --check-limits or --self-test")

    body_text = args.text or ""
    if args.body_file:
        body_text = pathlib.Path(args.body_file).read_text(encoding="utf-8")
    body_text = body_text.strip()
    if not body_text:
        ap.error("Provide --text or --body-file with non-empty content")

    records = load_sent_records()
    today = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d")
    sent_today = [r for r in records if r.get("date_utc") == today]
    already_sent = any(r.get("to", "").lower() == args.to.strip().lower() for r in records)

    if already_sent and not args.allow_duplicate:
        print(f"SKIP: {args.to} was already emailed (pass --allow-duplicate to override).", file=sys.stderr)
        return 3
    if len(sent_today) >= args.max_daily:
        print(f"STOP: Daily cap reached ({len(sent_today)}/{args.max_daily}).", file=sys.stderr)
        return 4

    payload = {
        "to": args.to.strip(),
        "from": {"address": args.from_addr.strip(), "name": args.from_name.strip()},
        "reply_to": args.reply_to.strip(),
        "subject": args.subject.strip(),
        "text": body_text,
        "html": text_to_clean_html(body_text),
    }

    if args.dry_run:
        print("DRY RUN payload (not sent):")
        print(json.dumps({**payload, "html": f"<{len(payload['html'])} bytes HTML>"}, indent=2))
        return 0

    if not account_id or not api_token:
        print("ERROR: CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_API_TOKEN are required.", file=sys.stderr)
        return 2

    res = cf_request("POST", f"/accounts/{account_id}/email/sending/send", api_token, payload)
    append_sent_record({
        "date_utc": today,
        "timestamp_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
        "to": args.to.strip(),
        "from": args.from_addr.strip(),
        "subject": args.subject.strip(),
        "result": res.get("result"),
    })
    print(json.dumps(res, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

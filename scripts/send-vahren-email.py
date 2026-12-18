#!/usr/bin/env python3
"""
Send low-volume 1:1 personal outreach, tester invites, or release alerts via:
  1. Fastmail JMAP (eric@rall.digital / *@rall.digital via FASTMAIL_SEND_TOKEN):
     Sends directly to ANY external recipient at $0/mo, with SPF/DKIM/DMARC on
     rall.digital and Sent copies archived straight into your Fastmail Sent folder.
  2. Cloudflare Email Service (hello@vahren.rall.digital via CLOUDFLARE_EMAIL_TOKEN):
     Sends verified-recipient alerts/digests free forever (and external emails if
     the Cloudflare account is upgraded to Workers Paid).

Strictly enforces:
  - Plain-text + clean HTML multipart bodies for deliverability
  - Local deduplication log (launch/.outreach-sent.jsonl) so nobody is emailed twice
  - Daily send ceiling (default: 15/day) to protect domain reputation
  - Safe --dry-run preview mode and live preflight checks (--check-limits, --check-fastmail).

Usage:
  doppler run --no-check-version -p shared-cf -c prd -- \\
    python3 scripts/send-vahren-email.py \\
      --to hello@console.dev \\
      --subject "Vahren v0.15.0 (Apache-2.0)" \\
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
DEFAULT_CF_FROM_ADDR = "hello@vahren.rall.digital"
DEFAULT_FM_FROM_ADDR = "eric@rall.digital"
DEFAULT_FROM_NAME = "Eric Rall (Vahren)"
DEFAULT_REPLY_TO = "eric@rall.digital"
DEFAULT_ACCOUNT_ID = "1df1deff91f6dfe943d9d202ba747a29"
USER_AGENT = "vahren-mailer/1.0 (+https://vahren.rall.digital/)"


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


def http_json(method: str, url: str, token: str, payload: dict | None = None) -> dict:
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    headers = {
        "Authorization": f"Bearer {token}",
        "User-Agent": USER_AGENT,
    }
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
        raise RuntimeError(f"HTTP {e.code} from {url}: {json.dumps(err_json)}") from e


def cf_request(method: str, path: str, token: str, payload: dict | None = None) -> dict:
    return http_json(method, f"https://api.cloudflare.com/client/v4{path}", token, payload)


def fastmail_preflight(token: str, from_addr: str) -> dict:
    session = http_json("GET", "https://api.fastmail.com/jmap/session", token)
    api_url = session["apiUrl"]
    account_id = session["primaryAccounts"]["urn:ietf:params:jmap:mail"]
    caps = set(session.get("capabilities", {}).keys())
    if "urn:ietf:params:jmap:submission" not in caps:
        raise RuntimeError("Fastmail token lacks urn:ietf:params:jmap:submission capability.")

    res = http_json(
        "POST",
        api_url,
        token,
        {
            "using": [
                "urn:ietf:params:jmap:core",
                "urn:ietf:params:jmap:mail",
                "urn:ietf:params:jmap:submission",
            ],
            "methodCalls": [
                ["Identity/get", {"accountId": account_id}, "id0"],
                ["Mailbox/get", {"accountId": account_id}, "mb0"],
            ],
        },
    )
    identities = res["methodResponses"][0][1].get("list", [])
    mailboxes = res["methodResponses"][1][1].get("list", [])

    wanted = from_addr.strip().lower()
    domain = wanted.split("@", 1)[-1]
    identity = next((i for i in identities if (i.get("email") or "").lower() == wanted), None)
    if identity is None:
        identity = next((i for i in identities if (i.get("email") or "").lower() == f"*@{domain}"), None)
    if identity is None:
        raise RuntimeError(f"No Fastmail sender identity matches {from_addr}")

    drafts_mb = next((m for m in mailboxes if m.get("role") == "drafts"), None)
    sent_mb = next((m for m in mailboxes if m.get("role") == "sent"), None)
    if not drafts_mb or not sent_mb:
        raise RuntimeError("Fastmail Drafts or Sent mailbox not found.")

    return {
        "api_url": api_url,
        "account_id": account_id,
        "username": session.get("username"),
        "identity_id": identity["id"],
        "identity_email": identity["email"],
        "drafts_mailbox_id": drafts_mb["id"],
        "sent_mailbox_id": sent_mb["id"],
    }


def fastmail_send(
    token: str,
    to_addr: str,
    from_addr: str,
    from_name: str,
    reply_to: str,
    subject: str,
    body_text: str,
    body_html: str,
) -> dict:
    ctx = fastmail_preflight(token, from_addr)
    email_obj = {
        "mailboxIds": {ctx["drafts_mailbox_id"]: True},
        "keywords": {"$draft": True},
        "from": [{"name": from_name, "email": from_addr}],
        "to": [{"email": to_addr}],
        "replyTo": [{"email": reply_to}],
        "subject": subject,
        "textBody": [{"partId": "text", "type": "text/plain"}],
        "htmlBody": [{"partId": "html", "type": "text/html"}],
        "bodyValues": {
            "text": {"value": body_text},
            "html": {"value": body_html},
        },
    }
    submission_obj = {
        "identityId": ctx["identity_id"],
        "emailId": "#draft1",
        "envelope": {
            "mailFrom": {"email": from_addr},
            "rcptTo": [{"email": to_addr}],
        },
    }
    res = http_json(
        "POST",
        ctx["api_url"],
        token,
        {
            "using": [
                "urn:ietf:params:jmap:core",
                "urn:ietf:params:jmap:mail",
                "urn:ietf:params:jmap:submission",
            ],
            "methodCalls": [
                ["Email/set", {"accountId": ctx["account_id"], "create": {"draft1": email_obj}}, "e1"],
                [
                    "EmailSubmission/set",
                    {
                        "accountId": ctx["account_id"],
                        "create": {"sub1": submission_obj},
                        "onSuccessUpdateEmail": {
                            "#sub1": {
                                f"mailboxIds/{ctx['drafts_mailbox_id']}": None,
                                f"mailboxIds/{ctx['sent_mailbox_id']}": True,
                                "keywords/$draft": None,
                                "keywords/$seen": True,
                            }
                        },
                    },
                    "s1",
                ],
            ],
        },
    )
    e_resp = res["methodResponses"][0][1]
    s_resp = res["methodResponses"][1][1]
    if e_resp.get("notCreated") or s_resp.get("notCreated"):
        raise RuntimeError(f"Fastmail JMAP send failed: {json.dumps(res)}")
    return {
        "provider": "fastmail",
        "email_id": (e_resp.get("created") or {}).get("draft1", {}).get("id"),
        "submission_id": (s_resp.get("created") or {}).get("sub1", {}).get("id"),
        "identity_used": ctx["identity_email"],
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="Send 1:1 Vahren email via Fastmail JMAP or Cloudflare Email Service.")
    ap.add_argument("--provider", choices=["auto", "fastmail", "cloudflare"], default="auto")
    ap.add_argument("--to", help="Recipient email address")
    ap.add_argument("--subject", help="Email subject")
    ap.add_argument("--text", help="Plain-text email body")
    ap.add_argument("--body-file", help="Path to plain-text body file")
    ap.add_argument("--from-addr", help="Sender address (default: eric@rall.digital for Fastmail, hello@vahren.rall.digital for Cloudflare)")
    ap.add_argument("--from-name", default=DEFAULT_FROM_NAME)
    ap.add_argument("--reply-to", default=DEFAULT_REPLY_TO)
    ap.add_argument("--max-daily", type=int, default=15, help="Hard daily send limit (default 15)")
    ap.add_argument("--allow-duplicate", action="store_true", help="Allow resending to a previously contacted email")
    ap.add_argument("--dry-run", action="store_true", help="Validate payload and print preview without sending")
    ap.add_argument("--check-limits", action="store_true", help="Inspect Cloudflare Email Service sending limits")
    ap.add_argument("--check-fastmail", action="store_true", help="Verify Fastmail JMAP submission session and sender identity")
    ap.add_argument("--self-test", action="store_true", help="Run local unit tests without calling network APIs")
    args = ap.parse_args()

    if args.self_test:
        html_out = text_to_clean_html("Hello there.\n\nSecond paragraph\nwith line break.")
        assert "<p " in html_out and "<br/>" in html_out
        assert "Hello there." in html_out
        print("send-vahren-email.py self-test OK")
        return 0

    account_id = os.environ.get("CLOUDFLARE_ACCOUNT_ID", DEFAULT_ACCOUNT_ID).strip()
    cf_token = (os.environ.get("CLOUDFLARE_EMAIL_TOKEN") or os.environ.get("CLOUDFLARE_API_TOKEN") or "").strip()
    fm_token = os.environ.get("FASTMAIL_SEND_TOKEN", "").strip()

    if args.check_limits:
        if not account_id or not cf_token:
            print("ERROR: CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_EMAIL_TOKEN are required.", file=sys.stderr)
            return 2
        res = cf_request("GET", f"/accounts/{account_id}/email/sending/limits", cf_token)
        print(json.dumps(res.get("result", res), indent=2))
        return 0

    if args.check_fastmail:
        if not fm_token:
            print("ERROR: FASTMAIL_SEND_TOKEN is required.", file=sys.stderr)
            return 2
        from_addr = (args.from_addr or DEFAULT_FM_FROM_ADDR).strip()
        ctx = fastmail_preflight(fm_token, from_addr)
        print(json.dumps({
            "ok": True,
            "username": ctx["username"],
            "from_addr": from_addr,
            "matched_identity": ctx["identity_email"],
            "has_sent_mailbox": bool(ctx["sent_mailbox_id"]),
        }, indent=2))
        return 0

    if not args.to or not args.subject:
        ap.error("--to and --subject are required unless using --check-limits, --check-fastmail, or --self-test")

    body_text = args.text or ""
    if args.body_file:
        body_text = pathlib.Path(args.body_file).read_text(encoding="utf-8")
    body_text = body_text.strip()
    if not body_text:
        ap.error("Provide --text or --body-file with non-empty content")

    provider = args.provider
    if provider == "auto":
        if args.from_addr and args.from_addr.strip().lower().endswith("@vahren.rall.digital"):
            provider = "cloudflare"
        elif fm_token:
            provider = "fastmail"
        else:
            provider = "cloudflare"

    from_addr = (
        args.from_addr.strip()
        if args.from_addr
        else (DEFAULT_FM_FROM_ADDR if provider == "fastmail" else DEFAULT_CF_FROM_ADDR)
    )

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

    body_html = text_to_clean_html(body_text)
    preview = {
        "provider": provider,
        "to": args.to.strip(),
        "from": {"address": from_addr, "name": args.from_name.strip()},
        "reply_to": args.reply_to.strip(),
        "subject": args.subject.strip(),
        "text": body_text,
        "html": f"<{len(body_html)} bytes HTML>",
    }

    if args.dry_run:
        print("DRY RUN payload (not sent):")
        print(json.dumps(preview, indent=2))
        return 0

    if provider == "fastmail":
        if not fm_token:
            print("ERROR: FASTMAIL_SEND_TOKEN is required for --provider fastmail.", file=sys.stderr)
            return 2
        res = fastmail_send(
            fm_token,
            args.to.strip(),
            from_addr,
            args.from_name.strip(),
            args.reply_to.strip(),
            args.subject.strip(),
            body_text,
            body_html,
        )
    else:
        if not account_id or not cf_token:
            print("ERROR: CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_EMAIL_TOKEN are required for --provider cloudflare.", file=sys.stderr)
            return 2
        payload = {
            "to": args.to.strip(),
            "from": {"address": from_addr, "name": args.from_name.strip()},
            "reply_to": args.reply_to.strip(),
            "subject": args.subject.strip(),
            "text": body_text,
            "html": body_html,
        }
        res = cf_request("POST", f"/accounts/{account_id}/email/sending/send", cf_token, payload)

    append_sent_record({
        "date_utc": today,
        "timestamp_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
        "provider": provider,
        "to": args.to.strip(),
        "from": from_addr,
        "subject": args.subject.strip(),
        "result": res.get("result", res),
    })
    print(json.dumps(res, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

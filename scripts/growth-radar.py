#!/usr/bin/env python3
"""
Daily autonomous growth, distribution health, and organic mention radar for Vahren.

Checks (all read-only public APIs, zero scraping, zero CAPTCHA bypasses):
  1. GitHub repository metrics (stars, forks, open issues, repo age) + directory
     milestone gate unlocks (e.g., stars >= 50 unlocks awesome-rust; age >= 180d
     unlocks pluja/awesome-privacy).
  2. Open Wave 1 tester issues and GitHub Discussion #1 comments.
  3. Live status of upstream open-source directory Pull Requests.
  4. HTTP 200 health across https://vahren.rall.digital/ SEO/GEO pages and RSS feed.
  5. Recent Hacker News (Algolia API) mentions of Vahren and high-intent organic
     privacy/local-AI threads (last 7 days).

Optional delivery:
  - Always prints Markdown digest to stdout (and appends to GITHUB_STEP_SUMMARY if set).
  - With --email and CLOUDFLARE_EMAIL_TOKEN set, sends the daily digest via
    Cloudflare Email Service from radar@vahren.rall.digital to eric@rall.digital
    (which is a verified destination address and sends free under Workers Free).
"""

import argparse
import datetime as dt
import html
import json
import os
import pathlib
import sys
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
PIPELINE_JSON = ROOT / "launch/OUTREACH-PIPELINE.json"
REPO = "ericrall/vahren"
DEFAULT_ACCOUNT_ID = "1df1deff91f6dfe943d9d202ba747a29"
DEFAULT_FROM = "radar@vahren.rall.digital"
DEFAULT_TO = "eric@rall.digital"

LIVE_URLS = [
    "https://vahren.rall.digital/",
    "https://vahren.rall.digital/security/",
    "https://vahren.rall.digital/blog/",
    "https://vahren.rall.digital/blog/ram-only-ai-and-pinned-weights-in-rust/",
    "https://vahren.rall.digital/robots.txt",
    "https://vahren.rall.digital/sitemap.xml",
    "https://vahren.rall.digital/feed.xml",
    "https://vahren.rall.digital/compare/local-ai-privacy/",
    "https://vahren.rall.digital/compare/encrypted-notes/",
    "https://vahren.rall.digital/use-cases/private-ai-after-heppner/",
    "https://vahren.rall.digital/use-cases/uk-icloud-encryption/",
]

DEFAULT_TRACKED_PRS = [
    {"repo": "serhii-londar/open-source-mac-os-apps", "number": 3093, "label": "open-source-mac-os-apps"},
    {"repo": "jaywcjlove/awesome-mac", "number": 6205, "label": "awesome-mac"},
]


def http_json(url: str, headers: dict | None = None, payload: dict | None = None) -> tuple[int, dict | list | str]:
    req_headers = {"User-Agent": "vahren-growth-radar/1.0 (+https://vahren.rall.digital/)"}
    if headers:
        req_headers.update(headers)
    data = None
    method = "GET"
    if payload is not None:
        data = json.dumps(payload).encode("utf-8")
        req_headers["Content-Type"] = "application/json"
        method = "POST"
    req = urllib.request.Request(url, data=data, headers=req_headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            raw = resp.read().decode("utf-8", errors="replace")
            try:
                return resp.status, json.loads(raw)
            except json.JSONDecodeError:
                return resp.status, raw
    except urllib.error.HTTPError as e:
        raw = e.read().decode("utf-8", errors="replace")
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, raw
    except Exception as e:
        return 0, str(e)


def gh_headers() -> dict:
    h = {"Accept": "application/vnd.github+json"}
    tok = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if tok:
        h["Authorization"] = f"Bearer {tok}"
    return h


def load_tracked_prs() -> list[dict]:
    if PIPELINE_JSON.exists():
        try:
            data = json.loads(PIPELINE_JSON.read_text(encoding="utf-8"))
            prs = data.get("opened_prs", [])
            if prs:
                return prs
        except Exception:
            pass
    return DEFAULT_TRACKED_PRS


def check_repo_and_gates() -> dict:
    status, data = http_json(f"https://api.github.com/repos/{REPO}", headers=gh_headers())
    if status != 200 or not isinstance(data, dict):
        return {"ok": False, "error": f"HTTP {status}: {str(data)[:160]}"}
    created = dt.datetime.fromisoformat(data["created_at"].replace("Z", "+00:00"))
    age_days = (dt.datetime.now(dt.timezone.utc) - created).days
    stars = int(data.get("stargazers_count", 0))
    forks = int(data.get("forks_count", 0))
    open_issues = int(data.get("open_issues_count", 0))
    gates = [
        {
            "target": "rust-unofficial/awesome-rust (61.6k stars)",
            "requirement": "50+ GitHub stars",
            "unlocked": stars >= 50,
            "progress": f"{stars}/50 stars",
        },
        {
            "target": "pluja/awesome-privacy (20.5k stars)",
            "requirement": "180+ days maturity + real users",
            "unlocked": age_days >= 180,
            "progress": f"{age_days}/180 days",
        },
    ]
    return {
        "ok": True,
        "stars": stars,
        "forks": forks,
        "open_issues": open_issues,
        "age_days": age_days,
        "gates": gates,
    }


def check_recent_issues() -> list[dict]:
    since = (dt.datetime.now(dt.timezone.utc) - dt.timedelta(days=7)).strftime("%Y-%m-%dT%H:%M:%SZ")
    url = f"https://api.github.com/repos/{REPO}/issues?state=open&since={since}&per_page=15"
    status, data = http_json(url, headers=gh_headers())
    if status != 200 or not isinstance(data, list):
        return []
    out = []
    for item in data:
        if "pull_request" in item:
            continue
        out.append({
            "number": item.get("number"),
            "title": item.get("title"),
            "url": item.get("html_url"),
            "user": (item.get("user") or {}).get("login"),
            "comments": item.get("comments", 0),
        })
    return out


def check_upstream_prs() -> list[dict]:
    results = []
    for pr in load_tracked_prs():
        repo = pr["repo"]
        num = pr["number"]
        status, data = http_json(f"https://api.github.com/repos/{repo}/pulls/{num}", headers=gh_headers())
        if status == 200 and isinstance(data, dict):
            state = "MERGED" if data.get("merged") else str(data.get("state", "unknown")).upper()
            results.append({
                "label": pr.get("label", repo),
                "url": data.get("html_url", f"https://github.com/{repo}/pull/{num}"),
                "state": state,
                "comments": int(data.get("comments", 0)) + int(data.get("review_comments", 0)),
                "updated_at": str(data.get("updated_at", ""))[:10],
            })
        else:
            results.append({
                "label": pr.get("label", repo),
                "url": f"https://github.com/{repo}/pull/{num}",
                "state": f"ERR_{status}",
                "comments": 0,
                "updated_at": "",
            })
    return results


def check_live_urls() -> list[dict]:
    out = []
    for url in LIVE_URLS:
        req = urllib.request.Request(url, headers={"User-Agent": "vahren-growth-radar/1.0"})
        try:
            with urllib.request.urlopen(req, timeout=15) as resp:
                body = resp.read()
                out.append({"url": url, "status": resp.status, "bytes": len(body)})
        except urllib.error.HTTPError as e:
            out.append({"url": url, "status": e.code, "bytes": 0})
        except Exception:
            out.append({"url": url, "status": 0, "bytes": 0})
    return out


def search_hn(query: str, days: int = 7, limit: int = 5, required_substr: str | None = None) -> list[dict]:
    cutoff = int((dt.datetime.now(dt.timezone.utc) - dt.timedelta(days=days)).timestamp())
    qs = urllib.parse.urlencode({
        "query": query,
        "tags": "(story,ask_hn,show_hn)",
        "numericFilters": f"created_at_i>{cutoff}",
        "hitsPerPage": max(limit * 3, 15),
    })
    status, data = http_json(f"https://hn.algolia.com/api/v1/search_by_date?{qs}")
    if status != 200 or not isinstance(data, dict):
        return []
    hits = []
    for h in data.get("hits", []):
        title = h.get("title") or h.get("story_title") or ""
        if not title:
            continue
        if required_substr:
            haystack = " ".join([
                title,
                str(h.get("url") or ""),
                str(h.get("story_text") or ""),
            ]).lower()
            if required_substr.lower() not in haystack:
                continue
        oid = h.get("objectID")
        hits.append({
            "title": title,
            "points": h.get("points") or 0,
            "comments": h.get("num_comments") or 0,
            "hn_url": f"https://news.ycombinator.com/item?id={oid}",
            "created": str(h.get("created_at", ""))[:10],
        })
        if len(hits) >= limit:
            break
    return hits


def build_report() -> dict:
    now = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    repo = check_repo_and_gates()
    issues = check_recent_issues()
    prs = check_upstream_prs()
    site = check_live_urls()
    hn_vahren = search_hn("vahren", days=30, limit=5, required_substr="vahren")
    hn_topics = (
        search_hn("local llm privacy", days=7, limit=4, required_substr="local")
        + search_hn("Heppner AI", days=14, limit=3, required_substr="heppner")
        + search_hn("Advanced Data Protection UK", days=14, limit=3, required_substr="data protection")
    )
    # Deduplicate HN topic threads by hn_url
    seen = set()
    dedup_topics = []
    for t in hn_topics:
        if t["hn_url"] not in seen:
            seen.add(t["hn_url"])
            dedup_topics.append(t)
    return {
        "generated_at": now,
        "repo": repo,
        "recent_issues": issues,
        "upstream_prs": prs,
        "site_health": site,
        "hn_vahren": hn_vahren,
        "hn_topics": dedup_topics[:8],
    }


def render_markdown(rep: dict) -> str:
    lines = [
        f"# Vahren Daily Growth & Distribution Radar ({rep['generated_at']})",
        "",
    ]
    repo = rep["repo"]
    if repo.get("ok"):
        lines.append("## GitHub Repository & Directory Gate Triggers")
        lines.append(
            f"- **Stars:** {repo['stars']} | **Forks:** {repo['forks']} | "
            f"**Open Issues:** {repo['open_issues']} | **Repo Age:** {repo['age_days']} days"
        )
        for g in repo["gates"]:
            badge = "UNLOCKED - READY FOR PR" if g["unlocked"] else "Waiting"
            lines.append(f"- `{badge}` **{g['target']}** ({g['requirement']}): {g['progress']}")
    else:
        lines.append(f"## GitHub Repository\n- Error fetching repo stats: {repo.get('error')}")

    lines.append("")
    lines.append("## Upstream Directory Pull Requests")
    for pr in rep["upstream_prs"]:
        lines.append(
            f"- **{pr['label']}**: `{pr['state']}` ({pr['comments']} comments, updated {pr['updated_at']}) - {pr['url']}"
        )

    lines.append("")
    lines.append("## Live Site & SEO/GEO Health")
    bad = [s for s in rep["site_health"] if s["status"] != 200]
    if not bad:
        lines.append(f"- All {len(rep['site_health'])} deployed URLs returned HTTP 200 OK.")
    else:
        for s in bad:
            lines.append(f"- ALERT HTTP {s['status']}: {s['url']}")

    lines.append("")
    lines.append("## Open Wave 1 Issues (Last 7 Days)")
    if not rep["recent_issues"]:
        lines.append("- No newly opened issues in the last 7 days.")
    else:
        for i in rep["recent_issues"]:
            lines.append(f"- #{i['number']} ({i['user']}, {i['comments']} comments): {i['title']} - {i['url']}")

    lines.append("")
    lines.append("## Hacker News Direct Mentions (Last 30 Days)")
    if not rep["hn_vahren"]:
        lines.append("- No HN mentions of `vahren` yet.")
    else:
        for h in rep["hn_vahren"]:
            lines.append(f"- [{h['title']}]({h['hn_url']}) ({h['points']} pts, {h['comments']} comments, {h['created']})")

    lines.append("")
    lines.append("## High-Intent Organic Threads on HN (Last 7-14 Days)")
    if not rep["hn_topics"]:
        lines.append("- No recent matching threads.")
    else:
        for h in rep["hn_topics"]:
            lines.append(f"- [{h['title']}]({h['hn_url']}) ({h['points']} pts, {h['comments']} comments, {h['created']})")

    return "\n".join(lines) + "\n"


def send_email_digest(md_text: str, to_addr: str, from_addr: str, account_id: str, token: str) -> tuple[int, object]:
    today = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d")
    subject = f"Vahren Growth Radar ({today})"
    html_body = (
        "<div style=\"font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;"
        "font-size:14px;color:#1f1c18;max-width:680px;line-height:1.55;\">"
        f"<pre style=\"white-space:pre-wrap;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;\">{html.escape(md_text)}</pre>"
        "</div>"
    )
    payload = {
        "from": {"address": from_addr, "name": "Vahren Growth Radar"},
        "to": [to_addr],
        "reply_to": to_addr,
        "subject": subject,
        "text": md_text,
        "html": html_body,
    }
    return http_json(
        f"https://api.cloudflare.com/client/v4/accounts/{account_id}/email/sending/send",
        headers={"Authorization": f"Bearer {token}"},
        payload=payload,
    )


def main() -> int:
    ap = argparse.ArgumentParser(description="Daily Vahren growth, PR, site, and organic mention radar.")
    ap.add_argument("--json", action="store_true", help="Emit JSON instead of Markdown")
    ap.add_argument("--email", action="store_true", help="Email digest via Cloudflare Email Service when CLOUDFLARE_EMAIL_TOKEN is set")
    ap.add_argument("--to", default=DEFAULT_TO, help=f"Recipient address (default: {DEFAULT_TO})")
    ap.add_argument("--from-addr", default=DEFAULT_FROM, help=f"Sender address (default: {DEFAULT_FROM})")
    ap.add_argument("--dry-run", action="store_true", help="Do not send email even if --email is set")
    args = ap.parse_args()

    rep = build_report()
    md = render_markdown(rep)

    if args.json:
        print(json.dumps(rep, indent=2))
    else:
        print(md)

    summary_path = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary_path:
        with open(summary_path, "a", encoding="utf-8") as f:
            f.write(md)

    if args.email:
        token = os.environ.get("CLOUDFLARE_EMAIL_TOKEN") or os.environ.get("CLOUDFLARE_API_TOKEN")
        account_id = os.environ.get("CLOUDFLARE_ACCOUNT_ID", DEFAULT_ACCOUNT_ID)
        if args.dry_run:
            print(f"[dry-run] Would email digest from {args.from_addr} to {args.to}", file=sys.stderr)
        elif not token:
            print("[skip] CLOUDFLARE_EMAIL_TOKEN not set; skipping email digest.", file=sys.stderr)
        else:
            code, resp = send_email_digest(md, args.to, args.from_addr, account_id, token)
            if code == 200 and isinstance(resp, dict) and resp.get("success"):
                print(f"[ok] Sent daily radar email to {args.to}", file=sys.stderr)
            else:
                print(f"[warn] Email digest skipped/failed (HTTP {code}): {str(resp)[:240]}", file=sys.stderr)

    bad_urls = [s for s in rep["site_health"] if s["status"] != 200]
    return 1 if bad_urls else 0


if __name__ == "__main__":
    raise SystemExit(main())

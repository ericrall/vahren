#!/usr/bin/env python3
"""Verify site/ and prototype/ stay synced with the latest Mac + iOS releases and copy rules."""

import json
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent

DEPLOYED_HTML = [
    ROOT / "site/index.html",
    ROOT / "site/media/index.html",
    ROOT / "site/security/index.html",
    ROOT / "site/blog/index.html",
    ROOT / "site/blog/ram-only-ai-and-pinned-weights-in-rust/index.html",
    ROOT / "site/guide/index.html",
    ROOT / "site/privacy/index.html",
    ROOT / "site/compare/local-ai-privacy/index.html",
    ROOT / "site/compare/encrypted-notes/index.html",
    ROOT / "site/use-cases/private-ai-after-heppner/index.html",
    ROOT / "site/use-cases/uk-icloud-encryption/index.html",
    ROOT / "prototype/vahren-prototype.html",
]

FORBIDDEN_PATTERNS = [
    ("em dash", re.compile(r"—|&mdash;", re.IGNORECASE)),
    ("banned term", re.compile(
        r"\b(PQ-KVAC|calm|thoughts|fortress|uncrackable|unhackable|gentle|gently|quiet|quietly|serene|soothing|peaceful)\b|quiet room|proximity SDK|Companion SDK",
        re.IGNORECASE,
    )),
    ("external script/stylesheet/tracker", re.compile(
        r"<script[^>]+src=[\"']https?://|<link[^>]+rel=[\"'](?:stylesheet|preconnect|preload|dns-prefetch)[\"'][^>]+href=[\"']https?://|google-analytics|googletagmanager|plausible\.io|segment\.com|mixpanel",
        re.IGNORECASE,
    )),
]


def read_versions() -> tuple[str, str]:
    tauri_cfg = json.loads((ROOT / "vahren-app/src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
    mac_ver = tauri_cfg["version"].strip()

    ios_yml = (ROOT / "vahren-ios/project.yml").read_text(encoding="utf-8")
    m = re.search(r'MARKETING_VERSION:\s*"([^"]+)"', ios_yml)
    if not m:
        raise RuntimeError("Could not parse MARKETING_VERSION from vahren-ios/project.yml")
    ios_ver = m.group(1).strip()
    return mac_ver, ios_ver


def main() -> int:
    mac_ver, ios_ver = read_versions()
    errors: list[str] = []

    index_html = (ROOT / "site/index.html").read_text(encoding="utf-8")
    guide_html = (ROOT / "site/guide/index.html").read_text(encoding="utf-8")

    expected_dmg = f"https://github.com/ericrall/vahren/releases/download/v{mac_ver}/Vahren-v{mac_ver}-macos-arm64.dmg"
    expected_tag = f"https://github.com/ericrall/vahren/releases/tag/v{mac_ver}"

    if f"v{mac_ver}" not in index_html:
        errors.append(f"site/index.html is missing Mac version v{mac_ver}")
    if expected_dmg not in index_html:
        errors.append(f"site/index.html is missing latest DMG URL: {expected_dmg}")
    if expected_tag not in index_html:
        errors.append(f"site/index.html is missing latest release URL: {expected_tag}")
    if f"v{ios_ver}" not in index_html:
        errors.append(f"site/index.html is missing iOS version v{ios_ver}")

    if f"v{mac_ver}" not in guide_html:
        errors.append(f"site/guide/index.html is missing Mac version v{mac_ver}")
    if f"v{ios_ver}" not in guide_html:
        errors.append(f"site/guide/index.html is missing iOS version v{ios_ver}")

    security_path = ROOT / "site/security/index.html"
    if security_path.exists():
        sec_html = security_path.read_text(encoding="utf-8")
        if f"v{mac_ver}" not in sec_html:
            errors.append(f"site/security/index.html is missing Mac version v{mac_ver}")
        if f"v{ios_ver}" not in sec_html:
            errors.append(f"site/security/index.html is missing iOS version v{ios_ver}")

    for asset_rel in [
        "site/og-card.png",
        "site/robots.txt",
        "site/sitemap.xml",
        "site/feed.xml",
        "site/assets/vahren-chat-paper.png",
        "site/assets/vahren-ephemeral-dark.png",
        "site/assets/vahren-backup-paper.png",
    ]:
        if not (ROOT / asset_rel).is_file():
            errors.append(f"Missing required site visual asset: {asset_rel}")

    appcast_path = ROOT / "site/appcast.xml"
    if not appcast_path.exists():
        errors.append("site/appcast.xml is missing")
    else:
        appcast_text = appcast_path.read_text(encoding="utf-8")
        try:
            ET.fromstring(appcast_text)
        except ET.ParseError as exc:
            errors.append(f"site/appcast.xml invalid XML: {exc}")
        expected_zip = f"https://github.com/ericrall/vahren/releases/download/v{mac_ver}/Vahren-v{mac_ver}-macos-arm64.zip"
        if f"<sparkle:shortVersionString>{mac_ver}</sparkle:shortVersionString>" not in appcast_text:
            errors.append(f"site/appcast.xml is missing shortVersionString {mac_ver}")
        if expected_zip not in appcast_text:
            errors.append(f"site/appcast.xml is missing latest Sparkle ZIP URL: {expected_zip}")
        if 'sparkle:edSignature="' not in appcast_text:
            errors.append("site/appcast.xml is missing sparkle:edSignature")

    for path in DEPLOYED_HTML:
        rel = path.relative_to(ROOT)
        if not path.exists():
            errors.append(f"Missing deployed file: {rel}")
            continue
        for lineno, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            for label, pat in FORBIDDEN_PATTERNS:
                m = pat.search(line)
                if m:
                    errors.append(f"{rel}:{lineno}: {label} ({m.group(0)!r})")

    if errors:
        print(f"Site sync check FAILED (Mac v{mac_ver}, iOS v{ios_ver}):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print(f"Site sync OK: Mac v{mac_ver}, iOS v{ios_ver}, {len(DEPLOYED_HTML)} deployed pages verified clean.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

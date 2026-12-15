#!/usr/bin/env python3
"""Sign a notarized Vahren macOS .zip update archive with Sparkle EdDSA and write site/appcast.xml."""

import argparse
import datetime
import email.utils
import pathlib
import re
import subprocess
import sys
import xml.sax.saxutils as saxutils

ROOT = pathlib.Path(__file__).resolve().parent.parent
SPARKLE_SIGN = ROOT / "vahren-app/.sparkle-cache/2.11.0/bin/sign_update"
DEFAULT_ACCOUNT = "digital.rall.vahren"


def sign_archive(zip_path: pathlib.Path, account: str) -> tuple[str, int]:
    if not SPARKLE_SIGN.exists():
        raise SystemExit(f"Sparkle sign_update not found at {SPARKLE_SIGN}; run bundle-macos.sh first.")
    out = subprocess.check_output(
        [str(SPARKLE_SIGN), "--account", account, str(zip_path)],
        text=True,
    ).strip()
    sig_m = re.search(r'sparkle:edSignature="([^"]+)"', out)
    len_m = re.search(r'length="(\d+)"', out)
    if not sig_m or not len_m:
        raise SystemExit(f"Unexpected sign_update output: {out!r}")
    return sig_m.group(1), int(len_m.group(1))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True, help="Short marketing version, e.g. 0.8.0")
    parser.add_argument("--build", required=True, help="CFBundleVersion build number, e.g. 8")
    parser.add_argument("--zip", required=True, help="Path to notarized Vahren-vX.Y.Z-macos-arm64.zip")
    parser.add_argument("--summary", required=True, help="Plain-English release summary bullet items separated by ';'")
    parser.add_argument("--critical", action="store_true", help="Mark release as <sparkle:criticalUpdate/>")
    parser.add_argument("--account", default=DEFAULT_ACCOUNT, help="Keychain account for Sparkle EdDSA key")
    args = parser.parse_args()

    zip_path = pathlib.Path(args.zip).resolve()
    if not zip_path.exists():
        raise SystemExit(f"ZIP archive not found: {zip_path}")

    ed_sig, length = sign_archive(zip_path, args.account)
    pub_date = email.utils.format_datetime(datetime.datetime.now(datetime.timezone.utc))
    download_url = (
        f"https://github.com/ericrall/vahren/releases/download/v{args.version}/{zip_path.name}"
    )
    notes_url = f"https://github.com/ericrall/vahren/releases/tag/v{args.version}"

    bullets = [b.strip() for b in args.summary.split(";") if b.strip()]
    bullets_html = "".join(f"<li>{saxutils.escape(b)}</li>" for b in bullets)
    critical_xml = (
        "\n      <sparkle:criticalUpdate />\n      <sparkle:tags><sparkle:criticalUpdate /></sparkle:tags>"
        if args.critical
        else ""
    )

    xml = f"""<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <channel>
    <title>Vahren for macOS Updates</title>
    <link>https://vahren.rall.digital/</link>
    <description>EdDSA-signed, Apple-notarized Vahren macOS releases with zero telemetry.</description>
    <language>en</language>
    <item>
      <title>Vahren v{saxutils.escape(args.version)}</title>
      <link>{saxutils.escape(notes_url)}</link>
      <pubDate>{pub_date}</pubDate>
      <sparkle:version>{saxutils.escape(str(args.build))}</sparkle:version>
      <sparkle:shortVersionString>{saxutils.escape(args.version)}</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>13.0</sparkle:minimumSystemVersion>{critical_xml}
      <sparkle:fullReleaseNotesLink>{saxutils.escape(notes_url)}</sparkle:fullReleaseNotesLink>
      <description><![CDATA[
        <h3>Vahren v{saxutils.escape(args.version)}</h3>
        <ul>{bullets_html}</ul>
        <p><a href="{saxutils.escape(notes_url)}">Full release notes &amp; SHA-256 checksums</a></p>
      ]]></description>
      <enclosure
        url="{saxutils.escape(download_url)}"
        length="{length}"
        type="application/octet-stream"
        sparkle:edSignature="{ed_sig}" />
    </item>
  </channel>
</rss>
"""

    appcast_path = ROOT / "site/appcast.xml"
    appcast_path.write_text(xml, encoding="utf-8")

    # Verify enclosure signature and sign the appcast XML feed itself (Sparkle 2.9+ feed signing)
    subprocess.check_call(
        [str(SPARKLE_SIGN), "--account", args.account, "--verify", str(zip_path), ed_sig]
    )
    subprocess.check_call(
        [str(SPARKLE_SIGN), "--account", args.account, "--disable-signing-warning", str(appcast_path)]
    )
    subprocess.check_call(
        [str(SPARKLE_SIGN), "--account", args.account, "--verify", str(appcast_path)]
    )
    print(f"Wrote & verified signed {appcast_path} (v{args.version} build {args.build}, critical={args.critical}, len={length})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

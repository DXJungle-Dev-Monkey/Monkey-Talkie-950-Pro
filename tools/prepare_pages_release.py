#!/usr/bin/env python3
"""Package the latest two stable FFW releases for GitHub Pages."""

import hashlib
import json
import os
import re
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs" / "releases"
OWNER_REPO = "DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro"
RELEASES_API = f"https://api.github.com/repos/{OWNER_REPO}/releases?per_page=100"
TAG = re.compile(r"^monkey-v(0|[1-9]\\d*)\\.(0|[1-9]\\d*)\\.(0|[1-9]\\d*)$")
# Temporarily keep the 2026-12-16 release out of the web flasher while its update
# procedure is investigated. The release remains available on GitHub.
WITHDRAWN_RELEASE_TAGS = {"monkey-v1.0.5"}
FORMAT = "dxjungle-monkey-talkie-release-1"


def get_bytes(url):
    headers = {"Accept": "application/vnd.github+json", "User-Agent": "DX-Jungle-Web-Flasher"}
    token = os.environ.get("GH_TOKEN")
    if token and url.startswith("https://api.github.com/"):
        headers["Authorization"] = f"Bearer {token}"
    request = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(request, timeout=60) as response:
        return response.read()


def digest_matches(expected, data, label):
    actual = hashlib.sha256(data).hexdigest()
    expected = (expected or "").removeprefix("sha256:").lower()
    if not re.fullmatch(r"[0-9a-f]{64}", expected) or actual != expected:
        raise SystemExit(f"{label} SHA-256 does not match GitHub release metadata.")
    return actual


def stable_release(release):
    return (
        release.get("draft") is False
        and release.get("prerelease") is False
        and TAG.fullmatch(release.get("tag_name", "")) is not None
    )


def package_stable(release):
    match = TAG.fullmatch(release["tag_name"])
    assets = release.get("assets", [])
    metadata_asset = next((asset for asset in assets if asset.get("name") == "release-metadata.json"), None)
    firmware_asset = next((asset for asset in assets if asset.get("name", "").startswith("MonkeyTalkie950Pro-v") and asset.get("name", "").endswith(".ffw")), None)
    if not metadata_asset or not firmware_asset:
        raise SystemExit(f"Stable release {release['tag_name']} is missing its metadata or FFW asset.")

    metadata_bytes = get_bytes(metadata_asset["browser_download_url"])
    digest_matches(metadata_asset.get("digest"), metadata_bytes, "Release metadata")
    metadata = json.loads(metadata_bytes)
    expected_version = ".".join(match.groups())
    if metadata.get("format") != FORMAT or metadata.get("monkey_talkie_version") != expected_version:
        raise SystemExit(f"Release metadata for {release['tag_name']} does not match its tag.")
    if metadata.get("firmware", {}).get("file") != firmware_asset["name"]:
        raise SystemExit(f"Release firmware filename for {release['tag_name']} does not match its metadata.")

    firmware_bytes = get_bytes(firmware_asset["browser_download_url"])
    firmware_digest = digest_matches(firmware_asset.get("digest"), firmware_bytes, "Firmware")
    if firmware_digest != metadata["firmware"].get("sha256", "").lower():
        raise SystemExit(f"Firmware SHA-256 for {release['tag_name']} does not match its metadata.")

    folder = OUT / release["tag_name"]
    folder.mkdir(parents=True, exist_ok=True)
    (folder / firmware_asset["name"]).write_bytes(firmware_bytes)
    (folder / "release-metadata.json").write_bytes(metadata_bytes)
    stable = {
        "name": release.get("name"),
        "tag_name": release["tag_name"],
        "draft": False,
        "prerelease": False,
        "published_at": release.get("published_at"),
        "body": release.get("body", ""),
        "assets": [{"name": metadata_asset["name"]}, {"name": firmware_asset["name"]}],
    }
    return {
        "release": stable,
        "metadata_url": f"./releases/{release['tag_name']}/release-metadata.json",
        "firmware": {
            "name": firmware_asset["name"],
            "digest": firmware_asset["digest"],
            "url": f"./releases/{release['tag_name']}/{firmware_asset['name']}",
        },
        "metadata_sha256": metadata_asset["digest"],
    }


def main():
    releases = json.loads(get_bytes(RELEASES_API))
    candidates = [
        release for release in releases
        if stable_release(release) and release.get("tag_name") not in WITHDRAWN_RELEASE_TAGS
    ]
    candidates.sort(key=lambda release: tuple(map(int, TAG.fullmatch(release["tag_name"]).groups())), reverse=True)
    if not candidates:
        raise SystemExit("No published stable Monkey Talkie release was found.")

    stable_rows = [package_stable(release) for release in candidates[:2]]
    latest = stable_rows[0]
    catalog = {
        "release": latest["release"],
        "metadata_url": latest["metadata_url"],
        "firmware": latest["firmware"],
        "metadata_sha256": latest["metadata_sha256"],
        "releases": stable_rows,
    }
    (OUT / "latest.json").write_text(json.dumps(catalog, indent=2) + "\\n", encoding="utf-8")

    (OUT / "test-build.json").unlink(missing_ok=True)
    print(f"Packaged {len(stable_rows)} stable Monkey Talkie releases for Pages.")


if __name__ == "__main__":
    main()

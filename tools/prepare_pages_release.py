#!/usr/bin/env python3
"""Package the two newest stable FFW releases for same-origin use by GitHub Pages."""

import hashlib
import json
import os
import re
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs" / "releases"
API = "https://api.github.com/repos/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/releases?per_page=100"
TAG = re.compile(r"^monkey-v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")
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


def package_release(release):
    match = TAG.fullmatch(release.get("tag_name", ""))
    if release.get("draft") is not False or release.get("prerelease") is not False or not match:
        raise SystemExit(f"{release.get('tag_name', 'Unknown release')} is not a published stable Monkey Talkie release.")

    assets = release.get("assets", [])
    metadata_asset = next((asset for asset in assets if asset.get("name") == "release-metadata.json"), None)
    firmware_asset = next((asset for asset in assets if asset.get("name", "").startswith("MonkeyTalkie950Pro-v") and asset.get("name", "").endswith(".ffw")), None)
    if not metadata_asset or not firmware_asset:
        raise SystemExit(f"{release['tag_name']} is missing its metadata or FFW asset.")

    metadata_bytes = get_bytes(metadata_asset["browser_download_url"])
    digest_matches(metadata_asset.get("digest"), metadata_bytes, "Release metadata")
    metadata = json.loads(metadata_bytes)
    expected_version = ".".join(match.groups())
    if metadata.get("format") != FORMAT or metadata.get("monkey_talkie_version") != expected_version:
        raise SystemExit(f"{release['tag_name']} metadata format or Monkey Talkie version does not match its tag.")
    if metadata.get("firmware", {}).get("file") != firmware_asset["name"]:
        raise SystemExit(f"{release['tag_name']} firmware filename does not match its metadata.")

    firmware_bytes = get_bytes(firmware_asset["browser_download_url"])
    firmware_digest = digest_matches(firmware_asset.get("digest"), firmware_bytes, "Firmware")
    if firmware_digest != metadata["firmware"].get("sha256", "").lower():
        raise SystemExit(f"{release['tag_name']} firmware SHA-256 does not match its release metadata.")

    metadata_name = f"release-metadata-{expected_version}.json"
    (OUT / firmware_asset["name"]).write_bytes(firmware_bytes)
    (OUT / metadata_name).write_bytes(metadata_bytes)
    return {
        "release": {
            "name": release.get("name"), "tag_name": release["tag_name"],
            "draft": False, "prerelease": False,
            "published_at": release.get("published_at"), "body": release.get("body", ""),
            "assets": [{"name": metadata_asset["name"]}, {"name": firmware_asset["name"]}],
        },
        "metadata_url": f"./releases/{metadata_name}",
        "metadata_sha256": metadata_asset["digest"],
        "firmware": {"name": firmware_asset["name"], "digest": firmware_asset["digest"], "url": f"./releases/{firmware_asset['name']}"},
    }


def main():
    releases = json.loads(get_bytes(API))
    stable = []
    for release in releases:
        match = TAG.fullmatch(release.get("tag_name", ""))
        if release.get("draft") is False and release.get("prerelease") is False and match:
            stable.append((tuple(map(int, match.groups())), release))
    stable.sort(key=lambda item: item[0], reverse=True)
    selected = [release for _, release in stable[:2]]
    if not selected:
        raise SystemExit("No published stable Monkey Talkie releases were found.")

    OUT.mkdir(parents=True, exist_ok=True)
    packaged = [package_release(release) for release in selected]
    (OUT / "latest.json").write_text(json.dumps({"releases": packaged}, indent=2) + "\n", encoding="utf-8")
    print("Packaged " + ", ".join(item["release"]["tag_name"] for item in packaged) + " for Pages.")


if __name__ == "__main__":
    main()

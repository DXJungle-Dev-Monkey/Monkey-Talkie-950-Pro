#!/usr/bin/env python3
"""Package the web flasher firmware for GitHub Pages.

The catalogue offers the JL1 Chat Edition prereleases pinned in
JL1_CATALOGUE below (tagged monkey-jl1-vMAJOR.MINOR.PATCH, edition jl1,
channel stable-test), each verified against GitHub's SHA-256 asset digests
and its release metadata. Exactly one pinned version is the default and is
preselected in the web flasher; the others are explicit extra choices.
Versions are added and the default is moved deliberately by editing
JL1_CATALOGUE, never automatically when a new prerelease appears. A pinned
non-default version that is not published yet is left out with a warning;
a missing default fails closed. The old pinned stable build (v1.0.5) was
removed from the flasher choice on 25 December 2026 as strongly outdated;
its GitHub release itself is untouched.
"""

import hashlib
import json
import os
import re
import shutil
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs" / "releases"
API = "https://api.github.com/repos/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/releases"
FORMAT = "dxjungle-monkey-talkie-release-1"

EDITIONS = {
    "jl1": {
        "tag": re.compile(r"^monkey-jl1-v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$"),
        "prerelease": True,
        "channel": "stable-test",
        "firmware_prefix": "MonkeyTalkie950Pro-JL1-v",
        "dir": "jl1",
    },
}

# The JL1 Chat Edition versions the flasher offers, in display order.
# Exactly one entry is the default (preselected). Add a version here only
# once its monkey-jl1-vX.Y.Z prerelease is published with verified assets,
# and move "default" only as a deliberate decision.
JL1_CATALOGUE = (
    {"version": "1.0.21", "default": True, "label": "JL1 Chat Edition v1.0.21 (default, Ferrite 0.9.20)"},
    {"version": "1.0.20", "default": False, "label": "JL1 Chat Edition v1.0.20 (previous)"},
)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def get_bytes(url):
    headers = {"Accept": "application/vnd.github+json", "User-Agent": "DX-Jungle-Web-Flasher"}
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if token and url.startswith("https://api.github.com/"):
        headers["Authorization"] = f"Bearer {token}"
    request = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(request, timeout=60) as response:
        return response.read()


def digest_matches(expected, data, label):
    actual = sha256(data)
    expected = (expected or "").removeprefix("sha256:").lower()
    if not re.fullmatch(r"[0-9a-f]{64}", expected) or actual != expected:
        raise SystemExit(f"{label} SHA-256 does not match GitHub release metadata.")
    return actual


def check_release(release, edition):
    """Return the version string when `release` is a published release of `edition`, else None."""
    spec = EDITIONS[edition]
    match = spec["tag"].fullmatch(release.get("tag_name", ""))
    if release.get("draft") is not False or release.get("prerelease") is not spec["prerelease"] or not match:
        return None
    return ".".join(match.groups())


def package(release, edition, label=None, default=False):
    """Verify one edition release and write its FFW + metadata under docs/releases/.

    Returns the catalogue entry for the web flasher.
    """
    spec = EDITIONS[edition]
    version = check_release(release, edition)
    if version is None:
        raise SystemExit(f"Release {release.get('tag_name')!r} is not a published {edition} Monkey Talkie release.")

    assets = release.get("assets", [])
    metadata_asset = next((asset for asset in assets if asset.get("name") == "release-metadata.json"), None)
    firmware_asset = next((asset for asset in assets if asset.get("name", "").startswith(spec["firmware_prefix"]) and asset.get("name", "").endswith(".ffw")), None)
    if not metadata_asset or not firmware_asset:
        raise SystemExit(f"{edition} release is missing its metadata or FFW asset.")

    metadata_bytes = get_bytes(metadata_asset["browser_download_url"])
    metadata_digest = digest_matches(metadata_asset.get("digest"), metadata_bytes, "Release metadata")
    metadata = json.loads(metadata_bytes)
    if metadata.get("format") != FORMAT or metadata.get("monkey_talkie_version") != version:
        raise SystemExit("Release metadata format or Monkey Talkie version does not match the release tag.")
    # The metadata must name this edition and channel exactly; legacy
    # metadata without edition fields (the retired stable build) is refused.
    if metadata.get("edition") != edition or metadata.get("channel") != spec["channel"]:
        raise SystemExit("Release metadata edition/channel does not match the release tag.")
    if metadata.get("firmware", {}).get("file") != firmware_asset["name"]:
        raise SystemExit("Release firmware filename does not match its metadata.")

    firmware_bytes = get_bytes(firmware_asset["browser_download_url"])
    firmware_digest = digest_matches(firmware_asset.get("digest"), firmware_bytes, "Firmware")
    if firmware_digest != metadata["firmware"].get("sha256", "").lower():
        raise SystemExit("Firmware SHA-256 does not match the release metadata.")

    # One directory per version: two catalogue versions each ship a
    # release-metadata.json, which would collide in a shared directory.
    out_dir = OUT / spec["dir"] / f"v{version}"
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / firmware_asset["name"]).write_bytes(firmware_bytes)
    (out_dir / "release-metadata.json").write_bytes(metadata_bytes)
    prefix = f"./releases/{spec['dir']}/v{version}/"
    print(f"Packaged {release['tag_name']} ({edition}) for Pages; FFW SHA-256 {firmware_digest}")
    return {
        "edition": edition,
        "version": version,
        "label": label,
        "default": default,
        "channel": spec["channel"],
        "release": {
            "name": release.get("name"), "tag_name": release["tag_name"],
            "draft": False, "prerelease": spec["prerelease"],
            "published_at": release.get("published_at"), "body": release.get("body", ""),
            "assets": [{"name": metadata_asset["name"]}, {"name": firmware_asset["name"]}],
        },
        "metadata_url": f"{prefix}release-metadata.json",
        "firmware": {"name": firmware_asset["name"], "digest": firmware_asset["digest"], "url": f"{prefix}{firmware_asset['name']}"},
        "metadata_sha256": metadata_digest,
    }


def catalogue_releases(releases, catalogue=JL1_CATALOGUE):
    """Pair each pinned catalogue entry with its published release.

    Returns [(catalogue_entry, release)] in catalogue order. Unlisted
    releases (including newer prereleases) are ignored. A pinned
    non-default version that is not published yet is skipped with a
    warning so the catalogue keeps working; a missing default, or a
    catalogue without exactly one default, fails closed.
    """
    if sum(1 for item in catalogue if item.get("default")) != 1:
        raise SystemExit("JL1_CATALOGUE must mark exactly one version as default.")
    by_version = {}
    for release in releases:
        version = check_release(release, "jl1")
        if version:
            by_version[version] = release
    selected = []
    for item in catalogue:
        release = by_version.get(item["version"])
        if release is None:
            if item["default"]:
                raise SystemExit(
                    f"Default JL1 Chat Edition v{item['version']} is not published; "
                    "refusing to package a catalogue without it.")
            print(f"JL1 Chat Edition v{item['version']} is not published yet; "
                  "leaving it out of the catalogue.")
            continue
        selected.append((item, release))
    return selected


def main():
    if len(sys.argv) != 1:
        raise SystemExit("No arguments: the catalogue is the JL1_CATALOGUE versions only.")

    selected = catalogue_releases(json.loads(get_bytes(f"{API}?per_page=100")))

    if OUT.exists():
        for item in OUT.iterdir():
            if item.is_dir() and not item.is_symlink():
                shutil.rmtree(item)
            else:
                item.unlink()
    OUT.mkdir(parents=True, exist_ok=True)

    editions = [package(release, "jl1", label=item["label"], default=item["default"])
                for item, release in selected]
    default = next(entry for entry in editions if entry["default"])

    # Top-level fields keep the original single-release catalogue shape for
    # older cached flasher pages and mirror the default entry, so a cached
    # page keeps offering the default; "editions" holds every pinned
    # version and the flasher preselects the one marked default.
    catalogue = dict(default)
    catalogue["editions"] = editions
    catalogue["default_tag"] = default["release"]["tag_name"]
    (OUT / "latest.json").write_text(json.dumps(catalogue, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()

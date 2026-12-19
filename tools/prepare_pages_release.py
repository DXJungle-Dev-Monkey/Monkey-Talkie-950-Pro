#!/usr/bin/env python3
"""Package the web flasher firmware for GitHub Pages.

The stable edition is the one explicitly pinned, radio-tested build in
release/webflash-testbuild.json, downloaded as an Actions artifact by the
Pages workflow and verified against the pin before packaging. The JL1
Edition stable test build, when published, is packaged alongside it: it is a
published prerelease tagged monkey-jl1-vMAJOR.MINOR.PATCH, verified against
GitHub's SHA-256 asset digests and its release metadata. A prerelease never
becomes /releases/latest, so the JL1 Edition never replaces stable. When no
JL1 Edition prerelease is published yet, only the pinned build is packaged.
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
PIN_PATH = ROOT / "release" / "webflash-testbuild.json"
API = "https://api.github.com/repos/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/releases"
FORMAT = "dxjungle-monkey-talkie-release-1"

EDITIONS = {
    "stable": {
        "tag": re.compile(r"^monkey-v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$"),
        "prerelease": False,
        "channel": "stable",
        "firmware_prefix": "MonkeyTalkie950Pro-v",
        "dir": "",
    },
    "jl1": {
        "tag": re.compile(r"^monkey-jl1-v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$"),
        "prerelease": True,
        "channel": "stable-test",
        "firmware_prefix": "MonkeyTalkie950Pro-JL1-v",
        "dir": "jl1",
    },
}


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


def package(release, edition):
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
    # Metadata written before editions existed has no edition fields; that is
    # the stable edition. Anything else must name this edition and channel.
    if metadata.get("edition", "stable") != edition or metadata.get("channel", "stable") != spec["channel"]:
        raise SystemExit("Release metadata edition/channel does not match the release tag.")
    if metadata.get("firmware", {}).get("file") != firmware_asset["name"]:
        raise SystemExit("Release firmware filename does not match its metadata.")

    firmware_bytes = get_bytes(firmware_asset["browser_download_url"])
    firmware_digest = digest_matches(firmware_asset.get("digest"), firmware_bytes, "Firmware")
    if firmware_digest != metadata["firmware"].get("sha256", "").lower():
        raise SystemExit("Firmware SHA-256 does not match the release metadata.")

    out_dir = OUT / spec["dir"] if spec["dir"] else OUT
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / firmware_asset["name"]).write_bytes(firmware_bytes)
    (out_dir / "release-metadata.json").write_bytes(metadata_bytes)
    prefix = f"./releases/{spec['dir']}/" if spec["dir"] else "./releases/"
    print(f"Packaged {release['tag_name']} ({edition}) for Pages; FFW SHA-256 {firmware_digest}")
    return {
        "edition": edition,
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


def newest_jl1_release(releases):
    """The highest-version published JL1 Edition prerelease, or None."""
    candidates = []
    for release in releases:
        version = check_release(release, "jl1")
        if version:
            candidates.append((tuple(int(part) for part in version.split(".")), release))
    return max(candidates, key=lambda item: item[0])[1] if candidates else None


def package_pinned(artifact_dir):
    """Verify the pinned tested build against release/webflash-testbuild.json
    and write it as the stable edition. Returns its catalogue entry."""
    pin = json.loads(PIN_PATH.read_text(encoding="utf-8"))
    metadata_path = artifact_dir / "development-metadata.json"
    sums_path = artifact_dir / "SHA256SUMS"
    firmware_path = artifact_dir / pin["firmware_file"]
    for path in (metadata_path, sums_path, firmware_path):
        if not path.is_file():
            raise SystemExit(f"Pinned artifact is missing {path.name}.")

    metadata_bytes = metadata_path.read_bytes()
    metadata = json.loads(metadata_bytes)
    firmware_bytes = firmware_path.read_bytes()
    actual_digest = sha256(firmware_bytes)
    expected_digest = pin["firmware_sha256"].lower()
    if not re.fullmatch(r"[0-9a-f]{64}", expected_digest) or actual_digest != expected_digest:
        raise SystemExit("Pinned FFW SHA-256 does not match the reviewed pin.")
    if metadata.get("format") != FORMAT:
        raise SystemExit("Pinned artifact metadata has an unsupported format.")
    if metadata.get("commit") != pin["commit"]:
        raise SystemExit("Pinned artifact commit does not match the reviewed pin.")
    if metadata.get("monkey_talkie_version") != pin["monkey_talkie_version"]:
        raise SystemExit("Pinned artifact Monkey Talkie version does not match the reviewed pin.")
    if metadata.get("ferrite_base_version") != pin["ferrite_base_version"]:
        raise SystemExit("Pinned artifact Ferrite version does not match the reviewed pin.")
    if metadata.get("firmware", {}).get("file") != pin["firmware_file"]:
        raise SystemExit("Pinned artifact filename does not match its metadata.")
    if metadata.get("firmware", {}).get("sha256", "").lower() != actual_digest:
        raise SystemExit("Pinned FFW SHA-256 does not match its build metadata.")

    sums = sums_path.read_text(encoding="utf-8")
    if not re.search(rf"^{actual_digest}  {re.escape(pin['firmware_file'])}$", sums, re.MULTILINE):
        raise SystemExit("Pinned FFW SHA-256 does not match SHA256SUMS.")

    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / pin["firmware_file"]).write_bytes(firmware_bytes)
    (OUT / "release-metadata.json").write_bytes(metadata_bytes)

    tag = f"monkey-v{pin['monkey_talkie_version']}"
    release = {
        "name": f"Monkey Talkie v{pin['monkey_talkie_version']} — getest",
        "tag_name": tag,
        "draft": False,
        "prerelease": False,
        "published_at": metadata.get("release_date_utc"),
        "body": "Vastgepinde stable build. Deze exacte, unsigned build is op de radio getest. SHA-256 en FFW-inhoud worden vóór het flashen gecontroleerd.",
        "assets": [
            {"name": "release-metadata.json"},
            {"name": pin["firmware_file"], "digest": f"sha256:{actual_digest}"},
        ],
    }
    print(f"Packaged pinned {tag} from Actions run {pin['run_id']}; FFW SHA-256 {actual_digest}")
    return {
        "edition": "stable",
        "channel": "stable",
        "release": release,
        "metadata_url": "./releases/release-metadata.json",
        "firmware": {
            "name": pin["firmware_file"],
            "digest": f"sha256:{actual_digest}",
            "url": f"./releases/{pin['firmware_file']}",
        },
        "metadata_sha256": sha256(metadata_bytes),
    }


def main():
    if len(sys.argv) != 2:
        raise SystemExit("Pass the directory containing the downloaded Actions artifact.")
    artifact_dir = Path(sys.argv[1]).resolve()

    if OUT.exists():
        for item in OUT.iterdir():
            if item.is_dir() and not item.is_symlink():
                shutil.rmtree(item)
            else:
                item.unlink()
    OUT.mkdir(parents=True, exist_ok=True)

    editions = [package_pinned(artifact_dir)]

    jl1 = newest_jl1_release(json.loads(get_bytes(f"{API}?per_page=100")))
    if jl1:
        editions.append(package(jl1, "jl1"))
    else:
        print("No JL1 Edition prerelease published yet; packaging the pinned build only.")

    # Top-level fields keep the original single-release catalogue shape for
    # older cached flasher pages; "editions" is the full list, stable first.
    catalogue = dict(editions[0])
    catalogue["editions"] = editions
    (OUT / "latest.json").write_text(json.dumps(catalogue, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()

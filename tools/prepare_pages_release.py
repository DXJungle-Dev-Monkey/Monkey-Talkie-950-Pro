#!/usr/bin/env python3
"""Package the latest two stable FFW releases and the pinned test build for GitHub Pages."""

import hashlib
import io
import json
import os
import re
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs" / "releases"
TEST_CONFIG = ROOT / "release" / "webflash-testbuild.json"
OWNER_REPO = "DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro"
RELEASES_API = f"https://api.github.com/repos/{OWNER_REPO}/releases?per_page=100"
ARTIFACT_API = f"https://api.github.com/repos/{OWNER_REPO}/actions/artifacts"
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


def package_test_build():
    if not TEST_CONFIG.exists():
        return None
    config = json.loads(TEST_CONFIG.read_text(encoding="utf-8"))
    artifact_id = config.get("artifact_id")
    if not isinstance(artifact_id, int):
        raise SystemExit("The pinned test build has no Actions artifact ID.")
    firmware_name = config["firmware"]["file"]
    local_artifact_dir = os.environ.get("PINNED_TEST_BUILD_DIR")
    if local_artifact_dir:
        try:
            firmware_bytes = (Path(local_artifact_dir) / firmware_name).read_bytes()
            metadata_bytes = (Path(local_artifact_dir) / "development-metadata.json").read_bytes()
        except OSError as error:
            raise SystemExit(f"The downloaded pinned test build artifact is incomplete: {error}")
    else:
        url = f"{ARTIFACT_API}/{artifact_id}/zip"
        try:
            archive = get_bytes(url)
        except urllib.error.HTTPError as error:
            if error.code in (404, 410):
                print(f"Test build artifact {artifact_id} has expired; publishing stable releases only.")
                return None
            raise

        try:
            with zipfile.ZipFile(io.BytesIO(archive)) as bundle:
                firmware_bytes = bundle.read(firmware_name)
                metadata_bytes = bundle.read("development-metadata.json")
        except (KeyError, zipfile.BadZipFile) as error:
            raise SystemExit(f"The pinned test build artifact is incomplete: {error}")

    metadata = json.loads(metadata_bytes)
    if metadata.get("format") != FORMAT:
        raise SystemExit("The test build metadata has an unknown format.")
    if metadata.get("commit") != config.get("commit"):
        raise SystemExit("The test build artifact commit does not match the pinned commit.")
    if metadata.get("firmware", {}).get("file") != firmware_name:
        raise SystemExit("The test build firmware filename does not match its metadata.")
    firmware_digest = digest_matches(metadata.get("firmware", {}).get("sha256"), firmware_bytes, "Test build firmware")
    if firmware_digest != config.get("firmware", {}).get("sha256", "").lower():
        raise SystemExit("The test build artifact does not match its pinned SHA-256.")

    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / firmware_name).write_bytes(firmware_bytes)
    return {
        "kind": "test",
        "tag_name": f"test-{metadata['commit'][:8]}",
        "name": f"Monkey Talkie v{metadata['monkey_talkie_version']} · Ferrite v{metadata['ferrite_base_version']}",
        "published_at": metadata.get("release_date_utc"),
        "body": "Unsigned P2000 FLEX diagnostic test build. This is a test version, not a stable release.",
        "metadata": metadata,
        "firmware": {
            "name": firmware_name,
            "digest": f"sha256:{firmware_digest}",
            "url": f"./releases/{firmware_name}",
        },
    }


def main():
    releases = json.loads(get_bytes(RELEASES_API))
    candidates = [release for release in releases if stable_release(release)]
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
    (OUT / "latest.json").write_text(json.dumps(catalog, indent=2) + "\n", encoding="utf-8")

    test = package_test_build()
    if test:
        (OUT / "test-build.json").write_text(json.dumps(test, indent=2) + "\n", encoding="utf-8")
        print(f"Packaged test build {test['tag_name']} for Pages.")
    else:
        (OUT / "test-build.json").unlink(missing_ok=True)
    print(f"Packaged {len(stable_rows)} stable Monkey Talkie releases for Pages.")


if __name__ == "__main__":
    main()

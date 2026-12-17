#!/usr/bin/env python3
"""Package one explicitly pinned, verified Monkey Talkie test build for Pages."""

import hashlib
import json
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs" / "releases"
PIN_PATH = ROOT / "release" / "webflash-testbuild.json"
FORMAT = "dxjungle-monkey-talkie-release-1"


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def main():
    if len(sys.argv) != 2:
        raise SystemExit("Pass the directory containing the downloaded Actions artifact.")
    artifact_dir = Path(sys.argv[1]).resolve()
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

    if OUT.exists():
        for item in OUT.iterdir():
            if item.is_dir() and not item.is_symlink():
                shutil.rmtree(item)
            else:
                item.unlink()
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
        "body": "Enige ingeschakelde webflasher-build. Deze exacte, unsigned build is op de radio getest. SHA-256 en FFW-inhoud worden vóór het flashen gecontroleerd.",
        "assets": [
            {"name": "release-metadata.json"},
            {"name": pin["firmware_file"], "digest": f"sha256:{actual_digest}"},
        ],
    }
    catalog = {
        "release": release,
        "metadata_url": "./releases/release-metadata.json",
        "firmware": {
            "name": pin["firmware_file"],
            "digest": f"sha256:{actual_digest}",
            "url": f"./releases/{pin['firmware_file']}",
        },
        "metadata_sha256": sha256(metadata_bytes),
    }
    (OUT / "latest.json").write_text(json.dumps(catalog, indent=2) + "\n", encoding="utf-8")
    print(f"Packaged only {tag} from pinned Actions run {pin['run_id']}; FFW SHA-256 {actual_digest}")


if __name__ == "__main__":
    main()

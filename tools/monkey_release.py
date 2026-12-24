#!/usr/bin/env python3
"""Read and validate the central Monkey Talkie release version and produce release metadata."""

import argparse
import datetime as dt
import hashlib
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VERSION_FILE = ROOT / "release" / "monkey-version.json"
WORKSPACE_FILE = ROOT / "Cargo.toml"
SEMVER = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")

# Firmware editions the web flasher can offer. "stable" is the official latest
# release; "jl1" is the JL1 Edition stable test build, published as a GitHub
# prerelease so it never replaces the stable release.
EDITIONS = {
    "stable": {"channel": "stable", "label": "Monkey Talkie", "tag_prefix": "monkey-v"},
    "jl1": {"channel": "stable-test", "label": "JL1 Chat Edition (stable test)", "tag_prefix": "monkey-jl1-v"},
}


def versions():
    monkey = json.loads(VERSION_FILE.read_text(encoding="utf-8"))["monkey_talkie_version"]
    if not SEMVER.fullmatch(monkey):
        raise ValueError(f"Invalid Monkey Talkie SemVer in {VERSION_FILE}: {monkey!r}")
    cargo = WORKSPACE_FILE.read_text(encoding="utf-8")
    section = re.search(r"(?ms)^\[workspace\.package\]\s*(.*?)(?=^\[|\Z)", cargo)
    ferrite = re.search(r'(?m)^version\s*=\s*"([^"]+)"', section.group(1) if section else "")
    if not ferrite:
        raise ValueError("Couldn't find [workspace.package].version in Cargo.toml")
    return monkey, ferrite.group(1)


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="command", required=True)
    show = sub.add_parser("show")
    show.add_argument("--gha", action="store_true", help="write GitHub Actions output variables")
    validate = sub.add_parser("validate")
    validate.add_argument("--requested", required=True)
    meta = sub.add_parser("metadata")
    meta.add_argument("--requested", required=True)
    meta.add_argument("--firmware", type=Path, required=True)
    meta.add_argument("--commit", required=True)
    meta.add_argument("--output", type=Path, required=True)
    meta.add_argument("--edition", choices=sorted(EDITIONS), default="stable")
    args = parser.parse_args()
    monkey, ferrite = versions()

    if args.command == "show":
        if args.gha:
            print(f"monkey_version={monkey}\nferrite_version={ferrite}")
        else:
            print(json.dumps({"monkey_talkie_version": monkey, "ferrite_base_version": ferrite}))
        return
    if args.requested != monkey:
        raise SystemExit(f"Release input v{args.requested} doesn't match release/monkey-version.json (v{monkey}). Update that file in a reviewed commit first.")
    if args.command == "validate":
        print(f"Monkey Talkie v{monkey}; Ferrite base v{ferrite}")
        return
    if not args.firmware.is_file():
        raise SystemExit(f"Firmware file not found: {args.firmware}")
    digest = hashlib.sha256(args.firmware.read_bytes()).hexdigest()
    edition = EDITIONS[args.edition]
    document = {
        "format": "dxjungle-monkey-talkie-release-1",
        "edition": args.edition,
        "channel": edition["channel"],
        "edition_label": edition["label"],
        "monkey_talkie_version": monkey,
        "ferrite_base_version": ferrite,
        "release_date_utc": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "commit": args.commit,
        "supported_hardware": ["Radtel RT-950 Pro", "Bajeton BJ-9000"],
        "firmware": {"file": args.firmware.name, "sha256": digest, "signed": False},
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(document, indent=2))


if __name__ == "__main__":
    main()

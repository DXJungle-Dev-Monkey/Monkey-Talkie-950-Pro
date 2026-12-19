#!/usr/bin/env python3
"""Host tests for edition selection in the Pages packager:
`python3 -m unittest tools/test_prepare_pages_release.py`.

Stable stays the published non-prerelease monkey-vX.Y.Z release; the JL1
Edition is the newest published monkey-jl1-vX.Y.Z prerelease and never
replaces stable. Packaging verifies digests and edition metadata.
"""
import hashlib
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prepare_pages_release as pages  # noqa: E402


def release(tag, prerelease, draft=False):
    return {"tag_name": tag, "draft": draft, "prerelease": prerelease,
            "name": tag, "published_at": "2026-12-19T00:00:00Z", "body": "notes", "assets": []}


class EditionSelection(unittest.TestCase):
    def test_stable_and_jl1_tags_are_distinct(self):
        self.assertEqual(pages.check_release(release("monkey-v1.0.5", False), "stable"), "1.0.5")
        self.assertIsNone(pages.check_release(release("monkey-v1.0.5", True), "stable"))
        self.assertEqual(pages.check_release(release("monkey-jl1-v1.0.6", True), "jl1"), "1.0.6")
        self.assertIsNone(pages.check_release(release("monkey-jl1-v1.0.6", False), "jl1"))
        self.assertIsNone(pages.check_release(release("monkey-jl1-v1.0.6", True, draft=True), "jl1"))
        self.assertIsNone(pages.check_release(release("monkey-v1.0.6", False), "jl1"))

    def test_newest_jl1_wins_and_stable_is_ignored(self):
        releases = [release("monkey-v1.0.5", False), release("monkey-jl1-v1.0.6", True),
                    release("monkey-jl1-v1.0.10", True), release("monkey-jl1-v1.0.9", True, draft=True)]
        self.assertEqual(pages.newest_jl1_release(releases)["tag_name"], "monkey-jl1-v1.0.10")
        self.assertIsNone(pages.newest_jl1_release([release("monkey-v1.0.5", False)]))


def packaged(edition, version, firmware_name, meta_extra):
    firmware = b"fake-ffw-bytes"
    metadata = {"format": pages.FORMAT, "monkey_talkie_version": version,
                "ferrite_base_version": "0.9.15",
                "firmware": {"file": firmware_name, "sha256": hashlib.sha256(firmware).hexdigest()}}
    metadata.update(meta_extra)
    metadata_bytes = json.dumps(metadata).encode()
    rel = release(f"monkey-{'jl1-' if edition == 'jl1' else ''}v{version}", edition == "jl1")
    rel["assets"] = [
        {"name": "release-metadata.json", "browser_download_url": "https://example.invalid/meta",
         "digest": "sha256:" + hashlib.sha256(metadata_bytes).hexdigest()},
        {"name": firmware_name, "browser_download_url": "https://example.invalid/fw",
         "digest": "sha256:" + hashlib.sha256(firmware).hexdigest()},
    ]
    downloads = {"https://example.invalid/meta": metadata_bytes, "https://example.invalid/fw": firmware}
    with tempfile.TemporaryDirectory() as tmp, \
            mock.patch.object(pages, "OUT", Path(tmp) / "releases"), \
            mock.patch.object(pages, "get_bytes", side_effect=lambda url: downloads[url]):
        entry = pages.package(rel, edition)
        written = sorted(str(p.relative_to(Path(tmp))) for p in Path(tmp).rglob("*") if p.is_file())
    return entry, written


class Packaging(unittest.TestCase):
    def test_jl1_packages_beside_stable_with_edition_metadata(self):
        entry, written = packaged("jl1", "1.0.6", "MonkeyTalkie950Pro-JL1-v1.0.6-Ferrite-v0.9.15.ffw",
                                  {"edition": "jl1", "channel": "stable-test"})
        self.assertEqual(entry["edition"], "jl1")
        self.assertEqual(entry["channel"], "stable-test")
        self.assertEqual(entry["firmware"]["url"], "./releases/jl1/MonkeyTalkie950Pro-JL1-v1.0.6-Ferrite-v0.9.15.ffw")
        self.assertIn("releases/jl1/release-metadata.json", written)

    def test_legacy_stable_metadata_without_edition_fields_still_packages(self):
        entry, written = packaged("stable", "1.0.5", "MonkeyTalkie950Pro-v1.0.5-Ferrite-v0.9.15.ffw", {})
        self.assertEqual(entry["edition"], "stable")
        self.assertIn("releases/release-metadata.json", written)

    def test_edition_mismatch_is_refused(self):
        with self.assertRaises(SystemExit):
            packaged("jl1", "1.0.6", "MonkeyTalkie950Pro-JL1-v1.0.6-Ferrite-v0.9.15.ffw",
                     {"edition": "stable", "channel": "stable"})


if __name__ == "__main__":
    unittest.main()

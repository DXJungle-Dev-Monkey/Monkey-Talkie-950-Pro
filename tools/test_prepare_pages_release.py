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


class PinnedPlusJl1Catalogue(unittest.TestCase):
    """Main packages one pinned tested build; the JL1 Edition prerelease is
    packaged beside it, never instead of it."""

    def test_main_packages_pinned_stable_and_jl1_editions(self):
        pinned_fw = b"pinned-ffw-bytes"
        pinned_meta = {"format": pages.FORMAT, "commit": "abc123",
                       "monkey_talkie_version": "1.0.5", "ferrite_base_version": "0.9.15",
                       "firmware": {"file": "MonkeyTalkie950Pro-dev-abc123-Ferrite-v0.9.15.ffw",
                                    "sha256": hashlib.sha256(pinned_fw).hexdigest()}}
        pin = {"run_id": 1, "commit": "abc123", "monkey_talkie_version": "1.0.5",
               "ferrite_base_version": "0.9.15",
               "firmware_file": pinned_meta["firmware"]["file"],
               "firmware_sha256": pinned_meta["firmware"]["sha256"]}
        jl1_fw = b"jl1-ffw-bytes"
        jl1_meta = {"format": pages.FORMAT, "edition": "jl1", "channel": "stable-test",
                    "monkey_talkie_version": "1.0.6", "ferrite_base_version": "0.9.15",
                    "firmware": {"file": "MonkeyTalkie950Pro-JL1-v1.0.6-Ferrite-v0.9.15.ffw",
                                 "sha256": hashlib.sha256(jl1_fw).hexdigest()}}
        jl1_meta_bytes = json.dumps(jl1_meta).encode()
        jl1_rel = release("monkey-jl1-v1.0.6", True)
        jl1_rel["assets"] = [
            {"name": "release-metadata.json", "browser_download_url": "https://example.invalid/meta",
             "digest": "sha256:" + hashlib.sha256(jl1_meta_bytes).hexdigest()},
            {"name": jl1_meta["firmware"]["file"], "browser_download_url": "https://example.invalid/fw",
             "digest": "sha256:" + hashlib.sha256(jl1_fw).hexdigest()},
        ]
        downloads = {f"{pages.API}?per_page=100": json.dumps([jl1_rel]).encode(),
                     "https://example.invalid/meta": jl1_meta_bytes,
                     "https://example.invalid/fw": jl1_fw}
        with tempfile.TemporaryDirectory() as tmp:
            artifact = Path(tmp) / "artifact"
            artifact.mkdir()
            (artifact / "development-metadata.json").write_text(json.dumps(pinned_meta))
            (artifact / pin["firmware_file"]).write_bytes(pinned_fw)
            (artifact / "SHA256SUMS").write_text(
                f"{pin['firmware_sha256']}  {pin['firmware_file']}\n")
            pin_path = Path(tmp) / "webflash-testbuild.json"
            pin_path.write_text(json.dumps(pin))
            out = Path(tmp) / "releases"
            with mock.patch.object(pages, "OUT", out), \
                    mock.patch.object(pages, "PIN_PATH", pin_path), \
                    mock.patch.object(pages, "get_bytes", side_effect=lambda url: downloads[url]), \
                    mock.patch.object(sys, "argv", ["prepare_pages_release.py", str(artifact)]):
                pages.main()
            catalogue = json.loads((out / "latest.json").read_text())
            self.assertEqual([e["edition"] for e in catalogue["editions"]], ["stable", "jl1"])
            self.assertEqual(catalogue["release"]["tag_name"], "monkey-v1.0.5")
            self.assertFalse(catalogue["release"]["prerelease"])
            self.assertTrue(catalogue["editions"][1]["release"]["prerelease"])
            self.assertTrue((out / pin["firmware_file"]).is_file())
            self.assertTrue((out / "jl1" / jl1_meta["firmware"]["file"]).is_file())


if __name__ == "__main__":
    unittest.main()

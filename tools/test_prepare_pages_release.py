#!/usr/bin/env python3
"""Host tests for catalogue selection in the Pages packager:
`python3 -m unittest tools/test_prepare_pages_release.py`.

The catalogue offers exactly one build: the newest published
monkey-jl1-vX.Y.Z prerelease (JL1 Chat Edition, edition jl1, channel
stable-test), preselected in the flasher. The old pinned stable build
(v1.0.5) is out of the choice; a stable monkey-vX.Y.Z release is never
packaged. Packaging verifies digests and edition metadata and fails
closed when no JL1 Chat Edition prerelease is published.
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
            "name": tag, "published_at": "2026-12-25T00:00:00Z", "body": "notes", "assets": []}


class EditionSelection(unittest.TestCase):
    def test_only_jl1_edition_exists(self):
        self.assertEqual(list(pages.EDITIONS), ["jl1"])
        self.assertEqual(pages.check_release(release("monkey-jl1-v1.0.14", True), "jl1"), "1.0.14")
        self.assertIsNone(pages.check_release(release("monkey-jl1-v1.0.14", False), "jl1"))
        self.assertIsNone(pages.check_release(release("monkey-jl1-v1.0.14", True, draft=True), "jl1"))
        # The retired stable line is never a catalogue candidate.
        self.assertIsNone(pages.check_release(release("monkey-v1.0.5", False), "jl1"))
        self.assertIsNone(pages.newest_jl1_release([release("monkey-v1.0.5", False)]))

    def test_newest_jl1_wins(self):
        releases = [release("monkey-v1.0.5", False), release("monkey-jl1-v1.0.13", True),
                    release("monkey-jl1-v1.0.14", True), release("monkey-jl1-v1.0.15", True, draft=True)]
        self.assertEqual(pages.newest_jl1_release(releases)["tag_name"], "monkey-jl1-v1.0.14")


def packaged(version, firmware_name, meta_extra):
    firmware = b"fake-ffw-bytes"
    metadata = {"format": pages.FORMAT, "monkey_talkie_version": version,
                "ferrite_base_version": "0.9.18",
                "firmware": {"file": firmware_name, "sha256": hashlib.sha256(firmware).hexdigest()}}
    metadata.update(meta_extra)
    metadata_bytes = json.dumps(metadata).encode()
    rel = release(f"monkey-jl1-v{version}", True)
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
        entry = pages.package(rel, "jl1")
        written = sorted(str(p.relative_to(Path(tmp))) for p in Path(tmp).rglob("*") if p.is_file())
    return entry, written


class Packaging(unittest.TestCase):
    def test_jl1_packages_with_edition_metadata(self):
        entry, written = packaged("1.0.14", "MonkeyTalkie950Pro-JL1-v1.0.14-Ferrite-v0.9.18.ffw",
                                  {"edition": "jl1", "channel": "stable-test",
                                   "edition_label": "JL1 Chat Edition (stable test)"})
        self.assertEqual(entry["edition"], "jl1")
        self.assertEqual(entry["channel"], "stable-test")
        self.assertEqual(entry["firmware"]["url"], "./releases/jl1/MonkeyTalkie950Pro-JL1-v1.0.14-Ferrite-v0.9.18.ffw")
        self.assertIn("releases/jl1/release-metadata.json", written)

    def test_legacy_metadata_without_edition_fields_is_refused(self):
        with self.assertRaises(SystemExit):
            packaged("1.0.14", "MonkeyTalkie950Pro-JL1-v1.0.14-Ferrite-v0.9.18.ffw", {})

    def test_edition_mismatch_is_refused(self):
        with self.assertRaises(SystemExit):
            packaged("1.0.14", "MonkeyTalkie950Pro-JL1-v1.0.14-Ferrite-v0.9.18.ffw",
                     {"edition": "stable", "channel": "stable"})


class Jl1OnlyCatalogue(unittest.TestCase):
    """Main packages only the newest JL1 Chat Edition prerelease: no pinned
    stable build, no v1.0.5, no older JL1 version in the catalogue."""

    def _run_main(self, releases, downloads):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "releases"
            all_downloads = {f"{pages.API}?per_page=100": json.dumps(releases).encode()}
            all_downloads.update(downloads)
            with mock.patch.object(pages, "OUT", out), \
                    mock.patch.object(pages, "get_bytes", side_effect=lambda url: all_downloads[url]), \
                    mock.patch.object(sys, "argv", ["prepare_pages_release.py"]):
                pages.main()
            catalogue = json.loads((out / "latest.json").read_text())
            written = sorted(str(p.relative_to(out)) for p in out.rglob("*") if p.is_file())
            return catalogue, written

    def test_main_packages_only_newest_jl1(self):
        jl1_fw = b"jl1-ffw-bytes"
        jl1_meta = {"format": pages.FORMAT, "edition": "jl1", "channel": "stable-test",
                    "edition_label": "JL1 Chat Edition (stable test)",
                    "monkey_talkie_version": "1.0.14", "ferrite_base_version": "0.9.18",
                    "firmware": {"file": "MonkeyTalkie950Pro-JL1-v1.0.14-Ferrite-v0.9.18.ffw",
                                 "sha256": hashlib.sha256(jl1_fw).hexdigest()}}
        jl1_meta_bytes = json.dumps(jl1_meta).encode()
        jl1_rel = release("monkey-jl1-v1.0.14", True)
        jl1_rel["assets"] = [
            {"name": "release-metadata.json", "browser_download_url": "https://example.invalid/meta",
             "digest": "sha256:" + hashlib.sha256(jl1_meta_bytes).hexdigest()},
            {"name": jl1_meta["firmware"]["file"], "browser_download_url": "https://example.invalid/fw",
             "digest": "sha256:" + hashlib.sha256(jl1_fw).hexdigest()},
        ]
        stable_rel = release("monkey-v1.0.5", False)
        older_jl1 = release("monkey-jl1-v1.0.13", True)
        catalogue, written = self._run_main(
            [stable_rel, older_jl1, jl1_rel],
            {"https://example.invalid/meta": jl1_meta_bytes,
             "https://example.invalid/fw": jl1_fw})
        self.assertEqual([e["edition"] for e in catalogue["editions"]], ["jl1"])
        self.assertEqual(catalogue["release"]["tag_name"], "monkey-jl1-v1.0.14")
        self.assertTrue(catalogue["release"]["prerelease"])
        self.assertNotIn("1.0.5", json.dumps(catalogue))
        self.assertNotIn("1.0.13", json.dumps(catalogue))
        self.assertIn("jl1/MonkeyTalkie950Pro-JL1-v1.0.14-Ferrite-v0.9.18.ffw", written)

    def test_main_fails_closed_without_jl1_prerelease(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "releases"
            downloads = {f"{pages.API}?per_page=100":
                         json.dumps([release("monkey-v1.0.5", False)]).encode()}
            with mock.patch.object(pages, "OUT", out), \
                    mock.patch.object(pages, "get_bytes", side_effect=lambda url: downloads[url]), \
                    mock.patch.object(sys, "argv", ["prepare_pages_release.py"]):
                with self.assertRaises(SystemExit):
                    pages.main()
            self.assertFalse((out / "latest.json").exists())


if __name__ == "__main__":
    unittest.main()

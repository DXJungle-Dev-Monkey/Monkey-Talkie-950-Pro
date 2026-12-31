#!/usr/bin/env python3
"""Host tests for catalogue selection in the Pages packager:
`python3 -m unittest tools/test_prepare_pages_release.py`.

The catalogue offers the JL1 Chat Edition prereleases pinned in
JL1_CATALOGUE (edition jl1, channel stable-test): v1.0.22 preselected as
default plus v1.0.21 as an extra choice. A pinned non-default version
that is not published yet is left out; unlisted newer prereleases are
ignored. The old pinned stable build (v1.0.5) is out of the choice; a
stable monkey-vX.Y.Z release is never packaged. Packaging verifies
digests and edition metadata and fails closed without the default.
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

    def test_catalogue_pins_v1022_default_and_v1021_choice(self):
        self.assertEqual([(item["version"], item["default"]) for item in pages.JL1_CATALOGUE],
                         [("1.0.22", True), ("1.0.21", False)])
        releases = [release("monkey-v1.0.5", False), release("monkey-jl1-v1.0.19", True),
                    release("monkey-jl1-v1.0.22", True), release("monkey-jl1-v1.0.21", True),
                    release("monkey-jl1-v1.0.23", True)]
        selected = pages.catalogue_releases(releases)
        # Catalogue order, default first; older and unlisted newer ignored.
        self.assertEqual([(item["version"], rel["tag_name"]) for item, rel in selected],
                         [("1.0.22", "monkey-jl1-v1.0.22"), ("1.0.21", "monkey-jl1-v1.0.21")])

    def test_missing_v1021_is_skipped_not_fatal(self):
        for releases in ([release("monkey-jl1-v1.0.22", True)],
                         [release("monkey-jl1-v1.0.22", True),
                          release("monkey-jl1-v1.0.21", True, draft=True)]):
            selected = pages.catalogue_releases(releases)
            self.assertEqual([item["version"] for item, _ in selected], ["1.0.22"])

    def test_missing_default_fails_closed(self):
        with self.assertRaises(SystemExit):
            pages.catalogue_releases([release("monkey-jl1-v1.0.21", True)])
        with self.assertRaises(SystemExit):
            pages.catalogue_releases([release("monkey-v1.0.5", False)])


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
        self.assertEqual(entry["version"], "1.0.14")
        self.assertFalse(entry["default"])
        self.assertEqual(entry["firmware"]["url"], "./releases/jl1/v1.0.14/MonkeyTalkie950Pro-JL1-v1.0.14-Ferrite-v0.9.18.ffw")
        self.assertIn("releases/jl1/v1.0.14/release-metadata.json", written)

    def test_legacy_metadata_without_edition_fields_is_refused(self):
        with self.assertRaises(SystemExit):
            packaged("1.0.14", "MonkeyTalkie950Pro-JL1-v1.0.14-Ferrite-v0.9.18.ffw", {})

    def test_edition_mismatch_is_refused(self):
        with self.assertRaises(SystemExit):
            packaged("1.0.14", "MonkeyTalkie950Pro-JL1-v1.0.14-Ferrite-v0.9.18.ffw",
                     {"edition": "stable", "channel": "stable"})


class PinnedCatalogue(unittest.TestCase):
    """Main packages the pinned JL1 versions: v1.0.22 as default plus
    v1.0.21 as a choice. No stable v1.0.5, no unlisted versions."""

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

    def _jl1(self, version, ferrite):
        firmware = f"ffw-{version}".encode()
        firmware_name = f"MonkeyTalkie950Pro-JL1-v{version}-Ferrite-v{ferrite}.ffw"
        metadata = {"format": pages.FORMAT, "edition": "jl1", "channel": "stable-test",
                    "edition_label": "JL1 Chat Edition (stable test)",
                    "monkey_talkie_version": version, "ferrite_base_version": ferrite,
                    "firmware": {"file": firmware_name,
                                 "sha256": hashlib.sha256(firmware).hexdigest()}}
        metadata_bytes = json.dumps(metadata).encode()
        rel = release(f"monkey-jl1-v{version}", True)
        rel["assets"] = [
            {"name": "release-metadata.json",
             "browser_download_url": f"https://example.invalid/{version}/meta",
             "digest": "sha256:" + hashlib.sha256(metadata_bytes).hexdigest()},
            {"name": firmware_name,
             "browser_download_url": f"https://example.invalid/{version}/fw",
             "digest": "sha256:" + hashlib.sha256(firmware).hexdigest()},
        ]
        downloads = {f"https://example.invalid/{version}/meta": metadata_bytes,
                     f"https://example.invalid/{version}/fw": firmware}
        return rel, downloads

    def test_main_packages_v1022_default_and_v1021_choice(self):
        rel21, dl21 = self._jl1("1.0.21", "0.9.20")
        rel22, dl22 = self._jl1("1.0.22", "0.9.20")
        catalogue, written = self._run_main(
            [release("monkey-v1.0.5", False), release("monkey-jl1-v1.0.23", True), rel22, rel21],
            {**dl21, **dl22})
        self.assertEqual([(e["version"], e["default"], e["label"]) for e in catalogue["editions"]],
                         [("1.0.22", True, "JL1 Chat Edition v1.0.22 (default, Ferrite 0.9.20)"),
                          ("1.0.21", False, "JL1 Chat Edition v1.0.21 (previous)")])
        # Top-level fields mirror the default for older cached pages.
        self.assertEqual(catalogue["release"]["tag_name"], "monkey-jl1-v1.0.22")
        self.assertEqual(catalogue["default_tag"], "monkey-jl1-v1.0.22")
        self.assertTrue(catalogue["default"])
        self.assertNotIn("1.0.5", json.dumps(catalogue))
        self.assertNotIn("1.0.23", json.dumps(catalogue))
        self.assertIn("jl1/v1.0.21/MonkeyTalkie950Pro-JL1-v1.0.21-Ferrite-v0.9.20.ffw", written)
        self.assertIn("jl1/v1.0.21/release-metadata.json", written)
        self.assertIn("jl1/v1.0.22/MonkeyTalkie950Pro-JL1-v1.0.22-Ferrite-v0.9.20.ffw", written)
        self.assertIn("jl1/v1.0.22/release-metadata.json", written)

    def test_main_without_v1021_packages_only_default(self):
        rel22, dl22 = self._jl1("1.0.22", "0.9.20")
        catalogue, written = self._run_main([rel22], dl22)
        self.assertEqual([(e["version"], e["default"]) for e in catalogue["editions"]],
                         [("1.0.22", True)])
        self.assertEqual(catalogue["default_tag"], "monkey-jl1-v1.0.22")
        self.assertIn("jl1/v1.0.22/release-metadata.json", written)

    def test_main_fails_closed_without_default(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "releases"
            downloads = {f"{pages.API}?per_page=100":
                         json.dumps([release("monkey-v1.0.5", False),
                                     release("monkey-jl1-v1.0.21", True)]).encode()}
            with mock.patch.object(pages, "OUT", out), \
                    mock.patch.object(pages, "get_bytes", side_effect=lambda url: downloads[url]), \
                    mock.patch.object(sys, "argv", ["prepare_pages_release.py"]):
                with self.assertRaises(SystemExit):
                    pages.main()
            self.assertFalse((out / "latest.json").exists())


if __name__ == "__main__":
    unittest.main()

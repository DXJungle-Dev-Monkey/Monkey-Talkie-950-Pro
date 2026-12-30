import test from "node:test";
import assert from "node:assert/strict";
import { catalogueOptionLabel, EDITIONS, editionOf, isJl1EditionRelease, MAX_LOCAL_FFW_BYTES, preselectedRow, sortCatalogueRows, validateLocalFfwFile, validateLocalFfwSummary, validateReleaseMetadata } from "../flasher-utils.mjs";

const jl1Release = { draft: false, prerelease: true, tag_name: "monkey-jl1-v1.0.6" };
const jl1Meta = { format: "dxjungle-monkey-talkie-release-1", edition: "jl1", channel: "stable-test", monkey_talkie_version: "1.0.6", ferrite_base_version: "0.9.15", firmware: { file: "MonkeyTalkie950Pro-JL1-v1.0.6-Ferrite-v0.9.15.ffw", sha256: "c".repeat(64), signed: false } };
const jl1Asset = { name: jl1Meta.firmware.file, digest: `sha256:${jl1Meta.firmware.sha256}` };

test("JL1 Chat Edition is the catalogue edition, a published prerelease", () => {
  assert.deepEqual(Object.keys(EDITIONS), ["jl1"]);
  assert.equal(EDITIONS.jl1.label, "JL1 Chat Edition (stable test)");
  assert.equal(isJl1EditionRelease(jl1Release), true);
  assert.equal(isJl1EditionRelease({ ...jl1Release, prerelease: false }), false);
  assert.equal(isJl1EditionRelease({ ...jl1Release, draft: true }), false);
  assert.equal(editionOf(jl1Release), "jl1");
  // The retired stable line is not a catalogue edition any more.
  assert.equal(editionOf({ draft: false, prerelease: false, tag_name: "monkey-v1.0.5" }), null);
  assert.equal(editionOf({ draft: false, prerelease: true, tag_name: "monkey-v9.9.9" }), null);
});

test("two JL1 versions: v1.0.21 default preselected, v1.0.20 a choice", () => {
  const v1021 = { tag_name: "monkey-jl1-v1.0.21", default: true,
    label: "JL1 Chat Edition v1.0.21 (default, Ferrite 0.9.20)",
    metadata: { monkey_talkie_version: "1.0.21" } };
  const v1020 = { tag_name: "monkey-jl1-v1.0.20", default: false,
    label: "JL1 Chat Edition v1.0.20 (previous)",
    metadata: { monkey_talkie_version: "1.0.20" } };
  const rows = sortCatalogueRows([v1020, v1021]);
  assert.deepEqual(rows.map((r) => r.tag_name), ["monkey-jl1-v1.0.21", "monkey-jl1-v1.0.20"]);
  assert.equal(preselectedRow(rows).tag_name, "monkey-jl1-v1.0.21");
  assert.equal(catalogueOptionLabel(v1021), "JL1 Chat Edition v1.0.21 (default, Ferrite 0.9.20)");
  assert.equal(catalogueOptionLabel(v1020), "JL1 Chat Edition v1.0.20 (previous)");
  // Without packager labels the default is still marked and preselected.
  const unlabelled = [{ ...v1020, label: null }, { ...v1021, label: null }];
  assert.match(catalogueOptionLabel(unlabelled[1]), /v1\.0\.21 \(default\)$/);
  assert.equal(preselectedRow(sortCatalogueRows(unlabelled)).tag_name, "monkey-jl1-v1.0.21");
  // A catalogue without v1.0.20 offers only the default.
  assert.equal(preselectedRow(sortCatalogueRows([v1021])).tag_name, "monkey-jl1-v1.0.21");
});

test("JL1 metadata must name the jl1 edition and stable-test channel", () => {
  assert.equal(validateReleaseMetadata(jl1Release, jl1Meta, jl1Asset), true);
  assert.throws(() => validateReleaseMetadata(jl1Release, { ...jl1Meta, edition: "stable" }, jl1Asset));
  assert.throws(() => validateReleaseMetadata(jl1Release, { ...jl1Meta, channel: "stable" }, jl1Asset));
  const legacyMeta = { ...jl1Meta }; delete legacyMeta.edition; delete legacyMeta.channel;
  assert.throws(() => validateReleaseMetadata(jl1Release, legacyMeta, jl1Asset));
  assert.throws(() => validateReleaseMetadata({ draft: false, prerelease: false, tag_name: "monkey-v1.0.5" }, jl1Meta, jl1Asset));
});

test("local .ffw picks must be a plausible .ffw file", () => {
  assert.equal(validateLocalFfwFile("monkey-talkie-dev-0e6418f.ffw", 1234567), true);
  assert.equal(validateLocalFfwFile("BUILD.FFW", 1), true);
  assert.throws(() => validateLocalFfwFile("firmware.btf", 1234567));
  assert.throws(() => validateLocalFfwFile("artifact.zip", 1234567));
  assert.throws(() => validateLocalFfwFile("firmware.ffw", 0));
  assert.throws(() => validateLocalFfwFile("firmware.ffw", MAX_LOCAL_FFW_BYTES + 1));
  assert.throws(() => validateLocalFfwFile("", 10));
});

test("local .ffw summary must carry a version and layout", () => {
  assert.equal(validateLocalFfwSummary({ version: "0.9.15", layout: 3 }), true);
  assert.throws(() => validateLocalFfwSummary(null));
  assert.throws(() => validateLocalFfwSummary({ version: "dev", layout: 3 }));
  assert.throws(() => validateLocalFfwSummary({ version: "0.9.15" }));
  assert.throws(() => validateLocalFfwSummary({ version: "0.9.15", layout: -1 }));
});

import test from "node:test";
import assert from "node:assert/strict";
import { editionOf, isJl1EditionRelease, isStableMonkeyRelease, layoutDecision, MAX_LOCAL_FFW_BYTES, validateLocalFfwFile, validateLocalFfwSummary, validateReleaseMetadata } from "../flasher-utils.mjs";

const release = { draft: false, prerelease: false, tag_name: "monkey-v1.2.3" };
const meta = { format: "dxjungle-monkey-talkie-release-1", monkey_talkie_version: "1.2.3", ferrite_base_version: "0.9.10", firmware: { file: "MonkeyTalkie950Pro-v1.2.3-Ferrite-v0.9.10.ffw", sha256: "a".repeat(64), signed: false } };
const asset = { name: meta.firmware.file, digest: `sha256:${meta.firmware.sha256}` };

test("only published non-prerelease Monkey Talkie SemVer tags are stable", () => {
  assert.equal(isStableMonkeyRelease(release), true);
  assert.equal(isStableMonkeyRelease({ ...release, prerelease: true }), false);
  assert.equal(isStableMonkeyRelease({ ...release, draft: true }), false);
  assert.equal(isStableMonkeyRelease({ ...release, tag_name: "v1.2.3" }), false);
});

test("release metadata must agree with the tag, asset and GitHub digest", () => {
  assert.equal(validateReleaseMetadata(release, meta, asset), true);
  assert.throws(() => validateReleaseMetadata(release, { ...meta, ferrite_base_version: "x" }, asset));
  assert.throws(() => validateReleaseMetadata(release, { ...meta, monkey_talkie_version: "1.2.4" }, asset));
  assert.throws(() => validateReleaseMetadata(release, meta, { ...asset, digest: `sha256:${"b".repeat(64)}` }));
  assert.throws(() => validateReleaseMetadata({ ...release, prerelease: true }, meta, asset));
});

const jl1Release = { draft: false, prerelease: true, tag_name: "monkey-jl1-v1.0.6" };
const jl1Meta = { format: "dxjungle-monkey-talkie-release-1", edition: "jl1", channel: "stable-test", monkey_talkie_version: "1.0.6", ferrite_base_version: "0.9.15", firmware: { file: "MonkeyTalkie950Pro-JL1-v1.0.6-Ferrite-v0.9.15.ffw", sha256: "c".repeat(64), signed: false } };
const jl1Asset = { name: jl1Meta.firmware.file, digest: `sha256:${jl1Meta.firmware.sha256}` };

test("JL1 Edition is a published prerelease with its own tag, never stable", () => {
  assert.equal(isJl1EditionRelease(jl1Release), true);
  assert.equal(isStableMonkeyRelease(jl1Release), false);
  assert.equal(isJl1EditionRelease({ ...jl1Release, prerelease: false }), false);
  assert.equal(isJl1EditionRelease({ ...jl1Release, draft: true }), false);
  assert.equal(editionOf(release), "stable");
  assert.equal(editionOf(jl1Release), "jl1");
  assert.equal(editionOf({ draft: false, prerelease: true, tag_name: "monkey-v9.9.9" }), null);
});

test("JL1 metadata must name the jl1 edition and stable-test channel", () => {
  assert.equal(validateReleaseMetadata(jl1Release, jl1Meta, jl1Asset), true);
  assert.throws(() => validateReleaseMetadata(jl1Release, { ...jl1Meta, edition: "stable" }, jl1Asset));
  assert.throws(() => validateReleaseMetadata(jl1Release, { ...jl1Meta, channel: "stable" }, jl1Asset));
  assert.throws(() => validateReleaseMetadata(jl1Release, meta, jl1Asset));
  assert.throws(() => validateReleaseMetadata(release, jl1Meta, asset));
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

test("layout decision: matching layouts flash normally", () => {
  assert.equal(layoutDecision({ chip: 3, firmware: 3 }, 3).action, "ok");
});

test("layout decision: chip 255 with agreeing firmware/FFW is recovery", () => {
  assert.equal(layoutDecision({ chip: 255, firmware: 3 }, 3).action, "recovery");
});

test("layout decision: real mismatches and unknown layouts stay blocked", () => {
  assert.equal(layoutDecision({ chip: 2, firmware: 2 }, 3).action, "blocked");
  assert.equal(layoutDecision({ chip: 255, firmware: 2 }, 3).action, "blocked");
  assert.equal(layoutDecision({ chip: 3, firmware: 2 }, 3).action, "blocked");
  assert.equal(layoutDecision({ chip: 255, firmware: 3 }, 2).action, "blocked");
  assert.equal(layoutDecision(null, 3).action, "blocked");
  assert.equal(layoutDecision(undefined, 3).action, "blocked");
  assert.equal(layoutDecision({}, 3).action, "blocked");
  assert.equal(layoutDecision({ chip: "255", firmware: 3 }, 3).action, "blocked");
  assert.equal(layoutDecision({ chip: 255, firmware: 3 }, undefined).action, "blocked");
});

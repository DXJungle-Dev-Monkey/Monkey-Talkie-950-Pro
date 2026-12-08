import test from "node:test";
import assert from "node:assert/strict";
import { isStableMonkeyRelease, validateReleaseMetadata } from "../flasher-utils.mjs";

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

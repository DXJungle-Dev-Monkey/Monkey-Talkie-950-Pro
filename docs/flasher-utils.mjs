export const RELEASE_TAG = /^monkey-v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
export const JL1_RELEASE_TAG = /^monkey-jl1-v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
export const METADATA_FORMAT = "dxjungle-monkey-talkie-release-1";

// Firmware editions the flasher offers. Stable is the official latest
// release; the JL1 Edition is a stable test build published as a prerelease,
// so it never replaces stable. Both are unofficial Ferrite-based builds.
export const EDITIONS = {
  stable: { channel: "stable", label: "Stable", tag: RELEASE_TAG, prerelease: false },
  jl1: { channel: "stable-test", label: "JL1 Edition (stable test)", tag: JL1_RELEASE_TAG, prerelease: true },
};

export function isStableMonkeyRelease(release) {
  return !!release && release.draft === false && release.prerelease === false && RELEASE_TAG.test(release.tag_name || "");
}

export function isJl1EditionRelease(release) {
  return !!release && release.draft === false && release.prerelease === true && JL1_RELEASE_TAG.test(release.tag_name || "");
}

export function editionOf(release) {
  if (isStableMonkeyRelease(release)) return "stable";
  if (isJl1EditionRelease(release)) return "jl1";
  return null;
}

export function validateReleaseMetadata(release, meta, firmwareAsset) {
  const edition = editionOf(release);
  if (!edition) throw new Error("This is not a published Monkey Talkie release.");
  const spec = EDITIONS[edition];
  const tag = release.tag_name.match(spec.tag);
  if (!meta || meta.format !== METADATA_FORMAT) throw new Error("Release metadata is missing or has an unknown format.");
  // Metadata written before editions existed has no edition fields; that is
  // the stable edition. Anything else must name this edition and channel.
  if ((meta.edition || "stable") !== edition || (meta.channel || "stable") !== spec.channel) {
    throw new Error("The release tag and firmware edition do not match.");
  }
  if (meta.monkey_talkie_version !== `${tag[1]}.${tag[2]}.${tag[3]}`) throw new Error("The release tag and Monkey Talkie version do not match.");
  if (!/^\d+\.\d+\.\d+$/.test(meta.ferrite_base_version || "")) throw new Error("Release metadata has no valid Ferrite base version.");
  if (!firmwareAsset || firmwareAsset.name !== meta.firmware?.file || !/\.ffw$/i.test(firmwareAsset.name)) throw new Error("The release firmware asset does not match its metadata.");
  if (!/^[0-9a-f]{64}$/i.test(meta.firmware?.sha256 || "")) throw new Error("Release metadata has no valid firmware SHA-256.");
  const apiDigest = (firmwareAsset.digest || "").replace(/^sha256:/i, "").toLowerCase();
  if (apiDigest && apiDigest !== meta.firmware.sha256.toLowerCase()) throw new Error("GitHub's asset digest and release metadata disagree.");
  return true;
}

export async function sha256Hex(bytes, subtle = globalThis.crypto?.subtle) {
  if (!subtle) throw new Error("This browser does not support SHA-256 verification.");
  const digest = new Uint8Array(await subtle.digest("SHA-256", bytes));
  return [...digest].map((x) => x.toString(16).padStart(2, "0")).join("");
}

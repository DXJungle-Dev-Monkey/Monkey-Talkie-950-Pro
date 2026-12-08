export const RELEASE_TAG = /^monkey-v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
export const METADATA_FORMAT = "dxjungle-monkey-talkie-release-1";

export function isStableMonkeyRelease(release) {
  return !!release && release.draft === false && release.prerelease === false && RELEASE_TAG.test(release.tag_name || "");
}

export function validateReleaseMetadata(release, meta, firmwareAsset) {
  if (!isStableMonkeyRelease(release)) throw new Error("This is not a published stable Monkey Talkie release.");
  const tag = release.tag_name.match(RELEASE_TAG);
  if (!meta || meta.format !== METADATA_FORMAT) throw new Error("Release metadata is missing or has an unknown format.");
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

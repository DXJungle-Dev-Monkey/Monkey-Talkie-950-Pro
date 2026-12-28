export const JL1_RELEASE_TAG = /^monkey-jl1-v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
export const METADATA_FORMAT = "dxjungle-monkey-talkie-release-1";

// The firmware edition the flasher offers: JL1 Chat Edition stable test
// builds, published as prereleases. The catalogue pins which versions are
// offered and marks exactly one as the preselected default.
// The old pinned stable build (v1.0.5) was removed from the flasher choice
// on 25 December 2026 as strongly outdated; its GitHub release is untouched.
// Unofficial Ferrite-based build. By DX Jungle — https://dxjungle.nl
export const EDITIONS = {
  jl1: { channel: "stable-test", label: "JL1 Chat Edition (stable test)", tag: JL1_RELEASE_TAG, prerelease: true },
};

export function isJl1EditionRelease(release) {
  return !!release && release.draft === false && release.prerelease === true && JL1_RELEASE_TAG.test(release.tag_name || "");
}

export function editionOf(release) {
  if (isJl1EditionRelease(release)) return "jl1";
  return null;
}

export function compareVersions(a, b) {
  const left = String(a).replace(/^v/i, "").split(".").map(Number);
  const right = String(b).replace(/^v/i, "").split(".").map(Number);
  if (left.length !== 3 || right.length !== 3 || [...left, ...right].some((n) => !Number.isSafeInteger(n))) return 0;
  for (let i = 0; i < 3; i++) if (left[i] !== right[i]) return left[i] < right[i] ? -1 : 1;
  return 0;
}

// Catalogue rows carry the packager's label and default flag. The default
// sorts first (and is preselected); the rest follow newest-first.
export function catalogueOptionLabel(row) {
  if (row.label) return row.label;
  const version = row.metadata?.monkey_talkie_version;
  if (version) return `${EDITIONS.jl1.label} · Monkey Talkie v${version}${row.default ? " (default)" : ""}`;
  return row.name || row.tag_name;
}

export function sortCatalogueRows(rows) {
  return [...rows].sort((a, b) =>
    (b.default === true) - (a.default === true) ||
    compareVersions(b.metadata?.monkey_talkie_version, a.metadata?.monkey_talkie_version));
}

export function preselectedRow(rows) {
  return rows.find((row) => row.default === true) || rows[0] || null;
}

export function validateReleaseMetadata(release, meta, firmwareAsset) {
  const edition = editionOf(release);
  if (!edition) throw new Error("This is not a published Monkey Talkie release.");
  const spec = EDITIONS[edition];
  const tag = release.tag_name.match(spec.tag);
  if (!meta || meta.format !== METADATA_FORMAT) throw new Error("Release metadata is missing or has an unknown format.");
  // The metadata must name the jl1 edition and stable-test channel exactly;
  // legacy metadata without edition fields (the retired stable build) fails.
  if (meta.edition !== edition || meta.channel !== spec.channel) {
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

// Local .ffw files (development/test builds from an Actions artifact) go
// through the same pinned-core validation as catalogue firmware: ZIP
// manifest, internal SHA-256 hashes, radio model/layout and protected SPI
// ranges. These pure checks run before that parse so a wrong or corrupt
// pick fails with a clear message and Flash stays disabled.
export const MAX_LOCAL_FFW_BYTES = 16 * 1024 * 1024;

export function validateLocalFfwFile(name, size) {
  if (!/\.ffw$/i.test(name || "")) throw new Error("Kies een .ffw-bestand (niet .btf, .zip of een ander type).");
  if (!Number.isSafeInteger(size) || size <= 0) throw new Error("Het gekozen .ffw-bestand is leeg.");
  if (size > MAX_LOCAL_FFW_BYTES) throw new Error("Het gekozen .ffw-bestand is onwaarschijnlijk groot en wordt geweigerd.");
  return true;
}

export function validateLocalFfwSummary(summary) {
  if (!summary || typeof summary !== "object") throw new Error("FFW-manifest kon niet worden gelezen.");
  if (!/^\d+\.\d+\.\d+$/.test(summary.version || "")) throw new Error("FFW-manifest heeft geen geldige Ferrite-versie.");
  if (!Number.isSafeInteger(summary.layout) || summary.layout < 0) throw new Error("FFW-manifest heeft geen geldige firmware-layout.");
  return true;
}

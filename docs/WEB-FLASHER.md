# DX Jungle Web Flasher and releases

## Version source

- `release/monkey-version.json` is the Monkey Talkie SemVer source. Change it in a reviewed commit when the next release version is ready.
- The Ferrite base version comes from `[workspace.package].version` in the root `Cargo.toml`, the version compiled into the firmware and its FFW manifest.
- `tools/monkey_release.py` validates both and writes the release metadata used by Actions and the web page. The radio About page and `ui radio` debug information show the Monkey Talkie version alongside the unchanged Ferrite version.

## Development firmware

Every branch push, pull request and manual dispatch builds an unsigned `.ffw` and `.btf` into a 30-day Actions artifact. The artifact includes the commit ID, both version numbers and SHA-256 sums. Development workflows never create tags or releases. The Pages workflow packages only the explicitly pinned test artifact from `release/webflash-testbuild.json`; the web flasher selects it by default and labels it clearly as unsigned. Update that pin to offer a later test build.

## Stable release

1. Update `release/monkey-version.json` in a reviewed change and merge it to `main`.
2. Open **Actions → Official Monkey Talkie release → Run workflow** on `main`.
3. Enter the exact version from the JSON file and a changelog. The workflow rejects malformed or mismatched SemVer and any existing release tag.
4. It builds/tests the FFW first, creates a draft with the FFW, `release-metadata.json` and `SHA256SUMS`, verifies the draft assets, then publishes it as the latest stable release.

An unsuccessful build never creates or updates a public release. The workflow makes an unsigned FFW, as requested; the browser verifies GitHub's published asset digest, the release metadata digest and the FFW manifest's internal hashes before writing. A local file is integrity-checked but is not authenticated as an official release.

## Web flasher behavior

The Pages workflow packages the two newest non-draft, non-prerelease `monkey-vMAJOR.MINOR.PATCH` releases, verifying metadata and FFW against GitHub's SHA-256 digests. It also packages the specifically pinned, unsigned diagnostic test artifact after checking its commit, metadata and SHA-256. The test build appears first by default; both stable releases remain selectable below it. The browser downloads same-origin firmware and verifies its digest and internal FFW hashes before flashing. If the pinned artifact expires, the page still deploys with stable releases only. Publishing a stable release automatically dispatches a Pages refresh.

The page builds the Ferrite update core from the exact commit in `release/ferrite-console-core-rev.txt`, together with the Ferrite crate sources at the Pages workflow's commit. The workflow uploads the generated WebAssembly files with the site. That core performs the FFW checks and generates the known bootloader frames and SPI write plan. The update writes only the MCU application plus manifest-approved Ferrite SPI regions; the bootloader, calibration sector, update area and user radio settings are outside the write plan.

For the first deployment, set **Repository Settings → Pages → Build and deployment → Source** to **GitHub Actions**. Later pushes to `main` that change `docs/` deploy the page automatically. A stable release is visible through the GitHub Releases API without a Pages rebuild.

## Physical validation still required

- The page needs HTTPS and desktop Chrome or Edge with Web Serial.
- Test cable detection, radio identification, battery readout, normal update, canceled/disconnected recovery and the completed SPI read-back on both an RT-950 Pro and a BJ-9000.
- Confirm whether the exact BJ-9000 hardware revision reports the RT-950 model ID accepted by the image.
- This code has not been used to flash a physical radio. Until that hardware pass is done, treat it as a review candidate.

## Upstream source and licensing

The browser flasher uses the Ferrite Console core's WebAssembly build for `.ffw` parsing, flash-frame generation, link framing, signature checks and protected SPI-range validation. Its exact source revision and license are carried under `docs/vendor/ferrite-core/` in the deployed Pages artifact. Upstream: [Ferrite Console](https://github.com/FerriteFW/console), PolyForm Noncommercial license.

## Current stable release

As of 2026-12-16, the latest stable release is Monkey Talkie v1.0.5 based on Ferrite 0.9.15. The Pages workflow packages the latest stable release automatically for the web flasher; development artifacts are not used there.

# DX Jungle Web Flasher and releases

The web flasher offers two catalogue editions: the pinned, user-tested stable
build (preselected) and, once published, the JL1 Edition stable test build.
It also accepts a local `.ffw` file (a development/test build from an Actions
artifact) through the file picker in the Firmware panel; local builds are
unsigned, are labelled as local test builds, and go through the same
pinned-core validation as catalogue firmware before Flash is enabled.

Recovery: if an earlier update was interrupted while writing the SPI data
files, the radio reports chip layout 255 (`LAYOUT_MOVING`) while its firmware
already matches the FFW layout. That is not a layout migration: the flasher
asks for explicit recovery confirmation and reinstalls the same FFW (MCU plus
SPI parts with read-back CRC) to finish the update; settings and calibration
stay outside the write plan. A real layout disagreement (for example chip and
firmware on layout 2 against a layout 3 FFW, or an unknown layout) stays
blocked and is referred to Ferrite Console for migration.

## Pinned stable build

- Monkey Talkie 1.0.5, based on Ferrite 0.9.15
- Firmware: `MonkeyTalkie950Pro-dev-2e95820-Ferrite-v0.9.15.ffw`
- Source commit: `2e95820092d0d66de039ae740559a4f796e32923`
- Actions run: [50020034833](https://github.com/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/actions/runs/50020034833)
- Artifact ID: `17100840944`
- SHA-256: `dbc2629144fd7dd29623824e6e3dd8242005b902a843b47bd9a1260c049ad16e`

The Pages workflow downloads this exact Actions artifact by run ID and artifact name. Before deploying it checks the build commit, both version numbers, firmware filename, the metadata SHA, the SHA256SUMS entry and the pinned firmware SHA-256. It clears the generated releases directory and writes this FFW and its metadata as the stable edition. The browser verifies the metadata digest, the FFW digest, the internal FFW manifest and protected memory ranges before enabling Flash.

The Actions artifact is temporary. Before it expires, replace `release/webflash-testbuild.json` with a newly tested build, or move to a reviewed stable release. If the artifact is unavailable, the Pages build fails closed and the web flasher will not publish another stable firmware.

## JL1 Edition (stable test)

The JL1 Edition is the hardware-tested JL1 build kept as the stable test reference: JL1 background decoder on slot C, PTT menu (event log, free text, CQ, QRV voice), no busy block on transmit. It is published separately from stable so it never replaces it:

1. The version in `release/monkey-version.json` on the JL1 branch is the JL1 Edition version (1.0.6 for the first JL1 Edition; About shows `MT1.0.6` and "Unofficial"). Bump it in a reviewed commit for the next JL1 Edition build; versions are never overwritten.
2. Open **Actions → Publish JL1 Edition (stable test) → Run workflow** on branch `codex/jl1-tool-mt1.0.5`, enter the exact version from the JSON file and optional extra changelog lines.
3. The workflow builds and tests the FFW, creates a draft **prerelease** tagged `monkey-jl1-vMAJOR.MINOR.PATCH` with `MonkeyTalkie950Pro-JL1-v<version>-Ferrite-v<base>.ffw`, `release-metadata.json` (with `"edition": "jl1"`, `"channel": "stable-test"`) and `SHA256SUMS`, verifies the draft assets, then publishes it as a prerelease. A prerelease never becomes `/releases/latest`, so stable is untouched.
4. Publishing dispatches a Pages refresh on `main`. The Pages workflow packages the newest published JL1 Edition prerelease beside the pinned stable build (`docs/releases/jl1/`, catalogue `editions` list in `docs/releases/latest.json`) after verifying its metadata and FFW against GitHub's SHA-256 digests. Until the first JL1 Edition is published, the page offers the pinned stable build only and the selector stays locked.

The browser preselects stable, labels the JL1 Edition "JL1 Edition (stable test)" with a short description, and verifies the chosen edition's metadata digest, FFW digest, internal FFW manifest and protected memory ranges before enabling Flash. Flash becomes active only after a compatible radio is connected and battery requirements are met.

## Version source

- `release/monkey-version.json` is the Monkey Talkie SemVer source. Change it in a reviewed commit when the next release version is ready (1.0.6 is the JL1 Edition version; the pinned stable build above stays 1.0.5 until its pin is deliberately replaced).
- The Ferrite base version comes from `[workspace.package].version` in the root `Cargo.toml`, the version compiled into the firmware and its FFW manifest.
- `tools/monkey_release.py` validates both and writes the release metadata used by Actions and the web page. The radio About page and `ui radio` debug information show the Monkey Talkie version alongside the unchanged Ferrite version.

## Development firmware

Every branch push, pull request and manual dispatch builds an unsigned `.ffw` and `.btf` into a 30-day Actions artifact. The artifact includes the commit ID, both version numbers and SHA-256 sums. Development workflows never create tags or releases; the flasher does not read Actions artifacts except for the one pinned stable build above; download the artifact and pick its `.ffw` with the local-file picker to flash a development build.

## Stable release

1. Update `release/monkey-version.json` in a reviewed change and merge it to `main`.
2. Open **Actions → Official Monkey Talkie release → Run workflow** on `main`.
3. Enter the exact version from the JSON file and a changelog. The workflow rejects malformed or mismatched SemVer and any existing release tag.
4. It builds/tests the FFW first, creates a draft with the FFW, `release-metadata.json` and `SHA256SUMS`, verifies the draft assets, then publishes it as the latest stable release.

An unsuccessful build never creates or updates a public release. The workflow makes an unsigned FFW, as requested; the browser verifies GitHub's published asset digest, the release metadata digest and the FFW manifest's internal hashes before writing.

## Update core

The update core is built from the pinned Ferrite Console source and the matching Ferrite 0.9.15 source commit in `release/ferrite-fw-core-rev.txt`. Keeping those pins aligned lets the web flasher recognize and safely update the firmware version it serves. That core performs the FFW checks and generates the known bootloader frames and SPI write plan. The update writes only the MCU application plus manifest-approved Ferrite SPI regions; the bootloader, calibration sector, update area and user radio settings are outside the write plan.

For the first deployment, set **Repository Settings → Pages → Build and deployment → Source** to **GitHub Actions**. Later pushes to `main` that change `docs/` deploy the page automatically.

## Recovery

If a flash stops, keep the radio powered and connected. Follow the Ferrite recovery instructions or use Ferrite Console to resume. The page never writes bootloader, calibration, update-area or user settings.

## Future stable releases

When the firmware is ready for general use, publish it through the repository's reviewed stable release workflow, then deliberately update the web flasher pin as part of that reviewed change.

## Physical validation still required

- The page needs HTTPS and desktop Chrome or Edge with Web Serial.
- Test cable detection, radio identification, battery readout, normal update, canceled/disconnected recovery and the completed SPI read-back on both an RT-950 Pro and a BJ-9000.
- Confirm whether the exact BJ-9000 hardware revision reports the RT-950 model ID accepted by the image.
- The JL1 Edition channel has not been used to flash a physical radio through the page yet; the JL1 firmware itself is hardware-tested.

## Upstream source and licensing

The browser flasher uses the Ferrite Console core's WebAssembly build for `.ffw` parsing, flash-frame generation, link framing, signature checks and protected SPI-range validation. Its exact source revision and license are carried under `docs/vendor/ferrite-core/` in the deployed Pages artifact. Upstream: [Ferrite Console](https://github.com/FerriteFW/console), PolyForm Noncommercial license.

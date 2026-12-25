# DX Jungle Web Flasher and releases

By DX Jungle — https://dxjungle.nl

The web flasher offers exactly one catalogue build, preselected: the JL1
Chat Edition stable test build (the newest published
`monkey-jl1-vMAJOR.MINOR.PATCH` prerelease). The old pinned stable build
(Monkey Talkie 1.0.5, Ferrite 0.9.15) was removed from the flasher choice
on 25 December 2026 as strongly outdated; its GitHub release itself is
untouched and stays available in the release history, it is just no longer
offered here. `release/webflash-testbuild.json` is retired and unused.
It also accepts a local `.ffw` file (a development/test build from an Actions
artifact) through the file picker in the Firmware panel; local builds are
unsigned, are labelled as local test builds, and go through the same
pinned-core validation as catalogue firmware before Flash is enabled.

## JL1 Chat Edition (stable test)

The JL1 Chat Edition is the hardware-tested JL1 build kept as the stable test reference and the Bluetooth companion firmware for the JL1 Chat Android app (https://dxjungle-dev-monkey.github.io/JL1-Android/): JL1 background decoder on slot C, PTT menu (event log, free text, CQ, QRV voice), no busy block on transmit. It is published as a prerelease:


1. The version in `release/monkey-version.json` on the JL1 branch is the JL1 Chat Edition version (1.0.14 for the current JL1 Chat Edition; About shows `MT1.0.14` and "Unofficial"). Bump it in a reviewed commit for the next JL1 Chat Edition build; versions are never overwritten.
2. Open **Actions → Publish JL1 Chat Edition (stable test) → Run workflow** on branch `codex/jl1-tool-mt1.0.5`, enter the exact version from the JSON file and optional extra changelog lines.
3. The workflow builds and tests the FFW, creates a draft **prerelease** tagged `monkey-jl1-vMAJOR.MINOR.PATCH` with `MonkeyTalkie950Pro-JL1-v<version>-Ferrite-v<base>.ffw`, `release-metadata.json` (with `"edition": "jl1"`, `"channel": "stable-test"`) and `SHA256SUMS`, verifies the draft assets, then publishes it as a prerelease.
4. Publishing dispatches a Pages refresh on `main`. The Pages workflow packages only the newest published JL1 Chat Edition prerelease (`docs/releases/jl1/`, the single entry in the catalogue `editions` list in `docs/releases/latest.json`) after verifying its metadata and FFW against GitHub's SHA-256 digests. With no JL1 Chat Edition prerelease published, packaging fails closed and offers nothing else.

The browser preselects the JL1 Chat Edition, labels it "JL1 Chat Edition (stable test)" with a short description, and verifies its metadata digest, FFW digest, internal FFW manifest and protected memory ranges before enabling Flash. Flash becomes active only after a compatible radio is connected and battery requirements are met.

## Version source

- `release/monkey-version.json` is the Monkey Talkie SemVer source. Change it in a reviewed commit when the next release version is ready (1.0.14 is the current JL1 Chat Edition version).
- The Ferrite base version comes from `[workspace.package].version` in the root `Cargo.toml`, the version compiled into the firmware and its FFW manifest.
- `tools/monkey_release.py` validates both and writes the release metadata used by Actions and the web page. The radio About page and `ui radio` debug information show the Monkey Talkie version alongside the unchanged Ferrite version.

## Development firmware

Every branch push, pull request and manual dispatch builds an unsigned `.ffw` and `.btf` into a 30-day Actions artifact. The artifact includes the commit ID, both version numbers and SHA-256 sums. Development workflows never create tags or releases; the flasher does not read Actions artifacts; download the artifact and pick its `.ffw` with the local-file picker to flash a development build.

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

## Future releases

The JL1 Chat Edition is the flasher's only catalogue offering. If a future
build should join or replace it in the choice, that is a deliberate,
reviewed change to `tools/prepare_pages_release.py`, `docs/flasher-utils.mjs`
and this document together — older releases are not re-added silently.

## Physical validation still required

- The page needs HTTPS and desktop Chrome or Edge with Web Serial.
- Test cable detection, radio identification, battery readout, normal update, canceled/disconnected recovery and the completed SPI read-back on both an RT-950 Pro and a BJ-9000.
- Confirm whether the exact BJ-9000 hardware revision reports the RT-950 model ID accepted by the image.
- The JL1 Chat Edition channel has not been used to flash a physical radio through the page yet; the JL1 firmware itself is hardware-tested.

## Upstream source and licensing

The browser flasher uses the Ferrite Console core's WebAssembly build for `.ffw` parsing, flash-frame generation, link framing, signature checks and protected SPI-range validation. Its exact source revision and license are carried under `docs/vendor/ferrite-core/` in the deployed Pages artifact. Upstream: [Ferrite Console](https://github.com/FerriteFW/console), PolyForm Noncommercial license.

# DX Jungle Web Flasher and releases

## Version source

- `release/monkey-version.json` is the Monkey Talkie SemVer source. Change it in a reviewed commit when the next release version is ready.
- The Ferrite base version comes from `[workspace.package].version` in the root `Cargo.toml`, the version compiled into the firmware and its FFW manifest.
- `tools/monkey_release.py` validates both and writes the release metadata used by Actions and the web page. The radio About page and `ui radio` debug information show the Monkey Talkie version alongside the unchanged Ferrite version.

## Development firmware

Every branch push, pull request and manual dispatch builds an unsigned `.ffw` and `.btf` into a 30-day Actions artifact. The artifact includes the commit ID, both version numbers and SHA-256 sums. Development workflows never create tags or releases; the flasher does not read Actions artifacts.

## Stable release

1. Update `release/monkey-version.json` in a reviewed change and merge it to `main`.
2. Open **Actions → Official Monkey Talkie release → Run workflow** on `main`.
3. Enter the exact version from the JSON file and a changelog. The workflow rejects malformed or mismatched SemVer and any existing release tag.
4. It builds/tests the FFW first, creates a draft with the FFW, `release-metadata.json` and `SHA256SUMS`, verifies the draft assets, then publishes it as the latest stable release.

An unsuccessful build never creates or updates a public release. The workflow makes an unsigned FFW, as requested; the browser verifies GitHub's published asset digest, the release metadata digest and the FFW manifest's internal hashes before writing. A local file is integrity-checked but is not authenticated as an official release.

## JL1 Edition (stable test)

The JL1 Edition is the hardware-tested JL1 build kept as the stable test reference: JL1 background decoder on slot C, PTT menu (event log, free text, CQ, QRV voice), no busy block on transmit. It is published separately from stable so it never replaces it:

1. The version in `release/monkey-version.json` on the JL1 branch is the JL1 Edition version (1.0.6 for the first JL1 Edition; About shows `MT1.0.6` and "Unofficial"). Bump it in a reviewed commit for the next JL1 Edition build; versions are never overwritten.
2. Open **Actions → Publish JL1 Edition (stable test) → Run workflow** on branch `codex/jl1-tool-mt1.0.5`, enter the exact version from the JSON file and optional extra changelog lines.
3. The workflow builds and tests the FFW, creates a draft **prerelease** tagged `monkey-jl1-vMAJOR.MINOR.PATCH` with `MonkeyTalkie950Pro-JL1-v<version>-Ferrite-v<base>.ffw`, `release-metadata.json` (with `"edition": "jl1"`, `"channel": "stable-test"`) and `SHA256SUMS`, verifies the draft assets, then publishes it as a prerelease. A prerelease never becomes `/releases/latest`, so stable is untouched.
4. Publishing dispatches a Pages refresh. The flasher page and `tools/prepare_pages_release.py` must be on `main` for the edition to appear (the Pages workflow deploys from `main`); until then the JL1 Edition release exists on GitHub but the page still offers stable only.

## Web flasher behavior

The Pages workflow reads GitHub's `/releases/latest` for the stable edition (only a non-draft, non-prerelease `monkey-vMAJOR.MINOR.PATCH` release) and the release list for the newest published JL1 Edition prerelease (`monkey-jl1-vMAJOR.MINOR.PATCH`), verifies each edition's metadata and FFW against GitHub's SHA-256 digests, and packages both with the site (`docs/releases/` for stable, `docs/releases/jl1/` for the JL1 Edition, catalogue in `docs/releases/latest.json`). The browser then downloads the same-origin FFW and checks its digest and internal FFW hashes before flashing. This avoids browser CORS failures on GitHub's release download CDN. It never uses a branch head or Actions artifact, and no prerelease other than the JL1 Edition tag. The page preselects stable and labels the JL1 Edition "JL1 Edition (stable test)" with a short description. Publishing either edition automatically dispatches a Pages refresh; the page source does not need editing.

The page builds the Ferrite update core from the exact commit in `release/ferrite-console-core-rev.txt`, together with the Ferrite crate sources at the Pages workflow's commit. The workflow uploads the generated WebAssembly files with the site. That core performs the FFW checks and generates the known bootloader frames and SPI write plan. The update writes only the MCU application plus manifest-approved Ferrite SPI regions; the bootloader, calibration sector, update area and user radio settings are outside the write plan.

For the first deployment, set **Repository Settings → Pages → Build and deployment → Source** to **GitHub Actions**. Later pushes to `main` that change `docs/` deploy the page automatically. A stable release is visible through the GitHub Releases API without a Pages rebuild.

## Physical validation still required

- The page needs HTTPS and desktop Chrome or Edge with Web Serial.
- Test cable detection, radio identification, battery readout, normal update, canceled/disconnected recovery and the completed SPI read-back on both an RT-950 Pro and a BJ-9000.
- Confirm whether the exact BJ-9000 hardware revision reports the RT-950 model ID accepted by the image.
- This code has not been used to flash a physical radio. Until that hardware pass is done, treat it as a review candidate.

## Upstream source and licensing

The browser flasher uses the Ferrite Console core's WebAssembly build for `.ffw` parsing, flash-frame generation, link framing, signature checks and protected SPI-range validation. Its exact source revision and license are carried under `docs/vendor/ferrite-core/` in the deployed Pages artifact. Upstream: [Ferrite Console](https://github.com/FerriteFW/console), PolyForm Noncommercial license.

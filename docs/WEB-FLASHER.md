# DX Jungle Web Flasher

The web flasher is pinned to one user-tested build:

- Monkey Talkie 1.0.5, based on Ferrite 0.9.15
- Firmware: `MonkeyTalkie950Pro-dev-2e95820-Ferrite-v0.9.15.ffw`
- Source commit: `2e95820092d0d66de039ae740559a4f796e32923`
- Actions run: [50020034833](https://github.com/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/actions/runs/50020034833)
- Artifact ID: `17100840944`
- SHA-256: `dbc2629144fd7dd29623824e6e3dd8242005b902a843b47bd9a1260c049ad16e`

The Pages workflow downloads this exact Actions artifact by run ID and artifact name. Before deploying it checks the build commit, both version numbers, firmware filename, the metadata SHA, the SHA256SUMS entry and the pinned firmware SHA-256. It clears the generated releases directory and writes only this FFW and its metadata. The browser verifies the metadata digest, the FFW digest, the internal FFW manifest and protected memory ranges before enabling Flash.

The release selector is locked to the single build. Local .ffw uploads and other releases are unavailable. Flash becomes active only after a compatible radio is connected and battery requirements are met.

The update core is built from the pinned Ferrite Console source and the matching Ferrite 0.9.15 source commit in `release/ferrite-fw-core-rev.txt`. Keeping those pins aligned lets the web flasher recognize and safely update the firmware version it serves.

The Actions artifact is temporary. Before it expires, replace `release/webflash-testbuild.json` with a newly tested build, or move to a reviewed stable release. If the artifact is unavailable, the Pages build fails closed and the web flasher will not publish another firmware.

## Recovery

If a flash stops, keep the radio powered and connected. Follow the Ferrite recovery instructions or use Ferrite Console to resume. The page never writes bootloader, calibration, update-area or user settings.

## Future stable releases

When the firmware is ready for general use, publish it through the repository's reviewed stable release workflow, then deliberately update the web flasher pin and remove the temporary single-build restriction as part of that reviewed change.

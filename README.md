<p align="center">
  <img src="assets/startup/monkey-talkie-950-pro.png" alt="Monkey Talkie 950 Pro startup artwork" width="240">
</p>

# Monkey Talkie 950 Pro

**DX Jungle firmware for the Radtel RT-950 Pro and Bajeton BJ-9000.**

An independent, unofficial DX Jungle firmware variant based on [FerriteFW](https://github.com/FerriteFW/ferrite).

**🌴 Official DX Jungle community and live radio tools: [https://dxjungle.nl](https://dxjungle.nl/)**

## DX Jungle features

The headline DX Jungle addition is **JungleLink JL1** — the JL1 Chat
Edition: a background JL1 decoder and chat tool (MENU 0 4 7 / 0 3 9),
Quick Send, directed auto-ACK, payload encryption (ENC), repeater/relay
and a Bluetooth companion link for the JL1 Chat Android app. See
[docs/JL1-TOOL.md](docs/JL1-TOOL.md) and
[docs/JL1-PROTOCOL.md](docs/JL1-PROTOCOL.md).

JungleLink (JL1)
Created and originally developed in 2026 by PD1TWO (Dev-Monkey), founder of DX Jungle, the Netherlands.
https://dxjungle.nl

That origin statement covers the JL1 protocol and the DX Jungle
additions in this firmware only. It does not claim authorship of
Ferrite (see below).

- Custom DX Jungle startup artwork and Monkey Talkie identity.
- Experimental receive-only P2000 FLEX decoder with capcode filtering.
- Integration with DX Jungle radio tools, including the DX Cluster and satellite tracker.
- Remote radio operation through DX Jungle with an external audio interface.

## Remote radio operation

Remote operation is already possible using the DX Jungle remote radio tools. Radio control and audio are separate connections: CAT provides radio control, while an external USB sound interface carries the audio.

### External USB audio interface setup

1. Connect a USB sound interface with audio input and output to the computer hosting the radio.
2. Connect the radio's speaker/audio output to the interface's input using a suitable cable and attenuation if needed.
3. For transmit audio, connect the interface's output to the radio's microphone input using a suitable radio-specific cable, with appropriate attenuation and isolation.
4. Establish the supported CAT connection between the radio and the host computer.
5. Open the DX Jungle remote radio tools at [dxjungle.nl](https://dxjungle.nl/) and select the USB audio interface as the audio input and output where applicable.
6. Test receive audio first, adjust levels to avoid clipping, and verify PTT and transmit audio locally before operating remotely.

A generic USB sound card does not provide CAT or PTT by itself. Check the radio connector pinout and audio levels before connecting cables. Only transmit on frequencies and under operating conditions permitted by your licence.

## P2000 FLEX — experimental

Ferrite already includes a POCSAG pager decoder, for example for DAPNET. The Dutch P2000 network uses FLEX on 169.650 MHz instead.

Initial FLEX reception and message decoding have been achieved in development builds. However, decoding reliability is still under investigation: some messages are incomplete or contain unreadable characters. This feature is not yet production-ready and must not be relied upon for emergency notifications.

## Firmware foundation

This fork is based on Ferrite for the Radtel RT-950 Pro and equivalent hardware, including the Bajeton BJ-9000. Upstream features include three receive slots, APRS, POCSAG paging, scanning and a bandscope. See the [Ferrite manual](https://ferritefw.dev/manual/) for the current upstream features.

Build instructions are available in [DEVELOPING.md](DEVELOPING.md).

## Channel presets — CSV downloads

Download individual CHIRP-style CSV channel lists or the combined collection:

- [PMR446.csv](https://raw.githubusercontent.com/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/main/channel-presets/PMR446.csv)
- [CB-EU.csv](https://raw.githubusercontent.com/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/main/channel-presets/CB-EU.csv)
- [LPD433.csv](https://raw.githubusercontent.com/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/main/channel-presets/LPD433.csv)
- [Amateur-2m-EU.csv](https://raw.githubusercontent.com/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/main/channel-presets/Amateur-2m-EU.csv)
- [Amateur-70cm-EU.csv](https://raw.githubusercontent.com/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/main/channel-presets/Amateur-70cm-EU.csv)
- [Marine-VHF-EU.csv](https://raw.githubusercontent.com/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/main/channel-presets/Marine-VHF-EU.csv)
- [All-Channels-EU.csv](https://raw.githubusercontent.com/DXJungle-Dev-Monkey/Monkey-Talkie-950-Pro/main/channel-presets/All-Channels-EU.csv)

Import using the CHIRP CSV option in Ferrite Console, if supported by your version. Back up your existing channels first. These presets have not yet been tested on the radio. CB, PMR, LPD and marine channels are marked receive-only. Amateur repeater entries are generic frequency presets, not a directory of active repeaters; check local band plans, offsets and access tones. Marine entries are conventional voice channels, not a complete national or international allocation list. Check local rules before use.

## DX Jungle Web Flasher

The [Monkey Talkie Web Flasher](https://dxjungle-dev-monkey.github.io/Monkey-Talkie-950-Pro/) installs published stable releases in desktop Chrome or Edge. It checks release metadata and firmware integrity before writing. Local `.ffw` files are supported too.

Release management, versioning and first-time Pages setup are documented in [docs/WEB-FLASHER.md](docs/WEB-FLASHER.md).

## Installation

Development `.ffw` files are built by GitHub Actions for branches and pull requests. Download the artifact from the workflow run; these builds are for testing and are never offered on the web flasher.

- Make a full radio backup before flashing and review the recovery instructions in the Ferrite manual.
- Enable **Allow unsigned files** in Ferrite Console.
- Experimental features may vary between builds; check the relevant build or release before installing.

Official releases are published only by manually running the release workflow on `main` with an explicit Monkey Talkie version and release notes. The original Ferrite base version remains intact.

## Origin, licence and branding

Two origins, kept separate:

- **Ferrite** — the firmware foundation — is the work of Alex Harvey
  ("Infamy") and its contributors ([FerriteFW/ferrite](https://github.com/FerriteFW/ferrite)).
  Required Notice: Copyright 2026 Alex Harvey (https://ferritefw.dev).
  This project is an unofficial fork of Ferrite; original copyright
  notices and the [PolyForm Noncommercial 1.0.0 licence](LICENSE.md)
  remain applicable to everything in this repository. Non-commercial
  hobby use is permitted; commercial distribution or sales require a
  separate commercial licence from the rights holder. Ferrite names
  and logos are not used as the branding of this modified firmware.
- **JungleLink (JL1)** and the DX Jungle additions (JL1 Chat Edition,
  P2000 FLEX decoder, Monkey Talkie identity and artwork) are DX
  Jungle developments:

JungleLink (JL1)
Created and originally developed in 2026 by PD1TWO (Dev-Monkey), founder of DX Jungle, the Netherlands.
https://dxjungle.nl

  The original JL1 code carries its own GPL-3.0-or-later headers where
  marked; that does not relicense Ferrite or any other part of this
  tree, and the PolyForm terms above still govern the firmware as a
  whole. Monkey Talkie is an independent DX Jungle project name.

See [AUTHORS.md](AUTHORS.md) for who made what, [HISTORY.md](HISTORY.md)
for how this edition came to be, and [NOTICE](NOTICE) for the notices
that must travel with copies.

## Join the Jungle

Explore live radio tools, satellite tracking, DX spots and the community at **[DX Jungle — dxjungle.nl](https://dxjungle.nl/)**.

*No bananas, no radio.*

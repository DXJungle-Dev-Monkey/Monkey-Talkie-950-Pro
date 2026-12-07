<p align="center">
  <img src="assets/startup/monkey-talkie-950-pro.png" alt="Monkey Talkie 950 Pro startup artwork" width="240">
</p>

# Monkey Talkie 950 Pro

**DX Jungle firmware for the Radtel RT-950 Pro and Bajeton BJ-9000.**

An independent, unofficial DX Jungle firmware variant based on [FerriteFW](https://github.com/FerriteFW/ferrite).

**🌴 Official DX Jungle community and live radio tools: [https://dxjungle.nl](https://dxjungle.nl/)**

## DX Jungle features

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

## DX Jungle Web Flasher — coming soon

The [Web Flasher landing page source](docs/index.html) is available in this repository. Browser flashing is not enabled yet. GitHub Pages must be configured to publish the `main` branch from `/docs`.

## Installation

An experimental `.ffw` build can be generated through **Actions → Monkey Talkie firmware → Run workflow**. Download the `monkey-talkie-950-pro-unsigned` artifact from the completed run and install the firmware using Ferrite Console.

- Make a full radio backup before flashing and review the recovery instructions in the Ferrite manual.
- Enable **Allow unsigned files** in Ferrite Console.
- Experimental features may vary between builds; check the relevant build or release before installing.

Direct flashing from this GitHub page is not currently available. Custom builds are not official Ferrite releases.

## Origin, licence and branding

This project is an unofficial fork of [FerriteFW/ferrite](https://github.com/FerriteFW/ferrite). Original copyright notices and the [PolyForm Noncommercial 1.0.0 licence](LICENSE.md) remain applicable. Non-commercial hobby use is permitted; commercial distribution or sales require a separate commercial licence from the rights holder.

Ferrite names and logos are not used as the branding of this modified firmware. Monkey Talkie is an independent DX Jungle project name.

## Join the Jungle

Explore live radio tools, satellite tracking, DX spots and the community at **[DX Jungle — dxjungle.nl](https://dxjungle.nl/)**.

*No bananas, no radio.*

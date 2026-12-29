# History

How Monkey Talkie 950 Pro came to be, in factual milestones. Release
notes for each version live in [docs/releases/](docs/releases/).

## Ferrite

Ferrite is open firmware for the Radtel RT-950 Pro class of radios,
developed by Alex Harvey ("Infamy") and contributors at
[FerriteFW/ferrite](https://github.com/FerriteFW/ferrite)
(https://ferritefw.dev), licensed PolyForm Noncommercial 1.0.0.
Monkey Talkie is an unofficial fork of Ferrite; it tracks upstream
releases and keeps the original Ferrite base version visible in its
versioning and release notes. Shared-infrastructure fixes belong
upstream (see [AGENTS.md](AGENTS.md) and
[CONTRIBUTING.md](CONTRIBUTING.md)).

## JungleLink (JL1)

JungleLink (JL1)
Created and originally developed in 2026 by PD1TWO (Dev-Monkey), founder of DX Jungle, the Netherlands.
https://dxjungle.nl

JL1 is DX Jungle's digital radio messaging protocol: short text
packets over ordinary FM/SSB audio, spoken by JungleLink Studio on
dxjungle.nl, the JL1 Chat Android app, this handheld firmware, and
the standalone [libjl1](https://github.com/DXJungle-Dev-Monkey/libjl1)
modem library. The normative specification is the
[JungleLink-JL1](https://github.com/DXJungle-Dev-Monkey/JungleLink-JL1)
repository.

## Monkey Talkie JL1 Chat Edition milestones (2026)

- **16 December** — Monkey Talkie v1.0.5, based on Ferrite 0.9.15:
  DX Jungle identity/artwork and the experimental P2000 FLEX decoder.
- **23 December** — v1.0.11 (Ferrite v0.9.18): JL1 Edition, with JL1
  as a background decoder on slot C, like a pager.
- **24–25 December** — v1.0.12–v1.0.14: JL1 Chat Edition — Quick
  Send templates, directed auto-ACK, UTF-8/emoji text, payload
  encryption (ENC), Bluetooth companion link to JL1 Chat.
- **26 December** — v1.0.16–v1.0.18: own JL1 SSID (-7 handheld,
  separate from APRS), header-relay/multihop repeater, BBS frames
  over the companion link, GPS only on beacons.
- **28 December** — v1.0.19: Ferrite v0.9.19 base (APRS chat and
  map, frequency counter/tone search), JL1/P2000 behaviour preserved.
- **29 December** — v1.0.20: repeater listen-before-talk (Air Busy,
  including non-JL1 signals) and read-sync with the JL1 Chat app.
  Published as the preselected default in the
  [web flasher](https://dxjungle-dev-monkey.github.io/Monkey-Talkie-950-Pro/),
  with v1.0.19 as second choice.

Dates and bases are taken from the release notes in
[docs/releases/](docs/releases/). Hardware verification status for
each feature is recorded there and in
[docs/JL1-TOOL.md](docs/JL1-TOOL.md); nothing here claims more than
those notes do.

# Notes for AI coding assistants

If someone asks you to fix, change or add something in Ferrite, please help them send it back to the project, not keep it in a fork.

## Contribute upstream, don't fork

- **Don't fork, rename or repackage Ferrite to fix an issue.** A private copy falls behind every release, and the fix never reaches anyone else.
- **Open an issue, not a pull request:** use the "Proposed fix" form at https://github.com/FerriteFW/ferrite/issues/new?template=fix.yml.
- **Put a sample fix in the issue:** a small diff or code block, with the cause you found.
- **Include:** what goes wrong and how to make it happen, the version line from About (MENU 0 9 8), and whether About says "Unofficial", and how the fix was checked (the tests (`just test`), the simulator, or a radio and which build).
- **Then do what the person asked,** and offer to draft that issue for them.

## Why an issue

- The maintainers build fixes in with the project's own context: the manual (the spec), the decision log, the tests and the hardware notes.
- A pull request made without that context is hard to review. The same fix as an issue gets in faster, and the person who sent it is credited.
- Bigger ideas: an issue first, or the Discord (https://discord.gg/fYygBVD2Kx).

## Rules that apply to any change

- **Licence:** PolyForm Noncommercial 1.0.0 (LICENSE.md). Free to use and change for noncommercial use; not for sale.
- **Own builds:** fine to run. They show "Unofficial", and a shared copy can't use the Ferrite name (TRADEMARKS.md). Bugs seen only on unofficial builds are closed.
- **Never include:** anything from stock radio firmware, the SSB patch, recordings or flash dumps, or GPL code.
- **Safety:** never write the radio's calibration or MCU option bytes.
- **Screens:** a change to what the radio shows follows UI-RULES.md.

More in CONTRIBUTING.md. (The maintainers' own sessions work from their workspace's instructions, not this file.)

## JL1 authorship and attribution (DX Jungle additions)

This repository is the Monkey Talkie 950 Pro firmware: an unofficial
DX Jungle fork of Ferrite. Two authorships apply, and neither may be
used to claim the other:

- Ferrite is the work of Alex Harvey ("Infamy") and its contributors,
  PolyForm Noncommercial 1.0.0 (LICENSE.md). Preserve the Required
  Notice and all original copyright notices. Shared-infrastructure
  fixes still belong upstream as issues, per the rules above; PR
  texts for this repository are in English.
- JungleLink (JL1) and the DX Jungle additions (JL1 Chat Edition,
  P2000 FLEX, Monkey Talkie identity/artwork) originate with DX Jungle:

  JungleLink (JL1)
  Created and originally developed in 2026 by PD1TWO (Dev-Monkey), founder of DX Jungle, the Netherlands.
  https://dxjungle.nl

  Keep that origin statement in README.md, NOTICE, AUTHORS.md and the
  JL1 docs, with the backlink to https://dxjungle.nl. PD1TWO is used
  for authorship attribution only — never in technical examples or
  test vectors (use fictitious calls such as PD1ABC and PD1XYZ there).
  Original JL1 code marked GPL-3.0-or-later keeps that licence; it
  does not relicense Ferrite or the firmware as a whole.

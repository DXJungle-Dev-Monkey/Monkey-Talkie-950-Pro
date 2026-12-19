# JL1 Tool — experimental Monkey Talkie 950 Pro branch

JungleLink (JL1), copyright © 2026 DX Jungle. This port follows DX Jungle's original web protocol and modem (source: DXJungle-Dev-Monkey/dxjungle, feature/junglelink-studio commit d2806bec7d959fe9642a6cc053ff05e4d271e001). It does not define a new wire format. Original JL1 code is GPL-3.0-or-later; existing Ferrite licensing and notices remain in place.

## Radio operation

- MENU → 0 → 3 (Tools) → 9 (JL1 Tool).
- Use a free active slot (A or B recommended). It is temporarily overlaid with simplex FM, no CTCSS/DCS or offset, default **434.750 MHz**. Normal VFO/channel settings are not overwritten. Other audio decoders and APRS automatic TX wait while the tool is active; existing P2000 FLEX decoding code is not changed.
- Left/right or knob tunes in 12.5 kHz steps. Hash (#) opens six-digit frequency entry, e.g. 434750, followed by OK. Frequency remains selected during this power-on session; after power-cycle the default applies.
- PTT or OK opens the JL1 menu: 1 Event log, 2 Free text, 3 CQ (callsign announcement), 4 QRV voice (broadcast "<callsign> QRV voice" to all stations). Choose with digits, arrows or knob, then OK; digits only select, OK confirms, so nothing transmits by accident. While a carrier is on the channel the TX items (2-4) are greyed and OK refuses with "Channel busy"; the log always opens. The callsign is taken from the station callsign setting (2–10 uppercase letters/digits or /). Free text: multi-tap keypad, star cycles ABC/abc/123, hash adds a space, BACK deletes. OK transmits at most 64 ASCII characters as one CHAT fragment to broadcast *. Hold BACK leaves the tool; BACK during TX cancels. No ACK, retry, relay or automatic TX. Every TX still passes the firmware's standard safety checks and band limits; use an authorized frequency.
- While the tool is open the decoder gets raw audio with no squelch gating (the 53 ms preamble is shorter than any squelch decision); the squelch only feeds carrier/busy detection at a fixed low level. The terminal shows status and a new-message count only; received CQ, HELLO and CHAT frames appear under JL1 in Event Log (menu 1, or filter via left/right). Opening the log from the tool keeps the tool decoding behind it; BACK returns to the tool. Incoming long text is truncated to 64 display bytes; individual fragments are marked rather than reassembled. No BBS, ARQ or connection handling on this first branch.
- The transmitter uses Normal QPSK; receiver understands Robust BPSK, Normal QPSK and Fast 16-QAM profiles. FM only. RF offset handling for SSB is deliberately omitted.

## Validation

- Firmware base is exact pinned webflasher source 2e95820092d0d66de039ae740559a4f796e32923 (Ferrite 0.9.15 / MT 1.0.5). No release, webflasher, or stable branch is replaced.
- cargo test -p ferrite-core --test jl1 --locked exercises CRC and one-frame bounds, cross-language web modem audio vectors for all three speeds, and radio waveform loopback.
- Web PCM vectors: encode frame from PD1TWO to * with message ID 0x1234, text "Hallo Jungle!", CHAT/broadcast. jlModulate(frame, 0/1/2), samples rounded to signed little-endian i16 with multiplier 12000. The fixture came from the exact web implementation, not radio code.
- Bench/OTA checks still needed: boot and flash compatibility on the RT-950 Pro, receiver audio calibration and filter response, packet timing at 12 kHz, DSP processing deadlines and RAM, interoperability in both directions. Use a dummy load/compatible receiver first, then an authorized FM channel. Test cancellation, RX on return, and P2000 reactivation after closing JL1. Unsigned development artifact only, not a production firmware recommendation.


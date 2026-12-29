# JL1 Tool — Monkey Talkie 950 Pro JL1 Chat Edition (stable test)

**Credits: DX Jungle / Dev-Monkey — https://dxjungle.nl**

JungleLink (JL1)
Created and originally developed in 2026 by PD1TWO (Dev-Monkey), founder of DX Jungle, the Netherlands.
https://dxjungle.nl

This statement covers the JL1 protocol and the DX Jungle additions
only. The firmware foundation is Ferrite by Alex Harvey ("Infamy")
and its contributors, PolyForm Noncommercial 1.0.0 — see
[../LICENSE.md](../LICENSE.md), [../AUTHORS.md](../AUTHORS.md) and
[../NOTICE](../NOTICE).

JungleLink (JL1), copyright © 2026 DX Jungle. This port follows DX Jungle's original web protocol and modem (source: DXJungle-Dev-Monkey/dxjungle, feature/junglelink-studio commit d2806bec7d959fe9642a6cc053ff05e4d271e001). It does not define a new wire format. Original JL1 code is GPL-3.0-or-later; existing Ferrite licensing and notices remain in place.

## Radio operation

- MENU → 0 → 3 (Tools) → 9 (JL1 Tool).
- Default decoder: on a fresh setup (no saved settings) slot C starts as P2000 FLEX pager on **169.650 MHz**, speaker muted, and the JL1 decoder is off; turn JL1 on at MENU 0 4 7 when wanted. Saved settings are never overwritten by this default — an existing radio keeps the decoder it had, including a saved POCSAG setup from before P2000 existed.
- Background decoder: MENU → 0 → 4 (Decoders) → 7 (JL1 decoder) → 1 Decode On. Slot C/VFO 3 is then held like Pager mode (also selectable as "JL1" at 0 5 3): fixed on the JL1 frequency (0 4 7 2, default **434.750 MHz**, FM wide, no tones; anywhere the radio transmits, see below), speaker muted, raw audio to the decoder whatever screen is up, and the radio returns to normal 3-VFO use with A and B free. APRS mode, Tracker, KISS, Pager/P2000 and JL1 hold slot C one at a time; switching names what it turned off, and switching the decoder off puts back what it replaced. Received messages go to the Event Log with an unseen count, a toast (Popups, 0 4 4) and the message sound. The slot C card shows "JL1 Decoder", the frequency, messages heard and "Raw audio, speaker muted". PTT or OK on slot C opens the JL1 Tool; hold MENU on C opens the decoder settings. Decoding is best-effort beside voice: heard voice on A/B, a transmission, SSTV/ACARS screens and exclusive modes pause it, and it resumes after.
- Without the background decoder, use a free active slot (A or B recommended). It is temporarily overlaid with simplex FM, no CTCSS/DCS or offset, default **434.750 MHz**. Normal VFO/channel settings are not overwritten. Other audio decoders and APRS automatic TX wait while the tool is active; existing P2000 FLEX decoding code is not changed.
- The JL1 frequency is free over the radio's whole transmit range -- the hardware TX windows (TX-41): **18-64 MHz** (11 m CB, 10 m, 6 m and everything between, chip 1 through the band relay), **136-174**, **200-260** and **400-520 MHz**. Left/right or knob tunes in 12.5 kHz steps, jumping the gaps between those windows; hash (#) opens six-digit frequency entry, e.g. 434750 or 027185, followed by OK, and a frequency outside the TX windows is refused. The frequency is the decoder's setting (0 4 7 2) and is kept across power cycles. MENU 0 4 7 5 is the **10 m preset, 29.600 MHz FM**. Arriving below 64 MHz starts transmit at Low power, as tuning a VFO there does (TX-36): the stock whip is no antenna for those bands and nothing measures the match, so use a proper antenna and raise the slot's power on home (hold 2) only when you mean to. Whether a send actually keys still follows the region band plan / Extend TX rules, exactly as voice does.
- **HF receive (MENU 0 4 7 6, or HF mode's options row 5 "JL1 decode")**: opens HF mode (0 3 3) with the JL1 decoder claiming the audio route as the SSTV screen does -- the SI4732's audio reaches the same PA2 decoder route -- so JL1 is heard over the full HF range the SI4732 covers (AM, and USB/LSB/CW to 30 MHz with the SSB patch), tuned with HF mode's own keys, band list and frequency entry. Heard messages land in the Event Log with toast and sound, the screen shows "JL1 RX: receive only", and leaving HF mode pauses it (coming back resumes). HF is **receive only**: there is no SSB transmit path, so a directed message heard on HF is never ACKed; answer on 10 m FM or 70 cm. PTT in HF mode keeps its normal meaning (voice on chip-1 FM/AM 18-64 MHz, refused on the SI4732's frequencies and modes). While HF mode is open everything else pauses as usual, the slot C decoder included -- nothing goes deaf silently: the JL1 HF state is on the HF screen and in 0 4 7 6.
- PTT or OK opens the JL1 menu: 1 Event log, 2 Free text, 3 CQ (callsign announcement), 4 Quick send, 5 Heard stations, 6 Repeater: Off/On (toggle, kept across power cycles), 7 SSID: -7 (JL1's own station SSID editor: knob/◀▶ or type 0-15, kept across power cycles). Choose with digits, arrows or knob, then OK; digits only select, OK confirms, so nothing transmits by accident. A carrier on the channel is only noted ("Carrier on channel"); sending is never refused for it. The callsign is taken from the station callsign setting (2–10 uppercase letters/digits or /). Free text: multi-tap keypad, star cycles ABC/abc/123, hash adds a space, BACK deletes. OK transmits at most 64 bytes as one CHAT fragment to broadcast *. (The keypad types ASCII; text from the companion app or another station may be any UTF-8, see below.)
- Quick send lists sixteen templates, numbered 01–16 (01 CQ CQ CQ, 02 QRV VOICE, 03 QRV JL1, 04 QSL, 05 ROGER, 06 PSE REPEAT, 07 STANDBY, 08 CALL ME, 09 QSY VOICE, 10 SIGNAL TEST, 11 REPORT PSE, 12 ALL OK, 13 NEED HELP, 14 QRT, 15 73, 16 BEER TIME). Scroll with the knob or ▲▼, or type the two digits; OK sends the selected one as a CHAT broadcast "<callsign> <template>" (for example "PD1XYZ QRV VOICE"). Star marks the selected template as the favourite (shown with a * in the list, kept across power cycles; 02 QRV VOICE until changed), and PTT in the Quick send list sends the favourite at once. Hold BACK leaves the tool; BACK during TX cancels.
- While the tool is open, and continuously on slot C with the background decoder on, the decoder gets raw audio with no squelch gating (the 53 ms preamble is shorter than any squelch decision); the squelch only feeds carrier detection at a fixed low level. The tool screen says "Raw audio to decoder", or "Decoder on C | raw audio" with the background decoder on. The terminal shows status and a new-message count only; received CQ, HELLO, CHAT and ACK frames appear under JL1 in Event Log (menu 1, or filter via left/right). Opening the log from the tool keeps the tool decoding behind it; BACK returns to the tool. In that log, hold MENU opens the log's options as everywhere — Mark all read, Clear the log (asks first, as a destructive action), Decoder settings — and BACK from the options returns to the log, the tool still open behind it; choosing Decoder settings or 0 Full menu closes the tool first (the background decoder, if on, keeps slot C). Heard stations (menu 5) lists who was heard, newest first from the Event Log: the sender, how long ago its newest message arrived, and the grid square its message carried, with the distance when this radio's own position is known (GPS fix or fixed position). It is derived from the log, so it needs no state of its own and clearing the log clears it.
- Every received message is logged, directed to another station included (a retransmission of a fragment already logged inside the dedupe window is the one exception, see ACKs below): directed CHAT shows as "SRC > DST: text". A whole web fragment (180 bytes) plus its heading is kept (256 display bytes, in the event log's part records past 64, chunked on UTF-8 boundaries so a character is never split across records, so the detail shows the full text; ◀▶ page a long detail); anything longer -- or whose character boundaries would need a fifth record -- is cut with an explicit trailing "...". Multi-fragment messages are shown fragment by fragment, labelled "[Part i/n]", each fragment whole — no reassembly, so a missing fragment loses nothing else.
- **Send location (MENU 0 4 7 7)**: Off (the default), Grid, or Grid+GPS — see "Send location" below.
- **JL1 repeater (JL1 Tool menu item 6)**: Off (the default) or On — repeat eligible broadcast CHAT/CQ, directed CHAT and its ACK in transit, with a relay header/trailer, see "Repeater" below.
- **Identity (CALL-7)**: the JL1 identity is the station callsign plus JL1's own SSID (JL1 Tool menu item 7, default 7, the handheld; SSID 0 is the bare callsign). APRS-style numbering only: the JL1 SSID is a JL1 setting of its own, fully separate from the APRS decoder and its SSID (MENU 0 5 5 1) — changing one never touches the other, and setting the JL1 SSID never puts APRS on slot C. Frame source, text prefix, ENC prefix, ACKs, BBS and the companion STATUS all carry `CALL-7`, so the handheld and the home station/PC with the same call are different stations. Directed traffic to the bare callsign still lands and is ACKed from `CALL-7`; another SSID is another station. Heard stations plot the originator of a relayed message, never the repeater (the repeater appears only from its own beacon/CQ/chat).
- **ENC encryption (MENU 0 4 7 8)**: Off (the default) or On; **ENC key (0 4 7 9)** sets the passphrase, **Clear ENC key (0 4 7 0)** forgets it — see "Payload encryption (JL1 ENC)" below.
- ACKs follow the web semantics. A directed CHAT addressed to this station (dst is the callsign, or callsign@user) is ACKed automatically — tool open or background decoder alike — with the web ACK payload (acked msgId, received-fragment bitmap, SNR unknown, no speed suggestion). The sender may share this station's callsign under another identity (for example `PD1XYZ@19XX01` in Studio on the operator's PC writing to the radio's plain `PD1XYZ`): that is another station, not an echo, and it is ACKed; only src == dst exactly is an echo. The ACK answers as the identity the radio was addressed by (the plain callsign, or `callsign@user` as sent), because the web session matches an ACK's source against the destination it sent to, exactly. Broadcast and another station's traffic are never ACKed; a fragment already ACKed is not ACKed again unless flagged a retransmission. A retransmitted fragment is ACKed again but logged, counted and toasted only once (dedupe window ten minutes, as the web session; a later fragment of the same message still logs as its own part), so the Event Log and the companion app show it once. At most two ACKs wait for the channel, none keys over a voice transmission, a keying refusal keeps the ACK queued (retried once a second), and a stale one is dropped after a minute, never retried past that. A received ACK is logged as "ACK SRC > DST msg N"; one matching the last message this radio sent also sets the tool status to "ACK received". On the radio itself CQ, free text and templates are broadcast; the companion app's directed send (below) is the directed path, and its ACK sets the tool status as above. Address the PC by its full identity (`callsign@username`, as heard) for that ACK: the web session only answers frames addressed to its exact identity. Directed retry/session handling stays with the endpoints; relay is the opt-in repeater below, and BBS frames ride the companion route below, never the chat log.
- Unread and the lamp: a received directed, broadcast or CQ message from another station is unread until read -- it counts in the unseen/badge (the red LED pattern) and its log entry carries the unread mark. An ACK and this station's own identity coming back through a repeater are logged and count as heard, but are never unread and raise no toast or sound. Opening the JL1 event log (tool menu 1, or MENU 0 4 7 3) marks its JL1 entries read, and a message arriving while that log is open is read as it lands; reading in the companion app marks the same entries through read sync (sub-op 7 below), so log, app and lamp always agree, across restarts too.
- Transmit power is the JL1 slot's own power: on home with slot C active, hold 2 cycles Low, Mid, High for JL1 (the quick settings' Power row does the same), and the card and toast name the power JL1 actually sends at. It is not the APRS power (0 5 6 3), which stays for when APRS holds slot C again.
- Weak analog signals: the decoder is level-invariant (a clean signal decodes to about -60 dBFS peak in simulation, far below any analog level), and its sync threshold is set for quiet, noisy, de-emphasised audio — the kind a PC modem decodes through a data port while the radio's de-emphasised path tilts it. Simulated thresholds (5/5 decodes): Normal QPSK at 6 dB SNR flat and 8 dB with a 750 us de-emphasis tilt, Robust BPSK at 4 dB flat and 6 dB tilted. Robust mode therefore needs no better audio than Normal — it is the mode for weak paths, about 2 dB better; Fast 16-QAM is the demanding one. What still defeats it is a signal under those SNRs, heavy clipping, or a carrier offset beyond the small SSB tuning error the decoder covers.
- The transmitter uses Normal QPSK; receiver understands Robust BPSK, Normal QPSK and Fast 16-QAM profiles. Transmit is FM only, on any frequency in the radio TX windows above; HF SSB/AM is receive only, and the decoder's carrier-offset handling covers small SSB tuning errors -- tune for the clearest audio, as with SSTV.

## Companion app: the binary JL1 link request (Bluetooth / cable)

JL1 Chat (DX Jungle, DXJungle.nl) sends through the radio over the
Ferrite link with a binary request, type `0x65` (answer `0xE5`, status
byte first as every link answer). `HELLO`'s capability byte carries the
JL1 bit (8), the JL1 BBS bit (16), the JL1 fragment bit (32) and the JL1 read-sync bit (64) in every build, the user build included — the request needs
no line commands, which stay bench-only (decision 347). The payload's
first byte is a sub-op:

```
0  status   no further bytes
1  send     [dst_len][dst][text_len][text]   directed chat, plain words, ACK requested
2  cq       [text_len][text]                 broadcast chat, plain words
3  quick    [index 1-16]                     a Quick Send template, as the tool sends it
4  set ENC  [on u8][key_len u8][passphrase]  JL1 payload encryption on/off and key (below)
5  BBS      [kind 0xB/0xD][dst_len][dst][msg_id u16 LE][frag_idx][frag_count][flags][payload_len][payload]  one BBS fragment (below)
6  fragment [frag_id][index][count][slice]   one slice of a fragmented JL1 request (below)
7  read sync [count 0-16][seq u32 LE x count]  mark JL1 log entries read (below)
```

Sub-op 6 fragments the link request itself: the Bluetooth module
probabilistically corrupts multi-chunk frames over ~40 wire bytes, so
the app splits a long JL1 request payload (`[sub_op][body...]`, any
sub-op but 6) into slices small enough that every wire frame stays
under that, and the radio reassembles and dispatches it once. Bounds:
count 2–16, index < count, slice 1–64 bytes, reassembled at most 240
bytes. Each slice answers status 0 then `[6][frag_id][index][0]`
stored, or the same with a trailing 2 when invalid; the slice
completing the assembly answers the real JL1 answer instead, in its
normal format with no fragment header. Slices may arrive out of order
and duplicates are acked stored again, never double-stored; a
duplicate of a completed assembly's slice returns the cached real
answer without dispatching (or transmitting) again, until the next
assembly starts. One assembly slot per session: a new frag_id
replaces a stale partial, and a partial expires after 10 s. A header
too short to ack (under 4 payload bytes) answers status 3 (bad
argument), as a fragment of a fragment is refused with the trailing 2.
Unfragmented requests are unchanged.

Sub-op 7 is read sync: the app marks JL1 event-log entries read by
their log sequence numbers (the seq the log records over the link
carry), so reading in the app also clears the radio's log entry,
unseen count and badge/LED, and the other way round opening the JL1
log on the radio marks its entries read for the app. The answer is
status 0 then `[marked u8][jl1_unseen u16 LE][log_top_seq u32 LE]`,
the top sequence as `LOG_READ` defines it; count 0 only queries.
Unknown, already-read and non-JL1 sequence numbers are skipped
silently, so resending after a disconnect is safe; a count past 16
or a length that is not exactly `2 + 4 x count` answers bad
argument. The mark is the log record's own read byte in flash: it
survives a restart, and the unseen count is derived from the stored
log at power-on, so the lamp is right after a reboot either way.
One request is one store job however many it marks, so a batch
never overflows the write queue. An older app never sends sub-op 7
and ignores caps bit 64; nothing else on the link changes.

The identity and the Send location choice live in the radio, not in
the app: `send` and `cq` carry plain words only and the radio
composes the on-air text around them, in the tool's own forms (see
[JL1-PROTOCOL.md](JL1-PROTOCOL.md)). Directed and broadcast plain
text goes out as `<identity> <words>`, with the location appended
when MENU 0 4 7 7 chose one — for example a directed `QRV JL1` to
19XX01 is `01 06 "19XX01" 07 "QRV JL1"` and transmits
`PD1XYZ QRV JL1` (plus ` JO22NC` with Send location Grid). A
broadcast starting with the token `CQ` is a CQ announcement, sent as
the tool's CQ frame: bare `CQ` (`02 02 "CQ"`) transmits the CQ
announcement shown as `CQ PD1XYZ` (plus the location when chosen),
and `CQ <words>` keeps the words after the identity, shown
`CQ PD1XYZ <words>`. The app's HELLO/beacon arrives as such a `cq`
text. `quick` composes the template the same way, as the tool does.
(The tool's own free text is the one exception: typed on the radio,
it goes as written with only the location appended.)

An older app that already prefixed this radio's identity or appended
a grid/GPS gets no second one: `CQ PD1XYZ JO22NC` from an old app is
the same announcement, once, and `PD1XYZ hello JO22NC` goes exactly
as written. The text is UTF-8: emoji and accented letters (🙂🐒, é, ë)
go exactly as written, in directed and broadcast sends alike, and
received emoji/accents are kept exactly in the Event Log and for the
app -- the radio's own screen shows one `?` per character its font
lacks (accents it has, emoji it does not). Invalid UTF-8 and control
characters are refused (`jl1: text must be printable text`). The
composed text must fit the one 64-byte fragment -- the limit is
bytes, so an emoji counts four and an accented letter two: if it
does not fit, the location is dropped whole first, the words are
never cut, and words that still do not fit are refused
(`jl1: text too long (64 max)`).

A queued send answers status 0 and the message id (u16,
little-endian). The status answer is status 0, then the state (0
off, 1 decoder on, 2 tool open), the JL1 frequency (u32
little-endian, 10 Hz units), the messages heard since power-on (u16)
and the last sender (length, text; length 0, none yet). Appended
after that — so an older app reading only the original answer is
unaffected — come the radio's identity (length, text; length 0, no
callsign set), its grid square (length, text; length 0, no position
known), the Send location choice (u8: 0 off, 1 grid, 2 grid+GPS),
whether a position is known (u8), and only then the position itself
(latitude, longitude: i32 little-endian, degrees × 1e7). The position
is the send location's source: the radio's own GPS fix, else the
fixed position (MENU 0 6 9); the grid and position are reported
whatever the Send location choice, which rides as its own byte.
Appended last, again so an older app stops before it: JL1 ENC on
(u8) and a key set (u8), never the key itself. A
send the radio won't queue answers status 4 (refused) with the
reason as UTF-8 text; a malformed payload answers status 3 (bad
argument).

The decoder must be on (MENU 0 4 7) or the tool open; the frame queues
on the same bounded TX path as the tool, on slot C while the decoder
holds it. A refusal says why (`jl1: decoder off (MENU 0 4 7)`, `jl1: no
callsign set`, `jl1: busy`, `jl1: text too long (64 max)`, `jl1: bad
destination or callsign`) and queues nothing. Nothing transmits
without the explicit request, a carrier never refuses a send, and
region/Extend TX rules apply as for voice. The request sits past the
link authorisation, as `MSG_SEND` does: with the PIN lock on, a
Bluetooth session that hasn't given the PIN reads no status and
transmits nothing until `AUTH` (LINK-30).

The same four operations exist as a terminal command for bench builds
(line commands), with the same checks, refusals and radio-side
composition — the text is plain words there too:

```
jl1 send <dst> <text...>   directed chat to one station, ACK requested
jl1 cq <text...>           broadcast chat; a leading CQ token is a CQ announcement
jl1 quick <01-16>          a Quick Send template, as the tool sends it
jl1 status                 decoder state, frequency, heard, last sender, identity, location
```

Its answer is `jl1: queued <id>` once queued; `jl1 status` only reads,
the sending forms transmit.

## Payload encryption (JL1 ENC)

Optional payload encryption, off by default; the full wire/crypto
specification for other developers is in
[JL1-PROTOCOL.md](JL1-PROTOCOL.md) ("Payload encryption (JL1 ENC)"),
copyright © 2026 DX Jungle (DXJungle.nl). Only the operator's words
encrypt; the header and the identity/location prefix stay readable,
so ACKs, heard lists and reporting keep working.

> **Warning:** encrypted traffic may not be permitted on all bands.
> Identification stays readable, but the operator is responsible for
> using ENC only where the band and service allow it. The ENC key
> screen says the same on the radio.

- **MENU 0 4 7 9 "ENC key"** (shows Set or None, never the key) opens
  passphrase entry: multi-tap like the other text entries (star
  cycles ABC/abc/123/Sym, hash adds a space), up to 16 characters on
  the radio, typed masked (stars, the last character showing while
  typed) and never shown again. OK starts deriving the key
  (PBKDF2-HMAC-SHA256, 8,192 iterations, sliced between UI passes
  so the radio stays responsive and never resets); the toast says
  "key deriving..." and then "key set" when the derived key swaps
  in. Only the derived key is stored; the passphrase itself is
  never stored. OK with an empty entry leaves the key unchanged.
  While a derivation runs, JL1 sends refuse with "key deriving,
  wait" (never plain, never under the key being replaced).
- **MENU 0 4 7 8 "ENC encryption"** turns encryption on or off for
  sending. On with no key set is refused with the reason. The JL1
  tool screen shows "ENC on" / "ENC off" (and "key set") so the state
  is visible before sending.
- **MENU 0 4 7 0 "Clear ENC key"** (the tenth row, digit 0; the help line shows it as 0 4 7 10) asks
  first, then forgets the key and turns ENC off. The nonce counter
  is kept, so setting the same passphrase again never reuses a nonce.
- With ENC on, everything the radio sends encrypts the words: tool
  CQ (no words), tool free text (the draft as typed, identity and
  location in the readable prefix in front), Quick Send templates,
  and the companion app's directed/broadcast/quick sends (the app
  still sends plain words; the radio encrypts). A send is never
  silently sent plain instead: no key, or words too long, refuses
  with the reason.
- Capacity: an encrypted payload is at most 120 bytes in one
  fragment; overhead is 29 bytes plus the readable prefix, so with
  prefix `PD1XYZ JO22NC ` up to 77 bytes of words fit, with
  `PD1XYZ ` up to 84. The location is dropped first when words do
  not fit, then the words are refused whole
  (`jl1: text too long (ENC 120 max)`). The radio's own free-text
  draft still holds 64 characters; longer words come from the app.
- Receiving: with a key set and authentication OK, the Event Log,
  toast and companion app read the plain prefix plus the decrypted
  words. With no key, a wrong key or a tampered frame, they read the
  prefix identity with `[encrypted]` (for example
  `PD1XYZ JO22NC [encrypted]`) — never gibberish. A directed
  encrypted message is ACKed either way. A set key decrypts received
  traffic even while ENC is off for sending. Plain traffic is
  unchanged.
- Companion app: sub-op 4 sets ENC over the link —
  `[4][on u8][key_len u8][passphrase]`, key_len 0 keeps the key
  already set, a passphrase of 1–64 bytes replaces it (only the
  derived key is stored). It sits past the same authorisation as the
  sending sub-ops and answers status 0 **at once** — never after the
  key derivation, which is sliced between UI passes so the link and
  the watchdog never wait on it — with
  `[enc_on u8][has_key u8][deriving u8][progress u8]`. The first two
  bytes are the state in force now; with a passphrase `deriving` is
  1 and they change only when the derivation finishes and the key
  swaps in. Poll the status sub-op (which appends the same four
  bytes last) until `deriving` is 0 (`progress` is percent, 100 when
  none is under way) before sending: a send, a second set or a
  toggle while deriving refuses with `jl1: ENC key deriving, wait`.
  Turning on with no key, or an unusable passphrase, refuses with the
  reason as text (status 4); a malformed payload answers status 3.
  There is no clear-key operation over the link; clearing is
  MENU 0 4 7 0 on the radio (and cancels a derivation under way).

## Send location

MENU 0 4 7 7 "Send location" chooses what location goes out with this station's own CQ and messages: **Off** (the default — a location is never sent without this choice), **Grid**, or **Grid+GPS**. The grid is what we send; GPS coordinates are an optional extra on top of it. The text formats and parsing rules are a protocol-level convention for all JL1 implementations, specified in [JL1-PROTOCOL.md](JL1-PROTOCOL.md) so other developers can adopt them unchanged.

- With Grid or Grid+GPS chosen, the default CQ reads `CQ <callsign> <grid>` — for example `CQ PD1XYZ JO22NC`, a 6-character Maidenhead square in capitals. Quick Send templates, companion-app messages and the tool's free text get the square appended: `PD1XYZ QRV VOICE JO22NC`.
- Grid+GPS additionally appends the GPS fix's coordinates after the square, 4 decimals — but only on beacons (the bare CQ announcement, no words): `CQ PD1XYZ JO22NC 52.0907N 5.1214E`. Chat, directed, CQ-with-words, Quick Send and free text carry the grid alone, so coordinates never eat the 64-byte text budget. Coordinates are only sent when there is a fix; without one, Grid+GPS sends just the grid.
- The square comes from the radio's own GPS fix, or from the fixed position (MENU 0 6 9) when there is no fix. A phone position does not count.
- With no position known at all, the message goes without a location (a toast says so) and is never refused — no location is ever invented. If the location does not fit the 64-byte fragment, the text is sent whole without it, also with a toast; text is never silently cut.
- ACKs never carry a location. Receiving needs no change: the location is plain text in the Event Log, readable by web stations and other radios alike.

### Why callsign and grid travel inside the message

The callsign and grid are deliberately part of the message text itself, not side information. PSK Reporter reporting needs the callsign and grid of every station heard, and working out the distance between heard beacons or stations needs the grid from both ends. If that data only lived in a header or a system line, a receiving station could not use it once the message is stored, forwarded or exported.

That separation also holds for the display: a future UI may suppress system information and show messages only, but that is presentation. The callsign and grid stay in the message, available for parsing — for a heard list, for distance calculation, and for reporting — whether or not the screen chooses to show them.

### PSK Reporter: working via Studio

PSK Reporter reporting works. JungleLink Studio reports heard JL1 stations to PSK Reporter as mode JL1, using the callsign and grid from this convention, and the spots appear live on the PSK Reporter map — confirmed 22 December 2026: a monitor on 27.250 MHz (11 m), software DXJUNGLE.NL, listed as an active JL1 monitor on 11 m. The handheld itself does not report directly (it has no internet connection); the Studio/gateway station that hears it does the reporting. So a Monkey Talkie sending `CQ <callsign> <grid>` can be spotted on PSK Reporter by any Studio station that hears it.

### Planned, not implemented

- Showing the bearing to a heard station or beacon, from both grids (the Heard stations page shows the distance; bearing is not shown yet).

On the handheld the grid is sent (when the option is on), shown as plain text in the Event Log, and parsed back for the Heard stations page.

## Validation

- Firmware base is Ferrite v0.9.19 (merged from upstream FerriteFW/ferrite, retaining JL1, P2000 FLEX and Monkey Talkie branding; JL1 menus unchanged, mute speaker at MENU 0 5 9 6 only silences Pager/P2000 when the user turns it on, so P2000 stays audible after updating). The next JL1 Chat Edition build is Monkey Talkie 1.0.20 (About, MENU 0 9 8, shows `MT1.0.20` and "Unofficial"), prepared as a `monkey-jl1-v1.0.20` prerelease; see `docs/releases/v1.0.20.md`. Once it is published and the catalogue update lands, v1.0.20 becomes the preselected default catalogue choice in the web flasher and v1.0.19 remains the previous choice; until then v1.0.19 stays the default (the old pinned stable v1.0.5 was removed from the flasher choice on 25 December 2026; its GitHub release is untouched). See `docs/WEB-FLASHER.md` for the publish steps.
- cargo test -p ferrite-core --test jl1 --locked exercises CRC and one-frame bounds, cross-language web modem audio vectors for all three speeds, and radio waveform loopback.
- JL1 ENC (shipped in MT1.0.14): the RFC 8439 AEAD/Poly1305 vectors and the shared JL1 vector in JL1-PROTOCOL.md pass; unit tests cover encrypted broadcast/directed/CQ/Quick/tool roundtrips, wrong/no key and tamper placeholders, directed ACK and dedupe with ENC, the 120-byte capacity and location drop, nonce-counter persistence across a reboot, old settings records loading ENC off, and the link sub-op 4/STATUS append. Simulator journey and goldens cover the ENC menu rows, masked key entry, tool ENC status and clear confirm. Host suite, bench-feature suite, stackcheck, slowcheck, stallcheck and regcheck pass locally. Hardware-confirmed 25 December 2026: the key set from the JL1 Chat Android app into the radio, the radio then sending encrypted standalone, and ENC on/off all work on the real radio.
- Web PCM vectors: encode frame from PD1XYZ to * with message ID 0x1234, text "Hallo Jungle!", CHAT/broadcast. jlModulate(frame, 0/1/2), samples rounded to signed little-endian i16 with multiplier 12000. The fixture came from the exact web implementation, not radio code.
- Bench/OTA checks still needed: boot and flash compatibility on the RT-950 Pro, receiver audio calibration and filter response, packet timing at 12 kHz, DSP processing deadlines and RAM, interoperability in both directions. Use a dummy load/compatible receiver first, then an authorized FM channel. Test cancellation, RX on return, and P2000 reactivation after closing JL1. Unsigned development artifact only, not a production firmware recommendation.


## BBS via the companion app (JL5)

JL1 Chat's BBS tab (Monkey Talkie mode) talks to a gateway station
through this radio: the app owns fragmentation/ARQ (64-byte
fragments, window 1) and the radio carries the frames. `HELLO` caps
bit 16 advertises it; sub-op 5 (above) sends one `0xB` request or
`0xD` ACK fragment with the radio's callsign as source, and received
`0xB`/`0xC`/`0xD` frames for this station (or broadcast) are pushed
raw to the app as `EVENT` kind 9 under subscription mask 128. The
radio itself ACKs directed `0xC` responses with `0xD` (cumulative
bitmap, as chat), so the app never ACKs over Bluetooth. BBS frames
never become chat bubbles or event-log chat on the radio. BBS is a
public room: with ENC on (0 4 7 8) a BBS send is refused with the
reason — turn ENC off for BBS. The decoder must be on (0 4 7) as for
chat sends, and the identity stays in the radio. A queued Ok from
sub-op 5 means the radio accepted the fragment, not that it is on
air yet: the STATUS answer's last append byte is the last send's
state (0 idle, 1 queued/keying/playing, 2 sent, 3 failed/dropped,
4 chat ACK received), so the app can tell queue acceptance from a
frame that really transmitted. A queued send waits bounded (30 s)
for a free channel instead of dropping silently when a relay copy,
ACK or voice transmission is keyed at that moment. Wire details:
[JL1-PROTOCOL.md](JL1-PROTOCOL.md), "BBS kinds (JL5)".

## Repeater (JL1 Tool menu item 6)

Off by default. On, the radio repeats eligible **broadcast CHAT/CQ**,
**directed CHAT in transit** and that exchange's **ACK in transit**
(so a directed conversation works through the repeater both ways;
the radio never ACKs other stations' traffic itself and never
repeats its own ACKs) — never HELLO or BBS, never traffic addressed
to this radio, never its own messages, never a frame that already
came through this radio — with
the originator, destination and payload core unchanged and a relay
extension trailer appended (hop count/limit, origin, last relay,
path; flags `0x20`/`0x40`). Hop limit starts at 3 and decrements;
a spent limit drops. Copies dedupe (ten minutes broadcast, briefly
for a directed exchange so retries still relay) and queue four deep,
first in first out behind your own sends and ACKs (you always go
first; a fifth eligible frame while the queue is full drops, the
four waiting stay). A copy is due 1.2-3.0 s after reception (delay
plus jitter, so repeaters do not key together) and then listens
before it talks: it keys only when the JL1 channel has been free --
the slot's carrier sense, the squelch decision (RSSI and noise) at
the decoder overlay's fixed low level, so any signal on the
frequency counts, voice included, not only a decoded JL1 frame;
squelch level 0 and monitor do not fake a carrier -- continuously
for a 350 ms silence gap, which also absorbs carrier flicker on a
raw FM slot. Busy at the due moment, or a gap still too short,
defers the copy by 300-999 ms (seeded deterministically from the
message and the deferral count, so two repeaters back off
differently), at most 40 deferrals, and every copy expires hard
30 s after it queued: past that it drops and never sends, however
long the channel or the operator held it. Hearing another
repeater's copy of a queued message while it waits cancels ours --
matched on the originator identity (sender, destination, kind,
fragment and the original message id; the acked id and bitmap for
an ACK), never on the text alone, so the same words under another
message id do not cancel; a CQ carries message id 0, has no
identity to match, and never cancels. Manual sends (PTT, Quick
Send, free text, the companion app) are never delayed by any of
this, and neither are this station's own ACKs: an ACK is the
time-critical answer to a directed message, already bounded (two
waiting, a minute stale, never over voice), and holding it for a
silence gap would only invite the sender's retry; an ACK in transit
through the repeater listens before talk like every queued copy. Heard relayed
traffic logs with a ` [via <station> h<hops>]` suffix. No repeating
while JL1 decoding is off or from HF receive. Honest limits: one
decoder audio route, half-duplex — while the radio transmits it is
deaf on the JL1 slot, and each repeat takes a whole frame time on
channel. Full spec: [JL1-PROTOCOL.md](JL1-PROTOCOL.md),
"Relay / multihop extension trailer".

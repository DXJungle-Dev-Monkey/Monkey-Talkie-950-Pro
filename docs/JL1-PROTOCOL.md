# JL1 protocol conventions for implementers

**Credits: DX Jungle / Dev-Monkey — https://dxjungle.nl**

JungleLink (JL1)
Created and originally developed in 2026 by PD1TWO (Dev-Monkey), founder of DX Jungle, the Netherlands.
https://dxjungle.nl

This statement covers the JL1 protocol and the DX Jungle additions
only. The firmware foundation is Ferrite by Alex Harvey ("Infamy")
and its contributors, PolyForm Noncommercial 1.0.0 — see
[../LICENSE.md](../LICENSE.md), [../AUTHORS.md](../AUTHORS.md) and
[../NOTICE](../NOTICE).

JungleLink (JL1), copyright © 2026 DX Jungle. The wire format — modem,
framing and ARQ — is defined by DX Jungle's web implementation and its
protocol document (`docs/junglelink-protocol.md` in
DXJungle-Dev-Monkey/dxjungle, branch `feature/junglelink-studio`). This
document does not redefine that wire format. It records the text-level
conventions that every JL1 implementation — web tool, Android client,
handheld firmware — should follow so that heard lists, distance
calculation and reporting work the same everywhere, whoever built the
client.

## Text encoding: UTF-8, counted in bytes

CHAT and CQ payload text is UTF-8. Emoji and accented letters are
ordinary text and travel exactly as written -- for example
`PD1XYZ héllo 🙂🐒 JO22NC`. Control code points (below U+0020, U+007F,
and the C1 range U+0080–U+009F) are not text: a sender refuses them,
and invalid UTF-8, rather than putting them on air.

Length limits are in **bytes**, not characters. This radio composes
one fragment of at most 64 bytes including the identity and location,
so an emoji counts four of those bytes and an accented letter two;
words that do not fit are refused whole, never cut, with the location
dropped first. Receivers keep valid UTF-8 exactly in their logs and
exports; a display that lacks a glyph (the radio's own font has no
emoji) shows one `?` per missing character, and each invalid byte or
control code point received becomes one `?` without breaking the text
after it. Stored text is chunked on UTF-8 boundaries, never inside a
character, so every stored record decodes as UTF-8 on its own.

The callsign, grid and coordinate tokens below stay plain ASCII, so
the parsing rules are unaffected by the rest of the text.

## Station identity: callsign + SSID (APRS-style)

JL1 adopts the APRS SSID numbering system for its station identity: `CALL-SSID`, SSID 0-15,
written `-7` style (one or two digits, no leading zero; SSID 0 is the
bare callsign, as APRS writes it). The handheld is `-7` (APRS:
handheld/portable), so a handheld `PD1XYZ-7` and the same operator's
home station or PC `PD1XYZ` are different stations on the air, never
duplicates. Suggested SSIDs, following APRS practice: `-7` handheld,
bare/`-0` home station, `-1` to `-4` gateways/repeaters/BBS or
second stations, `-9` mobile, `-15` other. The identity is used
whole everywhere: frame source, the text prefix below, the ENC
readable prefix and AAD source, ACK source, BBS source, and the
relay trailer's ORIGIN / LAST_RELAY / PATH / GATEWAY identities.
An `@user` suffix may still follow the station identity
(`PD1XYZ-7@HOME`, `PD1XYZ@HOME`).

On this radio the JL1 SSID is JL1's own setting (JL1 Tool menu
item 7, default 7, 0-15): APRS-style numbering only, fully separate
from the APRS decoder and its SSID setting (MENU 0 5 5 1). Changing
one never touches the other, and setting the JL1 SSID never takes
slot C for APRS. SSID 0 sends the bare callsign.

Back-compat: a directed frame addressed to the bare callsign is
still recognised by the `-7` handheld and ACKed — answered from
`CALL-7`, so the sender learns the handheld's real identity. A frame
addressed to another SSID (`CALL-9` to a `CALL-7` radio) is another
station and is not ACKed. A frame from the bare callsign to `CALL-7`
(the home station writing to the handheld) is a different station,
not an echo; only the radio's own full identity heard back is an
echo. Heard lists plot `CALL` and `CALL-7` as separate stations.
Gateways and apps should address the full identity the radio
reports (companion STATUS); the bare form is a migration path, not
the address to keep using.

## Callsign and grid inside the message text

CHAT and CQ text carries the sender's identity in the text itself:
callsign first, grid square last. This is a convention on the payload
text only; it changes no frame, header or modem parameter, and the
protocol version stays 1.

### Formats

- Beacon (a bare CQ announcement, no words): `CQ <CALLSIGN> <GRID6>`,
  optionally followed by GPS coordinates:
  `CQ PD1XYZ JO22NC`
  `CQ PD1XYZ JO22NC 52.0907N 5.1214E`
- Ordinary messages (chat, directed, CQ with words, quick-send
  templates, free text): the callsign leads and the grid square is
  the last token. GPS coordinates do not ride on these, so they never
  eat the 64-byte text budget:
  `PD1XYZ QRV VOICE JO22NC`

`<GRID6>` is a 6-character Maidenhead locator in capitals, matching
`[A-R]{2}[0-9]{2}[A-X]{2}` (for example `JO22NC`). It comes from a GPS
fix or from a fixed position the operator entered; never from a guessed
or stale position presented as current.

GPS coordinates are decimal degrees with 4 decimals and the hemisphere
letter attached, latitude first: `<lat><N|S> <lon><E|W>`, no sign
character (for example `52.0907N 5.1214E`, `33.8688S 151.2093E`).
Latitude is 0–90, longitude 0–180.

### Sending rules

- Location is opt-in. The option defaults to off in every
  implementation: a grid or coordinates are sent only when the operator
  turned the option on. GPS coordinates are a separate, more precise
  step on top of the grid (on this radio: MENU 0 4 7 7 "Send location"
  Off / Grid / Grid+GPS), never sent when only the grid was chosen.
  Grid+GPS means: the grid on every message, the coordinates only on
  beacons (bare CQ announcements). Receivers still accept coordinates
  after the grid on any message, for older senders.
- With the option on but no position known, send the message without a
  location. Never invent one, and never refuse or delay the message
  because the location is missing.
- If the location does not fit the fragment, send the text whole
  without it; never silently cut the operator's text to make room.
- ACKs never carry a location. HELLO/CONNECT keep carrying the grid in
  their binary payload as the wire format defines; this convention is
  for CHAT/CQ text, which is what heard lists and logs actually store.

### Companion apps: the radio composes

When a companion app sends through a radio (on this radio the binary
JL1 link request, type `0x65`; see JL1-TOOL.md), the identity, grid
and Send location choice live in the radio and the app sends plain
words only. The radio composes exactly the formats above:
`<identity> <words>[ <location>]` for directed and broadcast text,
and a broadcast starting with the token `CQ` as the CQ announcement
`CQ <identity>[ <words>][ <location>]`. An older app that already
prefixed the radio's identity or appended a grid/GPS gets no second
one. If the composed text passes the 64-byte fragment limit (bytes, so
an emoji counts four), the location is dropped whole before the words
are ever refused, and the words are never cut. The app reads the
radio's identity, grid, Send location choice and position back from
the status answer, so it needs no callsign or location settings of
its own.

### Parsing rules for receivers

- Strip an optional trailing coordinate pair first (two tokens matching
  the `<lat><N|S> <lon><E|W>` shape above). The grid is then the last
  remaining token, if it matches `[A-R]{2}[0-9]{2}[A-X]{2}`. Senders
  use capitals; receivers should match case-insensitively and normalise
  to capitals.
- The callsign is the first token, or the second token when the first
  is `CQ`.
- Everything between callsign and grid is the message text. Unknown or
  extra tokens are ignored, and a message is never rejected, hidden or
  treated as invalid because the grid or coordinates are missing or do
  not parse — older clients send plain text, and that stays valid.
- Directed addressing stays in the frame header: source and destination
  identities there decide routing and ACKs. The text convention is
  supplementary. If header and text disagree, trust the header for
  addressing; the text identity is a claim, like every callsign heard
  on air, not authentication.

### Why the identity travels in the text

Reporting in the style of PSK Reporter needs the callsign and grid of
every station heard, and the distance and bearing between heard
beacons or stations need the grid from both ends. Heard lists, event
logs and exports store message text; if callsign and grid only lived
in a header or a system line, they would be lost the moment a message
is stored, forwarded or exported. In the text they survive all of
that, readable by old clients and parseable by new ones.

Display is separate from data: a UI may suppress system information
and show messages only, but the callsign and grid stay in the message,
available for parsing — heard list, distance, reporting — whether or
not the screen shows them.

PSK Reporter reporting works: JungleLink Studio reports heard JL1
stations to PSK Reporter as mode JL1, using this convention, and
the spots appear live on the map — confirmed 22 December 2026 on
27.250 MHz (11 m). The handheld does not report directly (no internet connection); the
Studio/gateway station that hears it reports. Distance and bearing
between heard beacons remain planned.

### Compatibility

- No wire change: same frames, same version nibble, same modem. Old
  clients display the text unchanged, grid and all; new clients parse
  the extra identity out of it.
- A client that never sends a location is fully interoperable; it
  simply does not appear with a grid in other stations' heard lists.
- Implementations that adopt this convention should use exactly these
  formats and the same opt-in default, so a station heard by the web
  tool, an Android client and a handheld yields the same callsign,
  grid, distance and report everywhere.

## Payload encryption (JL1 ENC)

JungleLink payload encryption, copyright © 2026 DX Jungle
(DXJungle.nl). Optional, off by default everywhere, and defined here
so every JL1 implementation — web tool, Android client, handheld
firmware — encrypts and decrypts identically.

> **Legal warning.** Encrypted traffic may not be permitted on all
> bands or services. The operator is responsible for using encryption
> only where the rules for that band and service allow it. Station
> identification stays readable under this scheme (below), but that
> does not by itself make encrypted traffic lawful everywhere.

### What is encrypted, what stays readable

Only the operator's words in a CHAT (kind 4) or CQ (kind 5) payload
are encrypted. The frame header — source identity, destination
identity, message id, kind, flags — stays readable, so routing, ACKs
and deduplication work exactly as for plain traffic. The identity and
location convention above also stays readable, as a plain-text prefix
in front of the ciphertext, so heard lists, distance and PSK Reporter
reporting keep working for encrypted stations.

An encrypted frame sets flag `0x10` (the existing flags are `0x01`
ACK requested, `0x02` broadcast, `0x04` retransmission, `0x08` more
fragments). The payload layout is:

```
[prefix_len u8][plain prefix][nonce 12][ciphertext][Poly1305 tag 16]
```

The plain prefix is the identity/location part, always ending in one
space:

- directed or broadcast CHAT: `<CALLSIGN> `, or with Send location
  on `<CALLSIGN> <GRID6> ` (GPS coordinates may follow the grid, as
  in the plain formats above);
- CQ: `CQ <CALLSIGN> `, or `CQ <CALLSIGN> <GRID6> `.

The encrypted plaintext is the operator's words only, UTF-8, emoji
allowed, no identity and no location inside. A bare CQ encrypts zero
words; a Quick Send template encrypts the template's words. Directed
frames keep flag `0x01` and are ACKed as usual — including by a
receiver that cannot decrypt them, because the header is readable.
ACK frames themselves are never encrypted.

### Cryptography

- AEAD: ChaCha20-Poly1305 IETF as in RFC 8439 (12-byte nonce,
  16-byte tag, ChaCha block counter starting at 1 for the data).
- Key: PBKDF2-HMAC-SHA256 over the passphrase's UTF-8 bytes, salt
  `JL1 payload encryption v1`, **8,192 iterations**, 32-byte output.
  Every implementation must use exactly these parameters: the same
  passphrase must derive the same key everywhere, and a different
  iteration count is a different key (traffic then reads as
  `[encrypted]`). 8,192 is a deliberate, documented trade: the
  50,000 first tried in a testbuild blocked the radio's UI/link
  task for seconds in software SHA-256 and, at its 24 MHz rest
  clock, past its watchdog, so setting a key timed the companion
  app out and reset the radio. The radio now also derives in
  slices between UI passes, so the link answers at once and the
  watchdog is fed throughout; the lower count keeps the whole
  derivation well under a second at its normal clock. The cost is
  offline guessing about 6× cheaper (about 2.6 bits) than 50,000 —
  passphrase length is the real defence either way (even 50,000
  PBKDF2 iterations fall quickly to a GPU), so use a long
  passphrase: the radio's keypad accepts 16 characters, a companion
  app may set up to 64 bytes over the link (see JL1-TOOL.md).
  Implementations store only the derived key, never the passphrase,
  and never display either. A passphrase is 1–64 bytes of printable
  UTF-8.
- Additional authenticated data, exactly:
  `"JL1ENC1" || src || 0x00 || dst || 0x00 || msg_id (u16 BE) || kind (u8)`,
  where `src` and `dst` are the header identities as bytes (`*` for
  broadcast) and `msg_id` is the wire message id (0 for CQ). The
  prefix is not in the AAD; it is a readable claim, like the identity
  in plain text.

### Nonce uniqueness

A nonce must never repeat under the same key. This radio keeps a
persisted per-send counter in its settings: the nonce is
`counter (u32 BE) || msg_id (u16 BE) || FNV-1a(src) (u32 BE) ||
now_ms low 16 bits (BE)`, and the counter block is reserved in the
settings and saved before the frame transmits, so a power cut cannot
make it repeat after reboot. The counter is never reset, not even
when the key is cleared and the same passphrase set again. Other
implementations must provide the same guarantee by their own means
(a persisted counter, or a random 96-bit nonce from a real RNG).
Copying one station's settings — derived key and counter together —
onto a second radio weakens this; set the passphrase afresh on each
radio instead.

### Size limits

An encrypted payload is at most **120 bytes** in one fragment (plain
payloads stay at most 64). Fixed overhead is 29 bytes: 1 prefix-length
byte, 12 nonce, 16 tag. The words therefore fit in
`120 - 29 - prefix_len` bytes: with prefix `PD1XYZ JO22NC ` (14
bytes) up to 77 bytes of words, with `PD1XYZ ` (7 bytes) up to 84.
If the words do not fit with the location, the location is dropped
first, as with plain text; if they still do not fit, the message is
refused whole with a clear reason, never cut and never sent plain
instead. Encrypted frames are single-fragment; a receiver treats a
multi-fragment or over-120-byte encrypted payload as undecryptable
(placeholder below) rather than failing.

### Receiving

- Flag `0x10`, a key set, and authentication succeeds: display and
  log the plain prefix followed by the decrypted words (a bare CQ
  shows the prefix alone, trimmed). Companion apps receive the
  decrypted text through the event log, as plain traffic.
- No key, wrong key, authentication failure, or a malformed payload:
  display and log the readable prefix identity with the placeholder
  `[encrypted]` — for example `PD1XYZ JO22NC [encrypted]`, directed
  `PD1XYZ > 19XX01: PD1XYZ [encrypted]`. Never show ciphertext or
  gibberish, and never crash on a malformed prefix.
- Deduplication is unchanged, except that the encrypted payload bytes
  take part in the duplicate check, so two different encrypted
  messages under one id are not mistaken for one. A retransmission is
  ACKed again and shown once, as plain traffic.
- Plain traffic is received exactly as before, key set or not. A set
  key decrypts received traffic whether or not encryption is switched
  on for sending; the on/off switch governs sending only.

### Security notes, honestly

Everyone who knows the passphrase can read and forge messages; the
readable identity is a claim, not authentication, and there is no
per-station key, no forward secrecy and no replay protection beyond
the ordinary deduplication window. The derived key sits in the
radio's settings (and therefore in a settings backup): anyone with
raw flash, settings-backup or authorised link access to the radio
can recover the derived key, though never the passphrase. Passphrase
strength still matters — PBKDF2 slows guessing, it does not stop it.

### Shared test vector

- Passphrase: `jungle-test-key`
- Derived key (PBKDF2-HMAC-SHA256, salt `JL1 payload encryption v1`,
  8,192 iterations):
  `5979f6dfb2db63c9f47a2d15c5b8dd669516990201678037c993a4138650fac5`
- Nonce: `000102030405060708090a0b`
- src `PD1XYZ`, dst `19XX01`, msg_id `0x1234`, kind 4 (CHAT), so the
  AAD is `4a4c31454e433150443158595a0031395858303100123404`
- Plain prefix: `PD1XYZ JO22NC ` (14 bytes)
- Plaintext words: `héllo 🐒` (UTF-8 `68c3a96c6c6f20f09f9092`)
- Ciphertext: `f40f14fdf2fee69275b3c8`
- Tag: `18552bfdcf1b03d07d0ab449b1807a20`

So the full payload is
`0e 50443158595a204a4f32324e4320 000102030405060708090a0b
f40f14fdf2fee69275b3c8 18552bfdcf1b03d07d0ab449b1807a20`
(0x0e = 14 prefix bytes). The RFC 8439 AEAD and Poly1305 vectors also
pass in this radio's test suite.

## BBS kinds (JL5) and the Bluetooth companion route

JungleLink BBS (JL5), copyright © 2026 DX Jungle (DXJungle.nl). A
client talks to a gateway station (the BBS host) in directed binary
frames; the payload is the BBS protocol's own (JSON requests/responses
in the current client), fragmented and ARQ'd by the endpoints, window
1. Frame kinds, in the low nibble beside HELLO (1), CHAT (4), CQ (5)
and ACK (6):

- `0xB` client → gateway request fragment;
- `0xC` gateway → client response fragment;
- `0xD` transport ACK for either, with the same 8-byte ACK payload as
  kind 6 (acked msgId u16 BE, received-fragment bitmap u32 BE, SNR
  byte `0x80` = unknown, speed suggestion 255), the acknowledged
  frame's session, and the ACK's source the identity that was
  addressed, exactly as chat ACKs.

Fragments carry `frag_idx`/`frag_count` (at most 24), flag `0x01`
asks for the transport ACK, `0x08` marks more fragments, `0x04` a
retransmission. The companion app fragments at 64 payload bytes; a
gateway may send up to 180. BBS is a **public room: never encrypted**
(flag `0x10` on a BBS frame is dropped by receivers, and a radio with
ENC switched on refuses BBS sends rather than sending them plain
under ENC or encrypted). BBS frames are binary, never chat: they do
not become chat bubbles or event-log chat entries. A station ACKs a
directed `0xC` addressed to it (cumulative bitmap; a
retransmission-flagged repeat is ACKed again), never broadcast,
another station's traffic, or its own echo. Overheard BBS for other
stations is neither ACKed nor delivered to the app.

Through a radio (JL1 Chat over Bluetooth/cable, binary JL1 link
request `0x65`): `HELLO` caps bit 16 (`CAP_JL1_BBS`) advertises
support. Sub-op 5 sends one fragment:
`[5][kind 0xB/0xD][dst_len][dst][msg_id u16 LE][frag_idx][frag_count][flags][payload_len][payload ≤ 64]`.
The radio builds the frame with its own callsign as source (identity
stays in the radio), queues it on the bounded TX path like directed
chat, and answers `[0][msg_id u16 LE]` or a refusal with the reason
(ENC on, decoder off, busy). Received `0xB`/`0xC`/`0xD` frames
directed to the radio (or broadcast) are pushed raw to a subscribed
app as `EVENT` kind 9, `[9][raw JL1 frame bytes]`, byte-exact
including any relay trailer. The radio itself ACKs directed `0xC`
with `0xD`, so the app never ACKs over Bluetooth. Subscription is
mask bit 128 — a bit Hybrid mode (AX.25 frames, LINK-83) also uses;
the radio tells the two apart by the session's `HELLO` client name
(JL1 Chat gets BBS events and claims no hybrid engine; every other
client keeps Hybrid mode). Implementations defining new
subscriptions should not reuse a taken bit or event kind; this
sharing is a documented compatibility wart, not a pattern.

Read state syncs over the same request: `HELLO` caps bit 64
(`JL1_READ_SYNC`) advertises sub-op 7,
`[7][count 0-16][seq u32 LE x count]`, marking JL1 event-log
entries read by log sequence number and answering
`[0][marked u8][jl1_unseen u16 LE][log_top_seq u32 LE]` (count 0
queries only; unknown, already-read and non-JL1 seqs skip silently,
so it is idempotent). The mark is the stored record's read byte, so
it survives a restart, and the radio derives its unseen count from
the stored log at power-on. An ACK and the radio's own identity
heard back are never unread; directed, broadcast and CQ from other
stations are, until read on the radio or through this sync.

## Relay / multihop extension trailer

Relay extension, copyright © 2026 DX Jungle (DXJungle.nl). A repeater
retransmits an eligible frame so stations that cannot hear each other
directly still can, without changing who the message is from or what
it says. This is a header/trailer convention, not text: the payload
core is byte-exact.

New flags: `0x20` RELAYED (this copy was repeated), `0x40`
EXT_TRAILER (the payload ends in an extension trailer), `0x80`
reserved (never sent; receivers ignore it). A repeater keeps source
(the originator), destination, kind, session, msg_id, fragment
index/count and the payload core unchanged, sets RELAYED|EXT_TRAILER,
and appends the trailer at the very end of the payload:

```
[core][ext_body][ext_len u8][0x4A 'J'][0x58 'X']
ext_body = [version=1][hop_count][hop_limit][TLVs...]
TLV      = [type u8][len u8][value]
```

`ext_len` is the whole trailer length including the length byte and
the two magic bytes. TLV types: 1 ORIGIN identity, 2 LAST_RELAY
identity, 3 PATH (length-prefixed identities, capped at 4), 4
ORIGIN_MSG (msg_id u16 BE), 5 GATEWAY identity, 6 SESSION_BINDING
(opaque, never a secret), 7 RX_SNR (i8), 8 FREQ_HZ (u32 BE),
9 TIMESTAMP (u32 BE), 10 ROLE (bit 0 repeater, 1 gateway, 2 BBS,
3 internet bridge). Unknown TLVs are skipped by parsers and kept by
repeaters, so the trailer is future-proof: new metadata rides along
without breaking older stations.

Parsing: a trailer is valid only with flag `0x40` set, the `JX`
magic at the payload's end, `ext_len` naming exactly the trailer,
version 1, and TLVs parsing exactly to its end. Anything else is not
a trailer — the whole payload is the core, shown as ordinary payload,
never a crash and never a silently shortened message. Receivers
strip a valid trailer before display, logging and decryption, and
keep the relay info (hop count, LAST_RELAY/PATH) with the message;
this radio logs it as a ` [via <last relay> h<hops>]` suffix.

Encryption interplay: the trailer sits **after** the ciphertext and
Poly1305 tag and is **not** in the ENC AAD, so a relayed encrypted
frame decrypts exactly as the original; strip the trailer first,
then decrypt the core. The readable identity prefix, routing and
ACKs are unchanged by relaying.

Repeater rules (this radio, JL1 Tool menu item 6, off by default):

- Eligible: **broadcast CHAT/CQ**, a **directed CHAT in transit**
  (source and destination both other stations; src/dst/ACK-flag and
  core kept), and the **ACK of a directed exchange in transit**, so
  a directed conversation works through repeaters both ways. ACK
  relay is transit only, sharply: a repeater never originates an
  ACK for traffic not addressed to it and never repeats its own
  ACKs. Never HELLO, PING/PONG/BYE/CONNECT or BBS kinds; never a
  frame addressed to this station (that is ours to ACK, not relay);
  never a frame whose source is this station; never a frame that
  already came through this station (its PATH or LAST_RELAY names
  us — loops stop here).
- Heard lists and logs plot the **originator**, never the repeater:
  a relayed message is the originator's station entry (its grid,
  its last-heard, marked via the repeater), and the repeater earns
  a station entry only from its own traffic (its own HELLO beacon,
  CQ or chat, with its own grid). The repeater's RF path never
  overwrites the originator's SNR/distance.
- `hop_limit` starts at 3 on the first relay and decrements each
  relay; a frame heard with `hop_limit` 0 is dropped, not repeated.
  `hop_count` increments each relay.
- Dedupe on source + destination + kind + msg_id + fragment + hash
  of the payload core (trailer excluded, so direct and relayed
  copies key the same), bounded cache: ten minutes for broadcast, a
  short window (30 s here) for a directed exchange, and a
  retransmission-flagged copy always relays again — a sender retry
  whose first copy never landed must not die in the dedupe cache.
- Copies queue four deep, first in first out (a fifth eligible
  frame while full drops), behind the operator's own sends and
  ACKs (the operator always goes first), due 1.2-3.0 s after
  reception (delay plus jitter, so repeaters that heard the same
  frame do not key together), and then listen before talk: a copy
  keys only after the JL1 channel -- carrier sense on the slot,
  any signal on the frequency, voice included -- has been free
  continuously for 350 ms. Busy defers by 300-999 ms (seeded from
  the message and the deferral count), at most 40 deferrals, and a
  copy expires hard 30 s after queueing, never sent past that.
  Hearing another repeater's copy of a queued message cancels ours,
  matched on the originator identity (source, destination, kind,
  fragment, original msg_id -- the acked id and bitmap for an ACK;
  the header keeps msg_id through a relay and ORIGIN_MSG carries it
  in the trailer too), never on the text alone: the dedupe cache
  above may key on the payload hash, cancellation may not. A CQ
  (msg_id 0) has no identity to match and never cancels. This
  station's own ACKs do not listen before talk (bounded already:
  two waiting, a minute stale, never over voice); a transit ACK in
  the queue does. No repeat while JL1 decoding is off, and never
  from HF receive.
- Honest limits: one decoder audio route and half-duplex FM — while
  this radio transmits (voice, its own JL1, or a repeat) it is deaf
  on the JL1 slot, and a repeat occupies the channel for a whole
  frame time. A frame too long to repeat within this radio's
  transmit cap (a long web fragment plus trailer) is heard and
  logged, just not repeated here. Relaying is best-effort: a keying
  refusal drops the copy instead of retrying.

# JL1 protocol conventions for implementers

JungleLink (JL1), copyright © 2026 DX Jungle. The wire format — modem,
framing and ARQ — is defined by DX Jungle's web implementation and its
protocol document (`docs/junglelink-protocol.md` in
DXJungle-Dev-Monkey/dxjungle, branch `feature/junglelink-studio`). This
document does not redefine that wire format. It records the text-level
conventions that every JL1 implementation — web tool, Android client,
handheld firmware — should follow so that heard lists, distance
calculation and reporting work the same everywhere, whoever built the
client.

## Callsign and grid inside the message text

CHAT and CQ text carries the sender's identity in the text itself:
callsign first, grid square last. This is a convention on the payload
text only; it changes no frame, header or modem parameter, and the
protocol version stays 1.

### Formats

- CQ: `CQ <CALLSIGN> <GRID6>`, optionally followed by GPS coordinates:
  `CQ PD1TWO JO22NC`
  `CQ PD1TWO JO22NC 52.0907N 5.1214E`
- Ordinary messages (quick-send templates, free text): the callsign
  leads, the grid square is the last token, GPS coordinates optionally
  after it:
  `PD1TWO QRV VOICE JO22NC`
  `PD1TWO QRV VOICE JO22NC 52.0907N 5.1214E`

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
- With the option on but no position known, send the message without a
  location. Never invent one, and never refuse or delay the message
  because the location is missing.
- If the location does not fit the fragment, send the text whole
  without it; never silently cut the operator's text to make room.
- ACKs never carry a location. HELLO/CONNECT keep carrying the grid in
  their binary payload as the wire format defines; this convention is
  for CHAT/CQ text, which is what heard lists and logs actually store.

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
the spots appear live on the map — confirmed 22 December 2026 with
monitor 19PD12 (JO31BG) on 27.250 MHz (11 m) hearing 19PD01. The
handheld does not report directly (no internet connection); the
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

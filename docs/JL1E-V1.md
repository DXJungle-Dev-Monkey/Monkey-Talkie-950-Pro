# JL1E v1 — shared-key radio transport envelope

Status: experimental Studio implementation, staging only. Android and Monkey
Talkie support must be implemented and tested before encrypted interoperability
with those clients can be claimed. Ordinary JL1 remains unchanged when Off.

## Use in Studio / Gebruik

Audio / Profile → **Encryption / Encryptie** opens the settings. Default Off.
Choose Payload or Complete, generate a key or enter the same **64 hexadecimal
characters** at both stations, confirm permitted use, and Apply. Share the key
over a trusted separate channel. Never paste an operational key into a bug report.

The mode is remembered in browser preferences; the key is held only in the current
tab as a non-extractable Web Crypto key. Refreshing an enabled mode leaves TX
**blocked** until a key is entered or encryption is explicitly switched Off.
An entered key is cleared from the field on Apply/close. Forget removes the loaded
key. Reconfiguration stops TX/ARQ and disables automatic server activity; explicitly
re-enable the desired server options afterwards. A clipboard copy is outside the
application's control: clear it after sharing.

NL: Beide stations hebben dezelfde sleutel en JL1E v1 nodig. Na verversen opnieuw
invoeren; er is geen automatische terugval naar gewone tekst. Alleen de zendstand
wordt onthouden. De sleutel gaat niet naar de server, browseropslag of logs.

Encryption covers radio transport, **not local storage**: existing chat history
and exports remain readable locally. Decrypted receptions are never submitted to
PSK Reporter or repeated. While encrypted TX is selected, all PSK submissions and
the repeater are paused. Plain receptions remain readable. A loaded key can decrypt
even with TX Off; automatic replies to encrypted packets use at least the received
encryption mode. No-key/wrong-key packets produce a rate-limited locked notice,
are not buffered for later replay, and cannot trigger an ACK or repeater response.

Only use over the air when local law, licence and frequency rules permit it.
The operator is responsible. To the extent permitted by law DX Jungle accepts no
liability for misuse. This statement does not override applicable law or legal
rights. No country-specific permission is implied. See your regulator, e.g.
[RDI](https://www.rdi.nl/onderwerpen/vergunningen-en-registraties/radiozendamateurs).

## Primitive and key

Standard **AES-256-GCM**, 32-byte raw key, 12-byte random IV, 16-byte tag.
No password, custom KDF, key ID, key exchange, compression or padding. Hex is
case-insensitive, whitespace may be removed; exactly 32 decoded bytes are required.
Use the platform CSPRNG for keys and a fresh IV **on every physical transmission,
including retransmissions**. Never reuse an IV with a key. Rotate keys well before
2^32 transmitted frames. Test fixtures use fixed IVs for reproduction ONLY.

Web Crypto: importKey(raw, AES-GCM, extractable=false, encrypt/decrypt),
encrypt/decrypt({name: AES-GCM, iv, additionalData: AAD, tagLength: 128}).
The returned bytes are ciphertext followed by the tag. See
[MDN AesGcmParams](https://developer.mozilla.org/en-US/docs/Web/API/AesGcmParams).

All multibyte JL1 fields retain their existing unsigned **big-endian** encoding.
The physical modem, 512-byte packet ceiling, FEC and JL1 version 1 do not change.
Wrap each already-fragmented control/chat frame, immediately before modulation.
Unwrap and authenticate immediately after demodulation, before identity checks,
session processing or reassembly. Original inner types 1–9 only; no nesting/BBS.
Legacy receivers ignore the reserved outer type and cannot display its contents.

## Outer frame and AAD

Outer JL1 type **0xA** (`ENCRYPTED`), byte 2 = `0x1A`. It is an ordinary JL1 frame
with its normal CRC32. CRC32 detects transport corruption; it is not authentication.
Outer payload = `prefix || IV[12] || ciphertext[N] || tag[16]`.

Let `header0` be the **complete serialized outer frame with zero-length payload**,
including its payload-length field (zero) and its recalculated CRC32. Then:

`AAD = header0 || prefix`

Do not use the received outer CRC or its nonzero payload length in AAD. Reconstruct
the zero-payload outer frame with the same header fields and recompute its CRC.

### Mode 1 — payload only

Prefix: `4A 45 01 01 TT`, where TT is original inner type (1–9).
Outer src, dst, flags, sessionId, msgId, fragIndex and fragCount copy the original.
AES plaintext is **only the original payload bytes**. After authentication,
reconstruct the original frame with type TT, copied headers, decrypted payload
and recalculated CRC32. Header metadata and original type remain visible but are
authenticated as AAD. Additional wire length: **33 bytes**.

### Mode 2 — complete original frame

Prefix: `4A 45 01 02`.
Outer src=`JLE`, dst=`*`, flags=0, sessionId=0, msgId=0, fragIndex=0, fragCount=1.
AES plaintext is the **complete serialized original JL1 frame including its CRC32**.
After authentication, validate/decode that inner frame normally. Reject a mode-2
outer header that differs from these fixed values. Additional length: **54 bytes**.
Original identity, destination, type and fragmentation fields are hidden. The outer
envelope, length, timing, frequency and radio activity remain observable. This is
not anonymity, individual sender authentication or encrypted traffic analysis.

An ordinary maximum 180-byte CHAT fragment and maximum valid identities still fit
within a 512-byte physical packet in either mode. Reject oversize encrypted frames;
never truncate them or downgrade to plaintext. GCM tag failure, missing key or an
unknown envelope version means discard without passing anything to the session.
Retain the ordinary JL1 deduplication rules; this extension adds no durable replay
database. GCM does not by itself provide freshness/replay prevention. Key holders
can use any station identity; a shared key authenticates group membership only.

## Responses, retries and bounded resources

Attach the received encryption mode to responses synchronously generated by
session processing (ACK, PONG, CONNECT_ACK). Queue metadata must preserve that mode
until actual transmission, even when local TX is Off. Use max(local mode, received
mode). Retrying original frames must call encryption anew to generate a fresh IV.
Do not feed ciphertext to the ordinary session or deduplicate by outer `JLE` IDs.
Stop TX/ARQ before changing mode/key. Invalidate pending decrypt work on RX reset,
identity/settings changes and page close. Studio bounds the decrypt queue at 8 and
the existing TX queue at 32; a full queue drops packets instead of growing memory.

## Cross-platform handoff

- Android: standard `javax.crypto.Cipher` `AES/GCM/NoPadding`,
  `SecretKeySpec(raw, "AES")`, `GCMParameterSpec(128, iv)`, `updateAAD(AAD)`,
  `doFinal(plaintext)` returns ciphertext+tag. Use `SecureRandom` for IV/key.
  Keep keys out of SharedPreferences, history, logs and companion commands.
- Firmware: select an established audited AES-GCM implementation compatible with
  the firmware's **PolyForm Noncommercial** licence and target. Do not copy GPL
  Studio/Android source into firmware. Use independent code against this factual
  wire specification. Confirm a trustworthy hardware/CSPRNG entropy source before
  allowing TX; never seed IV generation with clocks, callsigns or counters alone.
- Both: explicit Off/Payload/Complete, legal acknowledgement, key entry/forget,
  clearly locked startup after reset, and no plaintext fallback. Until a firmware
  endpoint advertises support, the Android Bluetooth text companion must not send
  an encrypted request as an ordinary plaintext `jl1` command.

The matching public test vectors are `fixtures/jl1e-v1-vectors.json`. They contain
ONLY public non-operational keys. Test both directions, payload/frame headers,
fragmented directed ACK delivery, wrong/no key, queue cancellation, all speed modes,
and clean legacy Off traffic. Port PRs are preparation, not released compatibility.

## Studio staging validation

```
node tools/junglelink-test.mjs
node tools/junglelink-crypto-test.mjs
python3 tools/junglelink-crypto-interop-test.py
node --experimental-websocket tools/junglelink-crypto-browser-test.mjs
```

The commands above refer to the separate DX Jungle Studio workspace, not this port repository.

130 functional crypto checks, deterministic vectors independently reproduced by
Python cryptography AESGCM, and real Chrome modem-waveform TX/RX on 1440px/390px.
The browser suite checks consent, empty key DOM after Apply, no persisted key,
encrypted ACK when TX is Off, no PSK/repeater leak, wrong key and refresh lock.
No radio/CAT/PTT hardware was used and no on-air encrypted test is claimed.
CAT/PTT, audio routing and the modem algorithms are unchanged. Production and
standby deployment remain separate explicit steps.

This wire-format description and public vector facts may be reused independently
of implementation source; they do not impose the Studio source-code licence on
an independently written implementation. Each repository retains its own licence.

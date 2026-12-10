# ISM Signal Analyzer — experimental 1.0.3

## Hardware path inspected

Ferrite receives audio from the BK4829 EARO output, routed to ADC1/PA2. DMA fills the fixed
`ADC_BUF` and signals the DSP task every 8 ms; the buffer contains 48 kHz unsigned samples. The
normal DSP path decimates those samples for its existing audio decoders. This experiment taps the
same raw samples in RAM before decimation. Ferrite records the DMA-late counter so missed ADC halves
can be distinguished from samples that reached the analyzer.

The BK4829 has a documented FSK data modem and RSSI readout. Its published documentation does not
describe an OOK/ASK data modem, raw pulse pin, or an edge interrupt output. Ferrite's AM receive path
is already used by ACARS, but its compatibility with OOK envelope timing is unknown. The analyzer
reuses that AM path and does not add undocumented register writes, change processor clocks, voltage,
or other hardware settings. Its pulse widths are estimates from the demodulated audio envelope at
48 kHz, with nominal sample resolution of about 20.8 microseconds before radio/audio filtering.

The receiver covers 433.920 MHz within the chip's published tuning range. AT32F403A is a Cortex-M4;
the firmware's current linker layout reserves 96 KiB RAM and the fitted flash variant is 1 MiB. The
last repository size record is from 1 Dec 2026 and predates these changes, so CI must report current
flash and RAM use. No protocol parser or sensor-field interpretation is enabled.

## What this build measures

MENU 0 3 9 opens **ISM Signal Analyzer** at 433.920 MHz. Left/right changes frequency by 100 kHz.
It shows the tuned frequency, BK4829 RSSI, last measured high-pulse width, total detected pulses,
ADC DMA overruns, and clipped ADC samples. Console `ism stats` reports samples, transitions,
detected pulses, raw-ring overwrites, ADC overruns, clipping and last pulse width. Console `ism raw`
returns at most six recent high/low pulse-width pairs per request.

The measurement counters and a 32-pair raw ring are fixed-size RAM state. When full, the ring
overwrites its oldest pulse. The analyzer makes no event-log, channel-store, flash, or EEPROM writes.
Console output is request-driven and bounded; no raw sample stream is sent continuously.

## Validation status and next experiment

The UI and counters demonstrate only that samples were delivered to this measurement code. The
BK4829 AM-audio route has not been validated as an OOK/ASK receiver on an RT-950 Pro or BJ-9000.
Pulse threshold and widths are provisional; do not treat them as protocol data or claim sensor
decoding. A bench test should compare a known 433 MHz OOK transmitter and a direct SDR recording,
then check missed pulses, jitter, RSSI, raw-ring overwrites and ADC DMA overruns on both radios.

The rtl_433 project is a technical reference only. No rtl_433 source code is copied into this
PolyForm Noncommercial project. Its GPL-2.0 license remains applicable to that project.

//! Receive-only FLEX 1600/2 pager decoding (P2000).
//!
//! The receiver accepts discriminator audio at 24 kHz. FLEX frame timing, sync,
//! BCH(31,21), block interleave, short addresses and numeric/alphanumeric
//! vectors follow the FLEX signal structure (TIA-1500 / ARIB STD-43A).
//! There is deliberately no encoder or transmit path in this crate.
#![no_std]

pub const RATE_HZ: u32 = 24_000;
pub const BAUD: u16 = 1_600;
pub const TEXT_MAX: usize = 240;
const MODE: u16 = 0x870C;
const MARKER: u32 = 0xA6C6_AAAA;
const WORDS: usize = 88;
const DATA_BITS: usize = WORDS * 32;
const FIW_SYMBOLS: usize = 48;
const SYNC2_SYMBOLS: usize = 40;
const FRAGMENTS: usize = 8;
const FRAGMENT_TIMEOUT: u32 = 128;

/// Cheap counters used by the optional Console diagnostics. No formatting or
/// logging happens in the sample callback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub frames: u32,
    pub syncs: u32,
    pub lost_syncs: u32,
    pub codewords: u32,
    pub corrected: u32,
    pub uncorrectable: u32,
    pub addresses: u32,
    pub vectors: u32,
    pub messages: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message {
    pub capcode: u32,
    pub numeric: bool,
    pub len: u16,
    pub text: [u8; TEXT_MAX],
    fragment: u8,
    continuation: bool,
    number: u8,
}

#[derive(Clone, Copy)]
enum State { Hunt, Fiw, Sync2, Data }

struct Frame {
    state: State,
    count: u16,
    inverted: bool,
    fiw: u32,
    words: [u32; WORDS],
    decoded: [u32; WORDS],
    good: [bool; WORDS],
    data_bit: usize,
}

/// A bounded, per-capcode FLEX fragment reassembler. Storage is fixed so a
/// busy pager channel cannot allocate or stall the DSP task.
#[derive(Clone, Copy)]
struct Fragment {
    active: bool,
    capcode: u32,
    number: u8,
    next: u8,
    last_frame: u32,
    len: u16,
    truncated: bool,
    text: [u8; TEXT_MAX],
}

impl Fragment {
    const fn new() -> Self {
        Self { active: false, capcode: 0, number: 0, next: 0, last_frame: 0, len: 0, truncated: false, text: [0; TEXT_MAX] }
    }

    fn clear(&mut self) {
        self.active = false;
        self.len = 0;
        self.text.fill(0);
    }

    fn append(&mut self, text: &[u8]) {
        for &ch in text {
            if self.len as usize >= TEXT_MAX { self.truncated = true; break; }
            self.text[self.len as usize] = ch;
            self.len += 1;
        }
    }

    fn page(&self, truncated: bool) -> Message {
        let mut page = Message {
            capcode: self.capcode, numeric: false, len: self.len, text: self.text,
            fragment: 3, continuation: false, number: self.number,
        };
        if truncated || self.truncated {
            let end = (page.len as usize).min(TEXT_MAX);
            if end >= 3 {
                page.text[end - 3..end].copy_from_slice(b"...");
            } else {
                page.text[..3].copy_from_slice(b"...");
                page.len = 3;
            }
        }
        page
    }
}

struct Reassembler {
    slots: [Fragment; FRAGMENTS],
    frame: u32,
    next_slot: usize,
}

impl Reassembler {
    const fn new() -> Self {
        Self { slots: [Fragment::new(); FRAGMENTS], frame: 0, next_slot: 0 }
    }

    fn on_frame(&mut self, mut emit: impl FnMut(Message)) {
        self.frame = self.frame.wrapping_add(1);
        for slot in &mut self.slots {
            if slot.active && self.frame.wrapping_sub(slot.last_frame) > FRAGMENT_TIMEOUT {
                emit(slot.page(true));
                slot.clear();
            }
        }
    }

    fn accept(&mut self, message: Message, mut emit: impl FnMut(Message)) {
        if message.numeric {
            emit(message);
            return;
        }
        let initial = message.fragment == 3;
        let found = self.slots.iter().position(|slot| slot.active && slot.capcode == message.capcode && slot.number == message.number);
        if initial {
            if !message.continuation {
                if let Some(i) = found { self.slots[i].clear(); }
                emit(message);
                return;
            }
            let i = found.or_else(|| self.slots.iter().position(|slot| !slot.active)).unwrap_or_else(|| {
                let i = self.next_slot;
                self.next_slot = (self.next_slot + 1) % FRAGMENTS;
                emit(self.slots[i].page(true));
                i
            });
            let slot = &mut self.slots[i];
            *slot = Fragment { active: true, capcode: message.capcode, number: message.number, next: 0, last_frame: self.frame, len: 0, truncated: false, text: [0; TEXT_MAX] };
            slot.append(&message.text[..message.len as usize]);
            return;
        }

        let Some(i) = found else {
            // An orphan continuation is still useful to diagnose reception;
            // make the missing prefix visible instead of silently shortening it.
            let mut page = message;
            let len = (page.len as usize).min(TEXT_MAX);
            let keep = len.min(TEXT_MAX - 3);
            page.text.copy_within(0..keep, 3);
            page.text[..3].copy_from_slice(b"...");
            page.len = (keep + 3) as u16;
            emit(page);
            return;
        };

        let slot = &mut self.slots[i];
        if message.fragment != slot.next {
            slot.append(b"<...>");
        }
        slot.append(&message.text[..message.len as usize]);
        slot.next = (message.fragment + 1) % 3;
        slot.last_frame = self.frame;
        if !message.continuation {
            emit(slot.page(false));
            slot.clear();
        }
    }
}

impl Frame {
    const fn new() -> Self {
        Self { state: State::Hunt, count: 0, inverted: false, fiw: 0, words: [0; WORDS], decoded: [0; WORDS], good: [false; WORDS], data_bit: 0 }
    }

    fn begin(&mut self, inverted: bool) {
        self.state = State::Fiw;
        self.count = 0;
        self.inverted = inverted;
        self.fiw = 0;
    }

    fn symbol(&mut self, mut high: bool, found: &mut impl FnMut(Message), stats: &mut Stats, debug: bool) -> bool {
        if self.inverted { high = !high; }
        match self.state {
            State::Hunt => return false,
            State::Fiw => {
                self.count += 1;
                if self.count > 16 {
                    self.fiw >>= 1;
                    if high { self.fiw |= 0x8000_0000; }
                }
                if self.count == FIW_SYMBOLS as u16 {
                    if decode_word(self.fiw).is_none() {
                        if debug { stats.lost_syncs = stats.lost_syncs.saturating_add(1); }
                        self.state = State::Hunt;
                        return true
                    }
                    // FIW is protected by the FLEX BCH codeword. The FLEX message/vector
                    // checksum is not a nibble-sum check on this word.
                    self.state = State::Sync2;
                    self.count = 0;
                }
            }
            State::Sync2 => {
                self.count += 1;
                if self.count == SYNC2_SYMBOLS as u16 {
                    self.state = State::Data;
                    self.count = 0;
                    self.data_bit = 0;
                    self.words.fill(0);
                }
            }
            State::Data => {
                let c = self.data_bit;
                let wi = ((c >> 5) & !7) | (c & 7);
                let bi = (c >> 3) & 31;
                if high { self.words[wi] |= 1 << bi; }
                self.data_bit += 1;
                if self.data_bit == DATA_BITS {
                    if debug { stats.frames = stats.frames.saturating_add(1); }
                    self.pages(found, stats, debug);
                    self.state = State::Hunt;
                    return true;
                }
            }
        }
        false
    }

    fn pages(&mut self, found: &mut impl FnMut(Message), stats: &mut Stats, debug: bool) {
        self.decoded.fill(0);
        self.good.fill(false);
        for i in 0..WORDS {
            if let Some((w, corrected)) = decode_word(self.words[i]) {
                self.decoded[i] = w;
                self.good[i] = true;
                if debug {
                    stats.codewords = stats.codewords.saturating_add(1);
                    stats.corrected = stats.corrected.saturating_add((corrected != 0) as u32);
                }
            } else if debug {
                stats.uncorrectable = stats.uncorrectable.saturating_add(1);
            }
        }
        if !self.good[0] || self.decoded[0] == 0 || self.decoded[0] == 0x1F_FFFF { return; }
        let a = ((self.decoded[0] >> 8) & 3) as usize + 1;
        let v = ((self.decoded[0] >> 10) & 0x3F) as usize;
        if v < a || v + (v - a) > WORDS { return; }

        for i in a..v {
            let j = v + i - a;
            if debug { stats.addresses = stats.addresses.saturating_add(1); }
            if !self.good[i] || !self.good[j] { continue; }
            if debug { stats.vectors = stats.vectors.saturating_add(1); }
            let address = self.decoded[i];
            // P2000 uses the standard seven-digit short FLEX address.
            if address == 0 || address == 0x1F_FFFF || address < 0x8001 || address > 0x1F_FFFF { continue; }
            let capcode = address - 0x8000;
            let vector = self.decoded[j];
            // FLEX vector words carry message type, location and check bits; they do
            // not use the POCSAG-style nibble checksum.
            // FLEX raw vector: checksum[0..3], type[4..6], message start[7..13],
            // message count/data[14..20].
            match (vector >> 4) & 7 {
                2 => {
                    if let Some(m) = short_numeric(capcode, vector) {
                        if debug { stats.messages = stats.messages.saturating_add(1); }
                        found(m);
                    }
                }
                3 | 4 | 7 => {
                    if let Some(m) = numeric_page(capcode, vector, (vector >> 4 & 7) as u8, &self.decoded, &self.good) {
                        if debug { stats.messages = stats.messages.saturating_add(1); }
                        found(m);
                    }
                }
                5 => {
                    if let Some(m) = alpha_page(capcode, vector, &self.decoded, &self.good) {
                        if debug { stats.messages = stats.messages.saturating_add(1); }
                        found(m);
                    }
                }
                _ => {}
            }
        }
    }
}

/// One audio sample. A fixed-point timing loop recovers the 1600-baud symbol
/// clock and votes across the middle 80% of each symbol (multimon-ng's PLL
/// approach), instead of sampling one fixed ADC position for the whole frame.
pub struct Receiver {
    dc: i32,
    phase: u32,
    last_high: Option<bool>,
    crossed: bool,
    no_crossing_symbols: u8,
    ones: u8,
    samples: u8,
    sync: u64,
    frame: Frame,
    fragments: Reassembler,
    stats: Stats,
    debug: bool,
}

impl Default for Receiver { fn default() -> Self { Self::new() } }

impl Receiver {
    pub const fn new() -> Self {
        Self { dc: 0, phase: 0, last_high: None, crossed: false, no_crossing_symbols: 0, ones: 0, samples: 0, sync: 0, frame: Frame::new(), fragments: Reassembler::new(), stats: Stats { frames: 0, syncs: 0, lost_syncs: 0, codewords: 0, corrected: 0, uncorrectable: 0, addresses: 0, vectors: 0, messages: 0 }, debug: false }
    }

    pub fn set_debug(&mut self, on: bool) {
        if self.debug != on {
            self.debug = on;
            self.stats = Stats::default();
        }
    }

    pub const fn stats(&self) -> Stats { self.stats }

    pub fn push(&mut self, x: i16, mut found: impl FnMut(Message)) {
        let dc = self.dc;
        self.dc += ((x as i32) - dc) >> 11;
        let high = (x as i32) >= dc;
        if self.last_high.is_some_and(|last| last != high) {
            let percent = self.phase.saturating_mul(100) / 2_400_000;
            let error = if percent < 50 { self.phase as i32 } else { self.phase as i32 - 2_400_000 };
            // Same locked/unlocked loop gains as multimon-ng's FLEX demodulator.
            let gain = if matches!(self.frame.state, State::Hunt) { 50 } else { 45 };
            self.phase = (self.phase as i32 - error * gain / 1000).clamp(0, 2_399_999) as u32;
            self.crossed = true;
        }
        self.last_high = Some(high);

        let percent = self.phase.saturating_mul(100) / 2_400_000;
        if (10..90).contains(&percent) {
            self.ones += high as u8;
            self.samples += 1;
        }
        self.phase += 160_000; // 100 * 24 kHz * 1600 baud / 24 kHz sample rate
        if self.phase >= 2_400_000 {
            self.phase -= 2_400_000;
            let symbol = self.samples != 0 && self.ones * 2 >= self.samples;
            self.ones = 0;
            self.samples = 0;
            if self.crossed {
                self.no_crossing_symbols = 0;
            } else {
                self.no_crossing_symbols = self.no_crossing_symbols.saturating_add(1);
            }
            self.crossed = false;

            if matches!(self.frame.state, State::Hunt) {
                self.sync = (self.sync << 1) | ((!symbol) as u64);
                if let Some(inv) = sync_match(self.sync) {
                    self.frame.begin(inv);
                    self.sync = 0;
                    self.no_crossing_symbols = 0;
                    if self.debug { self.stats.syncs = self.stats.syncs.saturating_add(1); }
                }
            } else {
                if self.no_crossing_symbols > 100 && !matches!(self.frame.state, State::Data) {
                    self.frame.state = State::Hunt;
                    self.sync = 0;
                    self.no_crossing_symbols = 0;
                    if self.debug { self.stats.lost_syncs = self.stats.lost_syncs.saturating_add(1); }
                } else {
                    let frame_end = matches!(self.frame.state, State::Data) && self.frame.data_bit + 1 == DATA_BITS;
                    if frame_end { self.fragments.on_frame(&mut found); }
                    let (frame, fragments) = (&mut self.frame, &mut self.fragments);
                    if frame.symbol(symbol, &mut |m| fragments.accept(m, &mut found), &mut self.stats, self.debug) {
                        self.sync = 0;
                        self.no_crossing_symbols = 0;
                    }
                }
            }
        }
    }
}

fn sync_match(reg: u64) -> Option<bool> {
    for (r, inv) in [(reg, false), (!reg, true)] {
        let marker = (r >> 16) as u32;
        let hi = (r >> 48) as u16;
        let lo = !(r as u16);
        if (marker ^ MARKER).count_ones() <= 3 && (hi ^ lo).count_ones() <= 3 && (hi ^ MODE).count_ones() <= 3 {
            return Some(inv);
        }
    }
    None
}

fn decode_word(raw: u32) -> Option<(u32, u8)> {
    let (fixed, errors) = upocsag::bch::correct(raw.reverse_bits())?;
    Some((fixed.reverse_bits() & 0x1F_FFFF, errors))
}

fn alpha_page(capcode: u32, vector: u32, words: &[u32; WORDS], good: &[bool; WORDS]) -> Option<Message> {
    let mut start = ((vector >> 7) & 0x7F) as usize;
    let mut count = ((vector >> 14) & 0x7F) as usize;
    if count == 0 || start >= WORDS || !good[start] { return None; }
    let header = words[start];
    let first_fragment = (header >> 11) & 3 == 3;
    start += 1;
    count -= 1;
    if start + count > WORDS { return None; }
    let mut out = Message { capcode, numeric: false, len: 0, text: [0; TEXT_MAX], fragment: ((header >> 11) & 3) as u8, continuation: (header >> 10) & 1 != 0, number: ((header >> 13) & 0x3F) as u8 };
    let mut ended = false;
    for (k, wi) in (start..start + count).enumerate() {
        // Keep word positions even when BCH cannot repair a word. Breaking here
        // made every later character disappear and looked like a short message.
        for c in 0..3 {
            if k == 0 && c == 0 && first_fragment { continue; }
            let ch = if good[wi] {
                ((words[wi] >> (c * 7)) & 0x7F) as u8
            } else {
                b'?'
            };
            if ch == 3 { ended = true; break; }
            if (0x20..0x7F).contains(&ch) && (out.len as usize) < TEXT_MAX {
                out.text[out.len as usize] = ch;
                out.len += 1;
            }
        }
        if ended { break; }
    }
    // A full FLEX frame can carry slightly more than the UI page buffer. Mark
    // this instead of silently presenting an apparently complete prefix.
    if !ended && out.len as usize == TEXT_MAX {
        out.text[TEXT_MAX - 3..].copy_from_slice(b"...");
    }
    Some(out)
}

fn short_numeric(capcode: u32, vector: u32) -> Option<Message> {
    if (vector >> 7) & 3 != 0 { return None; }
    let mut out = Message { capcode, numeric: true, len: 0, text: [0; TEXT_MAX], fragment: 3, continuation: false, number: 0 };
    let alphabet = b"0123456789.U -][";
    for shift in [9, 13, 17] {
        let ch = alphabet[((vector >> shift) & 0xF) as usize];
        out.text[out.len as usize] = ch;
        out.len += 1;
    }
    // A three-space t=00 vector is a tone-only alert, not text padding.
    while out.len != 0 && out.text[out.len as usize - 1] == b' ' { out.len -= 1; }
    Some(out)
}

fn numeric_page(capcode: u32, vector: u32, kind: u8, words: &[u32; WORDS], good: &[bool; WORDS]) -> Option<Message> {
    let start = ((vector >> 7) & 0x7F) as usize;
    let count = ((vector >> 14) & 7) as usize + 1;
    if start + count > WORDS { return None; }
    let alphabet = b"0123456789.U -][";
    let mut out = Message { capcode, numeric: true, len: 0, text: [0; TEXT_MAX], fragment: 3, continuation: false, number: 0 };
    let mut nibble = 0u8;
    let mut bits = 0u8;
    let mut nibble_good = true;
    // The first two bits are K; numbered numeric messages then have a
    // 10-bit message number before their first BCD digit.
    let mut skip = if kind == 7 { 12u8 } else { 2u8 };
    for wi in start..start + count {
        for bit in 0..21 {
            if skip > 0 { skip -= 1; continue; }
            nibble |= ((((words[wi] >> bit) & 1) as u8) & (good[wi] as u8)) << bits;
            nibble_good &= good[wi];
            bits += 1;
            if bits == 4 {
                let ch = if nibble_good { alphabet[nibble as usize] } else { b'?' };
                if ch != b' ' && (out.len as usize) < TEXT_MAX {
                    out.text[out.len as usize] = ch;
                    out.len += 1;
                }
                nibble = 0;
                bits = 0;
                nibble_good = true;
            }
        }
    }
    while out.len != 0 && out.text[out.len as usize - 1] == b' ' { out.len -= 1; }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPS: usize = 15;

    fn codeword(info: u32) -> u32 {
        let pocsag_data = info.reverse_bits() >> 11;
        upocsag::bch::encode(pocsag_data).reverse_bits()
    }

    fn put_bcd(words: &mut [u32; WORDS], start: usize, pos: usize, value: u8) {
        for i in 0..4 {
            let at = pos + i;
            if value & (1 << i) != 0 {
                words[start + at / 21] |= 1 << (at % 21);
            }
        }
    }

    #[test]
    fn p2000_flex_frame_reaches_page_callback() {
        fn symbol(rx: &mut Receiver, high: bool, found: &mut Option<Message>, count: &mut usize) {
            let sample = if high { 12_000 } else { -12_000 };
            for _ in 0..SPS {
                rx.push(sample, |m| {
                    *count += 1;
                    *found = Some(m);
                });
            }
        }

        let capcode = 123_456u32;
        let mut words = [0u32; WORDS];
        // BIW: first address at word 1, vectors at word 3.
        words[0] = codeword(3 << 10);
        words[1] = codeword(0x8000 + capcode);
        words[3] = codeword((5 << 4) | (3 << 14) | (4 << 7)); // V=101, header plus two data words
        words[4] = codeword(3 << 11); // K: complete alphanumeric message
        let text = (b'X' as u32) | ((b'A' as u32) << 7) | ((b'B' as u32) << 14);
        words[5] = codeword(text); // leading 7-bit signature is skipped on K messages
        words[6] = codeword(b'C' as u32);

        let mut rx = Receiver::new();
        let mut found = None;
        let mut found_count = 0;

        // FLEX Sync 1 is searched as the 64-bit outer sync code.
        let sync = ((MODE as u64) << 48) | ((MARKER as u64) << 16) | (!MODE as u16 as u64);
        for bit in (0..64).rev() {
            let protocol_bit = (sync >> bit) & 1 != 0;
            // The slicer's Sync-1 convention is inverted; complement the preamble to acquire normal polarity.
            symbol(&mut rx, !protocol_bit, &mut found, &mut found_count);
        }
        assert!(matches!(rx.frame.state, State::Fiw), "FLEX Sync 1 was not acquired");

        // FIW: 16 dotting symbols, then a valid BCH codeword. FLEX FIW validity
        // is the BCH result; its information bits are not nibble-checksummed.
        for bit in 0..16 {
            symbol(&mut rx, bit & 1 != 0, &mut found, &mut found_count);
        }
        let fiw = codeword(0x1_2345u32);
        for bit in 0..32 {
            symbol(&mut rx, fiw & (1 << bit) != 0, &mut found, &mut found_count);
        }
        assert!(matches!(rx.frame.state, State::Sync2), "FIW did not validate");

        // Sync 2 is 25 ms at 1600 symbols/s: 40 symbols.
        for bit in 0..SYNC2_SYMBOLS {
            symbol(&mut rx, bit & 1 != 0, &mut found, &mut found_count);
        }
        assert!(matches!(rx.frame.state, State::Data), "Sync 2 did not enter data");

        // Feed FLEX's interleaved 88-word data phase.
        for c in 0..DATA_BITS {
            let wi = ((c >> 5) & !7) | (c & 7);
            let bi = (c >> 3) & 31;
            symbol(&mut rx, words[wi] & (1 << bi) != 0, &mut found, &mut found_count);
        }

        assert_eq!(found_count, 1);
        let page = found.expect("synthetic FLEX page");
        assert_eq!(page.capcode, capcode);
        assert!(!page.numeric);
        assert_eq!(page.len, 3);
        assert_eq!(&page.text[..3], b"ABC");
    }

    #[test]
    fn vector_fields_use_flex_wire_bit_positions() {
        let v = (5u32 << 4) | (4 << 14) | (9 << 7);
        assert_eq!((v >> 4) & 7, 5); // alphanumeric
        assert_eq!((v >> 14) & 0x7F, 4); // four message words
        assert_eq!((v >> 7) & 0x7F, 9); // message begins at word 9
        let mut words = [0u32; WORDS];
        let mut good = [false; WORDS];
        good[9] = true; // message header
        for wi in 10..13 {
            words[wi] = (b'1' as u32) | ((b'6' as u32) << 7) | ((b'9' as u32) << 14);
            good[wi] = true;
        }
        let m = alpha_page(42, v, &words, &good).unwrap();
        assert_eq!(m.capcode, 42);
        assert_eq!(m.len, 9);
        assert_eq!(&m.text[..9], b"169169169");
    }

    #[test]
    fn short_message_vector_uses_subtype_and_payload_wire_positions() {
        let capcode = 2_029_579u32;
        let mut frame = Frame::new();
        frame.words[0] = codeword(2 << 10); // one address, vectors begin at word 2
        frame.words[1] = codeword(0x8000 + capcode);
        frame.words[2] = codeword((2 << 4) | (1 << 9) | (2 << 13) | (3 << 17));
        let mut found = None;
        let mut stats = Stats::default();
        frame.pages(&mut |m| found = Some(m), &mut stats, true);
        let page = found.expect("short P2000 FLEX page");
        assert_eq!(page.capcode, capcode);
        assert!(page.numeric);
        assert_eq!(&page.text[..page.len as usize], b"123");
        assert_eq!((stats.addresses, stats.vectors, stats.messages), (1, 1, 1));
        assert!(short_numeric(42, (2 << 4) | (1 << 7)).is_none());
    }

    #[test]
    fn numeric_bcd_alphabet_includes_period_and_brackets() {
        let mut words = [0u32; WORDS];
        let mut good = [false; WORDS];
        // K bits followed by BCD nibbles for '.', 'U', space, '-', ']' and '['.
        for (i, n) in (10u8..=15).enumerate() {
            put_bcd(&mut words, 4, 2 + i * 4, n);
        }
        for i in 6..10 {
            put_bcd(&mut words, 4, 2 + i * 4, 12); // FLEX space/fill
        }
        good[4] = true;
        good[5] = true;
        let v = (3u32 << 4) | (1 << 14) | (4 << 7); // V=011, two words
        let m = numeric_page(7, v, 3, &words, &good).unwrap();
        assert_eq!(&m.text[..m.len as usize], b".U-][");
    }

    #[test]
    fn numbered_numeric_skips_message_number_header() {
        let mut words = [0u32; WORDS];
        let mut good = [false; WORDS];
        // 2 K bits + 10 message-number bits + BCD nibbles 1, 2, 3.
        put_bcd(&mut words, 4, 12, 1);
        put_bcd(&mut words, 4, 16, 2);
        put_bcd(&mut words, 4, 20, 3);
        for i in 3..7 {
            put_bcd(&mut words, 4, 12 + i * 4, 12); // FLEX space/fill
        }
        good[4] = true;
        good[5] = true;
        let v = (7u32 << 4) | (1 << 14) | (4 << 7);
        let m = numeric_page(7, v, 7, &words, &good).unwrap();
        assert_eq!(&m.text[..m.len as usize], b"123");
    }

    #[test]
    fn alpha_damage_does_not_discard_following_codewords() {
        let mut words = [0u32; WORDS];
        let mut good = [false; WORDS];
        words[4] = (3 << 11) | (1 << 13); // first-fragment header
        good[4] = true;
        // First fragment uses its first seven bits for the signature, then ABC;
        // following word is uncorrectable but must retain its three positions.
        words[5] = (b'X' as u32) | ((b'A' as u32) << 7) | ((b'B' as u32) << 14);
        words[6] = 0;
        words[7] = (b'C' as u32) | ((b'D' as u32) << 7) | ((b'E' as u32) << 14);
        good[5] = true;
        good[7] = true;
        let v = (5u32 << 4) | (4 << 14) | (4 << 7);
        let m = alpha_page(1, v, &words, &good).unwrap();
        assert_eq!(&m.text[..m.len as usize], b"AB???CDE");
    }

    #[test]
    fn alpha_fragments_join_by_capcode_and_message_number() {
        let mut r = Reassembler::new();
        let mut first = Message { capcode: 2029579, numeric: false, len: 5, text: [0; TEXT_MAX], fragment: 3, continuation: true, number: 12 };
        first.text[..5].copy_from_slice(b"HELLO");
        let mut last = Message { capcode: 2029579, numeric: false, len: 6, text: [0; TEXT_MAX], fragment: 0, continuation: false, number: 12 };
        last.text[..6].copy_from_slice(b" WORLD");
        let mut result = None;
        r.accept(first, |m| result = Some(m));
        assert!(result.is_none(), "an incomplete fragment must wait for its continuation");
        r.accept(last, |m| result = Some(m));
        let page = result.expect("joined FLEX page");
        assert_eq!(&page.text[..page.len as usize], b"HELLO WORLD");
    }

    #[test]
    fn expired_alpha_fragment_is_marked_partial() {
        let mut r = Reassembler::new();
        let mut first = Message { capcode: 2029583, numeric: false, len: 3, text: [0; TEXT_MAX], fragment: 3, continuation: true, number: 4 };
        first.text[..3].copy_from_slice(b"A1 ");
        r.accept(first, |_| {});
        let mut result = None;
        for _ in 0..=FRAGMENT_TIMEOUT {
            r.on_frame(|m| result = Some(m));
        }
        let page = result.expect("timed-out fragment");
        assert_eq!(&page.text[..page.len as usize], b"...");
    }

    #[test]
    fn temporary_group_address_range_maps_to_capcodes() {
        assert_eq!(0x1F_7800 - 0x8000, 2_029_568);
        assert_eq!(0x1F_780F - 0x8000, 2_029_583);
    }

    #[test]
    fn p2000_sync_and_inverted_sync_are_recognized() {
        let reg = ((MODE as u64) << 48) | ((MARKER as u64) << 16) | (!MODE as u16 as u64);
        assert_eq!(sync_match(reg), Some(false));
        assert_eq!(sync_match(!reg), Some(true));
    }

    #[test]
    fn flex_bch_round_trip_uses_pocsag_primitive() {
        for info in [0x1u32, 0x20_000, 0x1F_FFFF, 0xA5_551] {
            let pocsag_data = info.reverse_bits() >> 11;
            let flex_word = upocsag::bch::encode(pocsag_data).reverse_bits();
            assert_eq!(decode_word(flex_word).map(|v| v.0), Some(info));
        }
    }

}


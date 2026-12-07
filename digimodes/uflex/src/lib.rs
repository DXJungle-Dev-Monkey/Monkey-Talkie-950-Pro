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
const SPS: usize = 15;
const MODE: u16 = 0x870C;
const MARKER: u32 = 0xA6C6_AAAA;
const WORDS: usize = 88;
const DATA_BITS: usize = WORDS * 32;
const FIW_SYMBOLS: usize = 48;
const SYNC2_SYMBOLS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message {
    pub capcode: u32,
    pub numeric: bool,
    pub len: u16,
    pub text: [u8; TEXT_MAX],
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

    fn symbol(&mut self, mut high: bool, found: &mut impl FnMut(Message)) -> bool {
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
                    if decode_word(self.fiw).is_none() { self.state = State::Hunt; return true }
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
                    self.pages(found);
                    self.state = State::Hunt;
                    return true;
                }
            }
        }
        false
    }

    fn pages(&mut self, found: &mut impl FnMut(Message)) {
        self.decoded.fill(0);
        self.good.fill(false);
        for i in 0..WORDS {
            if let Some((w, _)) = decode_word(self.words[i]) {
                self.decoded[i] = w;
                self.good[i] = true;
            }
        }
        if !self.good[0] || self.decoded[0] == 0 || self.decoded[0] == 0x1F_FFFF { return; }
        let a = ((self.decoded[0] >> 8) & 3) as usize + 1;
        let v = ((self.decoded[0] >> 10) & 0x3F) as usize;
        if v < a || v + (v - a) > WORDS { return; }

        for i in a..v {
            let j = v + i - a;
            if !self.good[i] || !self.good[j] { continue; }
            let address = self.decoded[i];
            // P2000 uses the standard seven-digit short FLEX address.
            if address == 0 || address == 0x1F_FFFF || address < 0x8001 || address > 0x1F_FFFF { continue; }
            let capcode = address - 0x8000;
            let vector = self.decoded[j];
            // FLEX vector words carry message type, location and check bits; they do
            // not use the POCSAG-style nibble checksum.
            match (vector >> 4) & 7 {
                2 => found(Message { capcode, numeric: false, len: 0, text: [0; TEXT_MAX] }),
                3 | 4 | 7 => {
                    if let Some(m) = numeric_page(capcode, vector, &self.decoded, &self.good) { found(m); }
                }
                5 => {
                    if let Some(m) = alpha_page(capcode, vector, &self.decoded, &self.good) { found(m); }
                }
                _ => {}
            }
        }
    }
}

/// One audio sample. Sync is searched at each of the 15 possible 1600-baud
/// sample phases; after lock, symbols are sampled at the chosen phase.
pub struct Receiver {
    sample: u32,
    dc: i32,
    audio: [i16; SPS],
    audio_at: usize,
    audio_sum: i32,
    sync: [u64; SPS],
    locked: Option<usize>,
    frame: Frame,
}

impl Default for Receiver { fn default() -> Self { Self::new() } }

impl Receiver {
    pub const fn new() -> Self {
        Self { sample: 0, dc: 0, audio: [0; SPS], audio_at: 0, audio_sum: 0, sync: [0; SPS], locked: None, frame: Frame::new() }
    }

    pub fn push(&mut self, x: i16, mut found: impl FnMut(Message)) {
        let dc = self.dc;
        self.dc += ((x as i32) - dc) >> 11;
        // Integrate a full FLEX symbol instead of slicing one possibly noisy sample.
        // The 15 possible symbol phases below then select the correct 15-sample window.
        self.audio_sum += x as i32 - self.audio[self.audio_at] as i32;
        self.audio[self.audio_at] = x;
        self.audio_at = (self.audio_at + 1) % SPS;
        // The 15-sample window is centered seven samples before its newest sample.
        // Keep the phase index tied to that center so lock and FIW start at the same symbol.
        let idx = (self.sample as usize + SPS - SPS / 2) % SPS;
        let high = self.audio_sum >= dc * SPS as i32;
        if let Some(p) = self.locked {
            if idx == p && self.frame.symbol(high, &mut found) {
                self.locked = None;
                self.sync.fill(0);
            }
        } else {
            let reg = (self.sync[idx] << 1) | ((!high) as u64);
            self.sync[idx] = reg;
            if let Some(inv) = sync_match(reg) {
                self.frame.begin(inv);
                self.locked = Some(idx);
                self.sync.fill(0);
            }
        }
        self.sample = self.sample.wrapping_add(1);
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
    let mut out = Message { capcode, numeric: false, len: 0, text: [0; TEXT_MAX] };
    for (k, wi) in (start..start + count).enumerate() {
        if !good[wi] { break; }
        for c in 0..3 {
            if k == 0 && c == 0 && first_fragment { continue; }
            let ch = ((words[wi] >> (c * 7)) & 0x7F) as u8;
            if ch == 3 { return Some(out); }
            if (0x20..0x7F).contains(&ch) && (out.len as usize) < TEXT_MAX {
                out.text[out.len as usize] = ch;
                out.len += 1;
            }
        }
    }
    Some(out)
}

fn numeric_page(capcode: u32, vector: u32, words: &[u32; WORDS], good: &[bool; WORDS]) -> Option<Message> {
    let start = ((vector >> 7) & 0x7F) as usize;
    let count = ((vector >> 14) & 7) as usize + 1;
    if start + count > WORDS { return None; }
    let alphabet = b"0123456789 U -][";
    let mut out = Message { capcode, numeric: true, len: 0, text: [0; TEXT_MAX] };
    let mut nibble = 0u8;
    let mut bits = 0u8;
    let mut skip = 2u8;
    for wi in start..start + count {
        if !good[wi] { break; }
        for bit in 0..21 {
            if skip > 0 { skip -= 1; continue; }
            nibble |= (((words[wi] >> bit) & 1) as u8) << bits;
            bits += 1;
            if bits == 4 {
                let ch = alphabet[nibble as usize];
                if ch != b' ' && (out.len as usize) < TEXT_MAX {
                    out.text[out.len as usize] = ch;
                    out.len += 1;
                }
                nibble = 0;
                bits = 0;
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p2000_flex_frame_reaches_page_callback() {
        fn codeword(info: u32) -> u32 {
            let pocsag_data = info.reverse_bits() >> 11;
            upocsag::bch::encode(pocsag_data).reverse_bits()
        }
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
        words[3] = codeword((2 << 14) | (4 << 7) | (5 << 4)); // two-word alphanumeric vector, starts at word 4
        words[4] = codeword(1); // non-fragmented message header
        let text = (b'A' as u32) | ((b'B' as u32) << 7) | ((b'C' as u32) << 14);
        words[5] = codeword(text);

        let mut rx = Receiver::new();
        let mut found = None;
        let mut found_count = 0;

        // FLEX Sync 1 is searched as the 64-bit outer sync code.
        let sync = ((MODE as u64) << 48) | ((MARKER as u64) << 16) | (!MODE as u16 as u64);
        for bit in (0..64).rev() {
            let protocol_bit = (sync >> bit) & 1 != 0;
            symbol(&mut rx, !protocol_bit, &mut found, &mut found_count);
        }
        assert_eq!(rx.locked, Some(SPS / 2), "FLEX symbol window did not lock at the symbol centre");
        assert!(matches!(rx.frame.state, State::Fiw), "Sync 1 did not enter FIW");

        // FIW: 16 dotting symbols, then a valid BCH codeword. FLEX FIW validity
        // is the BCH result; its information bits are not nibble-checksummed.
        for bit in 0..16 {
            symbol(&mut rx, bit & 1 != 0, &mut found, &mut found_count);
        }
        let fiw = codeword(0x1_2345u32);
        for bit in 0..32 {
            symbol(&mut rx, fiw & (1 << bit) != 0, &mut found, &mut found_count);
        }
        assert!(matches!(rx.frame.state, State::Sync2), "FIW did not validate: phase {:?}, count {}, FIW {:08x}", rx.locked, rx.frame.count, rx.frame.fiw);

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

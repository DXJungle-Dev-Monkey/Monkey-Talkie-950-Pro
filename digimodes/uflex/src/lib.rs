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
static CONFIDENCE_BY_MARGIN: [u8; 17] = [0, 0, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3];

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
    /// Valid FLEX syncs for modes other than 1600/2-FSK, which this receiver cannot yet demodulate.
    pub unsupported_modes: u32,
    pub lost_syncs: u32,
    pub codewords: u32,
    pub corrected: u32,
    pub corrected_one: u32,
    pub corrected_two: u32,
    pub chase_recovered: u32,
    pub uncorrectable: u32,
    pub parity_corrections: u32,
    /// Largest phase error at a detected transition, in recovered sample periods.
    pub max_timing_error_samples: u8,
    /// Last accepted raw and BCH-corrected on-air codewords.
    pub last_raw_codeword: u32,
    pub last_corrected_codeword: u32,
    /// Last raw codeword that remained uncorrectable.
    pub last_bad_codeword: u32,
    pub addresses: u32,
    pub vectors: u32,
    pub messages: u32,
    /// Frames with a missing or invalid block information word.
    pub invalid_biw: u32,
    /// Address/vector pairs discarded because either BCH word was bad.
    pub bad_pairs: u32,
    /// Valid vectors whose type is not implemented.
    pub unsupported_vectors: u32,
    /// Supported vectors rejected by their message range/length parser.
    pub invalid_page_vectors: u32,
    pub alpha_pages: u32,
    pub numeric_pages: u32,
    /// Uncorrectable payload codewords contributing placeholder characters.
    pub alpha_bad_words: u32,
    pub numeric_bad_words: u32,
    /// FLEX pages dropped when the DSP-to-UI page queue is full.
    pub page_queue_drops: u32,
    /// ADC DMA completed another half before the previous audio half was consumed.
    pub audio_overruns: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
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
    // Two-bit confidence per received bit, packed four per byte (0 weakest, 3 strongest).
    confidence: [u8; WORDS * 8],
    decoded: [u32; WORDS],
    good: [bool; WORDS],
    data_bit: usize,
    page_address: usize,
    page_vector: usize,
    page_end: usize,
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

    unsafe fn init_in(dst: *mut Self) {
        unsafe {
            core::ptr::addr_of_mut!((*dst).active).write(false);
            core::ptr::addr_of_mut!((*dst).capcode).write(0);
            core::ptr::addr_of_mut!((*dst).number).write(0);
            core::ptr::addr_of_mut!((*dst).next).write(0);
            core::ptr::addr_of_mut!((*dst).last_frame).write(0);
            core::ptr::addr_of_mut!((*dst).len).write(0);
            core::ptr::addr_of_mut!((*dst).truncated).write(false);
            core::ptr::write_bytes(core::ptr::addr_of_mut!((*dst).text).cast::<u8>(), 0, TEXT_MAX);
        }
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

    unsafe fn init_in(dst: *mut Self) {
        unsafe {
            let slots = core::ptr::addr_of_mut!((*dst).slots).cast::<Fragment>();
            for i in 0..FRAGMENTS {
                Fragment::init_in(slots.add(i));
            }
            core::ptr::addr_of_mut!((*dst).frame).write(0);
            core::ptr::addr_of_mut!((*dst).next_slot).write(0);
        }
    }

    fn on_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    fn expired(&mut self) -> Option<Message> {
        let i = self.slots.iter().position(|slot| {
            slot.active && self.frame.wrapping_sub(slot.last_frame) > FRAGMENT_TIMEOUT
        })?;
        let page = self.slots[i].page(true);
        self.slots[i].clear();
        Some(page)
    }

    fn accept(&mut self, message: Message) -> Option<Message> {
        if message.numeric {
            return Some(message);
        }
        let initial = message.fragment == 3;
        let found = self.slots.iter().position(|slot| slot.active && slot.capcode == message.capcode && slot.number == message.number);
        if initial {
            if !message.continuation {
                if let Some(i) = found { self.slots[i].clear(); }
                return Some(message);
            }
            let free = self.slots.iter().position(|slot| !slot.active);
            let (i, evicted) = if found.is_none() && free.is_none() {
                let i = self.next_slot;
                self.next_slot = (self.next_slot + 1) % FRAGMENTS;
                let page = self.slots[i].page(true);
                self.slots[i].clear();
                (i, Some(page))
            } else {
                (found.or(free).unwrap(), None)
            };
            let slot = &mut self.slots[i];
            *slot = Fragment { active: true, capcode: message.capcode, number: message.number, next: 0, last_frame: self.frame, len: 0, truncated: false, text: [0; TEXT_MAX] };
            slot.append(&message.text[..message.len as usize]);
            return evicted;
        }

        let Some(i) = found else {
            // Keep an orphan continuation visible with an explicit missing-prefix marker.
            let mut page = message;
            let len = (page.len as usize).min(TEXT_MAX);
            let keep = len.min(TEXT_MAX - 3);
            page.text.copy_within(0..keep, 3);
            page.text[..3].copy_from_slice(b"...");
            page.len = (keep + 3) as u16;
            return Some(page);
        };

        let slot = &mut self.slots[i];
        if message.fragment != slot.next {
            slot.append(b"<...>");
        }
        slot.append(&message.text[..message.len as usize]);
        slot.next = (message.fragment + 1) % 3;
        slot.last_frame = self.frame;
        if !message.continuation {
            let page = slot.page(false);
            slot.clear();
            Some(page)
        } else {
            None
        }
    }
}

impl Frame {
    const fn new() -> Self {
        Self { state: State::Hunt, count: 0, inverted: false, fiw: 0, words: [0; WORDS], confidence: [0xFF; WORDS * 8], decoded: [0; WORDS], good: [false; WORDS], data_bit: 0, page_address: 0, page_vector: 0, page_end: 0 }
    }

    unsafe fn init_in(dst: *mut Self) {
        unsafe {
            core::ptr::addr_of_mut!((*dst).state).write(State::Hunt);
            core::ptr::addr_of_mut!((*dst).count).write(0);
            core::ptr::addr_of_mut!((*dst).inverted).write(false);
            core::ptr::addr_of_mut!((*dst).fiw).write(0);
            core::ptr::write_bytes(core::ptr::addr_of_mut!((*dst).words).cast::<u32>(), 0, WORDS);
            core::ptr::write_bytes(core::ptr::addr_of_mut!((*dst).confidence).cast::<u8>(), 0xFF, WORDS * 8);
            core::ptr::write_bytes(core::ptr::addr_of_mut!((*dst).decoded).cast::<u32>(), 0, WORDS);
            core::ptr::write_bytes(core::ptr::addr_of_mut!((*dst).good).cast::<bool>(), 0, WORDS);
            core::ptr::addr_of_mut!((*dst).data_bit).write(0);
            core::ptr::addr_of_mut!((*dst).page_address).write(0);
            core::ptr::addr_of_mut!((*dst).page_vector).write(0);
            core::ptr::addr_of_mut!((*dst).page_end).write(0);
        }
    }

    fn begin(&mut self, inverted: bool) {
        self.state = State::Fiw;
        self.count = 0;
        self.inverted = inverted;
        self.fiw = 0;
        self.page_address = 0;
        self.page_vector = 0;
        self.page_end = 0;
    }

    fn symbol(&mut self, mut high: bool, confidence: u8, stats: &mut Stats, debug: bool) -> bool {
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
                    self.confidence.fill(0xFF);
                }
            }
            State::Data => {
                let c = self.data_bit;
                let wi = ((c >> 5) & !7) | (c & 7);
                let bi = (c >> 3) & 31;
                if high { self.words[wi] |= 1 << bi; }
                let ci = wi * 8 + (bi >> 2);
                let cs = (bi & 3) * 2;
                self.confidence[ci] = (self.confidence[ci] & !(3 << cs)) | ((confidence & 3) << cs);
                self.data_bit += 1;
                if self.data_bit == DATA_BITS {
                    if debug { stats.frames = stats.frames.saturating_add(1); }
                    self.prepare(stats, debug);
                    self.state = State::Hunt;
                    return true;
                }
            }
        }
        false
    }

    fn prepare(&mut self, stats: &mut Stats, debug: bool) {
        self.decoded.fill(0);
        self.good.fill(false);
        self.page_address = 0;
        self.page_vector = 0;
        self.page_end = 0;
        for i in 0..WORDS {
            if let Some((w, corrected)) = decode_word_confident(self.words[i], &self.confidence, i) {
                self.decoded[i] = w;
                self.good[i] = true;
                if debug {
                    stats.codewords = stats.codewords.saturating_add(1);
                    stats.corrected = stats.corrected.saturating_add((corrected != 0) as u32);
                    stats.corrected_one = stats.corrected_one.saturating_add((corrected == 1) as u32);
                    stats.corrected_two = stats.corrected_two.saturating_add((corrected == 2) as u32);
                    stats.chase_recovered = stats.chase_recovered.saturating_add((corrected >= 3) as u32);
                    // A BCH-clean word is already canonical. Re-encode only when a correction actually occurred,
                    // keeping opt-in diagnostics off the expensive path for the common clean codeword.
                    let corrected_word = if corrected == 0 { self.words[i] } else { encode_word(w) };
                    stats.parity_corrections = stats.parity_corrections
                        .saturating_add(((self.words[i] ^ corrected_word) >> 31) & 1);
                    stats.last_raw_codeword = self.words[i];
                    stats.last_corrected_codeword = corrected_word;
                }
            } else if debug {
                stats.uncorrectable = stats.uncorrectable.saturating_add(1);
                stats.last_bad_codeword = self.words[i];
            }
        }
        if !self.good[0] || self.decoded[0] == 0 || self.decoded[0] == 0x1F_FFFF {
            if debug { stats.invalid_biw = stats.invalid_biw.saturating_add(1); }
            return;
        }
        let a = ((self.decoded[0] >> 8) & 3) as usize + 1;
        let v = ((self.decoded[0] >> 10) & 0x3F) as usize;
        if v < a || v + (v - a) > WORDS {
            if debug { stats.invalid_biw = stats.invalid_biw.saturating_add(1); }
            return;
        }
        self.page_address = a;
        self.page_vector = v;
        self.page_end = v;
    }

    /// Decode at most one address/vector pair. Callers drain this after the audio
    /// sample path returns so message formatting never nests under demodulation.
    fn next_page(&mut self, stats: &mut Stats, debug: bool) -> Option<Message> {
        while self.page_address < self.page_end {
            let i = self.page_address;
            let j = self.page_vector;
            self.page_address += 1;
            self.page_vector += 1;
            if debug { stats.addresses = stats.addresses.saturating_add(1); }
            if !self.good[i] || !self.good[j] {
                if debug { stats.bad_pairs = stats.bad_pairs.saturating_add(1); }
                continue;
            }
            if debug { stats.vectors = stats.vectors.saturating_add(1); }
            let address = self.decoded[i];
            if address == 0 || address == 0x1F_FFFF || address < 0x8001 { continue; }
            let capcode = address - 0x8000;
            let vector = self.decoded[j];
            let kind = ((vector >> 4) & 7) as u8;
            let start = ((vector >> 7) & 0x7F) as usize;
            if debug {
                match kind {
                    2 => {},
                    3 | 4 | 7 => {
                        stats.numeric_pages = stats.numeric_pages.saturating_add(1);
                        let count = (vector >> 14 & 7) as usize + 1;
                        for wi in start..(start + count).min(WORDS) {
                            if !self.good[wi] { stats.numeric_bad_words = stats.numeric_bad_words.saturating_add(1); }
                        }
                    }
                    5 => {
                        stats.alpha_pages = stats.alpha_pages.saturating_add(1);
                        let count = ((vector >> 14) & 0x7F) as usize;
                        for wi in start..(start + count).min(WORDS) {
                            if !self.good[wi] { stats.alpha_bad_words = stats.alpha_bad_words.saturating_add(1); }
                        }
                    }
                    _ => stats.unsupported_vectors = stats.unsupported_vectors.saturating_add(1),
                }
            }
            let message = match kind {
                2 => short_numeric(capcode, vector),
                3 | 4 | 7 => numeric_page(capcode, vector, kind, &self.decoded, &self.good),
                5 => alpha_page(capcode, vector, &self.decoded, &self.good),
                _ => None,
            };
            if message.is_none() && debug && matches!(kind, 2 | 3 | 4 | 5 | 7) { stats.invalid_page_vectors = stats.invalid_page_vectors.saturating_add(1); }
            if message.is_some() && debug { stats.messages = stats.messages.saturating_add(1); }
            if message.is_some() { return message; }
        }
        None
    }
}

/// One audio sample. A fixed-point timing loop recovers the 1600-baud symbol
/// clock and votes across the middle 80% of each symbol (multimon-ng's PLL
/// approach), instead of sampling one fixed ADC position for the whole frame.
pub struct Receiver {
    dc: i32,
    amp: i32,
    lp: i32,
    phase: u32,
    /// PLL frequency term: phase-increment adjustment tracking baud/sample-rate offset.
    freq: i32,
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
        Self { dc: 0, amp: 0, lp: 0, phase: 0, freq: 0, last_high: None, crossed: false, no_crossing_symbols: 0, ones: 0, samples: 0, sync: 0, frame: Frame::new(), fragments: Reassembler::new(), stats: Stats { frames: 0, syncs: 0, unsupported_modes: 0, lost_syncs: 0, codewords: 0, corrected: 0, corrected_one: 0, corrected_two: 0, chase_recovered: 0, uncorrectable: 0, parity_corrections: 0, max_timing_error_samples: 0, last_raw_codeword: 0, last_corrected_codeword: 0, last_bad_codeword: 0, addresses: 0, vectors: 0, messages: 0, invalid_biw: 0, bad_pairs: 0, unsupported_vectors: 0, invalid_page_vectors: 0, alpha_pages: 0, numeric_pages: 0, alpha_bad_words: 0, numeric_bad_words: 0, page_queue_drops: 0, audio_overruns: 0 }, debug: false }
    }

    /// Initialize a receiver directly in its final slot to avoid a large temporary on the DSP stack.
    pub fn init_in(storage: &mut core::mem::MaybeUninit<Self>) {
        let dst = storage.as_mut_ptr();
        unsafe {
            core::ptr::addr_of_mut!((*dst).dc).write(0);
            core::ptr::addr_of_mut!((*dst).amp).write(0);
            core::ptr::addr_of_mut!((*dst).lp).write(0);
            core::ptr::addr_of_mut!((*dst).phase).write(0);
            core::ptr::addr_of_mut!((*dst).freq).write(0);
            core::ptr::addr_of_mut!((*dst).last_high).write(None);
            core::ptr::addr_of_mut!((*dst).crossed).write(false);
            core::ptr::addr_of_mut!((*dst).no_crossing_symbols).write(0);
            core::ptr::addr_of_mut!((*dst).ones).write(0);
            core::ptr::addr_of_mut!((*dst).samples).write(0);
            core::ptr::addr_of_mut!((*dst).sync).write(0);
            Frame::init_in(core::ptr::addr_of_mut!((*dst).frame));
            Reassembler::init_in(core::ptr::addr_of_mut!((*dst).fragments));
            core::ptr::addr_of_mut!((*dst).stats).write(Stats::default());
            core::ptr::addr_of_mut!((*dst).debug).write(false);
        }
    }

    pub fn set_debug(&mut self, on: bool) {
        if self.debug != on {
            self.debug = on;
            self.stats = Stats::default();
        }
    }

    pub const fn stats(&self) -> Stats { self.stats }

    /// Borrow the counters for low-stack snapshot publication from the audio task.
    pub const fn stats_ref(&self) -> &Stats { &self.stats }

    /// Compatibility helper for tests and non-audio callers.
    pub fn push(&mut self, x: i16, mut found: impl FnMut(&Message)) {
        self.push_sample(x);
        while let Some(message) = self.take_message() {
            found(&message);
        }
    }

    /// Process one discriminator sample without invoking the page callback.
    /// Keeping frame parsing and UI/event publication in separate calls avoids
    /// stacking the large FLEX frame parser with the event queue callback.
    #[inline(never)]
    pub fn push_sample(&mut self, x: i16) {
        // One-pole low-pass (alpha 1/4) ahead of the slicer: discriminator
        // noise above the symbol rate only manufactures crossings.
        self.lp += ((x as i32) - self.lp) >> 2;
        let x = self.lp.clamp(-32_768, 32_767) as i16;
        let dc = self.dc;
        self.dc += ((x as i32) - dc) >> 10;
        // Hysteresis slicer: the state only flips once the sample is clearly
        // past the centre, so noise near the threshold cannot manufacture
        // extra crossings for the PLL or flip vote samples.
        let dev = ((x as i32) - dc).abs();
        if dev > self.amp { self.amp += (dev - self.amp) >> 4; } else { self.amp -= self.amp >> 12; }
        let hyst = (self.amp >> 3).max(48);
        let high = match self.last_high {
            Some(true) => (x as i32) >= dc - hyst,
            Some(false) => (x as i32) > dc + hyst,
            None => (x as i32) >= dc,
        };
        if self.last_high.is_some_and(|last| last != high) {
            let percent = self.phase.saturating_mul(100) / 2_400_000;
            let error = if percent < 50 { self.phase as i32 } else { self.phase as i32 - 2_400_000 };
            if self.debug {
                let samples = (error.unsigned_abs() / 160_000).min(u8::MAX as u32) as u8;
                self.stats.max_timing_error_samples = self.stats.max_timing_error_samples.max(samples);
            }
            // Second-order loop: a phase term plus a frequency integral, so a
            // baud/sample-rate offset is tracked instead of settling at a
            // fixed phase error that grows toward the frame's end. The old
            // 4.5% phase-only gain left ~44% of a symbol of error at 1% offset.
            let gain = if matches!(self.frame.state, State::Hunt) { 100 } else { 80 };
            self.phase = (self.phase as i32 - error * gain / 1000).clamp(0, 2_399_999) as u32;
            self.freq = (self.freq - error / 6000).clamp(-4_800, 4_800);
            self.crossed = true;
        }
        self.last_high = Some(high);

        let percent = self.phase.saturating_mul(100) / 2_400_000;
        if (20..80).contains(&percent) {
            self.ones += high as u8;
            self.samples += 1;
        }
        self.phase = (self.phase as i32 + 160_000 + self.freq) as u32;
        if self.phase >= 2_400_000 {
            self.phase -= 2_400_000;
            let symbol = self.samples != 0 && self.ones * 2 >= self.samples;
            let margin = self.ones.abs_diff(self.samples - self.ones);
            let confidence = CONFIDENCE_BY_MARGIN[margin.min(16) as usize];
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
                if let Some((inv, mode)) = sync_mode(self.sync) {
                    self.sync = 0;
                    self.no_crossing_symbols = 0;
                    if mode == MODE {
                        self.frame.begin(inv);
                        if self.debug { self.stats.syncs = self.stats.syncs.saturating_add(1); }
                    } else if self.debug {
                        self.stats.unsupported_modes = self.stats.unsupported_modes.saturating_add(1);
                    }
                }
            } else if self.no_crossing_symbols > 100 && !matches!(self.frame.state, State::Data) {
                self.frame.state = State::Hunt;
                self.sync = 0;
                self.no_crossing_symbols = 0;
                if self.debug { self.stats.lost_syncs = self.stats.lost_syncs.saturating_add(1); }
            } else {
                let frame_end = matches!(self.frame.state, State::Data) && self.frame.data_bit + 1 == DATA_BITS;
                if frame_end { self.fragments.on_frame(); }
                if self.frame.symbol(symbol, confidence, &mut self.stats, self.debug) {
                    self.sync = 0;
                    self.no_crossing_symbols = 0;
                }
            }
        }
    }

    /// Return one completed page after sample processing has unwound.
    #[inline(never)]
    pub fn take_message(&mut self) -> Option<Message> {
        if let Some(message) = self.fragments.expired() { return Some(message); }
        loop {
            let message = self.frame.next_page(&mut self.stats, self.debug)?;
            if let Some(page) = self.fragments.accept(message) { return Some(page); }
        }
    }
}

fn sync_mode(reg: u64) -> Option<(bool, u16)> {
    for (r, inv) in [(reg, false), (!reg, true)] {
        let marker = (r >> 16) as u32;
        let hi = (r >> 48) as u16;
        let lo = !(r as u16);
        if (marker ^ MARKER).count_ones() <= 3 && (hi ^ lo).count_ones() <= 3 {
            // These are the standard FLEX/ReFLEX sync-mode words. The data
            // slicer below currently implements only 1600 baud, 2-level FSK.
            const MODES: [u16; 5] = [0x870C, 0x7B18, 0xB068, 0xDEA0, 0x4C7C];
            if let Some(&mode) = MODES.iter().find(|&&mode| (hi ^ mode).count_ones() <= 3) {
                return Some((inv, mode));
            }
        }
    }
    None
}

fn sync_match(reg: u64) -> Option<bool> {
    sync_mode(reg).filter(|(_, mode)| *mode == MODE).map(|(inv, _)| inv)
}

fn decode_word(raw: u32) -> Option<(u32, u8)> {
    let (fixed, errors) = upocsag::bch::correct(raw.reverse_bits())?;
    Some((fixed.reverse_bits() & 0x1F_FFFF, errors))
}

fn encode_word(info: u32) -> u32 {
    upocsag::bch::encode(info.reverse_bits() >> 11).reverse_bits()
}

/// Bounded Chase fallback for a hard-decision codeword that BCH could not fix.
/// It toggles only the six least reliable received bits, singly, in pairs and in triples.
/// A candidate must be a valid BCH word and the unique minimum weighted match;
/// ambiguous words remain erasures instead of becoming guessed text.
fn decode_word_confident(raw: u32, confidence: &[u8; WORDS * 8], word: usize) -> Option<(u32, u8)> {
    let base = decode_word(raw);
    let quality = |bit: usize| -> u8 {
        (confidence[word * 8 + (bit >> 2)] >> ((bit & 3) * 2)) & 3
    };
    let mut weakest = [0usize; 6];
    let mut weak_count = 0usize;
    for bit in 0..32 {
        let q = quality(bit);
        let mut at = weak_count.min(weakest.len() - 1);
        while at > 0 && quality(weakest[at - 1]) > q {
            if at < weakest.len() { weakest[at] = weakest[at - 1]; }
            at -= 1;
        }
        if weak_count < weakest.len() {
            weakest[at] = bit;
            weak_count += 1;
        } else if quality(weakest[weakest.len() - 1]) > q {
            weakest[at] = bit;
        }
    }
    if quality(weakest[0]) == 3 { return base; }

    // Weighted Chase: a candidate's cost is the sum of (quality + 1) over the
    // bits it flips. The plain BCH result wins ties: an equally cheap rival
    // must not turn a BCH-valid word into an erasure (that discarded good
    // words whenever several bits were weak). Ambiguity only erases when
    // BCH itself found nothing.
    let mut best: Option<(u32, u8)> = None;
    let mut best_cost = u8::MAX;
    let mut ambiguous = false;
    let mut try_candidate = |candidate: u32| {
        let Some((info, _)) = decode_word(candidate) else { return; };
        let valid = upocsag::bch::encode(info.reverse_bits() >> 11).reverse_bits();
        let mut cost = 0u8;
        let mut flips = 0u8;
        for bit in 0..32 {
            if (raw ^ valid) & (1 << bit) != 0 { cost += quality(bit) + 1; flips += 1; }
        }
        let is_base = base.is_some_and(|(b, _)| b == info);
        match best {
            None => { best = Some((info, flips)); best_cost = cost; ambiguous = false; }
            Some(_) if cost < best_cost => { best = Some((info, flips)); best_cost = cost; ambiguous = false; }
            Some((old_info, _)) if cost == best_cost && info != old_info => {
                if is_base {
                    best = Some((info, flips));
                    ambiguous = false;
                } else if !base.is_some_and(|(b, _)| b == old_info) {
                    ambiguous = true;
                }
            }
            _ => {}
        }
    };
    if base.is_some() { try_candidate(raw); }
    for a in 0..weak_count {
        try_candidate(raw ^ (1 << weakest[a]));
        for b in a + 1..weak_count {
            try_candidate(raw ^ (1 << weakest[a]) ^ (1 << weakest[b]));
            for c in b + 1..weak_count {
                try_candidate(raw ^ (1 << weakest[a]) ^ (1 << weakest[b]) ^ (1 << weakest[c]));
            }
        }
    }
    if ambiguous && base.is_none() { None } else { best.or(base) }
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
    extern crate std;
    extern crate alloc;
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
                    *found = Some(m.clone());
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
        // FIW: 16 dotting symbols, then a valid BCH codeword. FLEX FIW validity
        // is the BCH result; its information bits are not nibble-checksummed.
        // The slicer's low-pass delays crossings by a few samples, so sync is
        // acquired during the first dotting symbols, as on a real stream.
        for bit in 0..2 {
            symbol(&mut rx, bit & 1 != 0, &mut found, &mut found_count);
        }
        assert!(matches!(rx.frame.state, State::Fiw), "FLEX Sync 1 was not acquired");
        for bit in 2..16 {
            symbol(&mut rx, bit & 1 != 0, &mut found, &mut found_count);
        }
        let fiw = codeword(0x1_2345u32);
        for bit in 0..32 {
            symbol(&mut rx, fiw & (1 << bit) != 0, &mut found, &mut found_count);
        }
        // Sync 2 is 25 ms at 1600 symbols/s: 40 symbols. The first one also
        // clocks out the FIW's last vote (slicer delay, as above).
        symbol(&mut rx, false, &mut found, &mut found_count);
        assert!(matches!(rx.frame.state, State::Sync2), "FIW did not validate");
        for bit in 1..SYNC2_SYMBOLS {
            symbol(&mut rx, bit & 1 != 0, &mut found, &mut found_count);
        }
        // Feed FLEX's interleaved 88-word data phase; the first data symbol
        // clocks out Sync 2's last vote.
        for c in 0..DATA_BITS {
            let wi = ((c >> 5) & !7) | (c & 7);
            let bi = (c >> 3) & 31;
            symbol(&mut rx, words[wi] & (1 << bi) != 0, &mut found, &mut found_count);
        }
        for bit in 0..4 {
            symbol(&mut rx, bit & 1 != 0, &mut found, &mut found_count);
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
        let mut stats = Stats::default();
        frame.prepare(&mut stats, true);
        let page = frame.next_page(&mut stats, true).expect("short P2000 FLEX page");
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
        assert!(r.accept(first).is_none(), "an incomplete fragment must wait for its continuation");
        let page = r.accept(last).expect("joined FLEX page");
        assert_eq!(&page.text[..page.len as usize], b"HELLO WORLD");
    }

    #[test]
    fn expired_alpha_fragment_is_marked_partial() {
        let mut r = Reassembler::new();
        let mut first = Message { capcode: 2029583, numeric: false, len: 3, text: [0; TEXT_MAX], fragment: 3, continuation: true, number: 4 };
        first.text[..3].copy_from_slice(b"A1 ");
        let _ = r.accept(first);
        for _ in 0..=FRAGMENT_TIMEOUT {
            r.on_frame();
        }
        let page = r.expired().expect("timed-out fragment");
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
    fn other_standard_modes_are_detected_but_not_misdecoded_as_1600_2fsk() {
        const MODES: [u16; 4] = [0x7B18, 0xB068, 0xDEA0, 0x4C7C];
        for mode in MODES {
            let reg = ((mode as u64) << 48) | ((MARKER as u64) << 16) | (!mode as u16 as u64);
            assert_eq!(sync_mode(reg), Some((false, mode)));
            assert_eq!(sync_match(reg), None, "unsupported mode {mode:04X} must not enter the 1600/2-FSK parser");
        }
    }

    #[test]
    fn flex_bch_round_trip_uses_pocsag_primitive() {
        for info in [0x1u32, 0x20_000, 0x1F_FFFF, 0xA5_551] {
            let pocsag_data = info.reverse_bits() >> 11;
            let flex_word = upocsag::bch::encode(pocsag_data).reverse_bits();
            assert_eq!(decode_word(flex_word).map(|v| v.0), Some(info));
        }
    }

    #[test]
    fn flex_bch_matches_independent_wire_fixture_and_corrects_all_single_and_double_errors() {
        // Fixed vector independently calculated from the published BCH generator
        // polynomial (0x769), then mapped to the FLEX on-air bit order.
        let info = 0x15A2B3u32;
        let clean = codeword(info);
        assert_eq!(clean, 0xC055_A2B3);

        assert_eq!(decode_word(clean), Some((info, 0)));
        for a in 0..32 {
            assert_eq!(decode_word(clean ^ (1 << a)), Some((info, 1)), "single-bit error {a}");
            for b in a + 1..32 {
                assert_eq!(
                    decode_word(clean ^ (1 << a) ^ (1 << b)),
                    Some((info, 2)),
                    "two-bit errors {a},{b}"
                );
            }
        }
    }

    #[test]
    fn optional_diagnostics_record_parity_and_raw_wire_words() {
        let info = 0x15A2B3u32;
        let clean = codeword(info);
        let raw = clean ^ (1 << 31); // the extra even-parity bit in the FLEX wire order
        let mut frame = Frame::new();
        frame.words[87] = raw;
        let mut stats = Stats::default();
        frame.prepare(&mut stats, true);
        assert_eq!(stats.parity_corrections, 1);
        assert_eq!(stats.last_raw_codeword, raw);
        assert_eq!(stats.last_corrected_codeword, clean);
        assert_eq!(stats.uncorrectable, 0);
    }

    #[test]
    fn confidence_guided_bch_recovers_three_and_four_weak_bit_errors() {
        for bad_bits in [&[1usize, 7, 18][..], &[2usize, 10, 11, 30][..]] {
            let info = 0x15A_2B3u32;
            let mut raw = codeword(info);
            let mut confidence = [0xFF; WORDS * 8]; // high confidence by default
            for &bit in bad_bits {
                raw ^= 1 << bit;
                let i = bit >> 2;
                let shift = (bit & 3) * 2;
                confidence[i] &= !(3 << shift); // mark errors as least reliable
            }
            assert_eq!(decode_word_confident(raw, &confidence, 0).map(|v| v.0), Some(info));
        }
    }

    // ---- Waveform simulation harness (diagnosis + regression) ----
    #[derive(Clone, Copy)]
    struct Sim {
        noise: f32,        // gaussian sigma, fraction of amplitude
        baud_err: f32,     // relative symbol-rate error
        dc: f32,           // DC offset, fraction of amplitude
        asym: f32,         // high level = A*(1+asym), low = -A*(1-asym)
        lp: f32,           // one-pole lowpass alpha (1 = none)
        hp: f32,           // one-pole highpass coefficient (0 = none); droop per sample
        clip: f32,         // clip level, fraction of amplitude (large = none)
        burst: Option<(usize, usize)>, // symbol range replaced by noise (watch look-away)
        seed: u32,
    }
    impl Sim {
        fn clean() -> Self { Self { noise: 0.0, baud_err: 0.0, dc: 0.0, asym: 0.0, lp: 1.0, hp: 0.0, clip: 10.0, burst: None, seed: 0x1234_5678 } }
    }

    fn frame_bits(text: &[u8]) -> alloc::vec::Vec<bool> {
        let capcode = 2_029_569u32;
        let mut words = [0u32; WORDS];
        let msg_words = 1 + (text.len() + 4) / 3; // header + data (first data word carries signature+2 chars)
        words[0] = codeword(3 << 10);
        words[1] = codeword(0x8000 + capcode);
        words[3] = codeword((5 << 4) | ((msg_words as u32) << 14) | (4 << 7));
        words[4] = codeword(3 << 11);
        // first data word: signature byte + first 2 chars
        let mut chars = alloc::vec![b'X'];
        chars.extend_from_slice(text);
        chars.push(3);
        while chars.len() % 3 != 0 { chars.push(3); }
        for (i, trio) in chars.chunks(3).enumerate() {
            words[5 + i] = codeword(trio[0] as u32 | (trio[1] as u32) << 7 | (trio[2] as u32) << 14);
        }
        let mut bits = alloc::vec::Vec::new();
        let sync = ((MODE as u64) << 48) | ((MARKER as u64) << 16) | (!MODE as u16 as u64);
        for bit in (0..64).rev() { bits.push((sync >> bit) & 1 == 0); } // inverted slicer convention
        for bit in 0..16 { bits.push(bit & 1 != 0); }
        let fiw = codeword(0x1_2345);
        for bit in 0..32 { bits.push(fiw & (1 << bit) != 0); }
        for bit in 0..SYNC2_SYMBOLS { bits.push(bit & 1 != 0); }
        for c in 0..DATA_BITS {
            let wi = ((c >> 5) & !7) | (c & 7);
            let bi = (c >> 3) & 31;
            bits.push(words[wi] & (1 << bi) != 0);
        }
        bits
    }

    fn run_sim(text: &[u8], sim: &Sim) -> (alloc::vec::Vec<u8>, Stats) {
        let bits = frame_bits(text);
        let mut rx = Receiver::new();
        rx.set_debug(true);
        let mut found = alloc::vec::Vec::new();
        let amp = 10_000f32;
        let mut rng = sim.seed;
        let mut rand = move || { rng ^= rng << 13; rng ^= rng >> 17; rng ^= rng << 5; (rng >> 8) as f32 / 16_777_216.0 };
        let sps = 15.0f32 * (1.0 + sim.baud_err);
        let total = (bits.len() as f32 * sps) as usize + 4800;
        let mut lp_state = 0f32;
        let mut hp_state = 0f32;
        for n in 0..total {
            let sym = (n as f32 / sps) as usize;
            let high = sym < bits.len() && bits[sym];
            let in_burst = sim.burst.is_some_and(|(a, b)| sym >= a && sym < b);
            let mut v = if in_burst { (rand() * 2.0 - 1.0) * amp }
                else if high { amp * (1.0 + sim.asym) } else { -amp * (1.0 - sim.asym) };
            v += sim.dc * amp;
            // gaussian-ish noise: sum of 4 uniforms, sigma = noise*amp
            let g: f32 = (0..4).map(|_| rand() - 0.5).sum::<f32>() * 1.732;
            v += g * sim.noise * amp;
            lp_state += sim.lp * (v - lp_state);
            v = lp_state;
            if sim.hp > 0.0 {
                hp_state += sim.hp * (v - hp_state);
                v -= hp_state;
            }
            v = v.clamp(-sim.clip * amp, sim.clip * amp);
            rx.push(v as i16, |m| found.extend_from_slice(&m.text[..m.len as usize]));
        }
        (found, rx.stats())
    }

    fn cer(expected: &[u8], got: &[u8]) -> (usize, usize) {
        let mut bad = 0;
        for i in 0..expected.len() {
            if got.get(i) != Some(&expected[i]) { bad += 1; }
        }
        (bad, expected.len())
    }

    #[test]
    fn waveform_regression() {
        extern crate std;
        let text = b"A1 Biercafe Middelburg : 15139 Brandweer post centrum uitruk";
        let cases: &[(&str, Sim)] = &[
            ("clean", Sim::clean()),
            ("noise 0.2", Sim { noise: 0.2, ..Sim::clean() }),
            ("noise 0.35", Sim { noise: 0.35, ..Sim::clean() }),
            ("noise 0.5", Sim { noise: 0.5, ..Sim::clean() }),
            ("baud +0.2%", Sim { baud_err: 0.002, noise: 0.15, ..Sim::clean() }),
            ("baud +0.5%", Sim { baud_err: 0.005, noise: 0.15, ..Sim::clean() }),
            ("baud +1%", Sim { baud_err: 0.01, noise: 0.15, ..Sim::clean() }),
            ("baud -0.5%", Sim { baud_err: -0.005, noise: 0.15, ..Sim::clean() }),
            ("dc 0.3", Sim { dc: 0.3, noise: 0.15, ..Sim::clean() }),
            ("dc 0.6", Sim { dc: 0.6, noise: 0.15, ..Sim::clean() }),
            ("asym 0.4", Sim { asym: 0.4, noise: 0.15, ..Sim::clean() }),
            ("lp 0.35", Sim { lp: 0.35, noise: 0.15, ..Sim::clean() }),
            ("lp 0.2", Sim { lp: 0.2, noise: 0.15, ..Sim::clean() }),
            ("hp 0.01", Sim { hp: 0.01, noise: 0.15, ..Sim::clean() }),
            ("hp 0.03", Sim { hp: 0.03, noise: 0.15, ..Sim::clean() }),
            ("hp 0.06", Sim { hp: 0.06, noise: 0.15, ..Sim::clean() }),
            ("clip 0.5", Sim { clip: 0.5, noise: 0.15, ..Sim::clean() }),
            ("burst 80sym mid", Sim { burst: Some((900, 980)), noise: 0.1, ..Sim::clean() }),
            ("burst 160sym mid", Sim { burst: Some((900, 1060)), noise: 0.1, ..Sim::clean() }),
            ("combo mild", Sim { noise: 0.25, baud_err: 0.003, dc: 0.2, asym: 0.2, lp: 0.4, hp: 0.02, ..Sim::clean() }),
        ];
        for (name, sim) in cases {
            let (mut bad, mut total, mut uncorr, mut pages) = (0usize, 0usize, 0u32, 0usize);
            for seed in 0..8u32 {
                let sim = Sim { seed: 0x1234_5678u32.wrapping_add(seed.wrapping_mul(0x9E37_79B9)), ..*sim };
                let (got, st) = run_sim(text, &sim);
                let (b, t) = cer(text, &got);
                bad += b; total += t; uncorr += st.uncorrectable;
                if !got.is_empty() { pages += 1; }
            }
            std::println!("{name:18} CER {bad}/{total} pages {pages}/8 uncorr={uncorr}");
            // Regression bounds from the 2026-12-20 diagnosis (8 seeds x 60 chars).
            // The pre-fix decoder scored 480/480 at baud +1%, 157/480 at hp 0.03
            // and 30/480 on the mild combo; these bounds keep most of that gain.
            let bound = match *name {
                "hp 0.06" => 240,
                "burst 80sym mid" | "burst 160sym mid" => 40,
                "hp 0.03" | "combo mild" => 32,
                "noise 0.5" | "hp 0.01" => 8,
                _ => 4,
            };
            assert!(bad <= bound, "{name}: CER {bad}/{total} exceeds bound {bound}");
            if *name != "hp 0.06" { assert_eq!(pages, 8, "{name}: page lost"); }
        }
    }

}

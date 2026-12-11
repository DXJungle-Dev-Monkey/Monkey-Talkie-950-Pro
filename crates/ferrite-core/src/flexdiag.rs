//! Low-cost FLEX receiver diagnostics shared by the DSP and Console tasks.
//! The DSP publishes a snapshot once per audio block; the Console only reads it
//! when asked, so formatting never runs in the sample path.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub use uflex::Stats;

static ENABLED: AtomicBool = AtomicBool::new(false);
static FRAMES: AtomicU32 = AtomicU32::new(0);
static SYNCS: AtomicU32 = AtomicU32::new(0);
static UNSUPPORTED_MODES: AtomicU32 = AtomicU32::new(0);
static LOST_SYNCS: AtomicU32 = AtomicU32::new(0);
static CODEWORDS: AtomicU32 = AtomicU32::new(0);
static CORRECTED: AtomicU32 = AtomicU32::new(0);
static CORRECTED_ONE: AtomicU32 = AtomicU32::new(0);
static CORRECTED_TWO: AtomicU32 = AtomicU32::new(0);
static CHASE_RECOVERED: AtomicU32 = AtomicU32::new(0);
static UNCORRECTABLE: AtomicU32 = AtomicU32::new(0);
static PARITY_CORRECTIONS: AtomicU32 = AtomicU32::new(0);
static MAX_TIMING_ERROR_SAMPLES: AtomicU32 = AtomicU32::new(0);
static SYNC2_EARLY: AtomicU32 = AtomicU32::new(0);
static SYNC2_LATE: AtomicU32 = AtomicU32::new(0);
static LAST_RAW_CODEWORD: AtomicU32 = AtomicU32::new(0);
static LAST_CORRECTED_CODEWORD: AtomicU32 = AtomicU32::new(0);
static LAST_BAD_CODEWORD: AtomicU32 = AtomicU32::new(0);
static ADDRESSES: AtomicU32 = AtomicU32::new(0);
static VECTORS: AtomicU32 = AtomicU32::new(0);
static MESSAGES: AtomicU32 = AtomicU32::new(0);
static INVALID_BIW: AtomicU32 = AtomicU32::new(0);
static BAD_PAIRS: AtomicU32 = AtomicU32::new(0);
static UNSUPPORTED_VECTORS: AtomicU32 = AtomicU32::new(0);
static INVALID_PAGE_VECTORS: AtomicU32 = AtomicU32::new(0);
static ALPHA_PAGES: AtomicU32 = AtomicU32::new(0);
static NUMERIC_PAGES: AtomicU32 = AtomicU32::new(0);
static ALPHA_BAD_WORDS: AtomicU32 = AtomicU32::new(0);
static NUMERIC_BAD_WORDS: AtomicU32 = AtomicU32::new(0);
static PAGE_QUEUE_DROPS: AtomicU32 = AtomicU32::new(0);
static AUDIO_OVERRUNS: AtomicU32 = AtomicU32::new(0);

pub fn enabled() -> bool { ENABLED.load(Ordering::Relaxed) }

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    clear();
}

pub fn clear() {
    for counter in [&FRAMES, &SYNCS, &UNSUPPORTED_MODES, &LOST_SYNCS, &CODEWORDS, &CORRECTED, &CORRECTED_ONE, &CORRECTED_TWO, &CHASE_RECOVERED, &UNCORRECTABLE, &PARITY_CORRECTIONS, &MAX_TIMING_ERROR_SAMPLES, &SYNC2_EARLY, &SYNC2_LATE, &LAST_RAW_CODEWORD, &LAST_CORRECTED_CODEWORD, &LAST_BAD_CODEWORD, &ADDRESSES, &VECTORS, &MESSAGES, &INVALID_BIW, &BAD_PAIRS, &UNSUPPORTED_VECTORS, &INVALID_PAGE_VECTORS, &ALPHA_PAGES, &NUMERIC_PAGES, &ALPHA_BAD_WORDS, &NUMERIC_BAD_WORDS, &PAGE_QUEUE_DROPS, &AUDIO_OVERRUNS] {
        counter.store(0, Ordering::Relaxed);
    }
}

/// Count a page lost between the DSP decoder and the UI task.
pub fn note_page_queue_drop() {
    if enabled() { PAGE_QUEUE_DROPS.fetch_add(1, Ordering::Relaxed); }
}

/// Count a DMA capture half overwritten before the decoder task consumed it.
pub fn note_audio_overruns(count: u32) {
    if enabled() { AUDIO_OVERRUNS.fetch_add(count, Ordering::Relaxed); }
}

pub fn publish(s: &Stats) {
    FRAMES.store(s.frames, Ordering::Relaxed);
    SYNCS.store(s.syncs, Ordering::Relaxed);
    UNSUPPORTED_MODES.store(s.unsupported_modes, Ordering::Relaxed);
    LOST_SYNCS.store(s.lost_syncs, Ordering::Relaxed);
    CODEWORDS.store(s.codewords, Ordering::Relaxed);
    CORRECTED.store(s.corrected, Ordering::Relaxed);
    CORRECTED_ONE.store(s.corrected_one, Ordering::Relaxed);
    CORRECTED_TWO.store(s.corrected_two, Ordering::Relaxed);
    CHASE_RECOVERED.store(s.chase_recovered, Ordering::Relaxed);
    UNCORRECTABLE.store(s.uncorrectable, Ordering::Relaxed);
    PARITY_CORRECTIONS.store(s.parity_corrections, Ordering::Relaxed);
    MAX_TIMING_ERROR_SAMPLES.store(s.max_timing_error_samples as u32, Ordering::Relaxed);
    SYNC2_EARLY.store(s.sync2_early, Ordering::Relaxed);
    SYNC2_LATE.store(s.sync2_late, Ordering::Relaxed);
    LAST_RAW_CODEWORD.store(s.last_raw_codeword, Ordering::Relaxed);
    LAST_CORRECTED_CODEWORD.store(s.last_corrected_codeword, Ordering::Relaxed);
    LAST_BAD_CODEWORD.store(s.last_bad_codeword, Ordering::Relaxed);
    ADDRESSES.store(s.addresses, Ordering::Relaxed);
    VECTORS.store(s.vectors, Ordering::Relaxed);
    MESSAGES.store(s.messages, Ordering::Relaxed);
    INVALID_BIW.store(s.invalid_biw, Ordering::Relaxed);
    BAD_PAIRS.store(s.bad_pairs, Ordering::Relaxed);
    UNSUPPORTED_VECTORS.store(s.unsupported_vectors, Ordering::Relaxed);
    INVALID_PAGE_VECTORS.store(s.invalid_page_vectors, Ordering::Relaxed);
    ALPHA_PAGES.store(s.alpha_pages, Ordering::Relaxed);
    NUMERIC_PAGES.store(s.numeric_pages, Ordering::Relaxed);
    ALPHA_BAD_WORDS.store(s.alpha_bad_words, Ordering::Relaxed);
    NUMERIC_BAD_WORDS.store(s.numeric_bad_words, Ordering::Relaxed);
}

pub fn snapshot() -> Stats {
    Stats {
        frames: FRAMES.load(Ordering::Relaxed),
        syncs: SYNCS.load(Ordering::Relaxed),
        unsupported_modes: UNSUPPORTED_MODES.load(Ordering::Relaxed),
        lost_syncs: LOST_SYNCS.load(Ordering::Relaxed),
        codewords: CODEWORDS.load(Ordering::Relaxed),
        corrected: CORRECTED.load(Ordering::Relaxed),
        corrected_one: CORRECTED_ONE.load(Ordering::Relaxed),
        corrected_two: CORRECTED_TWO.load(Ordering::Relaxed),
        chase_recovered: CHASE_RECOVERED.load(Ordering::Relaxed),
        uncorrectable: UNCORRECTABLE.load(Ordering::Relaxed),
        parity_corrections: PARITY_CORRECTIONS.load(Ordering::Relaxed),
        max_timing_error_samples: MAX_TIMING_ERROR_SAMPLES.load(Ordering::Relaxed).min(u8::MAX as u32) as u8,
        sync2_early: SYNC2_EARLY.load(Ordering::Relaxed),
        sync2_late: SYNC2_LATE.load(Ordering::Relaxed),
        last_raw_codeword: LAST_RAW_CODEWORD.load(Ordering::Relaxed),
        last_corrected_codeword: LAST_CORRECTED_CODEWORD.load(Ordering::Relaxed),
        last_bad_codeword: LAST_BAD_CODEWORD.load(Ordering::Relaxed),
        addresses: ADDRESSES.load(Ordering::Relaxed),
        vectors: VECTORS.load(Ordering::Relaxed),
        messages: MESSAGES.load(Ordering::Relaxed),
        invalid_biw: INVALID_BIW.load(Ordering::Relaxed),
        bad_pairs: BAD_PAIRS.load(Ordering::Relaxed),
        unsupported_vectors: UNSUPPORTED_VECTORS.load(Ordering::Relaxed),
        invalid_page_vectors: INVALID_PAGE_VECTORS.load(Ordering::Relaxed),
        alpha_pages: ALPHA_PAGES.load(Ordering::Relaxed),
        numeric_pages: NUMERIC_PAGES.load(Ordering::Relaxed),
        alpha_bad_words: ALPHA_BAD_WORDS.load(Ordering::Relaxed),
        numeric_bad_words: NUMERIC_BAD_WORDS.load(Ordering::Relaxed),
        page_queue_drops: PAGE_QUEUE_DROPS.load(Ordering::Relaxed),
        audio_overruns: AUDIO_OVERRUNS.load(Ordering::Relaxed),
    }
}

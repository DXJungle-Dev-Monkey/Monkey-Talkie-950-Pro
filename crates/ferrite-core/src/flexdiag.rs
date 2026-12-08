//! Low-cost FLEX receiver diagnostics shared by the DSP and Console tasks.
//! The DSP publishes a snapshot once per audio block; the Console only reads it
//! when asked, so formatting never runs in the sample path.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub use uflex::Stats;

static ENABLED: AtomicBool = AtomicBool::new(false);
static FRAMES: AtomicU32 = AtomicU32::new(0);
static SYNCS: AtomicU32 = AtomicU32::new(0);
static LOST_SYNCS: AtomicU32 = AtomicU32::new(0);
static CODEWORDS: AtomicU32 = AtomicU32::new(0);
static CORRECTED: AtomicU32 = AtomicU32::new(0);
static CORRECTED_ONE: AtomicU32 = AtomicU32::new(0);
static CORRECTED_TWO: AtomicU32 = AtomicU32::new(0);
static CHASE_RECOVERED: AtomicU32 = AtomicU32::new(0);
static UNCORRECTABLE: AtomicU32 = AtomicU32::new(0);
static ADDRESSES: AtomicU32 = AtomicU32::new(0);
static VECTORS: AtomicU32 = AtomicU32::new(0);
static MESSAGES: AtomicU32 = AtomicU32::new(0);

pub fn enabled() -> bool { ENABLED.load(Ordering::Relaxed) }

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    clear();
}

pub fn clear() {
    for counter in [&FRAMES, &SYNCS, &LOST_SYNCS, &CODEWORDS, &CORRECTED, &CORRECTED_ONE, &CORRECTED_TWO, &CHASE_RECOVERED, &UNCORRECTABLE, &ADDRESSES, &VECTORS, &MESSAGES] {
        counter.store(0, Ordering::Relaxed);
    }
}

pub fn publish(s: Stats) {
    FRAMES.store(s.frames, Ordering::Relaxed);
    SYNCS.store(s.syncs, Ordering::Relaxed);
    LOST_SYNCS.store(s.lost_syncs, Ordering::Relaxed);
    CODEWORDS.store(s.codewords, Ordering::Relaxed);
    CORRECTED.store(s.corrected, Ordering::Relaxed);
    CORRECTED_ONE.store(s.corrected_one, Ordering::Relaxed);
    CORRECTED_TWO.store(s.corrected_two, Ordering::Relaxed);
    CHASE_RECOVERED.store(s.chase_recovered, Ordering::Relaxed);
    UNCORRECTABLE.store(s.uncorrectable, Ordering::Relaxed);
    ADDRESSES.store(s.addresses, Ordering::Relaxed);
    VECTORS.store(s.vectors, Ordering::Relaxed);
    MESSAGES.store(s.messages, Ordering::Relaxed);
}

pub fn snapshot() -> Stats {
    Stats {
        frames: FRAMES.load(Ordering::Relaxed),
        syncs: SYNCS.load(Ordering::Relaxed),
        lost_syncs: LOST_SYNCS.load(Ordering::Relaxed),
        codewords: CODEWORDS.load(Ordering::Relaxed),
        corrected: CORRECTED.load(Ordering::Relaxed),
        corrected_one: CORRECTED_ONE.load(Ordering::Relaxed),
        corrected_two: CORRECTED_TWO.load(Ordering::Relaxed),
        chase_recovered: CHASE_RECOVERED.load(Ordering::Relaxed),
        uncorrectable: UNCORRECTABLE.load(Ordering::Relaxed),
        addresses: ADDRESSES.load(Ordering::Relaxed),
        vectors: VECTORS.load(Ordering::Relaxed),
        messages: MESSAGES.load(Ordering::Relaxed),
    }
}


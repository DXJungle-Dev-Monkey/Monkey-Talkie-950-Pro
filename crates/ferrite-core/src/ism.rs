//! Experimental ISM audio-envelope and pulse monitor.
//!
//! This measures transitions in Ferrite's existing demodulated ADC audio. It does not claim that
//! the BK4829 AM path preserves OOK/ASK pulses faithfully, and it does not decode sensor protocols.
//! Counters and a bounded raw pulse ring are RAM-only. The ring overwrites the oldest pair.

use core::sync::atomic::{AtomicU32, Ordering};

pub const RAW_CAPACITY: usize = 32;
pub const RAW_READ_MAX: usize = 6;
const SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_PULSE_US: u16 = 80;
const MAX_PULSE_US: u16 = 20_000;
const THRESHOLD_HIGH: i32 = 140;
const THRESHOLD_LOW: i32 = 90;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pulse {
    pub mark_us: u16,
    pub space_us: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub samples: u32,
    pub pulses: u32,
    pub transitions: u32,
    pub clipped: u32,
    pub raw_overwrites: u32,
    pub adc_overruns: u32,
    pub last_mark_us: u16,
    pub last_space_us: u16,
    pub signal_peak: u16,
}

static SAMPLES: AtomicU32 = AtomicU32::new(0);
static PULSES: AtomicU32 = AtomicU32::new(0);
static TRANSITIONS: AtomicU32 = AtomicU32::new(0);
static CLIPPED: AtomicU32 = AtomicU32::new(0);
static RAW_OVERWRITES: AtomicU32 = AtomicU32::new(0);
static ADC_OVERRUNS: AtomicU32 = AtomicU32::new(0);
static LAST_MARK: AtomicU32 = AtomicU32::new(0);
static LAST_SPACE: AtomicU32 = AtomicU32::new(0);
static SIGNAL_PEAK: AtomicU32 = AtomicU32::new(0);
static RAW_HEAD: AtomicU32 = AtomicU32::new(0);
static RAW_SEQ: AtomicU32 = AtomicU32::new(0);
static RAW: [AtomicU32; RAW_CAPACITY] = [const { AtomicU32::new(0) }; RAW_CAPACITY];

/// A copyable streaming detector. The envelope is the absolute deviation from a slowly tracking
/// DC estimate; hysteresis avoids creating many edges around the threshold. Timing is quantized to
/// ADC samples and remains subject to the receiver/audio filter's unknown response.
#[derive(Clone, Copy, Debug)]
pub struct Analyzer {
    dc: i32,
    envelope: i32,
    high: bool,
    mark_samples: u32,
    space_samples: u32,
    peak: u16,
}

impl Analyzer {
    pub const fn new() -> Self {
        Self { dc: 2048, envelope: 0, high: false, mark_samples: 0, space_samples: 0, peak: 0 }
    }

    /// Consume one unsigned ADC sample. This runs alongside Ferrite's existing ADC/DSP processing.
    #[inline]
    pub fn push_sample(&mut self, sample: u16) {
        SAMPLES.fetch_add(1, Ordering::Relaxed);
        if sample <= 2 || sample >= 4093 {
            CLIPPED.fetch_add(1, Ordering::Relaxed);
        }
        // A 1/256 IIR follows DC offset but does not follow audio cycles.
        self.dc += (sample as i32 - self.dc) >> 8;
        let amplitude = (sample as i32 - self.dc).abs();
        self.envelope += (amplitude - self.envelope) >> 2;
        self.peak = self.peak.max(self.envelope.clamp(0, u16::MAX as i32) as u16);
        if self.peak >= 64 {
            SIGNAL_PEAK.fetch_max(self.peak as u32, Ordering::Relaxed);
        }
        let next = if self.high { self.envelope >= THRESHOLD_LOW } else { self.envelope >= THRESHOLD_HIGH };
        if next == self.high {
            if self.high { self.mark_samples = self.mark_samples.saturating_add(1); }
            else { self.space_samples = self.space_samples.saturating_add(1); }
            return;
        }
        TRANSITIONS.fetch_add(1, Ordering::Relaxed);
        self.high = next;
        if next {
            self.space_samples = self.space_samples.saturating_add(1);
            return;
        }
        self.mark_samples = self.mark_samples.saturating_add(1);
        let mark = samples_to_us(self.mark_samples);
        let space = samples_to_us(self.space_samples);
        // Keep this hot-path bound check as scalar comparisons: the DMA interrupt must not
        // read an anonymous range table from slow flash.
        if mark >= MIN_PULSE_US && mark <= MAX_PULSE_US {
            let pair = Pulse { mark_us: mark, space_us: space };
            record(pair);
            PULSES.fetch_add(1, Ordering::Relaxed);
            LAST_MARK.store(mark as u32, Ordering::Relaxed);
            LAST_SPACE.store(space as u32, Ordering::Relaxed);
        }
        self.mark_samples = 0;
        self.space_samples = 0;
        self.peak = 0;
    }
}

impl Default for Analyzer { fn default() -> Self { Self::new() } }

fn samples_to_us(n: u32) -> u16 {
    ((n.saturating_mul(1_000_000) / SAMPLE_RATE_HZ).min(u16::MAX as u32)) as u16
}

fn record(p: Pulse) {
    let seq = RAW_SEQ.fetch_add(1, Ordering::Relaxed);
    let index = seq as usize % RAW_CAPACITY;
    RAW[index].store(((p.mark_us as u32) << 16) | p.space_us as u32, Ordering::Relaxed);
    RAW_HEAD.store(seq.wrapping_add(1), Ordering::Release);
    if seq >= RAW_CAPACITY as u32 {
        RAW_OVERWRITES.fetch_add(1, Ordering::Relaxed);
    }
}

/// Add ADC DMA half-buffer losses, as observed by Ferrite's existing DMA-late counter.
pub fn note_adc_overruns(n: u32) { ADC_OVERRUNS.fetch_add(n, Ordering::Relaxed); }

pub fn stats() -> Stats {
    Stats {
        samples: SAMPLES.load(Ordering::Relaxed), pulses: PULSES.load(Ordering::Relaxed),
        transitions: TRANSITIONS.load(Ordering::Relaxed), clipped: CLIPPED.load(Ordering::Relaxed),
        raw_overwrites: RAW_OVERWRITES.load(Ordering::Relaxed), adc_overruns: ADC_OVERRUNS.load(Ordering::Relaxed),
        last_mark_us: LAST_MARK.load(Ordering::Relaxed) as u16, last_space_us: LAST_SPACE.load(Ordering::Relaxed) as u16,
        signal_peak: SIGNAL_PEAK.load(Ordering::Relaxed) as u16,
    }
}

/// Returns up to six newest raw mark/space pairs, oldest first within the returned slice.
pub fn raw_recent(out: &mut [Pulse]) -> usize {
    let len = out.len().min(RAW_READ_MAX);
    let end = RAW_HEAD.load(Ordering::Acquire);
    let available = (end.min(RAW_CAPACITY as u32)) as usize;
    let count = len.min(available);
    let start = end.saturating_sub(count as u32);
    for (i, dst) in out[..count].iter_mut().enumerate() {
        let packed = RAW[(start as usize + i) % RAW_CAPACITY].load(Ordering::Relaxed);
        *dst = Pulse { mark_us: (packed >> 16) as u16, space_us: packed as u16 };
    }
    count
}

//! Web interoperability vectors generated from DX Jungle's original web
//! modem, not from the radio implementation. PCM: signed LE i16, 12 kHz.
use ferrite_core::jl1::{broadcast,message,Packet,Rx,Tx,MAX_TEXT};

const EXPECTED: &[u8] = &[0x4a,0x4c,0x14,0x02,0,0,0x12,0x34,0,1,6,
    b'P',b'D',b'1',b'T',b'W',b'O',1,b'*',0,13,
    b'H',b'a',b'l',b'l',b'o',b' ',b'J',b'u',b'n',b'g',b'l',b'e',b'!',0xa8,0xc0,0x17,0xf0];

#[test]
fn web_frame_and_crc() {
    let p=broadcast(b"PD1TWO",b"Hallo Jungle!",0x1234,false).unwrap();
    assert_eq!(p.data(),EXPECTED);
    let m=message(&p).unwrap();assert_eq!(m.name(),b"PD1TWO");assert_eq!(m.text(),b"Hallo Jungle!");
    let mut bad=p; bad.bytes[23]^=1;assert!(message(&bad).is_none());
    assert!(broadcast(b"PD1TWO",&[b'A';MAX_TEXT+1],2,false).is_none());
    assert!(broadcast(b"",b"hello",2,false).is_none());
}
fn assert_packet(p:&Packet) {
    let expected=broadcast(b"PD1TWO",b"Hallo Jungle!",0x1234,false).unwrap();
    assert_eq!(p.data(),expected.data());
}
#[test]
fn web_audio_all_profiles() {
    for pcm in [include_bytes!("../../../tools/test-data/jl1/web-0.pcm").as_slice(),include_bytes!("../../../tools/test-data/jl1/web-1.pcm").as_slice(),include_bytes!("../../../tools/test-data/jl1/web-2.pcm").as_slice()] {
        let mut rx=Rx::new();let mut heard=0;
        for chunk in pcm.chunks_exact(2) {
            let x=i16::from_le_bytes([chunk[0],chunk[1]]);
            rx.feed24(&[x,x],|p| {assert_packet(p);heard+=1;});
        }
        assert_eq!(heard,1);
    }
}
#[test]
fn radio_audio_loopback() {
    let p=broadcast(b"PD1TWO",b"Hallo Jungle!",0x1234,false).unwrap();
    let mut tx=Tx::new(&p).unwrap();let mut rx=Rx::new();let mut heard=0;
    while let Some(x)=tx.next_sample(){rx.feed24(&[x,x],|p|{assert_packet(p);heard+=1;});}
    assert_eq!(heard,1);
}

#[test]
fn short_broadcast_memory_budget_and_maximum_text() {
    use ferrite_core::jl1::{TxPacket, MAX_TX};
    assert!(core::mem::size_of::<TxPacket>() <= 96);
    let p = broadcast(b"ABCDEFGHIJ", &[b'A'; MAX_TEXT], 3, false).unwrap();
    assert_eq!(p.data().len(), MAX_TX);
    assert_eq!(message(&p).unwrap().text(), &[b'A'; MAX_TEXT]);
    assert!(Tx::new(&p).is_some());
}

// --- Sync-search cost and robustness (perf/jl1-decoder) ---
// Deterministic pseudo-noise: LCG uniforms summed to a near-Gaussian.
struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        let mut s = 0.0f32;
        for _ in 0..4 {
            self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
            s += (self.0 >> 8) as f32 / 16_777_216.0 - 0.5;
        }
        s // roughly N(0, 0.29)
    }
}

#[test]
fn noise_never_runs_full_correlation_or_locks() {
    // Raw FM noise: loud, HF-heavy. Two seconds at 12 kHz through feed24's
    // pair averaging (24 kHz in). The screen must run (energy gate open)
    // but the full correlation must stay essentially off, and nothing locks.
    for hf in [false, true] {
        let mut rx = Rx::new();
        let mut nz = Noise(0x1234_5678);
        let mut prev = 0.0f32;
        let mut heard = 0;
        for _ in 0..48_000 {
            let g = nz.next() * 9000.0;
            let v = if hf { g - prev } else { g };
            prev = g;
            rx.feed24(&[v.clamp(-32768.0, 32767.0) as i16], |_| heard += 1);
        }
        let (screens, fulls) = rx.correlations();
        assert_eq!(heard, 0, "hf={hf}");
        assert!(screens > 20_000, "screen should run in noise: {screens}");
        assert!(fulls * 100 < screens, "full correlation in noise: {fulls}/{screens}");
    }
}

#[test]
fn silence_skips_correlation_entirely() {
    let mut rx = Rx::new();
    for _ in 0..24_000 {
        rx.feed24(&[0], |_| panic!("packet in silence"));
    }
    assert_eq!(rx.correlations(), (0, 0));
}

fn tx_samples() -> Vec<i16> {
    let p = broadcast(b"PD1TWO", b"Hallo Jungle!", 0x1234, false).unwrap();
    let mut tx = Tx::new(&p).unwrap();
    let mut v = Vec::new();
    while let Some(x) = tx.next_sample() {
        v.push(x);
    }
    v
}

#[test]
fn decode_survives_noise_clipping_and_emphasis() {
    let clean = tx_samples();
    let rms = (clean.iter().map(|&x| (x as f64).powi(2)).sum::<f64>() / clean.len() as f64).sqrt();
    // (name, transform) -- each must still decode exactly once.
    for (name, snr_db, clip, emph) in [
        ("noise 10 dB", 10.0, 32767.0, 0.0),
        ("noise 8 dB", 8.0, 32767.0, 0.0),
        ("clip 3000", 99.0, 3000.0, 0.0),
        ("clip 2000 + noise 12 dB", 12.0, 2000.0, 0.0),
        ("emphasis 1.0", 99.0, 32767.0, 1.0),
        ("emphasis 1.0 + noise 10 dB", 10.0, 32767.0, 1.0),
    ] {
        let mut nz = Noise(0x9e37_79b9);
        let nrms = if snr_db > 90.0 { 0.0 } else { rms / 10f64.powf(snr_db / 20.0) };
        let mut rx = Rx::new();
        let mut heard = 0;
        let mut prev = 0.0f32;
        // Noise before and after, like a carrier opening in FM noise.
        let mut feed = |rx: &mut Rx, v: f32, heard: &mut i32| {
            let x = v.clamp(-clip, clip).clamp(-32768.0, 32767.0) as i16;
            rx.feed24(&[x, x], |p| {
                assert_packet(p);
                *heard += 1;
            });
        };
        for _ in 0..2400 {
            feed(&mut rx, nz.next() * 9000.0, &mut heard);
        }
        for &x in &clean {
            let v = x as f32 + emph * (x as f32 - prev) + nz.next() * (nrms as f32) * 3.45;
            prev = x as f32;
            feed(&mut rx, v, &mut heard);
        }
        for _ in 0..2400 {
            feed(&mut rx, nz.next() * 9000.0, &mut heard);
        }
        assert_eq!(heard, 1, "{name}");
        let (screens, fulls) = rx.correlations();
        assert!(fulls * 20 < screens, "{name}: full {fulls}/{screens}");
    }
}

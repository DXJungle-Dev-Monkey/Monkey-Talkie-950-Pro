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

// --- Quick Send era: directed display, long text, ACK (web semantics) ---

fn crc32(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for &x in b {
        c ^= x as u32;
        for _ in 0..8 { c = (c >> 1) ^ if c & 1 != 0 { 0xedb88320 } else { 0 }; }
    }
    !c
}
/// A web-format frame as Studio would send it.
fn frame(src: &[u8], dst: &[u8], kind: u8, flags: u8, session: u16, id: u16, frag: (u8, u8), payload: &[u8]) -> Packet {
    let mut p = Packet::empty();
    let b = &mut p.bytes;
    b[..11].copy_from_slice(&[0x4a, 0x4c, 0x10 | kind, flags, (session >> 8) as u8, session as u8,
        (id >> 8) as u8, id as u8, frag.0, frag.1, src.len() as u8]);
    let mut n = 11 + src.len();
    b[11..n].copy_from_slice(src);
    b[n] = dst.len() as u8; n += 1;
    b[n..n + dst.len()].copy_from_slice(dst); n += dst.len();
    b[n..n + 2].copy_from_slice(&(payload.len() as u16).to_be_bytes()); n += 2;
    b[n..n + payload.len()].copy_from_slice(payload); n += payload.len();
    let c = crc32(&b[..n]); b[n..n + 4].copy_from_slice(&c.to_be_bytes());
    p.len = (n + 4) as u16;
    p
}

#[test]
fn directed_to_another_station_shown_in_full() {
    // The field report: this was cut at "...leven ge" by the old 64 cap.
    let text = b"een aap die geen banananen eet is geen aap die van het leven geniet";
    let p = frame(b"PD1TWO@19PD12", b"PD1RGW", 4, 1, 7, 42, (0, 1), text);
    let m = message(&p).unwrap();
    assert_eq!(m.name(), b"PD1TWO@19PD12");
    assert_eq!(m.dst(), b"PD1RGW");
    assert_eq!(m.text(), b"PD1TWO@19PD12 > PD1RGW: een aap die geen banananen eet is geen aap die van het leven geniet");
    assert!(!m.to_call(b"PD1TWO") || m.dst() == b"PD1RGW");
    assert!(ferrite_core::jl1::directed_to(b"PD1TWO@19PD12", b"PD1TWO"));
    assert!(!ferrite_core::jl1::directed_to(b"*", b"PD1TWO"));
    assert!(!ferrite_core::jl1::directed_to(b"@JUNGLE", b"PD1TWO"));
    assert!(!ferrite_core::jl1::directed_to(b"PD1TWOO", b"PD1TWO"));
}

#[test]
fn long_fragment_kept_whole_and_overlong_cut_marked() {
    use ferrite_core::jl1::MAX_RX_TEXT;
    let payload = [b'x'; 180]; // one whole web fragment
    let p = frame(b"PD1RGW", b"PD1TWO", 4, 1, 0, 9, (0, 1), &payload);
    let m = message(&p).unwrap();
    assert_eq!(m.text().len(), "PD1RGW > PD1TWO: ".len() + 180);
    assert!(m.text().ends_with(&payload));
    // Past the display cap the cut is explicit, never silent.
    let p = frame(b"PD1RGW", b"*", 4, 2, 0, 9, (0, 1), &[b'y'; 300]);
    let m = message(&p).unwrap();
    assert_eq!(m.text().len(), MAX_RX_TEXT);
    assert!(m.text().ends_with(b"..."));
    // Fragments are labelled with their place, text whole.
    let p = frame(b"PD1RGW", b"PD1TWO", 4, 1, 0, 9, (1, 3), b"middle");
    assert_eq!(message(&p).unwrap().text(), b"[Part 02/03] PD1RGW > PD1TWO: middle");
}

#[test]
fn ack_encode_decode_web_format() {
    use ferrite_core::jl1::{ack, KIND_ACK};
    let p = frame(b"PD1RGW", b"PD1TWO@19PD12", 4, 1, 7, 0x1234, (1, 3), b"hello");
    let m = message(&p).unwrap();
    let a = ack(b"PD1TWO", &m, 0b011).unwrap();
    let b = a.data();
    assert_eq!(&b[..4], &[0x4a, 0x4c, 0x10 | KIND_ACK, 0]);
    assert_eq!(&b[4..6], &7u16.to_be_bytes(), "the frame's session");
    // Payload: acked id, bitmap, SNR unknown, no speed suggestion.
    let payload = &b[b.len() - 12..b.len() - 4];
    assert_eq!(payload, &[0x12, 0x34, 0, 0, 0, 0b011, 0x80, 255]);
    let d = message(&a).unwrap();
    assert_eq!((d.kind, d.name(), d.dst()), (KIND_ACK, &b"PD1TWO"[..], &b"PD1RGW"[..]));
    assert_eq!((d.ack_msg_id, d.ack_bitmap), (0x1234, 0b011));
    assert_eq!(d.text(), b"ACK PD1TWO > PD1RGW msg 4660");
    // Never for broadcast, another station, or our own echo.
    let bc = message(&frame(b"PD1RGW", b"*", 4, 2, 0, 1, (0, 1), b"hi")).unwrap();
    assert!(ack(b"PD1TWO", &bc, 1).is_none());
    let other = message(&frame(b"PD1RGW", b"PD9ZZZ", 4, 1, 0, 1, (0, 1), b"hi")).unwrap();
    assert!(ack(b"PD1TWO", &other, 1).is_none());
    let own = message(&frame(b"PD1TWO", b"PD1TWO", 4, 1, 0, 1, (0, 1), b"hi")).unwrap();
    assert!(ack(b"PD1TWO", &own, 1).is_none());
}

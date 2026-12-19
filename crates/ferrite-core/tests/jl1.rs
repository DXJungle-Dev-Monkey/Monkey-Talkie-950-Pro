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

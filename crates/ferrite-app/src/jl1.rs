//! JungleLink JL1 terminal state. Copyright (c) 2026 DX Jungle.
//! SPDX-License-Identifier: GPL-3.0-or-later
use crate::{App, Screen};
use crate::data::{Event, Fix, Pos, Src, PART_LONG};
use ferrite_core::{jl1::{self, Message, TxPacket}, msg::RadioCmd};
use ferrite_ui::text::Buf;

pub const DEFAULT_FREQ:u32=43_475_000; // 10 Hz units
/// The 10 m JL1 preset (0 4 7 5): the FM calling frequency, chip 1 through the band relay.
pub const PRESET_10M:u32=2_960_000; // 29.600 MHz
/// Where JL1 may sit: exactly the radio's hardware transmit windows
/// (TX-41, `txplan::check` with Extend TX): 18-64 MHz (chip 1 through the
/// band relay: 11 m CB, 10 m, 6 m and everything between), 136-174,
/// 200-260 and 400-520 MHz, top edge excluded as there. Whether a send
/// actually keys still follows the region/Extend TX rules in the Radio
/// task, as voice does; this only stops JL1 parking where the radio can
/// never transmit. Below 18 MHz is HF receive-only, in HF mode (`hf`).
pub const TX_RANGES:[(u32,u32);4]=[(1_800_000,6_400_000),(13_600_000,17_400_000),(20_000_000,26_000_000),(40_000_000,52_000_000)];
pub fn fm_freq_ok(f:u32)->bool {TX_RANGES.iter().any(|&(lo,hi)|f>=lo&&f<hi)}
pub fn is_10m(f:u32)->bool {(2_800_000..=2_970_000).contains(&f)}
/// Below 64 MHz: chip 1 through the band relay (TX-36's country).
pub fn below_64(f:u32)->bool {f<6_400_000}
/// One 12.5 kHz step from `f`, jumping the gaps between the TX windows so
/// the knob can walk 11 m -> 10 m -> 6 m -> VHF -> 200 MHz -> UHF (and
/// back) without landing where the radio cannot transmit.
pub fn step_freq(f:u32,d:i32)->u32 {
    let top=TX_RANGES[3].1-1250;
    let n=(f as i64+d as i64*1250).clamp(TX_RANGES[0].0 as i64,top as i64) as u32;
    if fm_freq_ok(n) {return n;}
    if d>0 {TX_RANGES.iter().find(|b|b.0>n).map_or(top,|b|b.0)}
    else {TX_RANGES.iter().rev().find(|b|b.1<=n).map_or(TX_RANGES[0].0,|b|b.1-1250)}
}
/// What the PTT menu sends: CQ announcement, the free-text draft, or a Quick
/// Send template (its index into [`TEMPLATES`]).
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Kind { Cq, Free, Quick(u8) }
/// The Quick Send templates, 01-16 as the list numbers them. Sent as a CHAT
/// broadcast with the station callsign in front: "PD1TWO QRV VOICE".
pub const TEMPLATES: [&[u8]; 16] = [
    b"CQ CQ CQ", b"QRV VOICE", b"QRV JL1", b"QSL", b"ROGER", b"PSE REPEAT",
    b"STANDBY", b"CALL ME", b"QSY VOICE", b"SIGNAL TEST", b"REPORT PSE",
    b"ALL OK", b"NEED HELP", b"QRT", b"73", b"BEER TIME",
];
/// 0 4 7 7 Send location: off (default), the grid square, or grid plus
/// GPS coordinates. The grid is what we send; the coordinates are the
/// optional extra, only with a fix. A location is only ever sent when
/// the user chose Grid or Grid+GPS here.
pub const LOC_OFF:u8=0;
pub const LOC_GRID:u8=1;
pub const LOC_GRID_GPS:u8=2;
pub const LOC_NAMES:[&[u8];3]=[b"Off",b"Grid",b"Grid+GPS"];
/// The 6-character Maidenhead square in capitals ("JO22AB"), from the same
/// conversion the GPS screens use ([`crate::screens::lists::grid`]).
pub fn grid_text(pos:Pos)->[u8;6] {
    let mut g=crate::screens::lists::grid(pos);
    g[4]=g[4].to_ascii_uppercase();g[5]=g[5].to_ascii_uppercase();g
}
/// Compact coordinates, 4 decimals (about 11 m): "52.0907N 5.1214E",
/// "33.8688S 151.2093E". Integer maths, rounded, never past the globe.
pub fn gps_text(pos:Pos)->Buf<24> {
    let pos=pos.on_globe();
    let mut b=Buf::<24>::new();
    let part=|b:&mut Buf<24>,v:i32,hemis:[u8;2]| {
        let a=(v as i64).abs();
        let mut deg=a/10_000_000;
        let mut frac=((a%10_000_000)+500)/1000; // 4 decimals, rounded
        if frac>=10_000 {deg+=1;frac=0;}
        let _=ufmt::uwrite!(b,"{}.",deg);
        for d in [1000,100,10,1] {b.push(&[b'0'+(frac/d%10) as u8]);}
        b.push(&[hemis[(v<0) as usize]]);
    };
    part(&mut b,pos.lat,[b'N',b'S']);
    b.push(b" ");
    part(&mut b,pos.lon,[b'E',b'W']);
    b
}
pub struct State {
    pub open:bool,
    pub slot:u8,
    pub freq:u32,
    pub draft:[u8;jl1::MAX_TEXT],
    pub len:u8,
    pub pending:Option<TxPacket>,
    pub busy:bool,
    pub stop:bool,
    /// Messages heard since the Event Log was last opened from the tool. The messages themselves live
    /// only in the Event Log; the live screen shows this count, not the texts.
    pub unseen:u16,
    /// Messages heard since power-on, and the last sender: the slot C card's counts (as Pager's).
    pub heard:u16,
    pub last:[u8;10],
    pub last_len:u8,
    /// A carrier on the JL1 slot (busy lockout / menu greying), from the live snapshot.
    pub carrier:bool,
    /// The Event Log was opened from the tool: the tool stays open (and decoding) behind it.
    pub log_open:bool,
    /// JL1 HF receive (HF mode's options, or 0 4 7 6): while HF mode is open
    /// the decoder claims the audio route as SSTV's screen does, and heard
    /// messages land in the Event Log. Receive only -- no SSB transmit path,
    /// so no ACK either; answer on 10 m FM or 70 cm. Session only, off at
    /// power-on; leaving HF mode pauses it, coming back resumes it.
    pub hf:bool,
    /// The radio's own recent GPS fix, noted each tick while the tool is
    /// open (the App holds no data store; PTT sends without one). None:
    /// no fix -- the fixed position (0 6 9) is the fallback, never a
    /// guessed location.
    pub gps_pos:Option<Pos>,
    /// The Jl1Slot mask last sent to the Radio task, so repeats cost no queue room.
    pub sent:u8,
    pub version:u32,
    pub status:u8, // 0 listening, 1 sending, 2 sent, 3 stopped/refused, 4 ACK received
    id:u16,
    /// The last message id actually sent (0 none), for matching a received ACK.
    last_tx:u16,
    /// The directed message last ACKed: sender hash, msgId and the fragment
    /// bitmap already ACKed, so a repeated fragment is not ACKed twice and a
    /// later fragment ACKs the cumulative bitmap. One entry: bounded, and a
    /// new sender/message replaces it.
    ack_hash:u32,
    ack_msg:u16,
    ack_bitmap:u32,
}
impl Default for State {
    fn default()->Self {Self{open:false,slot:0,freq:DEFAULT_FREQ,draft:[0;jl1::MAX_TEXT],len:0,pending:None,busy:false,stop:false,unseen:0,heard:0,last:[0;10],last_len:0,carrier:false,log_open:false,hf:false,gps_pos:None,sent:0,version:0,status:0,id:1,last_tx:0,ack_hash:0,ack_msg:0,ack_bitmap:0}}
}
impl App {
    pub fn jl1_enter(&mut self)->bool {
        if self.jl1.open {return true;}
        // With the background decoder on, the tool is its front end on slot C: same frequency, same
        // raw route, and closing it leaves the decoder running.
        if self.jl1_decoder_on() {
            if self.tx_busy() || self.radio.mode==crate::screens::activity::Mode::Xb || self.sstv.open {
                self.show_toast(b"JL1 Tool",b"Busy just now",false);return false;
            }
            self.jl1.open=true;self.jl1.slot=crate::aprs::APRS_SLOT;self.jl1.freq=self.set.jl1_freq;
            self.jl1_low_below_64(crate::aprs::APRS_SLOT);
            self.jl1.status=0;self.jl1.log_open=false;
            return true;
        }
        let s=self.active;
        if self.tx_busy() || self.low_power() || self.set.chan_only ||
            self.radio.mode==crate::screens::activity::Mode::Xb || self.aprs_slot(s) || self.slot_off(s) || self.sstv.open {
            self.show_toast(b"JL1 Tool",b"Use free VFO A or B",false);return false;
        }
        // Keep the normal VFO/channel untouched. tuned_freq/cfg supply a temporary FM simplex overlay.
        self.jl1.open=true;self.jl1.slot=s;self.jl1.freq=self.set.jl1_freq;self.jl1.status=0;self.jl1.log_open=false;
        self.jl1_low_below_64(s);
        for slot in 0..crate::SLOTS as u8 {
            if self.scan_mask&1<<slot!=0 {self.out.push(RadioCmd::Scan{slot,on:false});self.scan_mask &= !(1<<slot);}
        }
        self.send_slot(s);
        self.out.push(RadioCmd::Watch(self.watch_mask()));
        self.out.push(RadioCmd::Awake(1 << s));
        self.send_jl1_slot(1 << s);
        true
    }
    pub fn jl1_close(&mut self) {
        if !self.jl1.open || self.jl1.busy {return;}
        let slot=self.jl1.slot;
        self.jl1.open=false;self.jl1.pending=None;self.jl1.stop=false;self.jl1.log_open=false;
        if self.jl1_decoder_on() {
            // The decoder keeps slot C and its raw route; only the tool screen goes.
            self.send_aprs_slot();
            return;
        }
        self.jl1.carrier=false;
        self.send_jl1_slot(0);
        self.send_slot(slot);
        self.out.push(RadioCmd::Watch(self.watch_mask()));
        self.send_aprs_slot();
    }
    pub fn jl1_screen(&self)->bool {matches!(self.screen,Screen::Jl1(_))}
    /// Slot `s` carries JL1 now: C while the background decoder holds it, else the tool's slot.
    pub fn jl1_slot(&self,s:u8)->bool {
        if self.jl1_decoder_on() {s==crate::aprs::APRS_SLOT} else {self.jl1.open && s==self.jl1.slot}
    }
    pub(crate) fn send_jl1_slot(&mut self,mask:u8) {
        if self.jl1.sent!=mask {self.jl1.sent=mask;self.out.push(RadioCmd::Jl1Slot(mask));}
    }
    /// The tool may stay open behind its own Event Log view; every other screen closes it.
    pub fn jl1_kept(&self)->bool {self.jl1_screen() || (self.jl1.log_open && matches!(self.screen,Screen::Log(_)))}
    /// TX-36's rule for JL1: arriving below 64 MHz (11 m, 10 m, 6 m: chip 1
    /// through the relay) starts transmit at Low, as tuning a VFO there
    /// does -- the stock whip is no antenna for those bands and nothing
    /// measures the match. The user can raise the slot's power on home.
    pub(crate) fn jl1_low_below_64(&mut self,slot:u8) {
        if below_64(self.set.jl1_freq) {self.slots[slot as usize%crate::SLOTS].cfg.power=0;}
    }
    /// JL1 HF receive is live: switched on and HF mode open (its exclusive
    /// mode pauses the slot C decoder, so the claim is free, as SSTV's is).
    pub fn jl1_hf_active(&self)->bool {
        self.jl1.hf && self.radio.mode==crate::screens::activity::Mode::Hf
    }
    pub fn set_jl1_hf(&mut self,on:bool) {
        if self.jl1.hf==on {return;}
        self.jl1.hf=on;
        self.jl1.version=self.jl1.version.wrapping_add(1);
        if on {self.show_toast(b"JL1 HF receive",b"RX only, no ACK",false);}
        else {self.show_toast(b"JL1 HF receive",b"Off",false);}
    }
    pub fn jl1_freq(&mut self,f:u32)->bool {
        if self.jl1.busy || !fm_freq_ok(f) {
            self.show_toast(b"JL1 FM",b"Outside TX range",false);return false;
        }
        let was_below=below_64(self.set.jl1_freq);
        self.jl1.freq=f;self.set.jl1_freq=f;
        if below_64(f) && !was_below {
            let slot=if self.jl1_decoder_on() {crate::aprs::APRS_SLOT} else {self.jl1.slot};
            self.jl1_low_below_64(slot);
            self.show_toast(b"JL1 FM",b"Below 64 MHz, power Low",false);
        }
        if self.jl1_decoder_on() {self.send_slot(crate::aprs::APRS_SLOT);}
        else if self.jl1.open {self.send_slot(self.jl1.slot);}
        self.jl1.version=self.jl1.version.wrapping_add(1);true
    }
    /// The Quick Send favourite (settings, kept across power cycles), 0-15.
    pub fn jl1_fav(&self)->u8 { self.set.jl1_fav % 16 }
    pub fn jl1_set_fav(&mut self,i:u8) {
        self.set.jl1_fav=i%16;
        self.jl1.version=self.jl1.version.wrapping_add(1);
    }
    /// 0 4 7 7 as read: anything past GPS reads as Off, so a damaged
    /// record never starts sending a location.
    pub fn jl1_loc(&self)->u8 { if self.set.jl1_loc<=LOC_GRID_GPS {self.set.jl1_loc} else {LOC_OFF} }
    /// Note the store's fix (each tick while the tool is open): only the
    /// radio's own recent GPS fix counts -- not the phone's position and
    /// not the fixed position standing in for one (that is the fallback
    /// in [`App::jl1_location`], read from the settings).
    pub fn jl1_note_fix(&mut self,fix:Option<Fix>) {
        self.jl1.gps_pos=fix.filter(|f|!f.phone && f.age_s!=crate::gpsdata::FIXED_AGE).map(|f|f.pos);
    }
    /// The location to append to a send, if 0 4 7 7 chose one and a
    /// position is known: always the 6-character grid square (of the GPS
    /// fix, else of the fixed position, 0 6 9); Grid+GPS adds the fix's
    /// coordinates after it when there is a fix. None when off or no
    /// position is known -- never a guessed location, and a send is
    /// never refused for it.
    pub fn jl1_location(&self)->Option<Buf<32>> {
        if self.jl1_loc()==LOC_OFF {return None;}
        let fixed=self.set.fixed_on.then_some(self.set.fixed);
        let pos=self.jl1.gps_pos.or(fixed)?;
        let mut b=Buf::<32>::from(&grid_text(pos)[..]);
        if self.jl1_loc()==LOC_GRID_GPS {
            if let Some(fix)=self.jl1.gps_pos {
                b.push(b" ");
                b.push(gps_text(fix).as_bytes());
            }
        }
        Some(b)
    }
    pub fn jl1_request(&mut self,kind:Kind)->bool {
        // No busy lockout: a carrier on the channel never refuses a JL1 send the user asked for.
        if !self.jl1.open || self.jl1.busy || self.tx_busy() {return false;}
        let call=self.set.callsign.as_bytes();
        // Quick Send: a plain CHAT broadcast "<callsign> <template>" to all
        // stations, like CQ but without the CQ kind, so receivers show the
        // text as written. Broadcast is never ACKed (web semantics).
        let mut buf=[0u8;jl1::MAX_TEXT];
        let mut n=match kind {
            // CQ payload is the callsign alone, as before; receivers show
            // it as "CQ <callsign>", and with a location chosen the
            // payload "<callsign> <location>" shows "CQ <callsign> <location>".
            Kind::Cq=>{
                buf[..call.len()].copy_from_slice(call);
                call.len()
            }
            Kind::Free=>{
                let d=&self.jl1.draft[..self.jl1.len as usize];
                buf[..d.len()].copy_from_slice(d);
                d.len()
            }
            Kind::Quick(i)=>{
                let t=TEMPLATES[i as usize % 16];
                let n=call.len().min(jl1::MAX_TEXT-1-t.len());
                buf[..n].copy_from_slice(&call[..n]);
                buf[n]=b' ';
                buf[n+1..n+1+t.len()].copy_from_slice(t);
                n+1+t.len()
            }
        };
        // 0 4 7 7: append the location. If it does not fit the one
        // fragment the text goes as written -- never silently cut -- and
        // the toast says the location stayed behind.
        let mut note:Option<&[u8]>=None;
        if self.jl1_loc()!=LOC_OFF {
            match self.jl1_location() {
                Some(loc)=>{
                    if n+1+loc.as_bytes().len()<=jl1::MAX_TEXT {
                        buf[n]=b' ';n+=1;
                        buf[n..n+loc.as_bytes().len()].copy_from_slice(loc.as_bytes());
                        n+=loc.as_bytes().len();
                    } else {
                        note=Some(b"no room, sent without");
                    }
                }
                None=>note=Some(b"no position known"),
            }
        }
        let id=self.jl1.id.wrapping_add(1).max(1);
        let Some(p)=jl1::broadcast(call,&buf[..n],id,kind==Kind::Cq) else {
            self.show_toast(b"JL1 not sent",b"Check call/text",false);return false;
        };
        if let Some(why)=note {self.show_toast(b"JL1 location",why,false);}
        // One frame at normal speed (QPSK), never a retransmission.
        self.jl1.id=id; self.jl1.last_tx=id;
        self.jl1.pending=Some(p);self.jl1.busy=true;self.jl1.stop=false;self.jl1.status=1;
        true
    }
    /// A JL1 message decoded (tool or background decoder): counted, the sender remembered for the
    /// slot C card, and in the background a toast (Popups, 0 4 4) and the message sound, as a page.
    pub fn jl1_heard(&mut self,name:&[u8],text:&[u8]) {
        self.jl1.heard=self.jl1.heard.saturating_add(1);
        let n=name.len().min(10);
        self.jl1.last=[0;10];self.jl1.last[..n].copy_from_slice(&name[..n]);self.jl1.last_len=n as u8;
        if !matches!(self.screen,Screen::Log(_)) {self.jl1.unseen=self.jl1.unseen.saturating_add(1);}
        self.jl1.version=self.jl1.version.wrapping_add(1);
        if !self.jl1_screen() && !matches!(self.screen,Screen::Log(_)) {
            let mut head=ferrite_ui::text::Buf::<24>::new();
            head.push(b"JL1 ");
            head.push(name);
            self.notify_decode(head.as_bytes(),text);
            if self.aprs_cfg().sound!=0 {
                self.out.push(RadioCmd::Chime{sound:self.aprs_cfg().sound,level:self.set.msg_level()});
            }
        }
    }
    /// A decoded frame (tool or background decoder): counted and toasted as
    /// [`App::jl1_heard`], and the ACK to transmit for it, if any. Only a
    /// directed CHAT addressed to this station is ACKed -- never broadcast,
    /// never another station's traffic, never our own echo, and a fragment
    /// already ACKed is not ACKed again (a retransmission-flagged repeat is:
    /// the sender is telling us the first ACK did not arrive). The caller
    /// queues the returned frame on the bounded data-TX path; it is dropped,
    /// not retried, if the channel stays busy.
    pub fn jl1_rx(&mut self,m:&Message,ack_allowed:bool)->Option<TxPacket> {
        self.jl1_heard(m.name(),m.text());
        let call=self.set.callsign.as_bytes();
        if m.kind==jl1::KIND_ACK && m.to_call(call) {
            // Shown in the event log by the caller; here the status/toast.
            if self.jl1.last_tx!=0 && m.ack_msg_id==self.jl1.last_tx {
                self.jl1.status=4;
                let mut body=Buf::<24>::new();
                body.push(m.name());
                self.show_toast(b"JL1 ACK",body.as_bytes(),false);
            }
            return None;
        }
        // HF receive never ACKs: there is no SSB transmit path to ACK on,
        // and keying the FM slot would answer on the wrong band.
        if !ack_allowed || m.kind!=jl1::KIND_CHAT || !m.to_call(call) {return None;}
        // FNV-1a of the sender identity, never 0 (0 = nothing ACKed yet).
        let hash=m.name().iter().fold(0x811c_9dc5u32,|h,&b|(h^b as u32).wrapping_mul(0x0100_0193))|1;
        let bit=1u32<<(m.frag_idx.min(23));
        let same=self.jl1.ack_hash==hash && self.jl1.ack_msg==m.msg_id;
        let bitmap=if same {self.jl1.ack_bitmap|bit} else {bit};
        if same && bitmap==self.jl1.ack_bitmap && m.flags&4==0 {
            return None; // this fragment was already ACKed
        }
        let ack=jl1::ack(call,m,bitmap)?;
        self.jl1.ack_hash=hash;self.jl1.ack_msg=m.msg_id;self.jl1.ack_bitmap=bitmap;
        Some(ack)
    }
    pub fn jl1_finished(&mut self,ok:bool) {
        self.jl1.pending=None;self.jl1.busy=false;self.jl1.stop=false;
        self.jl1.status=if ok {2}else{3};
    }
}

/// Log one received frame in the event log: the head record, then DEC-4.5
/// part records for text past one record's 64 characters (up to the whole
/// MAX_RX_TEXT), so the detail shows the full text. Parts stop at the first
/// refused record, as a long page's do. Returns false when even the head was
/// refused. Every frame is logged, directed to another station included.
pub fn log_message(m:&Message,freq:u32,slot:u8,log:&mut dyn FnMut(&Event)->bool)->bool {
    let text=m.text();
    let head=Event{src:Src::Jl1,ago_s:0,freq,slot,unread:true,id:m.msg_id as u32,x:0,y:0,pos:None,
        part:if text.len()>64 {PART_LONG} else {0},name:Buf::from(m.name()),text:Buf::from(text)};
    if !log(&head) {return false;}
    if head.part&PART_LONG!=0 {
        for (k,chunk) in text.chunks(64).enumerate().skip(1).take(3) {
            let e=Event{part:k as u8,unread:false,text:Buf::from(chunk),..head};
            if !log(&e) {break;}
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferrite_core::jl1::{message, Packet};
    use std::format;

    fn app() -> App {
        let app = App::new(crate::tests::set(), crate::tests::alert());
        for &c in b"PD1TWO" { app.set.callsign.push(c); }
        app
    }
    fn crc32(b: &[u8]) -> u32 {
        let mut c = !0u32;
        for &x in b { c ^= x as u32; for _ in 0..8 { c = (c >> 1) ^ if c & 1 != 0 { 0xedb88320 } else { 0 }; } }
        !c
    }
    fn frame(src: &[u8], dst: &[u8], kind: u8, flags: u8, id: u16, frag: (u8, u8), payload: &[u8]) -> Message {
        let mut p = Packet::<512>::empty();
        let b = &mut p.bytes;
        b[..11].copy_from_slice(&[0x4a, 0x4c, 0x10 | kind, flags, 0, 7, (id >> 8) as u8, id as u8, frag.0, frag.1, src.len() as u8]);
        let mut n = 11 + src.len();
        b[11..n].copy_from_slice(src);
        b[n] = dst.len() as u8; n += 1;
        b[n..n + dst.len()].copy_from_slice(dst); n += dst.len();
        b[n..n + 2].copy_from_slice(&(payload.len() as u16).to_be_bytes()); n += 2;
        b[n..n + payload.len()].copy_from_slice(payload); n += payload.len();
        let c = crc32(&b[..n]); b[n..n + 4].copy_from_slice(&c.to_be_bytes());
        p.len = (n + 4) as u16;
        message(&p).unwrap()
    }

    #[test]
    fn templates_exact_and_sent_with_callsign() {
        assert_eq!(TEMPLATES, [
            &b"CQ CQ CQ"[..], b"QRV VOICE", b"QRV JL1", b"QSL", b"ROGER", b"PSE REPEAT",
            b"STANDBY", b"CALL ME", b"QSY VOICE", b"SIGNAL TEST", b"REPORT PSE",
            b"ALL OK", b"NEED HELP", b"QRT", b"73", b"BEER TIME",
        ]);
        let mut app = app();
        assert!(app.jl1_enter());
        for (i, t) in TEMPLATES.iter().enumerate() {
            assert!(app.jl1_request(Kind::Quick(i as u8)), "template {}", i + 1);
            let p = app.jl1.pending.take().unwrap();
            let m = message(&p).unwrap();
            assert_eq!((m.kind, m.dst()), (jl1::KIND_CHAT, &b"*"[..]));
            let mut want = b"PD1TWO ".to_vec();
            want.extend_from_slice(t);
            assert_eq!(m.text(), &want[..], "template {}", i + 1);
            app.jl1_finished(true);
        }
    }

    #[test]
    fn favourite_default_and_set() {
        let mut app = app();
        assert_eq!(app.jl1_fav(), 1, "default template 02 QRV VOICE");
        app.jl1_set_fav(15);
        assert_eq!((app.jl1_fav(), app.set.jl1_fav), (15, 15));
        app.set.jl1_fav = 200; // a record from elsewhere: read modulo 16
        assert_eq!(app.jl1_fav(), 8);
    }

    #[test]
    fn auto_ack_decision() {
        let mut app = app();
        // Directed to this station (also callsign@user): ACK, cumulative bitmap.
        let m = frame(b"PD1RGW", b"PD1TWO@19PD12", 4, 1, 42, (0, 2), b"one");
        let a = app.jl1_rx(&m,true).expect("ACK for directed CHAT to us");
        assert_eq!(message(&a).unwrap().ack_bitmap, 0b01);
        // The same fragment again: no second ACK (dedupe)...
        assert!(app.jl1_rx(&m,true).is_none());
        // ...unless flagged a retransmission: the first ACK did not arrive.
        let retry = frame(b"PD1RGW", b"PD1TWO@19PD12", 4, 1 | 4, 42, (0, 2), b"one");
        assert!(app.jl1_rx(&retry,true).is_some());
        // The next fragment ACKs both.
        let m2 = frame(b"PD1RGW", b"PD1TWO", 4, 1, 42, (1, 2), b"two");
        assert_eq!(message(&app.jl1_rx(&m2,true).unwrap()).unwrap().ack_bitmap, 0b11);
        // Broadcast and another station's traffic: heard and logged, never ACKed.
        let heard = app.jl1.heard;
        assert!(app.jl1_rx(&frame(b"PD1RGW", b"*", 4, 2, 43, (0, 1), b"all"),true).is_none());
        assert!(app.jl1_rx(&frame(b"PD1RGW", b"PD9ZZZ", 4, 1, 44, (0, 1), b"them"),true).is_none());
        assert_eq!(app.jl1.heard, heard + 2, "both still shown");
    }

    #[test]
    fn received_ack_matches_last_send() {
        let mut app = app();
        assert!(app.jl1_enter());
        assert!(app.jl1_request(Kind::Quick(1)));
        let sent = message(&app.jl1.pending.take().unwrap()).unwrap();
        app.jl1_finished(true);
        assert_eq!(app.jl1.status, 2);
        // An ACK for another message: logged, status untouched.
        let mut payload = [0u8; 8];
        payload[..2].copy_from_slice(&999u16.to_be_bytes());
        payload[5] = 1; payload[6] = 0x80; payload[7] = 255;
        assert!(app.jl1_rx(&frame(b"PD1RGW", b"PD1TWO", 6, 0, 0, (0, 1), &payload),true).is_none());
        assert_eq!(app.jl1.status, 2);
        // The ACK for ours: status and toast.
        payload[..2].copy_from_slice(&sent.msg_id.to_be_bytes());
        let m = frame(b"PD1RGW", b"PD1TWO", 6, 0, 0, (0, 1), &payload);
        assert_eq!(m.text(), format!("ACK PD1RGW > PD1TWO msg {}", sent.msg_id).as_bytes());
        assert!(app.jl1_rx(&m,true).is_none());
        assert_eq!(app.jl1.status, 4);
    }

    #[test]
    fn fm_bands_follow_radio_tx_windows() {
        // Everywhere the radio can transmit (TX-41 windows): 11 m CB, 10 m,
        // 6 m, VHF, 200 MHz band and UHF, edges included at the bottom.
        for f in [1_800_000, 2_696_500, 2_740_500, PRESET_10M, 5_012_500, 6_399_999,
                  13_600_000, 17_399_999, 20_000_000, 25_999_999,
                  40_000_000, DEFAULT_FREQ, 51_999_999] {
            assert!(fm_freq_ok(f), "{f}");
        }
        // Just outside each window, and HF below 18 MHz: refused.
        for f in [1_799_999, 6_400_000, 13_599_999, 17_400_000, 19_999_999,
                  26_000_000, 39_999_999, 52_000_000, 710_000, 0] {
            assert!(!fm_freq_ok(f), "{f} is outside the radio TX windows");
        }
        // The knob jumps the gaps, both ways, and stops at the ends.
        assert_eq!(step_freq(6_398_750, 1), 13_600_000);
        assert_eq!(step_freq(13_600_000, -1), 6_398_750);
        assert_eq!(step_freq(17_398_750, 1), 20_000_000);
        assert_eq!(step_freq(20_000_000, -1), 17_398_750);
        assert_eq!(step_freq(25_998_750, 1), 40_000_000);
        assert_eq!(step_freq(40_000_000, -1), 25_998_750);
        assert_eq!(step_freq(1_800_000, -1), 1_800_000);
        assert_eq!(step_freq(51_998_750, 1), 51_998_750);
        assert_eq!(step_freq(2_740_500, 1), 2_740_500 + 1250, "11 m steps freely");
        assert_eq!(step_freq(PRESET_10M, 1), PRESET_10M + 1250);
    }

    #[test]
    fn preset_10m_and_cb_start_at_low_power() {
        let mut app = app();
        app.slots[0].cfg.power = 2; // High
        assert!(app.jl1_freq(PRESET_10M));
        assert_eq!(app.set.jl1_freq, PRESET_10M);
        assert_eq!(app.slots[0].cfg.power, 0, "arriving below 64 MHz drops to Low (TX-36)");
        assert!(app.jl1_freq(2_718_500), "11 m CB channel 19");
        assert!(app.jl1_freq(5_012_500), "6 m");
        assert!(!app.jl1_freq(710_000), "HF below 18 MHz is receive-only");
        assert_eq!(app.set.jl1_freq, 5_012_500, "a refused frequency changes nothing");
        assert!(app.jl1_freq(DEFAULT_FREQ), "back to 70 cm");
    }

    #[test]
    fn hf_receive_never_acks() {
        let mut app = app();
        app.set_jl1_hf(true);
        assert!(app.jl1.hf && !app.jl1_hf_active(), "on, but HF mode is not open yet");
        let m = frame(b"PD1RGW", b"PD1TWO", 4, 1, 42, (0, 1), b"via HF");
        assert!(app.jl1_rx(&m, false).is_none(), "directed to us on HF: heard, never ACKed");
        assert_eq!(app.jl1.heard, 1);
        app.set_jl1_hf(false);
        assert!(!app.jl1.hf);
    }

    #[test]
    fn long_message_logs_in_parts_whole() {
        let text = b"een aap die geen banananen eet is geen aap die van het leven geniet";
        let m = frame(b"PD1TWO@19PD12", b"PD1RGW", 4, 1, 42, (0, 1), text);
        let mut events = std::vec::Vec::new();
        assert!(log_message(&m, 43_475_000, 2, &mut |e| { events.push(*e); true }));
        assert_eq!(events.len(), 2, "head plus one part");
        assert_eq!(events[0].part, PART_LONG);
        assert!(events[0].unread && !events[1].unread && events[1].is_part());
        let mut whole = events[0].text.as_bytes().to_vec();
        whole.extend_from_slice(events[1].text.as_bytes());
        assert_eq!(whole, m.text());
        assert_eq!(events[0].name.as_bytes(), b"PD1TWO@19PD12");
        // A short message is one whole record.
        let m = frame(b"PD1RGW", b"*", 4, 2, 1, (0, 1), b"short");
        let mut n = 0;
        assert!(log_message(&m, 43_475_000, 2, &mut |e| { n += 1; assert_eq!(e.part, 0); true }));
        assert_eq!(n, 1);
    }

    const UTRECHT: Pos = Pos { lat: 520_907_000, lon: 51_214_000 }; // 52.0907N 5.1214E

    fn sent_text(app: &mut App) -> std::vec::Vec<u8> {
        let p = app.jl1.pending.take().unwrap();
        let m = message(&p).unwrap();
        app.jl1_finished(true);
        m.text().to_vec()
    }

    #[test]
    fn location_formats() {
        assert_eq!(&grid_text(UTRECHT), b"JO22NC");
        assert_eq!(gps_text(UTRECHT).as_bytes(), b"52.0907N 5.1214E");
        // Southern/western hemispheres, rounding carry, off-globe clamped.
        assert_eq!(gps_text(Pos { lat: -338_688_000, lon: 1_512_093_000 }).as_bytes(), b"33.8688S 151.2093E");
        assert_eq!(gps_text(Pos { lat: 529_999_999, lon: -1 }).as_bytes(), b"53.0000N 0.0000W");
        assert_eq!(gps_text(Pos { lat: i32::MAX, lon: i32::MIN }).as_bytes(), b"90.0000N 180.0000W");
    }

    #[test]
    fn cq_and_messages_carry_location_when_chosen() {
        let mut app = app();
        assert!(app.jl1_enter());
        // Default Off: CQ is the callsign alone, templates as before, even
        // with a fix and a fixed position known.
        app.jl1.gps_pos = Some(UTRECHT);
        app.set.fixed_on = true;
        app.set.fixed = UTRECHT;
        assert!(app.jl1_request(Kind::Cq));
        assert_eq!(sent_text(&mut app), b"CQ PD1TWO");
        assert!(app.jl1_request(Kind::Quick(1)));
        assert_eq!(sent_text(&mut app), b"PD1TWO QRV VOICE");
        // Grid: CQ gains "CQ <grid>", templates and free text the grid.
        app.set.jl1_loc = LOC_GRID;
        assert!(app.jl1_request(Kind::Cq));
        assert_eq!(sent_text(&mut app), b"CQ PD1TWO JO22NC");
        assert!(app.jl1_request(Kind::Quick(1)));
        assert_eq!(sent_text(&mut app), b"PD1TWO QRV VOICE JO22NC");
        app.jl1.draft[..5].copy_from_slice(b"HALLO");
        app.jl1.len = 5;
        assert!(app.jl1_request(Kind::Free));
        assert_eq!(sent_text(&mut app), b"HALLO JO22NC");
        // Grid+GPS: the square, then the coordinates.
        app.set.jl1_loc = LOC_GRID_GPS;
        assert!(app.jl1_request(Kind::Cq));
        assert_eq!(sent_text(&mut app), b"CQ PD1TWO JO22NC 52.0907N 5.1214E");
        assert!(app.jl1_request(Kind::Quick(15)));
        assert_eq!(sent_text(&mut app), b"PD1TWO BEER TIME JO22NC 52.0907N 5.1214E");
    }

    #[test]
    fn location_fallbacks_never_invent_or_block() {
        let mut app = app();
        assert!(app.jl1_enter());
        app.set.jl1_loc = LOC_GRID_GPS;
        // No fix, fixed position set: just its grid, no coordinates.
        app.set.fixed_on = true;
        app.set.fixed = UTRECHT;
        assert!(app.jl1_request(Kind::Cq));
        assert_eq!(sent_text(&mut app), b"CQ PD1TWO JO22NC");
        // Grid without a fix uses the fixed position too.
        app.set.jl1_loc = LOC_GRID;
        assert!(app.jl1_request(Kind::Quick(1)));
        assert_eq!(sent_text(&mut app), b"PD1TWO QRV VOICE JO22NC");
        // No position at all: sent without, never refused.
        app.set.fixed_on = false;
        app.set.jl1_loc = LOC_GRID_GPS;
        assert!(app.jl1_request(Kind::Cq));
        assert_eq!(sent_text(&mut app), b"CQ PD1TWO");
        assert!(app.jl1_request(Kind::Quick(1)));
        assert_eq!(sent_text(&mut app), b"PD1TWO QRV VOICE");
        // A damaged setting value reads as Off.
        app.set.jl1_loc = 200;
        app.jl1.gps_pos = Some(UTRECHT);
        assert_eq!(app.jl1_loc(), LOC_OFF);
        assert!(app.jl1_request(Kind::Cq));
        assert_eq!(sent_text(&mut app), b"CQ PD1TWO");
    }

    #[test]
    fn location_left_behind_when_no_room() {
        let mut app = app();
        assert!(app.jl1_enter());
        app.set.jl1_loc = LOC_GRID;
        app.jl1.gps_pos = Some(UTRECHT);
        // 58 chars + " JO22NC" = 65 > 64: text whole, location omitted.
        app.jl1.draft = [b'A'; jl1::MAX_TEXT];
        app.jl1.len = 58;
        assert!(app.jl1_request(Kind::Free));
        assert_eq!(sent_text(&mut app), std::vec![b'A'; 58]);
        // 57 + 7 = 64 exactly: it fits.
        app.jl1.len = 57;
        assert!(app.jl1_request(Kind::Free));
        let mut want = std::vec![b'A'; 57];
        want.extend_from_slice(b" JO22NC");
        assert_eq!(sent_text(&mut app), want);
    }

    #[test]
    fn note_fix_takes_only_the_radios_own_fix() {
        let mut app = app();
        let fix = |age_s: u16, phone: bool| Fix {
            pos: UTRECHT, three_d: true, alt_m: 0, speed_kmh: 0, heading: 0,
            hdop_x10: 0, used: 9, age_s, utc_s: 0, phone, phone_send: false,
        };
        app.jl1_note_fix(Some(fix(3, false)));
        assert_eq!(app.jl1.gps_pos, Some(UTRECHT));
        app.jl1_note_fix(Some(fix(3, true))); // the phone's: not the radio's GPS
        assert_eq!(app.jl1.gps_pos, None);
        app.jl1_note_fix(Some(fix(crate::gpsdata::FIXED_AGE, false))); // fixed stand-in
        assert_eq!(app.jl1.gps_pos, None);
        app.jl1_note_fix(None);
        assert_eq!(app.jl1.gps_pos, None);
    }
}

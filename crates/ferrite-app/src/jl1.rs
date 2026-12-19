//! JungleLink JL1 terminal state. Copyright (c) 2026 DX Jungle.
//! SPDX-License-Identifier: GPL-3.0-or-later
use crate::{App, Screen};
use ferrite_core::{jl1::{self,TxPacket}, msg::RadioCmd};

pub const DEFAULT_FREQ:u32=43_475_000; // 10 Hz units
/// What the PTT menu sends: CQ announcement, the free-text draft, or the QRV voice broadcast.
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Kind { Cq, Free, Qrv }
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
    /// The Jl1Slot mask last sent to the Radio task, so repeats cost no queue room.
    pub sent:u8,
    pub version:u32,
    pub status:u8, // 0 listening, 1 sending, 2 sent, 3 stopped/refused
    id:u16,
}
impl Default for State {
    fn default()->Self {Self{open:false,slot:0,freq:DEFAULT_FREQ,draft:[0;jl1::MAX_TEXT],len:0,pending:None,busy:false,stop:false,unseen:0,heard:0,last:[0;10],last_len:0,carrier:false,log_open:false,sent:0,version:0,status:0,id:1}}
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
    pub fn jl1_freq(&mut self,f:u32)->bool {
        if self.jl1.busy || !((13_600_000..=17_400_000).contains(&f)||(40_000_000..=48_000_000).contains(&f)) {
            self.show_toast(b"JL1 FM",b"Use VHF or UHF",false);return false;
        }
        self.jl1.freq=f;self.set.jl1_freq=f;
        if self.jl1_decoder_on() {self.send_slot(crate::aprs::APRS_SLOT);}
        else if self.jl1.open {self.send_slot(self.jl1.slot);}
        self.jl1.version=self.jl1.version.wrapping_add(1);true
    }
    pub fn jl1_request(&mut self,kind:Kind)->bool {
        // No busy lockout: a carrier on the channel never refuses a JL1 send the user asked for.
        if !self.jl1.open || self.jl1.busy || self.tx_busy() {return false;}
        let call=self.set.callsign.as_bytes();
        // QRV voice: a plain CHAT broadcast "<callsign> QRV voice" to all stations, like CQ but
        // without the CQ kind, so receivers show the text as written.
        let mut qrv=[0u8;jl1::MAX_TEXT];
        let body:&[u8]=match kind {
            Kind::Cq=>call,
            Kind::Free=>&self.jl1.draft[..self.jl1.len as usize],
            Kind::Qrv=>{
                let n=call.len().min(jl1::MAX_TEXT-10);
                qrv[..n].copy_from_slice(&call[..n]);
                qrv[n..n+10].copy_from_slice(b" QRV voice");
                &qrv[..n+10]
            }
        };
        let id=self.jl1.id.wrapping_add(1).max(1);
        let Some(p)=jl1::broadcast(call,body,id,kind==Kind::Cq) else {
            self.show_toast(b"JL1 not sent",b"Check call/text",false);return false;
        };
        // One frame at normal speed (QPSK), never a retransmission.
        self.jl1.id=id; self.jl1.pending=Some(p);self.jl1.busy=true;self.jl1.stop=false;self.jl1.status=1;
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
    pub fn jl1_finished(&mut self,ok:bool) {
        self.jl1.pending=None;self.jl1.busy=false;self.jl1.stop=false;
        self.jl1.status=if ok {2}else{3};
    }
}

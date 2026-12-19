//! JungleLink JL1 terminal state. Copyright (c) 2026 DX Jungle.
//! SPDX-License-Identifier: GPL-3.0-or-later
use crate::{App, Screen};
use ferrite_core::{jl1::{self,Message,TxPacket}, msg::RadioCmd};

pub const DEFAULT_FREQ:u32=43_475_000; // 10 Hz units
pub const HISTORY:usize=3;
pub struct State {
    pub open:bool,
    pub slot:u8,
    pub freq:u32,
    pub draft:[u8;jl1::MAX_TEXT],
    pub len:u8,
    pub pending:Option<TxPacket>,
    pub busy:bool,
    pub stop:bool,
    pub history:[Option<Message>;HISTORY],
    pub version:u32,
    pub status:u8, // 0 listening, 1 sending, 2 sent, 3 stopped/refused
    id:u16,
}
impl Default for State {
    fn default()->Self {Self{open:false,slot:0,freq:DEFAULT_FREQ,draft:[0;jl1::MAX_TEXT],len:0,pending:None,busy:false,stop:false,history:[None;HISTORY],version:0,status:0,id:1}}
}
impl App {
    pub fn jl1_enter(&mut self)->bool {
        let s=self.active;
        if self.tx_busy() || self.low_power() || self.set.chan_only ||
            self.radio.mode==crate::screens::activity::Mode::Xb || self.aprs_slot(s) || self.slot_off(s) || self.sstv.open {
            self.show_toast(b"JL1 Tool",b"Use free VFO A or B",false);return false;
        }
        // Keep the normal VFO/channel untouched. tuned_freq/cfg supply a temporary FM simplex overlay.
        if self.jl1.open {return true;}
        self.jl1.open=true;self.jl1.slot=s;self.jl1.status=0;
        for slot in 0..crate::SLOTS as u8 {
            if self.scan_mask&1<<slot!=0 {self.out.push(RadioCmd::Scan{slot,on:false});self.scan_mask &= !(1<<slot);}
        }
        self.send_slot(s);
        self.out.push(RadioCmd::Watch(self.watch_mask()));
        self.out.push(RadioCmd::Awake(1 << s));
        self.out.push(RadioCmd::Jl1Slot(1 << s));
        true
    }
    pub fn jl1_close(&mut self) {
        if !self.jl1.open || self.jl1.busy {return;}
        self.jl1.open=false;self.jl1.pending=None;self.jl1.stop=false;
        self.out.push(RadioCmd::Jl1Slot(0));
        self.send_slot(self.jl1.slot);
        self.out.push(RadioCmd::Watch(self.watch_mask()));
        self.send_aprs_slot();
    }
    pub fn jl1_screen(&self)->bool {matches!(self.screen,Screen::Jl1(_))}
    pub fn jl1_freq(&mut self,f:u32)->bool {
        if self.jl1.busy || !((13_600_000..=17_400_000).contains(&f)||(40_000_000..=48_000_000).contains(&f)) {
            self.show_toast(b"JL1 FM",b"Use VHF or UHF",false);return false;
        }
        self.jl1.freq=f;self.send_slot(self.jl1.slot);self.jl1.version=self.jl1.version.wrapping_add(1);true
    }
    pub fn jl1_request(&mut self,cq:bool)->bool {
        if !self.jl1.open || self.jl1.busy || self.tx_busy() {return false;}
        let call=self.set.callsign.as_bytes();
        let body=if cq {call}else{&self.jl1.draft[..self.jl1.len as usize]};
        let id=self.jl1.id.wrapping_add(1).max(1);
        let Some(p)=jl1::broadcast(call,body,id,cq) else {
            self.show_toast(b"JL1 not sent",b"Check call/text",false);return false;
        };
        // One frame at normal speed (QPSK), never a retransmission.
        self.jl1.id=id; self.jl1.pending=Some(p);self.jl1.busy=true;self.jl1.stop=false;self.jl1.status=1;
        true
    }
    pub fn jl1_heard(&mut self,m:Message) {
        self.jl1.history.rotate_right(1);self.jl1.history[0]=Some(m);
        self.jl1.version=self.jl1.version.wrapping_add(1);
    }
    pub fn jl1_finished(&mut self,ok:bool) {
        self.jl1.pending=None;self.jl1.busy=false;self.jl1.stop=false;
        self.jl1.status=if ok {2}else{3};
    }
}

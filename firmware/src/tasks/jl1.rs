//! JL1 UI task bridge: the tool screen and the background decoder on slot C (0 4 7). Reuses Ferrite's bounded data key/unkey path.
use crate::{chan::DSP,store::Store};
use ferrite_app::{App,screens::transmit};
use ferrite_core::msg::{DspCmd,LiveAll};
use core::sync::atomic::Ordering::Relaxed;
use super::dsp::{JL1_RX,JL1_TX,JL1_DONE,JL1_STOP};

#[derive(Clone,Copy)]
enum Tx {Idle, Keying(u32,u8,ferrite_core::jl1::TxPacket,bool), Playing(u32,u8,bool)}
pub struct Tool {
    tx:Tx, on:bool, freq:u32,
    /// ACKs waiting for the channel: at most two, each dropped after a minute
    /// or when JL1 stops, never retried (no ACK storm). The bool in `Tx` is
    /// "the user's own send" (its status is the tool's); an ACK is silent.
    ack:[Option<(u32,ferrite_core::jl1::TxPacket)>;2],
}
impl Tool {
    pub const fn new()->Self {Self{tx:Tx::Idle,on:false,freq:0,ack:[None,None]}}
    pub fn due(&self,app:&App)->bool {
        app.jl1.open || app.jl1_decoder_on() || app.jl1_hf_active() || self.on || !matches!(self.tx,Tx::Idle) || !JL1_RX.is_empty()
            || self.ack.iter().any(|a|a.is_some())
    }
    #[inline(never)]
    pub fn poll(&mut self,app:&mut App,store:&Store,live:&LiveAll,now:u32) {
        if app.jl1.open && !app.jl1_kept() {
            if app.jl1.busy {app.jl1.stop=true;}else{app.jl1_close();}
        }
        // The decoder runs on slot C whatever screen is up; the tool alone runs only while kept.
        // While another slot transmits the radio gives it the pad, so decoding pauses there and
        // resumes after: nothing to do here but not log our own transmission's tail.
        // HF receive: HF mode is exclusive (the slot C decoder pauses), so
        // the claim is free and SI4732/chip-1 audio reaches PA2 as SSTV's
        // does. Receive only: no ACK is queued from HF, ever.
        let hf=app.jl1_hf_active();
        let want=hf || app.jl1_decoder_on() || (app.jl1.open && app.jl1_kept());
        let freq=if hf {app.settings().hf.freq} else if app.jl1_decoder_on() {app.settings().jl1_freq} else {app.jl1.freq};
        if self.on!=want || want && self.freq!=freq && !hf {
            while JL1_RX.try_receive().is_ok() {}
            if DSP.try_send(DspCmd::Jl1(want)).is_ok(){self.on=want;self.freq=freq;}
        } else if hf {
            // Tuning HF must not reset the decoder each step; the log's
            // frequency follows the dial.
            self.freq=freq;
        }
        if !want || hf {self.ack=[None,None];}
        while let Ok(m)=JL1_RX.try_receive() {
            if want && self.on && self.freq==freq && !app.jl1.busy {
                let slot=if hf {ferrite_app::screens::transmit::HF_SLOT} else if app.jl1_decoder_on() {ferrite_app::aprs::APRS_SLOT} else {app.jl1.slot};
                // Every frame is logged (directed to another station too, in
                // full via part records); a directed CHAT to this station
                // also queues its ACK, tool open or background decoder alike.
                let ack=app.jl1_rx(&m,!hf);
                ferrite_app::jl1::log_message(&m,freq,slot,&mut |e|store.log(e));
                if let Some(p)=ack {
                    if !self.ack.iter().any(|a|a.is_some_and(|(_,q)|q==p)) {
                        if let Some(slot)=self.ack.iter_mut().find(|a|a.is_none()) {*slot=Some((now,p));}
                    }
                }
            }
        }
        // Stale ACKs go: the sender has long retried or given up.
        for a in &mut self.ack {
            if a.is_some_and(|(at,_)|now.wrapping_sub(at)>60_000) {*a=None;}
        }
        match self.tx {
            Tx::Idle=>{
                // The user's send first; an ACK only while nothing else keys
                // (never over a voice transmission: it waits, bounded above).
                let next=if let Some(p)=app.jl1.pending.take() {
                    Some((p,app.jl1.slot,true))
                } else if want && !live.tx.keyed && !app.tx_busy() {
                    let slot=if app.jl1_decoder_on() {ferrite_app::aprs::APRS_SLOT} else {app.jl1.slot};
                    self.ack[0].take().map(|(_,p)|{self.ack[0]=self.ack[1].take();(p,slot,false)})
                } else {None};
                if let Some((p,slot,user))=next {
                    let power=app.tuned_cfg(slot).power;
                    if !want || user && app.jl1.stop || live.tx.keyed || !transmit::jl1_key(app,slot,power) {
                        if user {app.jl1_finished(false);}
                    }else{self.tx=Tx::Keying(now,slot,p,user);}
                }
            }
            Tx::Keying(at,slot,p,user)=>{
                if !want || user && app.jl1.stop || now.wrapping_sub(at)>3000 {
                    transmit::data_unkey(app,slot);
                    self.tx=Tx::Idle;if user {app.jl1_finished(false);}
                }else if live.tx.keyed && live.tx.slot==slot {
                    JL1_STOP.store(false,Relaxed);
                    JL1_DONE.reset();
                    JL1_TX.signal(p);
                    self.tx=Tx::Playing(now,slot,user);
                }
            }
            Tx::Playing(at,slot,user)=>{
                let abort=!want || user && app.jl1.stop || !live.tx.keyed || now.wrapping_sub(at)>8000;
                if abort {JL1_STOP.store(true,Relaxed);}
                let done=JL1_DONE.try_take();
                if abort || done.is_some() {
                    transmit::data_unkey(app,slot);
                    self.tx=Tx::Idle;if user {app.jl1_finished(!abort && done==Some(true));}
                }
            }
        }
        if !want && app.jl1.open && !app.jl1.busy {app.jl1_close();}
    }
}

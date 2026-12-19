//! JL1 UI task bridge: the tool screen and the background decoder on slot C (0 4 7). Reuses Ferrite's bounded data key/unkey path.
use crate::{chan::DSP,store::Store};
use ferrite_app::{App,data::{Event,Src},screens::transmit};
use ferrite_core::msg::{DspCmd,LiveAll};
use ferrite_ui::text::Buf;
use core::sync::atomic::Ordering::Relaxed;
use super::dsp::{JL1_RX,JL1_TX,JL1_DONE,JL1_STOP};

#[derive(Clone,Copy)]
enum Tx {Idle, Keying(u32,u8,ferrite_core::jl1::TxPacket), Playing(u32,u8)}
pub struct Tool { tx:Tx, on:bool, freq:u32 }
impl Tool {
    pub const fn new()->Self {Self{tx:Tx::Idle,on:false,freq:0}}
    pub fn due(&self,app:&App)->bool {
        app.jl1.open || app.jl1_decoder_on() || self.on || !matches!(self.tx,Tx::Idle) || !JL1_RX.is_empty()
    }
    #[inline(never)]
    pub fn poll(&mut self,app:&mut App,store:&Store,live:&LiveAll,now:u32) {
        if app.jl1.open && !app.jl1_kept() {
            if app.jl1.busy {app.jl1.stop=true;}else{app.jl1_close();}
        }
        // The decoder runs on slot C whatever screen is up; the tool alone runs only while kept.
        // While another slot transmits the radio gives it the pad, so decoding pauses there and
        // resumes after: nothing to do here but not log our own transmission's tail.
        let want=app.jl1_decoder_on() || (app.jl1.open && app.jl1_kept());
        let freq=if app.jl1_decoder_on() {app.settings().jl1_freq} else {app.jl1.freq};
        if self.on!=want || want && self.freq!=freq {
            while JL1_RX.try_receive().is_ok() {}
            if DSP.try_send(DspCmd::Jl1(want)).is_ok(){self.on=want;self.freq=freq;}
        }
        while let Ok(m)=JL1_RX.try_receive() {
            if want && self.on && self.freq==freq && !app.jl1.busy {
                let slot=if app.jl1_decoder_on() {ferrite_app::aprs::APRS_SLOT} else {app.jl1.slot};
                app.jl1_heard(m.name(),m.text());
                store.log(&Event{src:Src::Jl1,ago_s:0,freq,slot,unread:true,id:0,x:0,y:0,pos:None,part:0,name:Buf::from(m.name()),text:Buf::from(m.text())});
            }
        }
        match self.tx {
            Tx::Idle=>{
                if let Some(p)=app.jl1.pending.take() {
                    let slot=app.jl1.slot;
                    let power=app.tuned_cfg(slot).power;
                    if !want || app.jl1.stop || live.tx.keyed || !transmit::jl1_key(app,slot,power) {
                        app.jl1_finished(false);
                    }else{self.tx=Tx::Keying(now,slot,p);}
                }
            }
            Tx::Keying(at,slot,p)=>{
                if !want || app.jl1.stop || now.wrapping_sub(at)>3000 {
                    transmit::data_unkey(app,slot);
                    self.tx=Tx::Idle;app.jl1_finished(false);
                }else if live.tx.keyed && live.tx.slot==slot {
                    JL1_STOP.store(false,Relaxed);
                    JL1_DONE.reset();
                    JL1_TX.signal(p);
                    self.tx=Tx::Playing(now,slot);
                }
            }
            Tx::Playing(at,slot)=>{
                let abort=!want || app.jl1.stop || !live.tx.keyed || now.wrapping_sub(at)>8000;
                if abort {JL1_STOP.store(true,Relaxed);}
                let done=JL1_DONE.try_take();
                if abort || done.is_some() {
                    transmit::data_unkey(app,slot);
                    self.tx=Tx::Idle;app.jl1_finished(!abort && done==Some(true));
                }
            }
        }
        if !want && app.jl1.open && !app.jl1.busy {app.jl1_close();}
    }
}

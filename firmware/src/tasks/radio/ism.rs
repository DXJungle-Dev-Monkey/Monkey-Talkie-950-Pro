//! Experimental, receive-only AM tune for the ISM audio-envelope analyzer.
//! This deliberately reuses Ferrite's established ACARS receive path and makes no new chip-register writes.

use super::*;

pub(super) const ISM_TUNED: u8 = 8;

impl Radio {
    pub(super) async fn ism_rx(&mut self, f: Freq10) {
        if f == 0 {
            if self.ism.take().is_some() {
                self.tuned = [None; 2];
                self.live.mode = ModeLive::Off;
                speaker(false);
                let a = self.slots[self.active as usize].freq;
                self.select_rx(a, Cause::ActiveSlot).await;
                log(b"ism off", 0);
            }
            return;
        }
        if self.ism.replace(f).is_none() {
            let a = self.save.activity(now_ms());
            self.apply(a).await;
            self.tuned = [None; 2];
            speaker(false);
            log(b"ism on, khz ", f / 100);
        }
        if self.path.keyed().is_none() { self.ism_tune(f).await; }
    }

    async fn ism_tune(&mut self, f: Freq10) {
        let n = Sel::rx(f).chip();
        self.tune_chip(n, Some((ISM_TUNED, f))).await;
        self.tune_chip(n ^ 1, None).await;
        self.select_rx(f, Cause::ActiveSlot).await;
    }

    pub(super) async fn ism_tick(&mut self) {
        let Some(f) = self.ism else { return };
        let a = self.save.tick(now_ms(), true);
        self.apply(a).await;
        #[cfg(feature = "tx")]
        if self.path.keyed().is_some() { return self.tx_tick(now_ms() as u32).await; }
        self.ism_tune(f).await;
        let n = Sel::rx(f).chip();
        if !self.has(n) || self.tuned[n as usize] != Some((ISM_TUNED, f)) {
            self.live.mode = ModeLive::Ism { freq: 0, rssi: -127, open: false };
            return;
        }
        let mut bk = self.chip(n);
        let (rssi, st) = (bk.rssi_dbm(), bk.status());
        bk.af_out(AfOut::Normal);
        speaker(false);
        self.live.mode = ModeLive::Ism { freq: f, rssi, open: st.squelch_open };
    }
}

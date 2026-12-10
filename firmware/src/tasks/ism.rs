//! Keeps the fixed-size ISM ADC analyzer capture synchronized with the experimental screen.
use crate::chan::DSP;
use ferrite_app::App;
use ferrite_core::msg::{DspCmd, LiveAll};

pub struct Ism { on: Option<bool> }

impl Ism {
    pub const fn new() -> Self { Self { on: None } }
    pub fn due(&self, app: &App, live: &LiveAll) -> bool {
        self.on != Some(app.ism_decoding(live)) || self.on == Some(true)
    }
    pub fn poll(&mut self, app: &App, live: &LiveAll) {
        let want = app.ism_decoding(live);
        if self.on != Some(want) && DSP.try_send(DspCmd::Ism(want)).is_ok() { self.on = Some(want); }
    }
}

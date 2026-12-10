//! Experimental ISM audio signal analyzer. Pulses are measured from demodulated ADC samples; RF
//! envelope and timing fidelity have not yet been validated on the RT-950 Pro or BJ-9000.

use super::shared::*;
use super::{Cx, Hints, View};
use crate::chan::ChannelStore;
use crate::keys::{KeyEvent, Press};
use crate::{App, Screen};
use ferrite_core::freq::{mhz, Freq10};
use ferrite_core::keys::Key;
use ferrite_core::msg::{LiveAll, ModeLive, RadioCmd};
use ferrite_ui::assets::*;
use ferrite_ui::gfx::*;
use ferrite_ui::panel::Panel;
use ferrite_ui::text::Buf;
use ferrite_ui::widgets as w;
use ufmt::uwrite;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ism { pub freq: Freq10 }

pub fn open() -> Screen { Screen::Ism(Ism { freq: mhz(433) + 92_000 }) }

impl App {
    pub fn ism_decoding(&self, live: &LiveAll) -> bool {
        if !matches!(self.screen, Screen::Ism(_)) { return false; }
        self.radio.mode == super::activity::Mode::Ism
            && matches!(live.mode, ModeLive::Ism { .. })
    }
}

impl View for Ism {
    fn name(self) -> &'static str { "ISM analyzer" }
    fn title(self, _: &App, b: &mut Buf<10>) { b.set(b"ISM" ) }
    fn own_arrows(self) -> bool { true }

    fn key(self, app: &mut App, e: KeyEvent, _: &impl ChannelStore) {
        match (e.key, e.press) {
            (Key::Left | Key::Right, Press::Short | Press::Repeat) => {
                let delta = if e.key == Key::Left { -10_000 } else { 10_000 };
                let freq = (self.freq as i32 + delta).clamp(mhz(300) as i32, mhz(500) as i32) as Freq10;
                app.screen = Screen::Ism(Ism { freq });
                app.out.push(RadioCmd::IsmRx(freq));
            }
            (Key::Exit, Press::Short) => app.back(),
            _ => {}
        }
    }

    fn render(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        let (rssi, squelch_open, live_freq) = match cx.live.mode {
            ModeLive::Ism { freq, rssi, open } => (rssi, open, freq),
            _ => (-127, false, 0),
        };
        let stats = ferrite_core::ism::stats();
        let freq = w::freq3(if live_freq != 0 { live_freq } else { self.freq });
        let sig = w::s_text(rssi);
        let mut pulse = Buf::<40>::new();
        let _ = uwrite!(pulse, "Mark {}  Space {} us", stats.last_mark_us, stats.last_space_us);
        let mut count = Buf::<24>::new();
        let _ = uwrite!(count, "{} detected", stats.pulses);
        let mut diag = Buf::<40>::new();
        let _ = uwrite!(diag, "Samples {} Clip {} Drop {}", stats.samples, stats.clipped, stats.adc_overruns);
        let mut state = Buf::<40>::new();
        if live_freq == 0 {
            state.set(b"Tuning AM receiver...");
        } else if squelch_open {
            state.set(b"Squelch open; audio unvalidated");
        } else {
            state.set(b"Squelch closed; audio unvalidated");
        }

        // Keep the static frame separate from the live rows. Clearing the whole analyzer view every
        // time a pulse or ADC counter changes made the display visibly flash during reception.
        if app.dirty(1, 1) {
            lcd.fill(0, 24, 240, 190, BG);
            lcd.text4(10, 52, b"Experimental audio analyzer", &UI_12B, AMBER, BG);
        }
        if app.dirty(2, Mix::new().h(freq.as_bytes()).get()) {
            w::field(lcd, 10, 220, 68, 87, 82, freq.as_bytes(), const { &w::st(&UI_15B, TEXT, BG, Align::Left) });
        }
        if app.dirty(3, Mix::new().h(sig.as_bytes()).get()) {
            w::field(lcd, 10, 220, 92, 111, 106, sig.as_bytes(), const { &w::st(&UI_12B, GREEN, BG, Align::Left) });
        }
        if app.dirty(4, Mix::new().h(&pulse).get()) {
            w::field(lcd, 10, 220, 120, 139, 134, pulse.as_bytes(), const { &w::st(&UI_12, TEXT, BG, Align::Left) });
        }
        if app.dirty(5, Mix::new().h(&count).get()) {
            w::field(lcd, 10, 220, 144, 163, 158, count.as_bytes(), const { &w::st(&UI_12, TEXT, BG, Align::Left) });
        }
        if app.dirty(6, Mix::new().h(&diag).get()) {
            w::field(lcd, 10, 220, 168, 187, 182, diag.as_bytes(), const { &w::st(&UI_12, SUB, BG, Align::Left) });
        }
        if app.dirty(7, Mix::new().h(&state).get()) {
            w::field(lcd, 10, 220, 192, 211, 206, state.as_bytes(), const { &w::st(&UI_12, DIM, BG, Align::Left) });
        }
    }

    fn hints(self, _: &App) -> Hints { Hints::new(&[("◀▶", "Frequency"), ("BACK", "Exit")]) }
}

//! Two code lists on one screen shape: SAME location codes (A13; manual chapter 23, WX-10; MENU 0 4 6 2) and
//! the user's P2000 capcodes (MENU 0 4 5 5). SAME: up to 8 six-digit codes, FIPS in the US and CLC in Canada; a
//! warning shows when any of its areas is in the list, with none every warning shows; US and Canada only (WX-3).
//! P2000: up to 11 capcodes of up to 7 digits the user types in (e.g. fire and ambulance group capcodes to
//! monitor together); with the single filter (0 4 5 3) they decide which pages show, both empty shows every
//! capcode. OK edits the selected place (digits type, OK keeps, BACK deletes one, then cancels); * clears it.

use super::{Cx, Hints, View};
use crate::chan::ChannelStore;
use crate::hints;
use crate::keys::{KeyEvent, Press};
use crate::settings::{P2000_CAPS, SAME_CODES};
use crate::{App, Screen, MENU_TIMEOUT_MS};
use ferrite_core::keys::Key;
use ferrite_ui::panel::Panel;
use ferrite_ui::text::{Buf, Zero};
use ufmt::uwrite;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SameCodes {
    pub cur: u8,
    /// Editing the selected place: the digits typed so far (packed, 7 at most) and how many; `edit` false = the list.
    edit: bool,
    buf: [u8; 4],
    n: u8,
}

impl SameCodes {
    pub fn new() -> Self {
        SameCodes { cur: 0, edit: false, buf: [0; 4], n: 0 }
    }

    /// The P2000 capcode list (0 4 5 5).
    pub fn capcodes() -> Self {
        // Bit 7 of `cur`: the P2000 list, not SAME. Packed there so this
        // screen's state doesn't grow the UI task's stack pool.
        SameCodes { cur: 0x80, ..SameCodes::new() }
    }

    fn p2000(self) -> bool {
        self.cur & 0x80 != 0
    }

    fn at(self) -> usize {
        (self.cur & 0x7f) as usize
    }

    fn places(self) -> usize {
        if self.p2000() { P2000_CAPS } else { SAME_CODES }
    }

    fn digits(self) -> u8 {
        if self.p2000() { 7 } else { 6 }
    }

    fn code(self, app: &App, i: usize) -> u32 {
        if self.p2000() { app.set.p2000_cap_at(i) } else { app.set.same_codes[i] }
    }

    fn set_code(self, app: &mut App, i: usize, v: u32) {
        if self.p2000() {
            app.set.set_p2000_cap_at(i, v);
        } else {
            app.set.same_codes[i] = v;
        }
    }

    fn digit(self, i: u8) -> u8 {
        self.buf[i as usize / 2] >> (4 * (i % 2)) & 15
    }

    fn value(self) -> u32 {
        (0..self.n).fold(0, |v, i| v * 10 + self.digit(i) as u32)
    }

    fn typed(mut self, d: u8) -> Self {
        let i = self.n as usize;
        self.buf[i / 2] = self.buf[i / 2] & !(15 << (4 * (i % 2))) | d << (4 * (i % 2));
        self.n += 1;
        self
    }

    /// Whether the typed value may be kept at place `i`: SAME wants six digits, not all 0; a capcode is
    /// 1 to 2097151 and not already elsewhere in the list.
    fn keepable(self, app: &App, i: usize) -> Result<(), &'static [u8]> {
        if self.p2000() {
            let v = self.value();
            if v == 0 || v > ferrite_core::decoders::CAPCODE_MAX {
                return Err(b"capcode: 1 to 2097151");
            }
            if (0..P2000_CAPS).any(|k| k != i && app.set.p2000_cap_at(k) == v) {
                return Err(b"already in the list");
            }
            Ok(())
        } else if self.n == 6 && self.value() != 0 {
            Ok(())
        } else {
            Err(b"six digits, not all 0")
        }
    }
}

impl View for SameCodes {
    fn name(self) -> &'static str {
        if self.p2000() { "P2000 capcodes" } else { "Location codes" }
    }

    fn title(self, _: &App, b: &mut Buf<10>) {
        b.set(if self.p2000() { b"Capcodes" } else { b"Location" }); // 8 or fewer (SBAR-5)
    }

    fn timeout(self) -> Option<u32> {
        Some(MENU_TIMEOUT_MS)
    }

    fn key(self, app: &mut App, e: KeyEvent, _: &impl ChannelStore) {
        use Press::*;
        let mut s = self;
        if !s.p2000() && !app.set.wx_region() {
            if let (Key::Exit, Short) = (e.key, e.press) {
                app.back();
            }
            return;
        }
        let places = s.places();
        let i = s.at() % places;
        match (e.key, e.press, s.edit) {
            (Key::Up | Key::Down, Short | Repeat, false) => {
                let d = if e.key == Key::Up { places - 1 } else { 1 };
                s.cur = (s.cur & 0x80) | ((i + d) % places) as u8;
            }
            (Key::Menu, Short, false) => (s.edit, s.n) = (true, 0),
            (Key::Star, Short, false) if s.code(app, i) != 0 => {
                s.set_code(app, i, 0);
                if s.p2000() {
                    app.toast_t(b"Capcode", txt!("cleared"));
                } else {
                    app.toast_t(b"Location code", txt!("cleared"));
                }
            }
            (Key::Exit, Short, false) => return app.back(),
            (Key::Digit(d), Short, true) if s.n < s.digits() => s = s.typed(d),
            (Key::Menu, Short, true) => match s.keepable(app, i) {
                Ok(()) => {
                    let v = s.value();
                    s.set_code(app, i, v);
                    s.edit = false;
                    let mut b = Buf::<16>::new();
                    if s.p2000() {
                        let _ = uwrite!(b, "{}", v);
                        app.show_toast(b"Capcode", b.as_bytes(), false);
                    } else {
                        let _ = uwrite!(b, "{}", Zero(v, 6));
                        app.show_toast(b"Location code", b.as_bytes(), false);
                    }
                }
                Err(why) => app.show_toast(b"Bad code", why, false),
            },
            (Key::Exit, Short, true) if s.n > 0 => s.n -= 1,
            (Key::Exit, Short, true) => s.edit = false,
            _ => return,
        }
        app.screen = Screen::SameCodes(s);
    }

    /// The knob moves the cursor in the list, as Up/Down does (and Left/Right are the knob, KEY-19);
    /// while editing it does nothing, the digits are the entry.
    fn knob(self, app: &mut App, d: i32, _: &impl ChannelStore) {
        if self.edit || !self.p2000() && !app.set.wx_region() {
            return;
        }
        let places = self.places() as i32;
        let at = (self.at() as i32 + d).rem_euclid(places);
        app.screen = Screen::SameCodes(SameCodes { cur: (self.cur & 0x80) | at as u8, ..self });
    }

    fn render(self, app: &mut App, lcd: &mut impl Panel, _: &Cx<impl ChannelStore>) {
        app.page(lcd, self.p2000() || app.set.wx_region());
        if !self.p2000() && !app.set.wx_region() {
            app.list_head(lcd, b"Location codes", b"");
            app.empty(lcd, b"US and Canada only", b"SAME alerts aren't sent here");
            return;
        }
        let places = self.places();
        let used = (0..places).filter(|&k| self.code(app, k) != 0).count();
        let mut r = Buf::<16>::new();
        let _ = uwrite!(r, "{} of {}", used, places);
        let left: &[u8] = if self.p2000() {
            b"P2000 capcodes"
        } else if app.set.region == 2 {
            b"CLC codes"
        } else {
            b"FIPS codes"
        };
        app.list_head(lcd, left, r.as_bytes());
        // Eight rows fit; the capcode list's eleven page by eight, following the cursor.
        let start = if places > 8 { (self.at() / 8) * 8 } else { 0 };
        for row in 0..(places - start).min(8) {
            let k = start + row;
            let mut name = Buf::<8>::new();
            let _ = uwrite!(name, "{}", k + 1);
            let mut v = Buf::<16>::new();
            let sel = k == self.at();
            if sel && self.edit {
                for j in 0..self.digits() {
                    v.push(&[if j < self.n { b'0' + self.digit(j) } else { b'_' }]);
                }
            } else {
                match self.code(app, k) {
                    0 => v.set(b"-"),
                    c if self.p2000() => {
                        let _ = uwrite!(v, "{}", c);
                    }
                    c => {
                        let _ = uwrite!(v, "{}", Zero(c, 6));
                    }
                }
            }
            app.row1(lcd, row, name.as_bytes(), v.as_bytes(), false, sel, false);
        }
        let (help, path) = if self.p2000() {
            let help = if used == 0 && app.set.p2000_cap == 0 {
                txt!("None set: every capcode shows. Type your own.")
            } else {
                txt!("Only these capcodes (and 0 4 5 3) show.")
            };
            (help, &b"MENU 0 4 5 5"[..])
        } else {
            let help = if used == 0 {
                txt!("None set: every warning shows. Six digits each.")
            } else {
                txt!("A warning shows when one of its areas is here.")
            };
            (help, &b"MENU 0 4 5 2"[..])
        };
        app.help_txt(lcd, 300 - 38, 34, help, path);
    }

    fn hints(self, _: &App) -> Hints {
        if self.edit {
            hints!("0-9" "Type", "OK" "Keep", "BACK" "Delete")
        } else {
            hints!("OK" "Edit", "*" "Clear", "BACK" "Back")
        }
    }
}

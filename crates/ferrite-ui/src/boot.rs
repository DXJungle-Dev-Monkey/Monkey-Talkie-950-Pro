//! The boot screen: logo, wordmark, version and callsign, nothing else while the start-up is quick (BOOT-9,
//! decision 215: no progress bar, no "Self-test n of m"); a step that takes long gets one line naming it ([`BootInfo::note`]).
//! A failed check shows on the same screen, in red, naming the check; the radio then waits for a key (BOOT-10).
//! With the boot screen set to the owner card (MENU 0 7 3 3, SETUP-11), the card fills the screen instead and
//! the wordmark, version and self-test shrink to its bottom line (BootC mock-up, less its small logo); a failed
//! check still shows the logo screen, as the failure matters more.
//!
//! The logo screen shows the DX Jungle monkey badge and wordmark. [`draw_at`] and [`frame`] keep the splash
//! stable while the checks finish; the owner card doesn't animate.
use crate::assets::*;

use crate::gfx::{text4_width, Align, Gfx, BG, LINE, RED, SUB, TEXT};
use crate::panel::Panel;
use crate::theme::{ink_on, map, map_bg};
use crate::text::Buf;
use crate::v;
use crate::widgets::{fit, hint_bar};

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Pending,
    Ok,
    Off,
    Fail,
}

#[derive(Clone, Copy)]
pub struct Check {
    pub label: &'static str,
    pub value: &'static str,
    pub state: State,
}

/// The owner card's lines (SETUP-11): user data, any bytes. Characters the fonts lack draw as '?', and a line
/// too long for the screen is cut.
#[derive(Clone, Copy, Default)]
pub struct Owner<'a> {
    pub name: &'a [u8],
    pub phone: &'a [u8],
    pub email: &'a [u8],
}

pub struct BootInfo<'a> {
    pub version: &'a str,
    /// The owner's callsign, on the owner card; None until one is set.
    pub callsign: Option<&'a [u8]>,
    /// The logo screen's line under the version: Power-on message (0 7 3 2) gives the callsign, a text or None.
    pub line: Option<&'a [u8]>,
    /// The owner card, when the boot screen is set to it (MENU 0 7 3 3); None: the logo.
    pub owner: Option<Owner<'a>>,
    pub checks: &'a [Check],
    /// A slow step's line ("Checking GPS…", "Installing SSB patch"); None: the status line stays empty.
    pub note: Option<&'a [u8]>,
}

/// The text column's width, 12 px margins.
const COL: i32 = 216;

/// The callsign in capitals (SETUP-12), at most 16 characters.
fn upper(call: &[u8], out: &mut [u8; 16]) -> usize {
    let n = call.len().min(out.len());
    for (d, s) in out.iter_mut().zip(call) {
        *d = s.to_ascii_uppercase();
    }
    n
}

/// Full screen.
pub fn draw(lcd: &mut impl Panel, b: &BootInfo) {
    paint(lcd, b, true)
}

/// Only what the self-test changes: the bar and the status line (the logo, wordmark and card stay). Redrawing the
/// whole screen per check flashed the logo on the radio (Oct 12, 2026). Call after [`draw`], with the same
/// owner/failed layout (a failure switches from the card to the logo screen: [`draw`] again then).
pub fn update(lcd: &mut impl Panel, b: &BootInfo) {
    paint(lcd, b, false)
}

/// Whether `b` shows the owner card (the logo screen otherwise): a change needs [`draw`].
pub fn shows_card(b: &BootInfo) -> bool {
    b.owner.is_some() && !b.checks.iter().any(|c| c.state == State::Fail)
}

/// Draw the DX Jungle splash; t is kept for the boot task's existing timing interface.
pub fn draw_at(lcd: &mut impl Panel, b: &BootInfo, t: u32) {
    paint_at(lcd, b, true, Some(t))
}

/// The splash stays still while self-checks finish. Nothing on the owner card.
pub fn frame(_lcd: &mut impl Panel, _b: &BootInfo, _t: u32) {}

/// BOOT-9: the logo screen shows at least this long, ms.
pub const LOGO_MS: u32 = 1500;
/// BOOT-9 (decision 531, #268): the owner card shows at least this long, ms (any key skips it), long enough for a
/// finder to read it.
pub const CARD_MS: u32 = 8000;
/// BOOT-9: a check still pending this long, ms, counts as failed.
pub const CHECKS_MS: u32 = 5000;

/// BOOT-9: whether the boot screen ends `t` ms in: every check reported (`done`), the screen's least time gone or
/// a key pressed on the owner card (`skip`), the animation over; or a check still pending at [`CHECKS_MS`]. The
/// owner card's longer time holds only the screen: the checks still fail at [`CHECKS_MS`].
pub fn ends(t: u32, card: bool, done: bool, skip: bool, animating: bool) -> bool {
    let least = if card { CARD_MS } else { LOGO_MS };
    (done && (t >= least || skip) && !animating) || (!done && t >= CHECKS_MS) || t >= least.max(CHECKS_MS)
}

/// Keep the splash visible for the existing boot animation interval.
pub const ANIM_MS: u32 = 1300;
/// A small, theme-aware DX Jungle monkey badge built from scanline ellipses.
fn oval(lcd: &mut dyn Panel, cx: i32, cy: i32, rx: i32, ry: i32, color: u16) {
    let edge = rx * rx * ry * ry;
    for dy in -ry..=ry {
        let remain = edge - dy * dy * rx * rx;
        let mut dx = rx;
        while dx > 0 && dx * dx * ry * ry > remain {
            dx -= 1;
        }
        lcd.fill(cx - dx, cy + dy, dx * 2 + 1, 1, color);
    }
}

fn jungle_badge(lcd: &mut dyn Panel) {
    let bg = map_bg(BG);
    let (green, ear, face, dark, muzzle) = (
        ink_on(map(crate::gfx::GREEN), bg),
        ink_on(map(LINE), bg),
        ink_on(map(TEXT), bg),
        ink_on(map(BG), bg),
        ink_on(map(SUB), bg),
    );
    lcd.mask_hint(64, 28, 175, 139, green);
    if lcd.text_only() {
        return;
    }
    // The mascot from the DX Jungle logo, fitted to the radio's 112 px logo box.
    oval(lcd, 120, 84, 45, 45, green);
    oval(lcd, 86, 78, 19, 20, ear);
    oval(lcd, 154, 78, 19, 20, ear);
    oval(lcd, 120, 87, 32, 38, face);
    oval(lcd, 108, 79, 4, 6, dark);
    oval(lcd, 132, 79, 4, 6, dark);
    oval(lcd, 120, 100, 13, 9, muzzle);
    for dx in -7i32..=7 {
        let y = 102 + (dx * dx) / 18;
        lcd.fill(120 + dx, y, 1, 2, dark);
    }
    for dx in -13i32..=13 {
        let y = 54 + (dx * dx) / 24;
        lcd.fill(120 + dx, y, 1, 2, ear);
    }
}

/// One stable frame of the DX Jungle splash; the boot task's screen flow stays unchanged.
#[inline(never)]
fn anim(lcd: &mut dyn Panel, _t: u32) {
    jungle_badge(lcd);
    lcd.text4_aligned(120, 166, Align::Center, b"DX JUNGLE", &UI_15B, TEXT, BG);
}

/// The still DX Jungle logo on the boot screen.
#[inline(never)]
fn still_logo(lcd: &mut dyn Panel) {
    jungle_badge(lcd);
}

fn paint(lcd: &mut impl Panel, b: &BootInfo, full: bool) {
    paint_at(lcd, b, full, None)
}

fn paint_at(lcd: &mut impl Panel, b: &BootInfo, full: bool, t: Option<u32>) {
    let n = b.checks.len() as i32;
    let done = b.checks.iter().filter(|c| c.state != State::Pending).count() as i32;
    let failed = b.checks.iter().find(|c| c.state == State::Fail);
    if let (Some(o), None) = (b.owner, failed) {
        return card(lcd, b, &o, done, n, full);
    }
    if full {
        lcd.fill(0, 0, 240, 320, BG);
        if let Some(t) = t {
            anim(lcd, t);
        } else {
            still_logo(lcd);
            lcd.text4_aligned(120, 166, Align::Center, b"DX JUNGLE", &UI_15B, TEXT, BG);
        }
        lcd.text4_aligned(120, 187, Align::Center, b"MONKEY TALKIE 950 PRO", &UI_12B, SUB, BG);
        lcd.text4_aligned(120, 209, Align::Center, b.version.as_bytes(), &UI_12, SUB, BG);
        if let Some(l) = b.line {
            lcd.text4_aligned(120, 243, Align::Center, fit(l, &UI_15B, COL), &UI_15B, TEXT, BG);
        }
    }
    let _ = (done, n);
    let mut line = Buf::<31>::new();
    let (text, col): (&[u8], u16) = if let Some(c) = failed {
        (v!(line, "{}: {}", c.label, if c.value.is_empty() { "failed" } else { c.value }), RED)
    } else {
        (b.note.unwrap_or(b""), SUB)
    };
    // Each line paints its own full width (no blank first).
    crate::widgets::field(lcd, 0, 240, 276, 298, 290, text, &crate::widgets::st(&UI_12, col, BG, Align::Center));
    // BOOT-9.1: the foot says # is help (HOME-10), unless a failed check needs its "any key"
    let more: &[u8] = if failed.is_some() { b"Any key: continue" } else { b"Press # for help" };
    crate::widgets::field(lcd, 0, 240, 298, 320, 308, more, const { &crate::widgets::st(&UI_12, SUB, BG, Align::Center) });
}

/// The owner card (D13, BootC mock-up): who owns the radio and how to reach them, with the logo, version and
/// self-test in one line at the bottom. Any key skips it (the firmware's UI task).
fn card(lcd: &mut impl Panel, b: &BootInfo, o: &Owner, done: i32, n: i32, full: bool) {
    if full {
        card_static(lcd, b, o);
    }
    // The bottom line: wordmark and version, the self-test on the right (the version gives way); the bar.
    let x = 12 + crate::gfx::text4_width(b"DX JUNGLE", &UI_12B);
    // A slow step's note on the right (the version gives way); nothing while the start-up is quick (decision 215).
    let _ = (done, n);
    let status: &[u8] = b.note.unwrap_or(b"");
    let right = 228 - crate::gfx::text4_width(status, &UI_12);
    crate::widgets::field(lcd, x + 6, 222 - x, 265, 281, 277, fit(b.version.as_bytes(), &UI_12, right - x - 8), const { &crate::widgets::st(&UI_12, SUB, BG, Align::Left) });
    crate::widgets::field(lcd, right, 228 - right, 265, 281, 277, status, const { &crate::widgets::st(&UI_12, SUB, BG, Align::Left) });
}

/// The card's fixed part: drawn once.
fn card_static(lcd: &mut impl Panel, b: &BootInfo, o: &Owner) {
    lcd.fill(0, 0, 240, 320, BG);
    lcd.text4(12, 32, b"THIS RADIO BELONGS TO", &UI_12, SUB, BG);
    if let Some(call) = b.callsign {
        let mut up = [0u8; 16];
        let k = upper(call, &mut up);
        lcd.text4(12, 66, fit(&up[..k], &NAME_26, COL), &NAME_26, TEXT, BG); // 13 characters fit (decision 220)
    }
    lcd.text4(12, 93, fit(o.name, &UI_12B, COL), &UI_12B, TEXT, BG);
    if !o.phone.is_empty() || !o.email.is_empty() {
        lcd.fill(12, 113, COL, 1, LINE);
        lcd.text4(12, 137, b"IF FOUND, PLEASE CONTACT", &UI_12, SUB, BG);
        let mut y = 155;
        for line in [o.phone, o.email].into_iter().filter(|l| !l.is_empty()) {
            lcd.text4(12, y, fit(line, &UI_12B, COL), &UI_12B, TEXT, BG);
            y += 17;
        }
    }
    lcd.text4(12, 277, b"DX JUNGLE", &UI_12B, TEXT, BG);
    hint_bar(lcd, &[("Any key", "skip"), ("", "Set in Console")]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::FrameBuffer;

    fn count(fb: &FrameBuffer, y0: i32, y1: i32, c: u16) -> usize {
        (y0..y1).flat_map(|y| (0..240).map(move |x| (x, y))).filter(|&(x, y)| fb.at(x, y) == c).count()
    }

    fn info<'a>(owner: Option<Owner<'a>>, checks: &'a [Check]) -> BootInfo<'a> {
        BootInfo { version: "v0.9.0", callsign: Some(b"va7fer"), line: Some(b"Hello"), owner, checks, note: None }
    }

    /// BOOT-9 (decision 531, #268): the owner card shows at least 8 s, any key skips it; the logo at least 1.5 s;
    /// a check still pending at 5 s ends the boot screen (it counts as failed) even while the card shows.
    #[test]
    fn the_owner_card_shows_8_s_unless_a_key_skips_it() {
        assert_eq!(CARD_MS, 8000);
        // The card, every check done: held until 8 s, or ended by a key.
        assert!(!ends(7999, true, true, false, false));
        assert!(ends(8000, true, true, false, false));
        assert!(ends(600, true, true, true, false));
        // The logo: 1.5 s, not before the animation ends.
        assert!(!ends(1499, false, true, false, false));
        assert!(ends(1500, false, true, false, false));
        assert!(!ends(1500, false, true, false, true));
        // A check still pending: 5 s, card or not; the card's time doesn't delay the failure.
        assert!(!ends(4999, true, false, false, false));
        assert!(ends(5000, true, false, false, false));
        assert!(ends(5000, false, false, false, true));
    }

    /// BOOT-10: a failed check names itself in red ("failed" when it has no value of its own) with "Any key:
    /// continue" under it, on the logo screen even when the owner card is set.
    #[test]
    fn a_failed_check_shows_in_red_on_the_logo_screen() {
        let owner = Owner { name: b"Alex", phone: b"", email: b"" };
        let bad = [Check { label: "Flash", value: "", state: State::Fail }];
        let b = info(Some(owner), &bad);
        assert!(!shows_card(&b));
        let mut fb = FrameBuffer::new();
        draw(&mut fb, &b);
        assert!(count(&fb, 276, 298, RED) > 50, "the check's line in red");
        assert!((298..320).flat_map(|y| (0..240).map(move |x| (x, y))).any(|(x, y)| fb.at(x, y) != BG), "any key: continue");
        assert_ne!(fb.at(120, 40), BG, "the DX Jungle badge");
        assert_ne!(fb.at(120, 87), BG, "the monkey face");
    }

    /// BOOT-9.1: with every check fine, the logo screen's foot says "Press # for help" (a line of text there).
    #[test]
    fn the_foot_says_hash_is_help() {
        let ok = [Check { label: "Flash", value: "", state: State::Ok }];
        let mut fb = FrameBuffer::new();
        draw(&mut fb, &info(None, &ok));
        let lit = (298..320).flat_map(|y| (0..240).map(move |x| (x, y))).filter(|&(x, y)| fb.at(x, y) != BG).count();
        assert!(lit > 100, "the help line: {lit} pixels");
    }

    /// SETUP-11: the owner card with only a name has no contact block (no rule, no "If found"); with a phone or an
    /// email it has. The callsign shows in capitals.
    #[test]
    fn the_owner_card_shows_contact_lines_only_when_set() {
        let mut fb = FrameBuffer::new();
        let ok = [Check { label: "Flash", value: "", state: State::Ok }];
        let b = info(Some(Owner { name: b"Alex", phone: b"", email: b"" }), &ok);
        assert!(shows_card(&b));
        draw(&mut fb, &b);
        assert_eq!(count(&fb, 113, 114, LINE), 0);
        assert_eq!(count(&fb, 130, 190, TEXT) + count(&fb, 130, 190, SUB), 0, "no contact block");
        draw(&mut fb, &info(Some(Owner { name: b"Alex", phone: b"", email: b"a@example.ca" }), &ok));
        assert_eq!(count(&fb, 113, 114, LINE), COL as usize, "the rule over the contact block");
        assert!(count(&fb, 150, 170, TEXT) > 50, "the email on the first contact line");
        let mut up = [0u8; 16];
        let n = upper(b"va7fer-9", &mut up);
        assert_eq!(&up[..n], b"VA7FER-9");
    }

    /// The DX Jungle logo replaces Ferrite's spinner and stays visible for the splash interval.
    #[test]
    fn jungle_logo_is_stable_through_the_splash() {
        for theme in [crate::theme::DARK, crate::theme::DAYLIGHT, crate::theme::NIGHT_RED, crate::theme::CYBERPUNK, crate::theme::COLOR] {
            crate::theme::set(theme);
            let b = info(None, &[]);
            let (mut still, mut splash) = (FrameBuffer::new(), FrameBuffer::new());
            draw(&mut still, &b);
            for t in [0, 700, ANIM_MS] {
                draw_at(&mut splash, &b, t);
                assert!(still.px == splash.px, "theme {theme}, frame {t}: the DX Jungle splash is stable");
                assert_ne!(splash.at(120, 40), BG, "the badge is visible");
                frame(&mut splash, &b, t);
                assert!(still.px == splash.px, "theme {theme}, tick {t}: the frame stays still");
            }
        }
        crate::theme::set(crate::theme::DARK);
    }
    /// BOOT-18.4: the owner card isn't animated: a frame draws nothing on it.
    #[test]
    fn the_owner_card_stays_still() {
        let b = info(Some(Owner { name: b"Alex", phone: b"", email: b"" }), &[]);
        let mut fb = FrameBuffer::new();
        draw(&mut fb, &b);
        let before = fb.writes.clone();
        frame(&mut fb, &b, 700);
        assert!(fb.writes == before);
    }

    /// BOOT-9: an update repaints only the status line (the logo stays as drawn: redrawing it flashed on the radio).
    #[test]
    fn an_update_leaves_the_logo_alone() {
        let mut fb = FrameBuffer::new();
        let pending = [Check { label: "GPS", value: "", state: State::Pending }];
        let b = BootInfo { note: Some(b"Checking GPS"), ..info(None, &pending) };
        draw(&mut fb, &b);
        let before = fb.writes.clone();
        update(&mut fb, &BootInfo { note: None, ..b });
        for y in 0..270 {
            for x in 0..240 {
                let i = (y * 240 + x) as usize;
                assert_eq!(fb.writes[i], before[i], "({x}, {y}) written again");
            }
        }
        assert_eq!(count(&fb, 276, 298, SUB), 0, "the note cleared");
    }
}

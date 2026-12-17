//! The boot screen: logo, wordmark, version and callsign, nothing else while the start-up is quick (BOOT-9,
//! decision 215: no progress bar, no "Self-test n of m"); a step that takes long gets one line naming it ([`BootInfo::note`]).
//! A failed check shows on the same screen, in red, naming the check; the radio then waits for a key (BOOT-10).
//! With the boot screen set to the owner card (MENU 0 7 3 3, SETUP-11), the card fills the screen instead and
//! the wordmark, version and self-test shrink to its bottom line (BootC mock-up, less its small logo); a failed
//! check still shows the logo screen, as the failure matters more.
//!
//! The logo screen shows the complete DX Jungle wordmark from the first frame; the owner card doesn't animate.
use crate::assets::*;

use crate::gfx::{blend, text4_width, text_row, Align, Gfx, RleAt, BG, LINE, RED, SUB, TEXT};
use crate::panel::Panel;
use crate::theme::map_bg;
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
/// too long for the screen is cut; the e-mail (up to 40 characters, ferrite#378) takes two lines when it needs them.
#[derive(Clone, Copy, Default)]
pub struct Owner<'a> {
    pub name: &'a [u8],
    pub phone: &'a [u8],
    /// The e-mail's first part and the rest (stored apart), shown as one.
    pub email: &'a [u8],
    pub email_more: &'a [u8],
}

impl Owner<'_> {
    /// The e-mail whole, into `buf`.
    pub fn email<'b>(&self, buf: &'b mut [u8; 48]) -> &'b [u8] {
        let (a, b) = (&self.email[..self.email.len().min(48)], self.email_more);
        let b = &b[..b.len().min(48 - a.len())];
        buf[..a.len()].copy_from_slice(a);
        buf[a.len()..a.len() + b.len()].copy_from_slice(b);
        &buf[..a.len() + b.len()]
    }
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
/// Draw text in fixed brand colours, bypassing Ferrite's theme colour mapping.
fn brand_text(lcd: &mut dyn Panel, x: i32, baseline: i32, s: &[u8], f: &'static crate::font4::Font4, fg: u16) {
    if s.is_empty() { return; }
    // NAME_26 lives in the SPI name-font part on the radio. Resolve an absent or
    // mismatched part to the built-in font, as Gfx::text4 does, before drawing.
    let f = crate::names::usable(f);
    let width = text4_width(s, f);
    let top = baseline - f.ascent as i32;
    let bottom = top + f.line_h as i32;
    let x0 = x.max(0);
    let x1 = (x + width).min(240);
    let y0 = top.max(0);
    let y1 = bottom.min(320);
    if x1 <= x0 || y1 <= y0 { return; }
    let bg = crate::gfx::BLACK;
    let mut lut = [0u16; 16];
    for (a, colour) in lut.iter_mut().enumerate() {
        *colour = blend(bg, fg, a as u8);
    }
    lcd.window(x0, y0, x1 - 1, y1 - 1);
    lcd.text_style(f, fg, bg);
    lcd.text_hint(x0, y0, x1 - 1, y1 - 1, s);
    if lcd.text_only() { return; }
    let mut line = [0u16; 240];
    let mut rle = RleAt::default();
    let n = (x1 - x0) as usize;
    if crate::names::from_part(f) {
        // A part-backed font has no pixel bytes in the MCU image: read glyph
        // rows through the same bounded SPI window used by the normal text path.
        let mut win = crate::font4::Win::default();
        for row in y0..y1 {
            win.rows = (y1 - row) as u16;
            text_row(&mut line[..n], &lut, s, f, x, x0, baseline, row, &mut rle, Some(&mut win));
            lcd.push_buf(&line[..n]);
        }
    } else {
        for row in y0..y1 {
            text_row(&mut line[..n], &lut, s, f, x, x0, baseline, row, &mut rle, None);
            lcd.push_buf(&line[..n]);
        }
    }
}

/// The fixed DX Jungle brand wordmark: jungle green and white on black, independent of the selected UI theme.
fn wordmark(lcd: &mut dyn Panel, dx: &[u8], jungle: &[u8]) {
    let dx_w = text4_width(b"DX", &NAME_26);
    let jungle_w = text4_width(b"Jungle", &NAME_26);
    let gap = 7;
    let x = (240 - dx_w - gap - jungle_w) / 2;
    if !dx.is_empty() {
        brand_text(lcd, x, 112, dx, &NAME_26, crate::gfx::BRAND_GREEN);
    }
    if !jungle.is_empty() {
        brand_text(lcd, x + dx_w + gap, 112, jungle, &NAME_26, crate::gfx::WHITE);
    }
}

/// The complete DX Jungle wordmark, drawn on every splash frame.
#[inline(never)]
fn anim(lcd: &mut dyn Panel, _t: u32) {
    wordmark(lcd, b"DX", b"Jungle");
}

/// The still DX Jungle wordmark on the boot screen.
#[inline(never)]
fn still_logo(lcd: &mut dyn Panel) {
    wordmark(lcd, b"DX", b"Jungle");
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
        lcd.fill(0, 0, 240, 320, crate::gfx::BLACK);
        if let Some(t) = t {
            anim(lcd, t);
        } else {
            still_logo(lcd);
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
    let mut buf = [0u8; 48];
    let email = o.email(&mut buf);
    if !o.phone.is_empty() || !email.is_empty() {
        lcd.fill(12, 113, COL, 1, LINE);
        lcd.text4(12, 137, b"IF FOUND, PLEASE CONTACT", &UI_12, SUB, BG);
        let (e1, e2) = crate::widgets::two_lines(email, &UI_12B, COL);
        let mut y = 155;
        for line in [o.phone, e1, e2].into_iter().filter(|l| !l.is_empty()) {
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
        let owner = Owner { name: b"Alex", phone: b"", email: b"", email_more: b"" };
        let bad = [Check { label: "Flash", value: "", state: State::Fail }];
        let b = info(Some(owner), &bad);
        assert!(!shows_card(&b));
        let mut fb = FrameBuffer::new();
        draw(&mut fb, &b);
        assert!(count(&fb, 276, 298, RED) > 50, "the check's line in red");
        assert!((298..320).flat_map(|y| (0..240).map(move |x| (x, y))).any(|(x, y)| fb.at(x, y) != BG), "any key: continue");
        assert!((70..150).any(|y| (0..240).any(|x| { let p = fb.at(x, y); p != map_bg(BG) && p != 0 })), "DX Jungle wordmark");
    }

    #[test]
    fn wordmark_colours_ignore_every_theme() {
        let ok = [Check { label: "Flash", value: "", state: State::Ok }];
        for theme in 0..=crate::theme::COLOR {
            crate::theme::set(theme);
            let mut fb = FrameBuffer::new();
            draw(&mut fb, &info(None, &ok));
            assert!(count(&fb, 80, 140, crate::gfx::BRAND_GREEN) > 0, "phosphor-green DX in theme {theme}");
            assert!(count(&fb, 80, 140, crate::gfx::WHITE) > 0, "white Jungle in theme {theme}");
        }
        crate::theme::set(crate::theme::DARK);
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
        let b = info(Some(Owner { name: b"Alex", phone: b"", email: b"", email_more: b"" }), &ok);
        assert!(shows_card(&b));
        draw(&mut fb, &b);
        assert_eq!(count(&fb, 113, 114, LINE), 0);
        assert_eq!(count(&fb, 130, 190, TEXT) + count(&fb, 130, 190, SUB), 0, "no contact block");
        draw(&mut fb, &info(Some(Owner { name: b"Alex", phone: b"", email: b"a@example.ca", email_more: b"" }), &ok));
        assert_eq!(count(&fb, 113, 114, LINE), COL as usize, "the rule over the contact block");
        assert!(count(&fb, 150, 170, TEXT) > 50, "the email on the first contact line");
        let mut up = [0u8; 16];
        let n = upper(b"va7fer-9", &mut up);
        assert_eq!(&up[..n], b"VA7FER-9");
    }

    /// The brand wordmark is fixed jungle green and white on black across every UI theme and Colour hue.
    #[test]
    fn jungle_wordmark_is_complete_and_theme_independent() {
        let b = info(None, &[]);
        let mut reference: Option<std::vec::Vec<u16>> = None;
        for theme in [crate::theme::DARK, crate::theme::DAYLIGHT, crate::theme::NIGHT_RED, crate::theme::CYBERPUNK, crate::theme::COLOR] {
            crate::theme::set(theme);
            crate::theme::set_color((theme + 3) % crate::theme::COLORS.len() as u8);
            let mut still = FrameBuffer::new();
            draw(&mut still, &b);
            assert_eq!(still.at(0, 0), crate::gfx::BLACK, "theme {theme}: black background");
            let logo = &still.px[80 * 240..160 * 240];
            if let Some(expected) = &reference {
                assert_eq!(logo, expected.as_slice(), "theme {theme}: logo colours stay fixed");
            } else {
                reference = Some(logo.to_vec());
            }
            for t in [0, 100, 500, ANIM_MS] {
                let mut splash = FrameBuffer::new();
                draw_at(&mut splash, &b, t);
                assert_eq!(logo, &splash.px[80 * 240..160 * 240], "theme {theme}, frame {t}");
            }
        }
        crate::theme::set_color(crate::theme::TERMINAL_GREEN);
        crate::theme::set(crate::theme::DARK);
    }
    /// BOOT-18.4: the owner card isn't animated: a frame draws nothing on it.
    #[test]
    fn the_owner_card_stays_still() {
        let b = info(Some(Owner { name: b"Alex", phone: b"", email: b"", email_more: b"" }), &[]);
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

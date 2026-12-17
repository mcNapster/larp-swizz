//! The settings menu's sheet: a card with a caption and title, a legend of
//! the label colours, tabs in a rail, rows of settings (each name coloured by
//! when a change takes effect, a star for the favourites, and its control at
//! the right end: a bubble for each choice, a switch, a slider or a button),
//! a box describing the row the cursor is on, and the pad's and keyboard's
//! buttons along the bottom. Laid out in units of a 1080-line output and
//! drawn at the output's size; shapes are smoothed by how much of each pixel
//! they cover, text is the host's Segoe UI drawn by GDI. Where each part was
//! drawn is kept ([`Hit`]) so the mouse can point at it.

use super::{Picture, Tone};

/// When a change to a row takes effect: the colour of its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// At once.
    Live,
    /// At once, by the title's frame reset.
    Resets,
    /// At the next start.
    Restart,
    /// Fixed elsewhere (the environment): not changed here.
    Fixed,
    /// Neither (an action, a key binding).
    Plain,
}

/// The control at a row's right end.
#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    None,
    /// A bubble for each choice, the chosen one lit.
    Chips { choices: Vec<String>, at: Option<usize> },
    Switch(bool),
    /// A track filled to `at` (0 to 1) with a knob there, and the value;
    /// with a bubble for the default before it (lit, and no knob, when
    /// `at` is none).
    Slider { at: Option<f32>, text: String, default: Option<String> },
    /// A value as text only, in a tone.
    Text(String, Tone),
    /// An action, drawn as a small button with this word.
    Run(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub label: String,
    pub status: Status,
    pub control: Control,
    /// A star before the name: whether the row is a favourite; none where a
    /// row cannot be one.
    pub favourite: Option<bool>,
}

/// A button of the pad in the footer, with its key on the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    A,
    B,
    X,
    Y,
    /// The shoulders: drawn as two small key caps.
    Shoulders,
    /// No pad button: the keys alone.
    Keys,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub caption: String,
    pub title: String,
    /// Under the title, on the left and on the right.
    pub info: String,
    pub info_right: String,
    /// The search box: what is typed while searching, none otherwise.
    pub search: Option<String>,
    pub tabs: Vec<String>,
    pub tab: usize,
    /// The rows in view, the selected one among them (if any), and where they
    /// stand in the whole list (first shown, total) for the scroll bar.
    pub items: Vec<Item>,
    pub selected: Option<usize>,
    pub editing: bool,
    pub scroll: (usize, usize),
    pub help_title: String,
    pub help: String,
    /// A line under the help box (a refused change, a run's result).
    pub note: String,
    /// The buttons: the pad's, the keys that do the same, what they do.
    pub hints: Vec<(Button, String, String)>,
}

/// What the mouse can point at, with the part's place in units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// The heading, by which the sheet is moved.
    Drag,
    Tab(usize),
    /// A row in view, by its place among them.
    Row(usize),
    Chip(usize, usize),
    /// A row's slider, from `x0` to `x1` units across.
    Slider(usize, f32, f32),
    Switch(usize),
    Run(usize),
    Star(usize),
    /// The scroll bar's track, from `y0` to `y1` units down.
    Scroll(f32, f32),
    /// The tabs' arrows: back or on.
    TabStep(isize),
    /// The search box.
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub rect: [f32; 4],
    pub target: Target,
}

/// Rows shown at once.
pub const VISIBLE: usize = 11;

// The layout in units of a 1080-line output.
const W: f32 = 880.0;
const PAD: f32 = 28.0;
const TABS_Y: f32 = 104.0;
const TABS_H: f32 = 40.0;
const ROWS_Y: f32 = 156.0;
const ROW_H: f32 = 46.0;
const HELP_H: f32 = 96.0;
const NOTE_H: f32 = 24.0;
const FOOT_H: f32 = 40.0;

fn sheet_h() -> f32 {
    ROWS_Y + VISIBLE as f32 * ROW_H + 12.0 + HELP_H + NOTE_H + FOOT_H + 10.0
}

/// The colours (Larp Swizz's green).
mod ink {
    pub const BACK: [u8; 3] = [11, 14, 11];
    pub const RAIL: [u8; 3] = [18, 23, 18];
    pub const FIELD: [u8; 3] = [27, 35, 27];
    pub const CHIP: [u8; 3] = [22, 29, 22];
    pub const LINE: [u8; 3] = [46, 64, 42];
    pub const RULE: [u8; 3] = [28, 36, 27];
    pub const TEXT: [u8; 3] = [232, 242, 228];
    pub const WHITE: [u8; 3] = [255, 255, 255];
    pub const DIM: [u8; 3] = [138, 158, 132];
    pub const ACCENT: [u8; 3] = [16, 124, 16];
    pub const ACCENT_HI: [u8; 3] = [52, 160, 28];
    pub const LIME: [u8; 3] = [158, 232, 20];
    pub const LIVE: [u8; 3] = [246, 226, 120];
    pub const BLUE: [u8; 3] = [104, 172, 255];
    pub const RESTART: [u8; 3] = [240, 84, 84];
    pub const ORANGE: [u8; 3] = [255, 170, 60];
    pub const RED: [u8; 3] = [240, 90, 100];
    pub const YELLOW: [u8; 3] = [250, 200, 60];
    pub const KNOB_OFF: [u8; 3] = [196, 208, 192];
    pub const STAR: [u8; 3] = [250, 204, 60];
}

fn status_ink(s: Status) -> [u8; 3] {
    match s {
        Status::Live => ink::LIVE,
        Status::Resets => ink::BLUE,
        Status::Restart => ink::RESTART,
        Status::Fixed => ink::ORANGE,
        Status::Plain => ink::TEXT,
    }
}

fn tone_ink(t: Tone) -> [u8; 3] {
    match t {
        Tone::Heading => ink::WHITE,
        Tone::Text | Tone::Value => ink::TEXT,
        Tone::Dim => ink::DIM,
        Tone::Fixed | Tone::Later => ink::ORANGE,
        Tone::Now => ink::LIME,
        Tone::Rgb(c) => c,
    }
}

/// The sheet's size in units.
pub fn size() -> (f32, f32) {
    (W, sheet_h())
}

/// The scale the sheet is drawn at on an output of `width` x `height`: one
/// for each 1080 lines, smaller where it would not fit, in eighths so that
/// its edges fall the same from one drawing to the next. None if it does
/// not fit at half size.
pub(super) fn scale(width: u32, height: u32) -> Option<f32> {
    let mut s = (height as f32 / 1080.0).max(0.5);
    s = s.min(width as f32 * 0.96 / W).min(height as f32 * 0.96 / sheet_h());
    let s = (s * 8.0).floor() / 8.0;
    (s >= 0.5).then_some(s)
}

/// The pixels being drawn on.
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
    s: f32,
}

impl Canvas {
    fn blend(&mut self, x: usize, y: usize, c: [u8; 3], a: f32) {
        if x >= self.w || y >= self.h || a <= 0.0 {
            return;
        }
        let p = &mut self.px[y * self.w + x];
        let a = a.min(1.0);
        *p = std::array::from_fn(|i| (f32::from(p[i]) + (f32::from(c[i]) - f32::from(p[i])) * a).round() as u8);
    }

    /// A rectangle with corners of radius `r`, in units, smoothed.
    fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: [u8; 3]) {
        let s = self.s;
        let (x0, y0, x1, y1) = (x * s, y * s, (x + w) * s, (y + h) * s);
        let r = (r * s).min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (hx, hy) = ((x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
        for py in (y0.floor().max(0.0) as usize)..(y1.ceil().max(0.0) as usize).min(self.h) {
            for px in (x0.floor().max(0.0) as usize)..(x1.ceil().max(0.0) as usize).min(self.w) {
                let (qx, qy) = (((px as f32 + 0.5) - cx).abs() - hx, ((py as f32 + 0.5) - cy).abs() - hy);
                let outside = (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - r;
                self.blend(px, py, c, 0.5 - outside);
            }
        }
    }

    /// The outline of a rounded rectangle, `t` units thick.
    fn round_frame(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, t: f32, c: [u8; 3], inside: [u8; 3]) {
        self.round_rect(x, y, w, h, r, c);
        self.round_rect(x + t, y + t, w - 2.0 * t, h - 2.0 * t, (r - t).max(0.0), inside);
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, c: [u8; 3]) {
        self.round_rect(cx - r, cy - r, 2.0 * r, 2.0 * r, r, c);
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: [u8; 3]) {
        self.round_rect(x, y, w, h, 0.0, c);
    }

    /// A five-pointed star centred at (cx, cy), `r` units to its points;
    /// only its outline when `hollow` gives the colour inside it.
    fn star(&mut self, cx: f32, cy: f32, r: f32, c: [u8; 3], hollow: Option<[u8; 3]>) {
        let points = |r: f32| -> Vec<(f32, f32)> {
            (0..10)
                .map(|k| {
                    let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
                    let d = if k % 2 == 0 { r } else { r * 0.45 };
                    (cx + d * a.cos(), cy + d * a.sin())
                })
                .collect()
        };
        self.polygon(&points(r), c);
        if let Some(inside) = hollow {
            self.polygon(&points(r - 1.6), inside);
        }
    }

    /// A polygon (units), each pixel covered by how many of its 16 samples
    /// fall inside.
    fn polygon(&mut self, pts: &[(f32, f32)], c: [u8; 3]) {
        let s = self.s;
        let p: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| (x * s, y * s)).collect();
        let (x0, x1) = p.iter().fold((f32::MAX, f32::MIN), |(a, b), &(x, _)| (a.min(x), b.max(x)));
        let (y0, y1) = p.iter().fold((f32::MAX, f32::MIN), |(a, b), &(_, y)| (a.min(y), b.max(y)));
        let inside = |x: f32, y: f32| {
            let mut odd = false;
            let mut j = p.len() - 1;
            for i in 0..p.len() {
                let (xi, yi) = p[i];
                let (xj, yj) = p[j];
                if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                    odd = !odd;
                }
                j = i;
            }
            odd
        };
        for py in (y0.floor().max(0.0) as usize)..(y1.ceil() as usize).min(self.h) {
            for px in (x0.floor().max(0.0) as usize)..(x1.ceil() as usize).min(self.w) {
                let mut n = 0;
                for sy in 0..4 {
                    for sx in 0..4 {
                        if inside(px as f32 + (sx as f32 + 0.5) / 4.0, py as f32 + (sy as f32 + 0.5) / 4.0) {
                            n += 1;
                        }
                    }
                }
                self.blend(px, py, c, n as f32 / 16.0);
            }
        }
    }

    /// A triangle pointing left (`dir` -1) or right (1), centred at (cx, cy).
    fn arrow(&mut self, cx: f32, cy: f32, size: f32, dir: f32, c: [u8; 3]) {
        let s = self.s;
        let (cx, cy, half) = (cx * s, cy * s, size * s / 2.0);
        for py in ((cy - half).floor().max(0.0) as usize)..((cy + half).ceil() as usize).min(self.h) {
            for sub in 0..4 {
                let y = py as f32 + (sub as f32 + 0.5) / 4.0;
                let reach = half * 0.9 * (1.0 - (y - cy).abs() / half);
                if reach <= 0.0 {
                    continue;
                }
                // From the tip (cx + dir * reach/... ) back to the base.
                let (tip, base) = (cx + dir * half * 0.45, cx - dir * half * 0.45);
                let edge = base + dir * (reach / (half * 0.9)) * (tip - base).abs();
                let (a, b) = if dir > 0.0 { (base, edge) } else { (edge, base) };
                for px in (a.floor().max(0.0) as usize)..(b.ceil() as usize).min(self.w) {
                    let cover = ((px as f32 + 1.0).min(b) - (px as f32).max(a)).clamp(0.0, 1.0);
                    self.blend(px, py, c, cover / 4.0);
                }
            }
        }
    }
}

/// Text through GDI: the host's face at a size, drawn white on black into a
/// bitmap and laid over the canvas by its coverage.
mod text {
    use windows::Win32::Foundation::{COLORREF, RECT};
    use windows::Win32::Graphics::Gdi::*;
    use windows::core::w;

    pub struct Ink {
        dc: HDC,
    }

    #[derive(Clone, Copy)]
    pub struct Font {
        pub px: f32,
        pub weight: u32,
    }

    pub const REGULAR: u32 = 400;
    pub const SEMIBOLD: u32 = 600;
    pub const BOLD: u32 = 700;

    pub struct Mask {
        pub w: usize,
        pub h: usize,
        pub a: Vec<u8>,
    }

    impl Ink {
        pub fn new() -> Option<Ink> {
            // SAFETY: a memory device context of the screen's kind.
            let dc = unsafe { CreateCompatibleDC(None) };
            (!dc.is_invalid()).then_some(Ink { dc })
        }

        fn font(&self, f: Font, s: f32) -> HFONT {
            // SAFETY: plain GDI; the name is a static wide string.
            unsafe {
                CreateFontW(
                    -((f.px * s).round().max(6.0) as i32),
                    0,
                    0,
                    0,
                    f.weight as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    ANTIALIASED_QUALITY,
                    0,
                    if f.weight >= SEMIBOLD { w!("Segoe UI Semibold") } else { w!("Segoe UI") },
                )
            }
        }

        /// `text` measured and drawn: on one line, or wrapped into `wrap`
        /// pixels; at most `max_w` pixels wide and `max_h` high (an ellipsis
        /// where a single line is cut).
        pub fn draw(&self, text: &str, f: Font, s: f32, wrap: Option<i32>, max_w: i32, max_h: i32) -> Option<Mask> {
            if text.is_empty() || max_w <= 0 || max_h <= 0 {
                return None;
            }
            let mut wide: Vec<u16> = text.encode_utf16().collect();
            let font = self.font(f, s);
            if font.is_invalid() {
                return None;
            }
            let flags = DT_NOPREFIX
                | match wrap {
                    Some(_) => DT_WORDBREAK | DT_EDITCONTROL,
                    None => DT_SINGLELINE | DT_END_ELLIPSIS,
                };
            // SAFETY: GDI on our own device context and bitmap; the bitmap's
            // bits are read once GDI has flushed, and everything made here
            // is deleted before returning.
            unsafe {
                let old_font = SelectObject(self.dc, font.into());
                let mut r = RECT { left: 0, top: 0, right: wrap.unwrap_or(max_w).min(max_w), bottom: max_h };
                let mut measure = wide.clone();
                DrawTextW(self.dc, &mut measure, &mut r, flags | DT_CALCRECT);
                let (w, h) = ((r.right.min(max_w)).max(1) as usize, (r.bottom.min(max_h)).max(1) as usize);
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w as i32,
                        biHeight: -(h as i32),
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits = std::ptr::null_mut();
                let Ok(bitmap) = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                    SelectObject(self.dc, old_font);
                    let _ = DeleteObject(font.into());
                    return None;
                };
                let old_bitmap = SelectObject(self.dc, bitmap.into());
                SetBkMode(self.dc, TRANSPARENT);
                SetTextColor(self.dc, COLORREF(0x00FF_FFFF));
                let mut box_ = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
                DrawTextW(self.dc, &mut wide, &mut box_, flags);
                let _ = GdiFlush();
                let pixels = std::slice::from_raw_parts(bits as *const u32, w * h);
                let a = pixels.iter().map(|p| ((p >> 8) & 0xFF) as u8).collect();
                SelectObject(self.dc, old_bitmap);
                SelectObject(self.dc, old_font);
                let _ = DeleteObject(bitmap.into());
                let _ = DeleteObject(font.into());
                Some(Mask { w, h, a })
            }
        }

        /// A single line's width in pixels.
        pub fn width(&self, text: &str, f: Font, s: f32) -> i32 {
            self.draw(text, f, s, None, 4096, 1024).map_or(0, |m| m.w as i32)
        }
    }

    impl Drop for Ink {
        fn drop(&mut self) {
            // SAFETY: ours, made in `new`.
            unsafe {
                let _ = DeleteDC(self.dc);
            }
        }
    }
}

use text::{BOLD, Font, Ink, REGULAR, SEMIBOLD};

const CAPTION: Font = Font { px: 12.0, weight: SEMIBOLD };
const TITLE: Font = Font { px: 30.0, weight: SEMIBOLD };
const INFO: Font = Font { px: 14.0, weight: REGULAR };
const TAB: Font = Font { px: 15.0, weight: SEMIBOLD };
const LABEL: Font = Font { px: 16.5, weight: SEMIBOLD };
const LEGEND: Font = Font { px: 13.0, weight: SEMIBOLD };
const CHIP: Font = Font { px: 14.0, weight: SEMIBOLD };
const VALUE: Font = Font { px: 15.5, weight: SEMIBOLD };
const HELP_TITLE: Font = Font { px: 15.5, weight: SEMIBOLD };
const HELP: Font = Font { px: 14.0, weight: REGULAR };
const HINT: Font = Font { px: 14.0, weight: REGULAR };
const KEY: Font = Font { px: 12.0, weight: BOLD };

enum Align {
    Left,
    Right,
    Center,
}

/// Draws `text` with its top at `y` (units), from `x` (or ending at it, or
/// centred on it), at most `max_w` units wide; returns its width in units.
#[allow(clippy::too_many_arguments)]
fn put(c: &mut Canvas, ink: &Ink, text: &str, f: Font, x: f32, y: f32, align: Align, max_w: f32, colour: [u8; 3]) -> f32 {
    let s = c.s;
    let Some(m) = ink.draw(text, f, s, None, (max_w * s) as i32, (f.px * 2.0 * s) as i32) else { return 0.0 };
    let left = match align {
        Align::Left => x * s,
        Align::Right => x * s - m.w as f32,
        Align::Center => x * s - m.w as f32 / 2.0,
    }
    .round()
    .max(0.0) as usize;
    let top = (y * s).round().max(0.0) as usize;
    for row in 0..m.h {
        for col in 0..m.w {
            let a = m.a[row * m.w + col];
            if a != 0 {
                c.blend(left + col, top + row, colour, f32::from(a) / 255.0);
            }
        }
    }
    m.w as f32 / s
}

/// Wrapped text in a box `w` x `h` units at (x, y).
#[allow(clippy::too_many_arguments)]
fn put_wrapped(c: &mut Canvas, ink: &Ink, text: &str, f: Font, x: f32, y: f32, w: f32, h: f32, colour: [u8; 3]) {
    let s = c.s;
    let Some(m) = ink.draw(text, f, s, Some((w * s) as i32), (w * s) as i32, (h * s) as i32) else { return };
    let (left, top) = ((x * s).round() as usize, (y * s).round() as usize);
    for row in 0..m.h {
        for col in 0..m.w {
            let a = m.a[row * m.w + col];
            if a != 0 {
                c.blend(left + col, top + row, colour, f32::from(a) / 255.0);
            }
        }
    }
}

/// A key cap with `text` at `x`, centred on `cy`; returns its width.
fn keycap(c: &mut Canvas, ink: &Ink, text: &str, x: f32, cy: f32) -> f32 {
    let w = (ink.width(text, KEY, c.s) as f32 / c.s + 14.0).max(24.0);
    c.round_frame(x, cy - 11.0, w, 22.0, 6.0, 1.0, ink::LINE, ink::FIELD);
    put(c, ink, text, KEY, x + w / 2.0, cy - 8.0, Align::Center, w, ink::TEXT);
    w
}

/// The sheet drawn at scale `s`, and where its parts are.
pub(super) fn raster(sheet: &Sheet, s: f32) -> (Picture, Vec<Hit>) {
    let (width, height) = ((W * s).round() as usize, (sheet_h() * s).round() as usize);
    let mut c = Canvas { w: width, h: height, px: vec![ink::BACK; width * height], s };
    let mut hits = Vec::new();
    fn hit(hits: &mut Vec<Hit>, x: f32, y: f32, w: f32, h: f32, target: Target) {
        hits.push(Hit { rect: [x, y, x + w, y + h], target });
    }
    let Some(ink) = Ink::new() else {
        return (Picture { width: width as u32, height: height as u32, pixels: c.px }, hits);
    };
    let right = W - PAD;
    // The frame and a lit line along the top.
    c.rect(0.0, 0.0, W, 1.0, ink::LINE);
    c.rect(0.0, sheet_h() - 1.0, W, 1.0, ink::LINE);
    c.rect(0.0, 0.0, 1.0, sheet_h(), ink::LINE);
    c.rect(W - 1.0, 0.0, 1.0, sheet_h(), ink::LINE);
    c.rect(1.0, 0.0, W - 2.0, 2.0, ink::ACCENT);
    hit(&mut hits, 0.0, 0.0, W, TABS_Y - 4.0, Target::Drag);

    // Caption, title, the legend of the names' colours.
    put(&mut c, &ink, &sheet.caption, CAPTION, PAD, 20.0, Align::Left, 300.0, ink::LIME);
    put(&mut c, &ink, &sheet.title, TITLE, PAD - 1.0, 34.0, Align::Left, 360.0, ink::WHITE);
    let mut x = right;
    for (text, colour) in [("Restart required", ink::RESTART), ("Frame reset", ink::BLUE), ("Live", ink::LIVE)] {
        let w = put(&mut c, &ink, text, LEGEND, x, 44.0, Align::Right, 200.0, colour);
        c.circle(x - w - 9.0, 53.0, 4.0, colour);
        x -= w + 30.0;
    }
    // The search box at the right of the line under the title.
    let (box_w, box_y, box_h) = (230.0, 69.0, 30.0);
    let box_x = right - box_w;
    match &sheet.search {
        Some(query) => {
            c.round_frame(box_x, box_y, box_w, box_h, box_h / 2.0, 1.5, ink::LIME, ink::FIELD);
            let w = put(&mut c, &ink, query, INFO, box_x + 30.0, box_y + 6.0, Align::Left, box_w - 44.0, ink::WHITE);
            c.rect(box_x + 31.0 + w, box_y + 7.0, 1.5, box_h - 14.0, ink::LIME);
        }
        None => {
            c.round_frame(box_x, box_y, box_w, box_h, box_h / 2.0, 1.0, ink::LINE, ink::RAIL);
            put(&mut c, &ink, "Search", INFO, box_x + 30.0, box_y + 6.0, Align::Left, box_w - 70.0, ink::DIM);
            keycap(&mut c, &ink, "/", right - 32.0, box_y + box_h / 2.0);
        }
    }
    // A magnifier.
    c.circle(box_x + 15.0, box_y + 13.0, 6.0, ink::DIM);
    c.circle(box_x + 15.0, box_y + 13.0, 4.3, if sheet.search.is_some() { ink::FIELD } else { ink::RAIL });
    c.round_rect(box_x + 18.5, box_y + 17.0, 5.5, 2.4, 1.2, ink::DIM);
    hit(&mut hits, box_x, box_y, box_w, box_h, Target::Search);
    let info_right_w = put(&mut c, &ink, &sheet.info_right, INFO, box_x - 14.0, 76.0, Align::Right, 120.0, ink::TEXT);
    put(&mut c, &ink, &sheet.info, INFO, PAD, 76.0, Align::Left, box_x - 14.0 - PAD - info_right_w - 16.0, ink::DIM);

    // Tabs: those that fit, the current one among them, in a rail.
    let widths: Vec<f32> = sheet.tabs.iter().map(|t| ink.width(t, TAB, s) as f32 / s + 26.0).collect();
    let room = right - PAD - 12.0 - 40.0;
    // The tabs shown are those around the current one (the first while none is: searching).
    let anchor = if sheet.tab < widths.len() { sheet.tab } else { 0 };
    let (mut first, mut last) = (anchor, anchor);
    let mut used = widths.get(anchor).copied().unwrap_or(0.0);
    loop {
        let mut grew = false;
        if last + 1 < widths.len() && used + widths[last + 1] <= room {
            last += 1;
            used += widths[last];
            grew = true;
        }
        if first > 0 && used + widths[first - 1] <= room {
            first -= 1;
            used += widths[first];
            grew = true;
        }
        if !grew {
            break;
        }
    }
    c.round_rect(PAD - 6.0, TABS_Y, right - PAD + 12.0, TABS_H, TABS_H / 2.0, ink::RAIL);
    let mut x = PAD + 2.0;
    if first > 0 {
        c.arrow(x + 6.0, TABS_Y + TABS_H / 2.0, 10.0, -1.0, ink::DIM);
        hit(&mut hits, x - 6.0, TABS_Y, 22.0, TABS_H, Target::TabStep(-1));
        x += 16.0;
    }
    if !sheet.tabs.is_empty() {
        for i in first..=last.min(widths.len() - 1) {
            let w = widths[i];
            if i == sheet.tab {
                c.round_rect(x, TABS_Y + 4.0, w, TABS_H - 8.0, (TABS_H - 8.0) / 2.0, ink::FIELD);
                c.round_rect(x + w / 2.0 - 15.0, TABS_Y + TABS_H - 9.0, 30.0, 3.0, 1.5, ink::LIME);
            }
            put(&mut c, &ink, &sheet.tabs[i], TAB, x + w / 2.0, TABS_Y + 10.0, Align::Center, w, if i == sheet.tab { ink::WHITE } else { ink::DIM });
            hit(&mut hits, x, TABS_Y, w, TABS_H, Target::Tab(i));
            x += w;
        }
    }
    if last + 1 < sheet.tabs.len() {
        c.arrow(x + 8.0, TABS_Y + TABS_H / 2.0, 10.0, 1.0, ink::DIM);
        hit(&mut hits, x - 2.0, TABS_Y, 24.0, TABS_H, Target::TabStep(1));
    }

    // The rows.
    for (n, item) in sheet.items.iter().enumerate() {
        let y = ROWS_Y + n as f32 * ROW_H;
        let cy = y + ROW_H / 2.0;
        let selected = sheet.selected == Some(n);
        if selected {
            c.round_rect(PAD - 12.0, y + 2.0, right - PAD + 24.0, ROW_H - 4.0, 12.0, ink::FIELD);
            c.round_rect(PAD - 12.0, y + 11.0, 3.0, ROW_H - 22.0, 1.5, ink::LIME);
        } else if n + 1 < sheet.items.len() && sheet.selected != Some(n + 1) {
            c.rect(PAD, y + ROW_H - 1.0, right - PAD, 1.0, ink::RULE);
        }
        hit(&mut hits, PAD - 12.0, y, right - PAD + 24.0, ROW_H, Target::Row(n));
        let mut label_x = PAD;
        if let Some(on) = item.favourite {
            c.star(PAD + 8.0, cy, 8.5, if on { ink::STAR } else { ink::DIM }, (!on).then_some(if selected { ink::FIELD } else { ink::BACK }));
            hit(&mut hits, PAD - 4.0, y, 26.0, ROW_H, Target::Star(n));
            label_x += 24.0;
        }
        let label_w = ink.width(&item.label, LABEL, s) as f32 / s;
        let room = right - label_x - label_w.min(300.0) - 20.0;
        let used = control(&mut c, &ink, &item.control, right, cy, selected, selected && sheet.editing, room, n, &mut hits);
        put(&mut c, &ink, &item.label, LABEL, label_x, cy - 11.5, Align::Left, right - label_x - used - 16.0, status_ink(item.status));
    }
    // The scroll bar, when not all rows show.
    let (first_shown, total) = sheet.scroll;
    if total > VISIBLE {
        let track = VISIBLE as f32 * ROW_H - 8.0;
        let bar = (track * VISIBLE as f32 / total as f32).max(24.0);
        let at = (track - bar) * first_shown as f32 / (total - VISIBLE) as f32;
        c.round_rect(W - 11.0, ROWS_Y + 4.0, 4.0, track, 2.0, ink::RULE);
        c.round_rect(W - 11.0, ROWS_Y + 4.0 + at, 4.0, bar, 2.0, ink::LINE);
        hits.push(Hit { rect: [W - 18.0, ROWS_Y, W, ROWS_Y + track + 8.0], target: Target::Scroll(ROWS_Y + 4.0, ROWS_Y + 4.0 + track) });
    }

    // The help box, the note, the buttons.
    let help_y = ROWS_Y + VISIBLE as f32 * ROW_H + 12.0;
    c.round_frame(PAD - 12.0, help_y, right - PAD + 24.0, HELP_H, 12.0, 1.0, ink::LINE, ink::RAIL);
    put(&mut c, &ink, &sheet.help_title, HELP_TITLE, PAD, help_y + 9.0, Align::Left, right - PAD, ink::TEXT);
    put_wrapped(&mut c, &ink, &sheet.help, HELP, PAD, help_y + 32.0, right - PAD, HELP_H - 36.0, ink::DIM);
    let note_y = help_y + HELP_H + 4.0;
    put(&mut c, &ink, &sheet.note, HELP, PAD, note_y, Align::Left, right - PAD, ink::ORANGE);
    let foot_y = note_y + NOTE_H + 4.0;
    c.rect(PAD - 12.0, foot_y - 6.0, right - PAD + 24.0, 1.0, ink::RULE);
    let mut x = PAD;
    let cy = foot_y + 14.0;
    for (button, keys, text) in &sheet.hints {
        match button {
            Button::Shoulders => {
                for k in ["LB", "RB"] {
                    x += keycap(&mut c, &ink, k, x, cy) + 4.0;
                }
            }
            Button::Keys => {}
            b => {
                let (colour, letter) = match b {
                    Button::A => (ink::ACCENT_HI, "A"),
                    Button::B => (ink::RED, "B"),
                    Button::X => (ink::BLUE, "X"),
                    _ => (ink::YELLOW, "Y"),
                };
                c.circle(x + 11.0, cy, 11.0, colour);
                put(&mut c, &ink, letter, KEY, x + 11.0, cy - 8.0, Align::Center, 22.0, ink::BACK);
                x += 26.0;
            }
        }
        for k in keys.split(' ').filter(|k| !k.is_empty()) {
            x += keycap(&mut c, &ink, k, x, cy) + 4.0;
        }
        x += put(&mut c, &ink, text, HINT, x + 3.0, cy - 10.0, Align::Left, W - x - PAD, ink::DIM) + 22.0;
    }
    (Picture { width: width as u32, height: height as u32, pixels: c.px }, hits)
}

/// Draws a row's control against `right`, centred on `cy`, in at most
/// `room` units; returns its width in units.
#[allow(clippy::too_many_arguments)]
fn control(
    c: &mut Canvas,
    ink: &Ink,
    control: &Control,
    right: f32,
    cy: f32,
    selected: bool,
    editing: bool,
    room: f32,
    row: usize,
    hits: &mut Vec<Hit>,
) -> f32 {
    let s = c.s;
    match control {
        Control::None => 0.0,
        Control::Chips { choices, at } => {
            let gap = 6.0;
            let widths: Vec<f32> = choices.iter().map(|t| ink.width(t, CHIP, s) as f32 / s + 24.0).collect();
            // The chips that fit, the chosen one among them.
            let n = choices.len();
            let pick = at.unwrap_or(0).min(n.saturating_sub(1));
            let (mut first, mut last) = (pick, pick);
            let mut used = widths.get(pick).copied().unwrap_or(0.0);
            let arrows = 2.0 * 18.0;
            loop {
                let mut grew = false;
                if last + 1 < n && used + gap + widths[last + 1] <= room - arrows {
                    last += 1;
                    used += gap + widths[last];
                    grew = true;
                }
                if first > 0 && used + gap + widths[first - 1] <= room - arrows {
                    first -= 1;
                    used += gap + widths[first];
                    grew = true;
                }
                if !grew {
                    break;
                }
            }
            let mut x = right - used;
            if last + 1 < n {
                c.arrow(right - 6.0, cy, 11.0, 1.0, ink::DIM);
                x -= 18.0;
            }
            let start = x;
            for i in first..=last.min(n.saturating_sub(1)) {
                if n == 0 {
                    break;
                }
                let w = widths[i];
                let on = *at == Some(i);
                let h = 28.0;
                if on {
                    c.round_rect(x, cy - h / 2.0, w, h, h / 2.0, if selected { ink::ACCENT_HI } else { ink::ACCENT });
                } else {
                    c.round_frame(x, cy - h / 2.0, w, h, h / 2.0, 1.0, if selected { ink::LINE } else { ink::RULE }, ink::CHIP);
                }
                put(c, ink, &choices[i], CHIP, x + w / 2.0, cy - 10.0, Align::Center, w, if on { ink::WHITE } else if editing { ink::LIME } else { ink::DIM });
                hits.push(Hit { rect: [x, cy - h / 2.0, x + w, cy + h / 2.0], target: Target::Chip(row, i) });
                x += w + gap;
            }
            if first > 0 {
                c.arrow(start - 12.0, cy, 11.0, -1.0, ink::DIM);
                return right - start + 18.0;
            }
            right - start
        }
        Control::Switch(on) => {
            let (w, h) = (48.0, 26.0);
            let x = right - w;
            if *on {
                c.round_rect(x, cy - h / 2.0, w, h, h / 2.0, if selected { ink::ACCENT_HI } else { ink::ACCENT });
                c.circle(x + w - h / 2.0, cy, h / 2.0 - 4.0, ink::WHITE);
            } else {
                c.round_frame(x, cy - h / 2.0, w, h, h / 2.0, 1.5, if selected { ink::LIME } else { ink::LINE }, ink::FIELD);
                c.circle(x + h / 2.0, cy, h / 2.0 - 5.0, ink::KNOB_OFF);
            }
            hits.push(Hit { rect: [x - 6.0, cy - h / 2.0 - 4.0, right, cy + h / 2.0 + 4.0], target: Target::Switch(row) });
            w
        }
        Control::Slider { at, text, default } => {
            let value_w = 56.0;
            let track_w = 200.0;
            put(c, ink, text, VALUE, right, cy - 11.0, Align::Right, value_w, if editing { ink::LIME } else { ink::TEXT });
            let x = right - value_w - 14.0 - track_w;
            c.round_rect(x, cy - 2.5, track_w, 5.0, 2.5, ink::LINE);
            if let Some(at) = at {
                let at = at.clamp(0.0, 1.0);
                if at > 0.0 {
                    c.round_rect(x, cy - 2.5, track_w * at, 5.0, 2.5, if selected { ink::LIME } else { ink::ACCENT_HI });
                }
                let kx = x + track_w * at;
                if selected {
                    c.circle(kx, cy, 11.0, ink::ACCENT);
                }
                c.circle(kx, cy, 8.0, ink::WHITE);
            }
            hits.push(Hit { rect: [x - 10.0, cy - 16.0, x + track_w + 10.0, cy + 16.0], target: Target::Slider(row, x, x + track_w) });
            let mut used = value_w + 14.0 + track_w + 8.0;
            if let Some(label) = default {
                let w = ink.width(label, CHIP, s) as f32 / s + 24.0;
                let cx = x - 22.0 - w;
                let h = 28.0;
                if at.is_none() {
                    c.round_rect(cx, cy - h / 2.0, w, h, h / 2.0, if selected { ink::ACCENT_HI } else { ink::ACCENT });
                } else {
                    c.round_frame(cx, cy - h / 2.0, w, h, h / 2.0, 1.0, if selected { ink::LINE } else { ink::RULE }, ink::CHIP);
                }
                put(c, ink, label, CHIP, cx + w / 2.0, cy - 10.0, Align::Center, w, if at.is_none() { ink::WHITE } else { ink::DIM });
                hits.push(Hit { rect: [cx, cy - h / 2.0, cx + w, cy + h / 2.0], target: Target::Chip(row, 0) });
                used += w + 22.0;
            }
            used
        }
        Control::Text(text, tone) => put(c, ink, text, VALUE, right, cy - 11.0, Align::Right, room.max(60.0), tone_ink(*tone)),
        Control::Run(word) => {
            let w = ink.width(word, VALUE, s) as f32 / s + 28.0;
            c.round_frame(right - w, cy - 15.0, w, 30.0, 15.0, 1.2, if selected { ink::LIME } else { ink::LINE }, if selected { ink::FIELD } else { ink::BACK });
            put(c, ink, word, VALUE, right - w / 2.0, cy - 11.0, Align::Center, w, ink::TEXT);
            hits.push(Hit { rect: [right - w, cy - 15.0, right, cy + 15.0], target: Target::Run(row) });
            w
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a sample sheet to `LARP_SHEET_PPM` (a look at the layout; run by
    /// hand on Windows: `cargo test -p larp-gpu sheet_sample -- --ignored`).
    #[test]
    #[ignore]
    fn sheet_sample() {
        let chips = |c: &[&str], at: usize| Control::Chips { choices: c.iter().map(|t| (*t).to_owned()).collect(), at: Some(at) };
        let item = |label: &str, status: Status, control: Control, fav: Option<bool>| Item { label: label.to_owned(), status, control, favourite: fav };
        let sheet = Sheet {
            caption: "LARP SWIZZ SETTINGS".into(),
            title: "Favorites".into(),
            info: "Your favorite settings: X or F adds or removes the one under the cursor.".into(),
            info_right: "3 / 10".into(),
            search: None,
            tabs: ["Favorites", "Picture", "Perf", "Player", "Vehicle", "Screen", "World", "Controls", "Share", "Untested"].map(String::from).to_vec(),
            tab: 0,
            items: vec![
                item("UPSCALER", Status::Resets, chips(&["default", "off", "fsr", "dlss", "dlss-rr"], 4), Some(true)),
                item("UPSCALER MODE", Status::Resets, chips(&["default", "quality", "balanced", "performance", "ultra perf", "dlaa"], 2), Some(true)),
                item("FRAME GENERATION", Status::Live, chips(&["default", "off", "2x", "3x", "4x", "5x", "6x"], 3), Some(true)),
                item("NVIDIA REFLEX", Status::Live, chips(&["default", "off", "on", "boost"], 3), Some(true)),
                item("FRAME-RATE CAP", Status::Live, chips(&["default", "off", "30", "40", "60", "120"], 4), Some(true)),
                item("UPSCALER SHARPENING", Status::Live, Control::Slider { at: Some(1.0), text: "1".into(), default: Some("default 0.5".into()) }, Some(true)),
                item("EXPOSURE (EV)", Status::Live, Control::Slider { at: None, text: String::new(), default: Some("default 0".into()) }, Some(true)),
                item("TEXTURE DETAIL", Status::Live, chips(&["default", "low", "full"], 2), Some(true)),
                item("MOTION BLUR", Status::Resets, Control::Switch(true), Some(true)),
                item("HDR", Status::Restart, Control::Switch(true), Some(false)),
                item("SAVE GAME NOW", Status::Plain, Control::Run("Run".into()), None),
            ],
            selected: Some(2),
            editing: false,
            scroll: (0, 12),
            help_title: "Frame generation".into(),
            help: "Frames made between the game's own: 2x, 3x or 4x the frame rate. Smoother motion, a little more delay.".into(),
            note: "This run: 3x.".into(),
            hints: vec![
                (Button::A, "Enter".into(), "Change".into()),
                (Button::B, "Esc".into(), "Close".into()),
                (Button::X, "F".into(), "Favorite".into()),
                (Button::Shoulders, "Tab".into(), "Tabs".into()),
            ],
        };
        let s = scale(3440, 1440).expect("fits");
        let (p, hits) = raster(&sheet, s);
        assert!(hits.iter().any(|h| matches!(h.target, Target::Chip(2, 3))));
        let mut out = format!("P6\n{} {}\n255\n", p.width, p.height).into_bytes();
        for px in &p.pixels {
            out.extend_from_slice(px);
        }
        std::fs::write(std::env::var("LARP_SHEET_PPM").unwrap_or_else(|_| "sheet.ppm".into()), out).unwrap();
    }
}

//! Draws the window's content: shapes through GDI+ (smooth edges), text through GDI
//! (ClearType), with hand-written declarations, no crates. Sizes are in 96-DPI pixels, scaled.

#![allow(clippy::upper_case_acronyms)]

use std::ffi::c_void;

use crate::game::tasks::{CELL, Rarity};
use crate::game::trucks::Kind;
use crate::ui::graph::{GraphLine, GraphScreen};
use crate::ui::ranking::{MAX_PLAYERS, RankingScreen};
use crate::ui::season::{MAX_SERVERS, SeasonScreen};
use crate::ui::status::{DAY_NAMES, Day, Mark, Screen};
use crate::ui::tasks::{MAX_LINES, ScannedRun, TasksScreen, line_name};
use crate::ui::trucks::{POWER_MAX, POWER_STEP, TrucksScreen, kind_name, power_label, power_text};

pub type HANDLE = *mut c_void;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PointF {
    x: f32,
    y: f32,
}

#[repr(C)]
struct GdiplusStartupInput {
    version: u32,
    debug_callback: *const c_void,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> i32;
    fn GdipCreateFromHDC(hdc: HANDLE, graphics: *mut HANDLE) -> i32;
    fn GdipDeleteGraphics(graphics: HANDLE) -> i32;
    fn GdipSetSmoothingMode(graphics: HANDLE, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(graphics: HANDLE, mode: i32) -> i32;
    fn GdipCreateSolidFill(argb: u32, brush: *mut HANDLE) -> i32;
    fn GdipDeleteBrush(brush: HANDLE) -> i32;
    fn GdipCreatePen1(argb: u32, width: f32, unit: i32, pen: *mut HANDLE) -> i32;
    fn GdipDeletePen(pen: HANDLE) -> i32;
    fn GdipSetPenStartCap(pen: HANDLE, cap: i32) -> i32;
    fn GdipSetPenEndCap(pen: HANDLE, cap: i32) -> i32;
    fn GdipSetPenLineJoin(pen: HANDLE, join: i32) -> i32;
    fn GdipFillEllipse(graphics: HANDLE, brush: HANDLE, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipDrawEllipse(graphics: HANDLE, pen: HANDLE, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipDrawLines(graphics: HANDLE, pen: HANDLE, points: *const PointF, count: i32) -> i32;
    fn GdipCreatePath(fill_mode: i32, path: *mut HANDLE) -> i32;
    fn GdipDeletePath(path: HANDLE) -> i32;
    fn GdipAddPathArc(path: HANDLE, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    fn GdipClosePathFigure(path: HANDLE) -> i32;
    fn GdipFillPath(graphics: HANDLE, brush: HANDLE, path: HANDLE) -> i32;
    fn GdipDrawPath(graphics: HANDLE, pen: HANDLE, path: HANDLE) -> i32;
    fn GdipCreateBitmapFromScan0(
        width: i32,
        height: i32,
        stride: i32,
        format: i32,
        scan0: *mut u8,
        bitmap: *mut HANDLE,
    ) -> i32;
    fn GdipGetImageGraphicsContext(image: HANDLE, graphics: *mut HANDLE) -> i32;
    fn GdipCreateHICONFromBitmap(bitmap: HANDLE, icon: *mut HANDLE) -> i32;
    fn GdipDisposeImage(image: HANDLE) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> HANDLE;
    fn SelectObject(hdc: HANDLE, object: HANDLE) -> HANDLE;
    fn DeleteObject(object: HANDLE) -> i32;
    fn SetTextColor(hdc: HANDLE, color: u32) -> u32;
    fn SetBkMode(hdc: HANDLE, mode: i32) -> i32;
    fn CreateSolidBrush(color: u32) -> HANDLE;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn DrawTextW(hdc: HANDLE, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
    fn FillRect(hdc: HANDLE, rect: *const RECT, brush: HANDLE) -> i32;
}

const SMOOTHING_ANTIALIAS: i32 = 4;
const PIXEL_OFFSET_HALF: i32 = 4;
const UNIT_PIXEL: i32 = 2;
const LINE_CAP_ROUND: i32 = 2;
const LINE_JOIN_ROUND: i32 = 2;
const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;
const TRANSPARENT: i32 = 1;

const DT_CENTER: u32 = 0x1;
const DT_RIGHT: u32 = 0x2;
const DT_VCENTER: u32 = 0x4;
const DT_WORDBREAK: u32 = 0x10;
const DT_SINGLELINE: u32 = 0x20;
const DT_NOPREFIX: u32 = 0x800;
const DT_END_ELLIPSIS: u32 = 0x8000;

/// Colours as 0xRRGGBB.
const WHITE: u32 = 0xFFFFFF;
const TEXT: u32 = 0x111827;
const TEXT_SOFT: u32 = 0x4B5563;
const BORDER: u32 = 0xE3E6EA;
const GREEN: u32 = 0x1E9B4B;
const GREEN_TEXT: u32 = 0x1A8A43;
const GREEN_PALE: u32 = 0xE2F6E7;
const AMBER: u32 = 0xD97706;
const AMBER_TEXT: u32 = 0xB45309;
const AMBER_PALE: u32 = 0xFDF0DA;
const RED: u32 = 0xDC2626;
const RED_PALE: u32 = 0xFDE3E3;
const GREY: u32 = 0x9CA3AF;
const GREY_PALE: u32 = 0xF0F1F3;
pub const BLUE: u32 = 0x0B6BDE;
const BLUE_PRESSED: u32 = 0x0957B8;
const BLUE_DISABLED: u32 = 0x9DBDE6;

/// The layout, in 96-DPI pixels.
pub const WIDTH: f32 = 540.0;
pub const HEIGHT: f32 = FOOTER_Y + FOOTER_H + 16.0;
const MARGIN: f32 = 16.0;
const HEADER_Y: f32 = 22.0;
const BADGE: f32 = 68.0;
const CARD_Y: f32 = 114.0;
const ROWS: f32 = 9.0;
const ROW_H: f32 = 48.0;
const VS_Y: f32 = CARD_Y + ROWS * ROW_H + 24.0;
const TILES_Y: f32 = VS_Y + 34.0;
const TILE_H: f32 = 84.0;
const TILE_GAP: f32 = 8.0;
const DIVIDER_Y: f32 = TILES_Y + TILE_H + 24.0;
const FOOTER_Y: f32 = DIVIDER_Y + 16.0;
const FOOTER_H: f32 = 44.0;
const BUTTON_W: f32 = 148.0;

/// Where the update button goes, in 96-DPI pixels: x, y, width, height.
pub const BUTTON: (f32, f32, f32, f32) = (WIDTH - MARGIN - BUTTON_W, FOOTER_Y, BUTTON_W, FOOTER_H);

/// The secret tasks window's layout, in 96-DPI pixels.
pub const TASKS_WIDTH: f32 = MAP_SIDE + 2.0 * MARGIN;
pub const TASKS_HEIGHT: f32 = LINES_Y + MAX_LINES as f32 * LINE_H + 10.0;
const MAP_Y: f32 = 76.0;
const MAP_SIDE: f32 = 400.0;
const SUMMARY_Y: f32 = MAP_Y + MAP_SIDE + 10.0;
const LINES_Y: f32 = SUMMARY_Y + 26.0;
const LINE_H: f32 = 22.0;

/// The season window's layout.
pub const SEASON_WIDTH: f32 = 540.0;
pub const SEASON_HEIGHT: f32 = SERVERS_Y + MAX_SERVERS as f32 * SERVER_H + 8.0;
const SERVERS_Y: f32 = 70.0;
const SERVER_H: f32 = 28.0;
/// The "Show all" button, which graphs every server.
const SHOW_ALL: (f32, f32, f32, f32) =
    (SEASON_WIDTH - MARGIN - SCROLLBAR_W - 84.0, 12.0, 84.0, 26.0);
/// A server's "Graph" button; its y counts from the top of the server's line.
const GRAPH_BUTTON: (f32, f32, f32, f32) =
    (SEASON_WIDTH - MARGIN - SCROLLBAR_W - 64.0, 3.0, 64.0, 22.0);

/// The hero power window's layout.
pub const RANKING_WIDTH: f32 = 440.0;
pub const RANKING_HEIGHT: f32 = PLAYERS_Y + MAX_PLAYERS as f32 * PLAYER_H + 12.0;
const PLAYERS_Y: f32 = 76.0;
const PLAYER_H: f32 = 25.0;

/// The graph window's layout.
pub const GRAPH_WIDTH: f32 = 860.0;
pub const GRAPH_HEIGHT: f32 = 520.0;
const PLOT_X: f32 = MARGIN + 56.0;
const PLOT_Y: f32 = 88.0;
const PLOT_H: f32 = GRAPH_HEIGHT - PLOT_Y - 60.0;
/// The list of servers beside the graph, when it compares them, and a line of it.
const LIST_W: f32 = 236.0;
const LIST_H: f32 = 32.0;

/// The graph's line colours, on white. Neighbours stay apart for colour-blind eyes in this
/// order. The first is the account's own server's; servers past the last are grey.
const LINE_COLORS: [u32; 8] = [
    BLUE, 0xF47230, 0x00B894, 0xF2A600, 0xEE7FAC, 0x008A17, 0x6A4CE2, 0xEC4647,
];
/// The filters: "Shiny only" beside the title, "Ready in 5m" beside the zoom line.
const TOGGLE: (f32, f32, f32, f32) = (TASKS_WIDTH - MARGIN - 120.0, 12.0, 120.0, 30.0);
const SOON_TOGGLE: (f32, f32, f32, f32) = (TASKS_WIDTH - MARGIN - 120.0, 45.0, 120.0, 22.0);

/// The map's colours, after the game's minimap, and each rarity's.
const MAP_BG: u32 = 0x24352B;
const MAP_GRID: u32 = 0x2F4537;
/// Scanned in the last half hour, and earlier since the reset.
const MAP_SCANNED: u32 = 0x4A7458;
const MAP_SCANNED_OLD: u32 = 0x34503F;
const SR_BLUE: u32 = 0x3B82F6;
const SSR_PURPLE: u32 = 0xA855F7;
const UR_GOLD: u32 = 0xF59E0B;
const SHINY_GOLD: u32 = 0xFDE047;
const REINDEER_RED: u32 = 0xEF4444;
/// A city trucks drive between.
const CITY: u32 = 0x93C5FD;
/// The selected line in a list.
const SELECTED_PALE: u32 = 0xE3EEFC;

/// The trucks window has the secret tasks window's size and map. Its power slider sits where
/// the zoom line does there: its label, then the track.
const SLIDER_LABEL: (f32, f32, f32, f32) = (MARGIN, 45.0, 104.0, 22.0);
const SLIDER: (f32, f32, f32, f32) = (
    MARGIN + 116.0,
    45.0,
    TASKS_WIDTH - 2.0 * MARGIN - 116.0 - 8.0,
    22.0,
);
const KNOB: f32 = 7.0;

fn kind_color(kind: Kind) -> u32 {
    match kind {
        Kind::Reindeer => REINDEER_RED,
        Kind::Ur => UR_GOLD,
    }
}

/// Whether the 96-DPI point (x, y) is on the trucks window's "Reindeer only" switch.
pub fn on_reindeer_toggle(x: f32, y: f32) -> bool {
    on_tasks_toggle(x, y)
}

/// Whether the 96-DPI point (x, y) is on the power slider, its knob's reach included.
pub fn on_slider(x: f32, y: f32) -> bool {
    let (sx, sy, sw, sh) = SLIDER;
    (sx - KNOB..sx + sw + KNOB).contains(&x) && (sy..sy + sh).contains(&y)
}

/// The power the slider stands for with its knob at the 96-DPI x, to the step.
pub fn slider_power(x: f32) -> i64 {
    let (sx, _, sw, _) = SLIDER;
    let steps = (POWER_MAX / POWER_STEP) as f32;
    let step = (((x - sx) / sw).clamp(0.0, 1.0) * steps).round() as i64;
    step * POWER_STEP
}

/// Where the slider's knob is for `power`.
fn slider_x(power: i64) -> f32 {
    let (sx, _, sw, _) = SLIDER;
    sx + sw * power.clamp(0, POWER_MAX) as f32 / POWER_MAX as f32
}

fn rarity_color(rarity: Rarity) -> u32 {
    match rarity {
        Rarity::Shiny => SHINY_GOLD,
        Rarity::Ur => UR_GOLD,
        Rarity::Ssr => SSR_PURPLE,
        Rarity::Sr => SR_BLUE,
        Rarity::Other => GREY,
    }
}

/// Whether the 96-DPI point (x, y) is on the secret tasks window's "Shiny only" switch.
pub fn on_tasks_toggle(x: f32, y: f32) -> bool {
    let (tx, ty, tw, th) = TOGGLE;
    (tx..tx + tw).contains(&x) && (ty..ty + th).contains(&y)
}

/// Whether the 96-DPI point (x, y) is on the secret tasks window's "Ready in 5m" switch.
pub fn on_soon_toggle(x: f32, y: f32) -> bool {
    let (tx, ty, tw, th) = SOON_TOGGLE;
    (tx..tx + tw).contains(&x) && (ty..ty + th).contains(&y)
}

/// Which of `count` task lines, scrolled `scroll` lines down, the 96-DPI point (x, y) is on,
/// if any.
pub fn task_line_at(x: f32, y: f32, count: usize, scroll: usize) -> Option<usize> {
    let inside = (MARGIN..TASKS_WIDTH - MARGIN - SCROLLBAR_W).contains(&x) && y >= LINES_Y;
    let shown = ((y - LINES_Y) / LINE_H) as usize;
    let line = scroll.min(max_scroll(count)) + shown;
    (inside && shown < MAX_LINES && line < count).then_some(line)
}

/// How far a list of `count` task lines can scroll.
pub fn max_scroll(count: usize) -> usize {
    count.saturating_sub(MAX_LINES)
}

/// How far a list of `count` server lines can scroll.
pub fn max_server_scroll(count: usize) -> usize {
    count.saturating_sub(MAX_SERVERS)
}

/// Which of `count` server lines, scrolled `scroll` lines down, the 96-DPI point (x, y) is on,
/// if any.
pub fn server_line_at(x: f32, y: f32, count: usize, scroll: usize) -> Option<usize> {
    let inside = (MARGIN..SEASON_WIDTH - MARGIN - SCROLLBAR_W).contains(&x) && y >= SERVERS_Y;
    let shown = ((y - SERVERS_Y) / SERVER_H) as usize;
    let line = scroll.min(max_server_scroll(count)) + shown;
    (inside && shown < MAX_SERVERS && line < count).then_some(line)
}

/// Whether the 96-DPI point (x, y) is on the season window's "Show all" button.
pub fn on_show_all(x: f32, y: f32) -> bool {
    let (bx, by, bw, bh) = SHOW_ALL;
    (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y)
}

/// Whether the 96-DPI x, on a server's line, is on its "Graph" button.
pub fn on_graph_button(x: f32) -> bool {
    (GRAPH_BUTTON.0..GRAPH_BUTTON.0 + GRAPH_BUTTON.2).contains(&x)
}

/// The graph's plot area, narrower when servers are listed beside it.
fn plot(compare: bool) -> (f32, f32, f32, f32) {
    let right = if compare { LIST_W + 24.0 } else { 8.0 };
    (
        PLOT_X,
        PLOT_Y,
        GRAPH_WIDTH - MARGIN - right - PLOT_X,
        PLOT_H,
    )
}

/// Which of `ranks` places the 96-DPI point (x, y) is nearest on the graph, if it is on it.
pub fn graph_rank_at(x: f32, y: f32, compare: bool, ranks: usize) -> Option<usize> {
    let (px, py, pw, ph) = plot(compare);
    let inside = (px - 8.0..=px + pw + 8.0).contains(&x) && (py..=py + ph).contains(&y);
    let along = ((x - px) / pw).clamp(0.0, 1.0);
    (inside && ranks > 0).then(|| 1 + (along * (ranks - 1) as f32).round() as usize)
}

/// How far a list of `count` player lines can scroll.
pub fn max_player_scroll(count: usize) -> usize {
    count.saturating_sub(MAX_PLAYERS)
}

/// Room kept beside a list's lines for the scrollbar.
const SCROLLBAR_W: f32 = 10.0;

const DEBUG_LINK_W: f32 = 70.0;

/// The "Debug log" link in the footer, in 96-DPI pixels: at the right edge, or beside the
/// update button while it shows.
fn debug_link(button: bool) -> (f32, f32, f32, f32) {
    let right = if button {
        BUTTON.0 - 12.0
    } else {
        WIDTH - MARGIN
    };
    (right - DEBUG_LINK_W, FOOTER_Y, DEBUG_LINK_W, FOOTER_H)
}

/// Whether the 96-DPI point (x, y) is on the "Debug log" link, with the update button shown
/// or not.
pub fn on_debug_link(x: f32, y: f32, button: bool) -> bool {
    let (lx, ly, lw, lh) = debug_link(button);
    (lx..lx + lw).contains(&x) && (ly..ly + lh).contains(&y)
}

/// Which card row (0 = the first) the 96-DPI point (x, y) is on, if any.
pub fn row_at(x: f32, y: f32) -> Option<usize> {
    let inside =
        (MARGIN..WIDTH - MARGIN).contains(&x) && (CARD_Y..CARD_Y + ROWS * ROW_H).contains(&y);
    inside.then(|| ((y - CARD_Y) / ROW_H) as usize)
}

fn argb(rgb: u32) -> u32 {
    0xFF00_0000 | rgb
}

/// 0xRRGGBB as a GDI COLORREF, 0x00BBGGRR.
fn colorref(rgb: u32) -> u32 {
    ((rgb & 0xFF) << 16) | (rgb & 0xFF00) | (rgb >> 16)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Starts GDI+ for the life of the process; call once before drawing.
pub fn start() -> Result<(), String> {
    let input = GdiplusStartupInput {
        version: 1,
        debug_callback: std::ptr::null(),
        suppress_background_thread: 0,
        suppress_external_codecs: 0,
    };
    let mut token = 0usize;
    // SAFETY: `input` is a valid version-1 startup input; no output is requested.
    let status = unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) };
    if status != 0 {
        return Err(format!("cannot start GDI+ (status {status})"));
    }
    Ok(())
}

/// How a button is to be drawn.
#[derive(Debug, Clone, Copy)]
pub struct ButtonState {
    pub pressed: bool,
    pub enabled: bool,
    pub focus: bool,
}

#[derive(Clone, Copy)]
enum Font {
    Headline,
    Body,
    Label,
    Small,
    Button,
}

/// Draws onto one device context at one scale.
pub struct Painter {
    hdc: HANDLE,
    scale: f32,
    fonts: Vec<(u8, HANDLE)>,
}

impl Drop for Painter {
    fn drop(&mut self) {
        for (_, font) in &self.fonts {
            // SAFETY: the fonts were created by this painter, and are no longer selected
            // into its DC (each text call restores the DC's previous font).
            unsafe { DeleteObject(*font) };
        }
    }
}

impl Painter {
    /// # Safety
    ///
    /// `hdc` must be a valid device context for the painter's whole life.
    pub unsafe fn new(hdc: HANDLE, scale: f32) -> Painter {
        // SAFETY: plain setting on a DC the caller vouches for.
        unsafe { SetBkMode(hdc, TRANSPARENT) };
        Painter {
            hdc,
            scale,
            fonts: Vec::new(),
        }
    }

    fn px(&self, v: f32) -> f32 {
        (v * self.scale).round()
    }

    fn font(&mut self, font: Font) -> HANDLE {
        let (size, weight) = match font {
            Font::Headline => (30.0, 700),
            Font::Body => (15.0, 400),
            Font::Label => (17.0, 600),
            Font::Small => (15.0, 400),
            Font::Button => (15.0, 600),
        };
        let key = font as u8;
        if let Some((_, handle)) = self.fonts.iter().find(|(k, _)| *k == key) {
            return *handle;
        }
        let face: Vec<u16> = "Segoe UI".encode_utf16().chain([0]).collect();
        // SAFETY: `face` is NUL-terminated; the other arguments are plain values.
        let handle = unsafe {
            CreateFontW(
                -(size * self.scale).round() as i32,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                face.as_ptr(),
            )
        };
        self.fonts.push((key, handle));
        handle
    }

    /// Runs `draw` with a GDI+ graphics on the DC, smoothing on.
    fn graphics(&self, draw: impl FnOnce(HANDLE)) {
        let mut g: HANDLE = std::ptr::null_mut();
        // SAFETY: the DC is valid; the graphics is deleted before returning.
        unsafe {
            if GdipCreateFromHDC(self.hdc, &mut g) != 0 {
                return;
            }
            GdipSetSmoothingMode(g, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(g, PIXEL_OFFSET_HALF);
            draw(g);
            GdipDeleteGraphics(g);
        }
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, rgb: u32) {
        let rect = RECT {
            left: self.px(x) as i32,
            top: self.px(y) as i32,
            right: self.px(x + w) as i32,
            bottom: self.px(y + h) as i32,
        };
        // SAFETY: the brush is created, used and deleted here; the DC is valid.
        unsafe {
            let brush = CreateSolidBrush(colorref(rgb));
            FillRect(self.hdc, &rect, brush);
            DeleteObject(brush);
        }
    }

    /// A rounded rectangle, filled with `fill` and outlined with `line`, if given.
    fn rounded(&self, rect: (f32, f32, f32, f32), r: f32, fill: Option<u32>, line: Option<u32>) {
        let (x, y, w, h) = rect;
        let (x, y, w, h, d) = (
            self.px(x),
            self.px(y),
            self.px(w),
            self.px(h),
            self.px(r * 2.0),
        );
        let scale = self.scale;
        self.graphics(|g| {
            // SAFETY: `g` is valid for this closure; every object made here is deleted here.
            unsafe {
                let mut path: HANDLE = std::ptr::null_mut();
                if GdipCreatePath(0, &mut path) != 0 {
                    return;
                }
                GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
                GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
                GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
                GdipClosePathFigure(path);
                if let Some(fill) = fill {
                    let mut brush: HANDLE = std::ptr::null_mut();
                    if GdipCreateSolidFill(argb(fill), &mut brush) == 0 {
                        GdipFillPath(g, brush, path);
                        GdipDeleteBrush(brush);
                    }
                }
                if let Some(line) = line {
                    let mut pen: HANDLE = std::ptr::null_mut();
                    if GdipCreatePen1(argb(line), scale.max(1.0), UNIT_PIXEL, &mut pen) == 0 {
                        GdipDrawPath(g, pen, path);
                        GdipDeletePen(pen);
                    }
                }
                GdipDeletePath(path);
            }
        });
    }

    /// `text` in `rect` (96-DPI x, y, w, h) with DrawText `flags`.
    fn text(&mut self, text: &str, rect: (f32, f32, f32, f32), font: Font, rgb: u32, flags: u32) {
        // An empty string has no first character for its pointer to be at, and DrawText reads
        // one there even when told the length is 0.
        if text.is_empty() {
            return;
        }
        let handle = self.font(font);
        let (x, y, w, h) = rect;
        let mut r = RECT {
            left: self.px(x) as i32,
            top: self.px(y) as i32,
            right: self.px(x + w) as i32,
            bottom: self.px(y + h) as i32,
        };
        let text = wide(text);
        // SAFETY: the font is alive; `text` and `r` outlive the call; the old font goes back.
        unsafe {
            let old = SelectObject(self.hdc, handle);
            SetTextColor(self.hdc, colorref(rgb));
            DrawTextW(
                self.hdc,
                text.as_ptr(),
                text.len() as i32,
                &mut r,
                flags | DT_NOPREFIX,
            );
            SelectObject(self.hdc, old);
        }
    }

    /// A circle of radius `r` around (cx, cy) showing `mark`: solid colour with a white symbol,
    /// or (`pale`) a pale circle with a coloured symbol.
    fn mark(&self, cx: f32, cy: f32, r: f32, mark: Mark, pale: bool) {
        let (color, light) = match mark {
            Mark::Done => (GREEN, GREEN_PALE),
            Mark::Pending | Mark::Off => (GREY, GREY_PALE),
            Mark::Action => (AMBER, AMBER_PALE),
            Mark::Failed => (RED, RED_PALE),
            Mark::Download => (BLUE, 0xE3EEFC),
        };
        let (fill, ink) = if pale { (light, color) } else { (color, WHITE) };
        let s = self.scale;
        let (cx, cy, r) = (cx * s, cy * s, r * s);
        self.graphics(|g| {
            // SAFETY: `g` is valid for this closure; every object made here is deleted here.
            unsafe {
                let mut brush: HANDLE = std::ptr::null_mut();
                if GdipCreateSolidFill(argb(fill), &mut brush) == 0 {
                    GdipFillEllipse(g, brush, cx - r, cy - r, 2.0 * r, 2.0 * r);
                    GdipDeleteBrush(brush);
                }
                let at = |x: f32, y: f32| PointF {
                    x: cx + x * r,
                    y: cy + y * r,
                };
                let mut pen: HANDLE = std::ptr::null_mut();
                if GdipCreatePen1(argb(ink), r * 0.2, UNIT_PIXEL, &mut pen) != 0 {
                    return;
                }
                GdipSetPenStartCap(pen, LINE_CAP_ROUND);
                GdipSetPenEndCap(pen, LINE_CAP_ROUND);
                GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
                let lines = |points: &[PointF]| {
                    GdipDrawLines(g, pen, points.as_ptr(), points.len() as i32);
                };
                let dot = |x: f32, y: f32, radius: f32| {
                    let mut brush: HANDLE = std::ptr::null_mut();
                    if GdipCreateSolidFill(argb(ink), &mut brush) == 0 {
                        let p = at(x, y);
                        let d = radius * r;
                        GdipFillEllipse(g, brush, p.x - d, p.y - d, 2.0 * d, 2.0 * d);
                        GdipDeleteBrush(brush);
                    }
                };
                match mark {
                    Mark::Done => lines(&[at(-0.40, 0.02), at(-0.12, 0.30), at(0.40, -0.26)]),
                    Mark::Pending => {
                        for x in [-0.42, 0.0, 0.42] {
                            dot(x, 0.0, 0.12);
                        }
                    }
                    Mark::Action => {
                        lines(&[at(0.0, -0.42), at(0.0, 0.10)]);
                        dot(0.0, 0.38, 0.12);
                    }
                    Mark::Failed => {
                        lines(&[at(-0.28, -0.28), at(0.28, 0.28)]);
                        lines(&[at(0.28, -0.28), at(-0.28, 0.28)]);
                    }
                    Mark::Off => lines(&[at(-0.36, 0.0), at(0.36, 0.0)]),
                    Mark::Download => {
                        lines(&[at(0.0, -0.45), at(0.0, 0.18)]);
                        lines(&[at(-0.24, -0.06), at(0.0, 0.18), at(0.24, -0.06)]);
                        lines(&[at(-0.40, 0.30), at(0.40, 0.30)]);
                    }
                }
                GdipDeletePen(pen);
            }
        });
    }

    /// The bare download symbol, for the footer: an arrow into a tray, in blue.
    fn download_icon(&self, cx: f32, cy: f32, size: f32) {
        let s = self.scale;
        let (cx, cy, h) = (cx * s, cy * s, size * s / 2.0);
        self.graphics(|g| {
            // SAFETY: `g` is valid for this closure; the pen is deleted here.
            unsafe {
                let mut pen: HANDLE = std::ptr::null_mut();
                if GdipCreatePen1(argb(BLUE), 2.0 * s, UNIT_PIXEL, &mut pen) != 0 {
                    return;
                }
                GdipSetPenStartCap(pen, LINE_CAP_ROUND);
                GdipSetPenEndCap(pen, LINE_CAP_ROUND);
                GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
                let at = |x: f32, y: f32| PointF {
                    x: cx + x * h,
                    y: cy + y * h,
                };
                let lines = |points: &[PointF]| {
                    GdipDrawLines(g, pen, points.as_ptr(), points.len() as i32);
                };
                lines(&[at(0.0, -0.95), at(0.0, 0.25)]);
                lines(&[at(-0.45, -0.20), at(0.0, 0.25), at(0.45, -0.20)]);
                lines(&[at(-0.9, 0.2), at(-0.9, 0.9), at(0.9, 0.9), at(0.9, 0.2)]);
                GdipDeletePen(pen);
            }
        });
    }

    /// A hollow circle, for a VS day still to come.
    fn ring(&self, cx: f32, cy: f32, r: f32) {
        let s = self.scale;
        let (cx, cy, r) = (cx * s, cy * s, r * s);
        self.graphics(|g| {
            // SAFETY: `g` is valid for this closure; the pen is deleted here.
            unsafe {
                let mut pen: HANDLE = std::ptr::null_mut();
                if GdipCreatePen1(argb(BORDER), 2.0 * s, UNIT_PIXEL, &mut pen) == 0 {
                    GdipDrawEllipse(g, pen, cx - r, cy - r, 2.0 * r, 2.0 * r);
                    GdipDeletePen(pen);
                }
            }
        });
    }

    /// A circle of radius `r` around (cx, cy), filled and outlined (colour, width) in ARGB
    /// colours, if given.
    fn circle(&self, cx: f32, cy: f32, r: f32, fill: Option<u32>, line: Option<(u32, f32)>) {
        let s = self.scale;
        let (cx, cy, r) = (cx * s, cy * s, r * s);
        self.graphics(|g| {
            // SAFETY: `g` is valid for this closure; every object made here is deleted here.
            unsafe {
                if let Some(fill) = fill {
                    let mut brush: HANDLE = std::ptr::null_mut();
                    if GdipCreateSolidFill(fill, &mut brush) == 0 {
                        GdipFillEllipse(g, brush, cx - r, cy - r, 2.0 * r, 2.0 * r);
                        GdipDeleteBrush(brush);
                    }
                }
                if let Some((color, width)) = line {
                    let mut pen: HANDLE = std::ptr::null_mut();
                    if GdipCreatePen1(color, width * s, UNIT_PIXEL, &mut pen) == 0 {
                        GdipDrawEllipse(g, pen, cx - r, cy - r, 2.0 * r, 2.0 * r);
                        GdipDeletePen(pen);
                    }
                }
            }
        });
    }

    /// A checkbox and its label in `rect`: blue and ticked when `on`, an empty box when off.
    fn checkbox(&mut self, rect: (f32, f32, f32, f32), label: &str, on: bool) {
        let (x, y, w, h) = rect;
        let (side, top) = (14.0, y + (h - 14.0) / 2.0);
        if on {
            self.rounded((x, top, side, side), 3.0, Some(BLUE), None);
            let s = self.scale;
            self.graphics(|g| {
                // SAFETY: `g` is valid for this closure; the pen is deleted here.
                unsafe {
                    let mut pen: HANDLE = std::ptr::null_mut();
                    if GdipCreatePen1(argb(WHITE), 2.0 * s, UNIT_PIXEL, &mut pen) == 0 {
                        GdipSetPenStartCap(pen, LINE_CAP_ROUND);
                        GdipSetPenEndCap(pen, LINE_CAP_ROUND);
                        GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
                        let p = |px: f32, py: f32| PointF {
                            x: (x + px) * s,
                            y: (top + py) * s,
                        };
                        let tick = [p(3.5, 7.5), p(6.0, 10.0), p(10.5, 4.5)];
                        GdipDrawLines(g, pen, tick.as_ptr(), 3);
                        GdipDeletePen(pen);
                    }
                }
            });
        } else {
            self.rounded((x, top, side, side), 3.0, Some(WHITE), Some(GREY));
        }
        self.text(
            label,
            (x + side + 6.0, y, w - side - 6.0, h),
            Font::Small,
            if on { BLUE } else { TEXT_SOFT },
            DT_SINGLELINE | DT_VCENTER,
        );
    }

    /// The outline of `rect` (96-DPI x, y, w, h), in an ARGB colour.
    fn frame(&self, rect: (f32, f32, f32, f32), color: u32, width: f32) {
        let s = self.scale;
        let (x, y, w, h) = (rect.0 * s, rect.1 * s, rect.2 * s, rect.3 * s);
        self.graphics(|g| {
            // SAFETY: `g` is valid for this closure; the pen is deleted here.
            unsafe {
                let mut pen: HANDLE = std::ptr::null_mut();
                if GdipCreatePen1(color, width * s, UNIT_PIXEL, &mut pen) == 0 {
                    let p = |x, y| PointF { x, y };
                    let corners = [p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h), p(x, y)];
                    GdipDrawLines(g, pen, corners.as_ptr(), corners.len() as i32);
                    GdipDeletePen(pen);
                }
            }
        });
    }

    /// The secret tasks window, onto a DC the size of its client area. `note` replaces the
    /// summary for a moment, after a click; the list starts `scroll` lines down.
    pub fn tasks(&mut self, screen: &TasksScreen, note: Option<&str>, scroll: usize) {
        self.fill_rect(0.0, 0.0, TASKS_WIDTH, TASKS_HEIGHT, WHITE);

        // The server, the "Shiny only" switch, and the zoom with its dot.
        self.text(
            &screen.title,
            (MARGIN, 12.0, TASKS_WIDTH - 2.0 * MARGIN - TOGGLE.2, 30.0),
            Font::Label,
            if screen.shiny_today { AMBER_TEXT } else { TEXT },
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        self.checkbox(TOGGLE, "Shiny only", screen.filter.shiny_only);
        self.checkbox(SOON_TOGGLE, "Ready in 5m", screen.filter.soon_only);
        let (dot, ink) = match screen.zoom {
            Mark::Done => (GREEN, TEXT_SOFT),
            Mark::Failed => (RED, RED),
            _ => (GREY, TEXT_SOFT),
        };
        self.circle(MARGIN + 5.0, 56.0, 5.0, Some(argb(dot)), None);
        self.text(
            &screen.zoom_text,
            (
                MARGIN + 18.0,
                45.0,
                SOON_TOGGLE.0 - MARGIN - 18.0 - 8.0,
                22.0,
            ),
            Font::Body,
            ink,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );

        self.map_base(screen.size, &screen.scanned, screen.area);
        let size = screen.size.max(1) as f32;
        let to_x = |x: f32| MARGIN + x / size * MAP_SIDE;
        let to_y = |y: f32| MAP_Y + (1.0 - y / size) * MAP_SIDE;
        // Rarer tasks are drawn last, on top.
        for marker in screen.markers.iter().rev() {
            let (cx, cy) = (to_x(marker.x as f32 + 0.5), to_y(marker.y as f32 + 0.5));
            let color = argb(rarity_color(marker.rarity));
            let r = if marker.rarity == Rarity::Shiny {
                6.0
            } else {
                4.0
            };
            // Looted by the account already: a small grey dot.
            if marker.mine {
                self.circle(cx, cy, 2.5, Some(argb(GREY)), None);
                continue;
            }
            match (marker.ready, marker.rarity) {
                (true, Rarity::Shiny) => {
                    self.circle(cx, cy, r, Some(color), Some((argb(WHITE), 1.5)))
                }
                (true, _) => self.circle(cx, cy, r, Some(color), None),
                (false, _) => self.circle(cx, cy, r - 1.0, None, Some((color, 2.0))),
            }
        }

        // The account's own server isn't to be looted: a warning across the top of the map.
        if screen.own_server {
            let banner = (MARGIN + 12.0, MAP_Y + 12.0, MAP_SIDE - 24.0, 32.0);
            self.rounded(banner, 6.0, Some(RED_PALE), Some(RED));
            self.text(
                "Your own server · don't loot here",
                banner,
                Font::Label,
                RED,
                DT_SINGLELINE | DT_VCENTER | DT_CENTER,
            );
        }

        // The summary, or a note, and the tasks most worth going to.
        let (summary, color) = match note {
            Some(note) => (note, GREEN_TEXT),
            None => (screen.summary.as_str(), TEXT),
        };
        self.text(
            summary,
            (MARGIN, SUMMARY_Y, MAP_SIDE, 24.0),
            Font::Body,
            color,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        let scroll = scroll.min(max_scroll(screen.lines.len()));
        for (i, line) in screen.lines.iter().skip(scroll).take(MAX_LINES).enumerate() {
            let y = LINES_Y + i as f32 * LINE_H;
            // Looted by the account already: greyed out.
            let (color, ink) = if line.mine {
                (GREY, GREY)
            } else {
                (rarity_color(line.rarity), TEXT)
            };
            self.circle(MARGIN + 5.0, y + LINE_H / 2.0, 5.0, Some(argb(color)), None);
            self.text(
                &line_name(line),
                (MARGIN + 16.0, y, 74.0, LINE_H),
                Font::Label,
                ink,
                DT_SINGLELINE | DT_VCENTER,
            );
            self.text(
                &format!("X {}  Y {}", line.x, line.y),
                (MARGIN + 92.0, y, 90.0, LINE_H),
                Font::Body,
                ink,
                DT_SINGLELINE | DT_VCENTER,
            );
            self.text(
                &line.text,
                (MARGIN + 184.0, y, MAP_SIDE - 184.0 - SCROLLBAR_W, LINE_H),
                Font::Small,
                TEXT_SOFT,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );
        }
        self.scrollbar(screen.lines.len(), scroll);
    }

    /// The map `size` squares across, north (the highest y) at the top: what has been
    /// `scanned`, a line every tenth of the way, and a frame round the `area` loaded last.
    fn map_base(&self, size: u32, scanned: &[ScannedRun], area: Option<(u32, u32, u32, u32)>) {
        self.rounded((MARGIN, MAP_Y, MAP_SIDE, MAP_SIDE), 6.0, Some(MAP_BG), None);
        let size = size.max(1) as f32;
        let cell = CELL as f32 / size * MAP_SIDE;
        for run in scanned {
            let color = if run.fresh {
                MAP_SCANNED
            } else {
                MAP_SCANNED_OLD
            };
            // Rows count up from the bottom; the last row and column may be cut short.
            let bottom = MAP_Y + MAP_SIDE - run.row as f32 * cell;
            let top = (bottom - cell).max(MAP_Y);
            let left = MARGIN + run.from as f32 * cell;
            let right = (MARGIN + run.to as f32 * cell).min(MARGIN + MAP_SIDE);
            self.fill_rect(left, top, right - left, bottom - top, color);
        }
        for i in 1..10 {
            let at = i as f32 * MAP_SIDE / 10.0;
            self.fill_rect(MARGIN + at, MAP_Y + 4.0, 1.0, MAP_SIDE - 8.0, MAP_GRID);
            self.fill_rect(MARGIN + 4.0, MAP_Y + at, MAP_SIDE - 8.0, 1.0, MAP_GRID);
        }
        let to_x = |x: f32| MARGIN + x / size * MAP_SIDE;
        let to_y = |y: f32| MAP_Y + (1.0 - y / size) * MAP_SIDE;
        if let Some((left, bottom, right, top)) = area {
            let (x0, x1) = (to_x(left as f32), to_x(right as f32 + 1.0));
            let (y0, y1) = (to_y(top as f32 + 1.0), to_y(bottom as f32));
            self.frame(
                (x0, y0, (x1 - x0).max(2.0), (y1 - y0).max(2.0)),
                0xC0FF_FFFF,
                1.5,
            );
        }
    }

    /// A scrollbar beside a list of `count` lines scrolled `scroll` down, when there are more
    /// than fit: the thumb shows which are in view.
    fn scrollbar(&self, count: usize, scroll: usize) {
        if count <= MAX_LINES {
            return;
        }
        let (x, height) = (TASKS_WIDTH - MARGIN - 4.0, MAX_LINES as f32 * LINE_H);
        self.scrollbar_in((x, LINES_Y, 4.0, height), MAX_LINES, count, scroll);
    }

    /// A scrollbar filling `rect`, for a list of `count` lines, more than the `shown` that fit.
    fn scrollbar_in(&self, rect: (f32, f32, f32, f32), shown: usize, count: usize, scroll: usize) {
        let (x, y, w, height) = rect;
        self.rounded(rect, 2.0, Some(GREY_PALE), None);
        let thumb = height * shown as f32 / count as f32;
        let top = y + (height - thumb) * scroll as f32 / (count - shown) as f32;
        self.rounded((x, top, w, thumb), 2.0, Some(GREY), None);
    }

    /// Joined lines through `points` (96-DPI), in an ARGB colour.
    fn polyline(&self, points: &[(f32, f32)], color: u32, width: f32) {
        let s = self.scale;
        let points: Vec<PointF> = points
            .iter()
            .map(|&(x, y)| PointF { x: x * s, y: y * s })
            .collect();
        self.graphics(|g| {
            // SAFETY: `g` is valid for this closure; `points` outlives the call; the pen is
            // deleted here.
            unsafe {
                let mut pen: HANDLE = std::ptr::null_mut();
                if GdipCreatePen1(color, width * s, UNIT_PIXEL, &mut pen) == 0 {
                    GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
                    GdipDrawLines(g, pen, points.as_ptr(), points.len() as i32);
                    GdipDeletePen(pen);
                }
            }
        });
    }

    /// The trucks window, onto a DC the size of its client area. `note` replaces the summary
    /// for a moment, after a click; the list starts `scroll` lines down.
    pub fn trucks(&mut self, screen: &TrucksScreen, note: Option<&str>, scroll: usize) {
        self.fill_rect(0.0, 0.0, TASKS_WIDTH, TASKS_HEIGHT, WHITE);

        // The server, the "Reindeer only" switch, and the power slider.
        self.text(
            &screen.title,
            (MARGIN, 12.0, TASKS_WIDTH - 2.0 * MARGIN - TOGGLE.2, 30.0),
            Font::Label,
            TEXT,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        self.checkbox(TOGGLE, "Reindeer only", screen.filter.reindeer_only);
        self.text(
            &power_label(screen.filter.max_power),
            SLIDER_LABEL,
            Font::Body,
            TEXT,
            DT_SINGLELINE | DT_VCENTER,
        );
        let (sx, sy, sw, sh) = SLIDER;
        let cy = sy + sh / 2.0;
        self.rounded((sx, cy - 2.0, sw, 4.0), 2.0, Some(GREY_PALE), None);
        let knob = slider_x(screen.filter.max_power);
        if knob > sx + 1.0 {
            self.rounded((sx, cy - 2.0, knob - sx, 4.0), 2.0, Some(BLUE), None);
        }
        self.circle(knob, cy, KNOB, Some(argb(WHITE)), Some((argb(BLUE), 2.0)));

        // The map, the cities placed, the selected truck's way ahead, and the trucks where
        // they are now.
        self.map_base(screen.size, &screen.scanned, screen.area);
        let size = screen.size.max(1) as f32;
        let to_map = |(x, y): (f32, f32)| {
            (
                MARGIN + (x + 0.5) / size * MAP_SIDE,
                MAP_Y + (1.0 - (y + 0.5) / size) * MAP_SIDE,
            )
        };
        for &(x, y) in &screen.cities {
            let (cx, cy) = to_map((x as f32, y as f32));
            self.fill_rect(cx - 2.0, cy - 2.0, 4.0, 4.0, CITY);
        }
        if screen.route.len() > 1 {
            let path: Vec<(f32, f32)> = screen.route.iter().map(|&p| to_map(p)).collect();
            self.polyline(&path, 0xB0FF_FFFF, 1.5);
            for &(x, y) in &path[1..] {
                self.circle(x, y, 2.5, Some(argb(WHITE)), None);
            }
        }
        // Each truck's leg: a faint line in its colour to the city it is heading for.
        for marker in screen.markers.iter().rev() {
            if let Some(city) = marker.heading {
                let leg = [to_map((marker.x, marker.y)), to_map(city)];
                self.polyline(&leg, 0x9000_0000 | kind_color(marker.kind), 1.5);
            }
        }
        // Reindeer are drawn last, on top.
        for marker in screen.markers.iter().rev() {
            let (cx, cy) = to_map((marker.x, marker.y));
            let color = argb(kind_color(marker.kind));
            match marker.kind {
                Kind::Reindeer => self.circle(cx, cy, 5.5, Some(color), Some((argb(WHITE), 1.5))),
                Kind::Ur => self.circle(cx, cy, 4.5, Some(color), None),
            }
            if marker.selected {
                self.circle(cx, cy, 9.5, None, Some((argb(WHITE), 2.0)));
            }
        }

        // The summary, or a note, and the trucks.
        let (summary, color) = match note {
            Some(note) => (note, GREEN_TEXT),
            None => (screen.summary.as_str(), TEXT),
        };
        self.text(
            summary,
            (MARGIN, SUMMARY_Y, MAP_SIDE, 24.0),
            Font::Body,
            color,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        let scroll = scroll.min(max_scroll(screen.lines.len()));
        for (i, line) in screen.lines.iter().skip(scroll).take(MAX_LINES).enumerate() {
            let y = LINES_Y + i as f32 * LINE_H;
            if line.selected {
                self.fill_rect(MARGIN, y, MAP_SIDE - SCROLLBAR_W, LINE_H, SELECTED_PALE);
            }
            let color = argb(kind_color(line.kind));
            self.circle(MARGIN + 5.0, y + LINE_H / 2.0, 5.0, Some(color), None);
            self.text(
                kind_name(line.kind),
                (MARGIN + 16.0, y, 70.0, LINE_H),
                Font::Label,
                TEXT,
                DT_SINGLELINE | DT_VCENTER,
            );
            self.text(
                &power_text(line.power),
                (MARGIN + 88.0, y, 52.0, LINE_H),
                Font::Body,
                TEXT,
                DT_SINGLELINE | DT_VCENTER,
            );
            let at = match line.at {
                Some((x, y)) => format!("X {x}  Y {y}"),
                None => "X ?  Y ?".to_string(),
            };
            self.text(
                &at,
                (MARGIN + 142.0, y, 92.0, LINE_H),
                Font::Body,
                TEXT,
                DT_SINGLELINE | DT_VCENTER,
            );
            self.text(
                &line.text,
                (MARGIN + 236.0, y, MAP_SIDE - 236.0 - SCROLLBAR_W, LINE_H),
                Font::Small,
                TEXT_SOFT,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );
        }
        self.scrollbar(screen.lines.len(), scroll);
    }

    /// The season window, onto a DC the size of its client area; the list starts `scroll` lines
    /// down.
    pub fn season(&mut self, screen: &SeasonScreen, scroll: usize) {
        self.fill_rect(0.0, 0.0, SEASON_WIDTH, SEASON_HEIGHT, WHITE);
        let w = SEASON_WIDTH - 2.0 * MARGIN;
        self.text(
            &screen.title,
            (MARGIN, 10.0, w - SHOW_ALL.2 - 20.0, 30.0),
            Font::Label,
            TEXT,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        if screen.lines.is_empty() {
            self.text(
                "Open the season overview in the game to list the servers in your group.",
                (MARGIN, 48.0, w, 60.0),
                Font::Body,
                TEXT_SOFT,
                DT_WORDBREAK,
            );
            return;
        }
        let (number_x, king_x) = (MARGIN + 10.0, MARGIN + 90.0);
        let right = SEASON_WIDTH - MARGIN - SCROLLBAR_W;
        let power_x = GRAPH_BUTTON.0 - 116.0;
        let loaded = screen.lines.iter().any(|l| l.power.is_some());
        self.small_button(SHOW_ALL, "Show all", loaded);
        for (heading, x) in [("Server", number_x), ("King", king_x)] {
            self.text(
                heading,
                (x, SERVERS_Y - 26.0, 80.0, 24.0),
                Font::Small,
                TEXT_SOFT,
                DT_SINGLELINE | DT_VCENTER,
            );
        }
        self.text(
            "Hero power",
            (power_x, SERVERS_Y - 26.0, 100.0, 24.0),
            Font::Small,
            TEXT_SOFT,
            DT_SINGLELINE | DT_VCENTER | DT_RIGHT,
        );
        let count = screen.lines.len();
        let scroll = scroll.min(max_server_scroll(count));
        for (i, line) in screen
            .lines
            .iter()
            .skip(scroll)
            .take(MAX_SERVERS)
            .enumerate()
        {
            let y = SERVERS_Y + i as f32 * SERVER_H;
            self.fill_rect(MARGIN, y, right - MARGIN, 1.0, BORDER);
            self.text(
                &line.server.to_string(),
                (number_x, y, 76.0, SERVER_H),
                Font::Label,
                if line.home { BLUE } else { TEXT },
                DT_SINGLELINE | DT_VCENTER,
            );
            let (power, color) = match &line.power {
                Some(power) => (power.as_str(), TEXT),
                None => ("Not loaded", TEXT_SOFT),
            };
            self.text(
                power,
                (power_x, y, 100.0, SERVER_H),
                Font::Body,
                color,
                DT_SINGLELINE | DT_VCENTER | DT_RIGHT,
            );
            let (king, color) = match &line.king {
                Some(king) => (king.as_str(), TEXT),
                None => ("No king", TEXT_SOFT),
            };
            self.text(
                king,
                (king_x, y, power_x - 10.0 - king_x, SERVER_H),
                Font::Body,
                color,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );
            let (gx, gy, gw, gh) = GRAPH_BUTTON;
            self.small_button((gx, y + gy, gw, gh), "Graph", line.power.is_some());
        }
        if count > MAX_SERVERS {
            let height = MAX_SERVERS as f32 * SERVER_H;
            let bar = (SEASON_WIDTH - MARGIN - 4.0, SERVERS_Y, 4.0, height);
            self.scrollbar_in(bar, MAX_SERVERS, count, scroll);
        }
    }

    /// The hero power window, onto a DC the size of its client area; the list starts `scroll`
    /// lines down.
    pub fn ranking(&mut self, screen: &RankingScreen, scroll: usize) {
        self.fill_rect(0.0, 0.0, RANKING_WIDTH, RANKING_HEIGHT, WHITE);
        let w = RANKING_WIDTH - 2.0 * MARGIN;
        self.text(
            &screen.title,
            (MARGIN, 12.0, w, 30.0),
            Font::Label,
            TEXT,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        self.text(
            &screen.summary,
            (MARGIN, 42.0, w, 24.0),
            Font::Body,
            TEXT_SOFT,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        let count = screen.lines.len();
        let scroll = scroll.min(max_player_scroll(count));
        let right = RANKING_WIDTH - MARGIN - SCROLLBAR_W;
        let power_x = right - 80.0;
        let left = DT_SINGLELINE | DT_VCENTER;
        let shown = screen.lines.iter().skip(scroll).take(MAX_PLAYERS);
        for (i, line) in shown.enumerate() {
            let y = PLAYERS_Y + i as f32 * PLAYER_H;
            self.fill_rect(MARGIN, y, right - MARGIN, 1.0, BORDER);
            let rank = line.rank.to_string();
            let name_x = MARGIN + 112.0;
            // The tag has its own column, so names written right to left don't move it.
            for (text, x, width, font, color, flags) in [
                (
                    rank.as_str(),
                    MARGIN,
                    34.0,
                    Font::Body,
                    TEXT_SOFT,
                    left | DT_RIGHT,
                ),
                (
                    &line.alliance,
                    MARGIN + 50.0,
                    58.0,
                    Font::Body,
                    TEXT_SOFT,
                    left,
                ),
                (
                    &line.name,
                    name_x,
                    power_x - name_x,
                    Font::Body,
                    TEXT,
                    left | DT_END_ELLIPSIS,
                ),
                (
                    &line.power,
                    power_x,
                    72.0,
                    Font::Button,
                    TEXT,
                    left | DT_RIGHT,
                ),
            ] {
                self.text(text, (x, y, width, PLAYER_H), font, color, flags);
            }
        }
        if count > MAX_PLAYERS {
            let height = MAX_PLAYERS as f32 * PLAYER_H;
            let bar = (RANKING_WIDTH - MARGIN - 4.0, PLAYERS_Y, 4.0, height);
            self.scrollbar_in(bar, MAX_PLAYERS, count, scroll);
        }
    }

    /// A small outlined button in `rect`, greyed while it can't be pressed.
    fn small_button(&mut self, rect: (f32, f32, f32, f32), label: &str, enabled: bool) {
        let (line, ink) = if enabled {
            (BLUE, BLUE)
        } else {
            (BORDER, GREY)
        };
        self.rounded(rect, 5.0, None, Some(line));
        self.text(
            label,
            rect,
            Font::Button,
            ink,
            DT_SINGLELINE | DT_VCENTER | DT_CENTER,
        );
    }

    /// The graph window, onto a DC the size of its client area: rank across, hero power up.
    /// `hover` is the rank pointed at.
    pub fn graph(&mut self, screen: &GraphScreen, hover: Option<usize>) {
        self.fill_rect(0.0, 0.0, GRAPH_WIDTH, GRAPH_HEIGHT, WHITE);
        let ranks = screen.ranks();
        let hover = hover.filter(|r| (1..=ranks).contains(r));
        let w = GRAPH_WIDTH - 2.0 * MARGIN;
        let caption = match hover {
            Some(rank) => screen.caption_at(rank),
            None => screen.caption.clone(),
        };
        for (text, y, font, color) in [
            (&screen.title, 12.0, Font::Label, TEXT),
            (&caption, 42.0, Font::Body, TEXT_SOFT),
        ] {
            let flags = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;
            self.text(text, (MARGIN, y, w, 28.0), font, color, flags);
        }
        let Some(axis) = screen.axis() else {
            return;
        };

        // The axes: a faint line and a label at each round power, and the ranks below.
        let (px, py, pw, ph) = plot(screen.compare);
        let x_of = |rank: usize| px + (rank - 1) as f32 / (ranks - 1).max(1) as f32 * pw;
        let y_of = |power: f64| {
            let up = (power - axis.bottom) / (axis.top - axis.bottom);
            py + ph - up as f32 * ph
        };
        for i in 0..=((axis.top - axis.bottom) / axis.step).round() as usize {
            let power = axis.bottom + i as f64 * axis.step;
            let y = y_of(power);
            self.fill_rect(px, y, pw, 1.0, if i == 0 { GREY } else { BORDER });
            self.text(
                &format!("{:.0}M", power / 1e6),
                (0.0, y - 12.0, px - 8.0, 24.0),
                Font::Small,
                TEXT_SOFT,
                DT_SINGLELINE | DT_VCENTER | DT_RIGHT,
            );
        }
        let every = if ranks > 60 { 50 } else { 10 };
        let marks = std::iter::once(1).chain((every..=ranks).step_by(every));
        for rank in marks {
            self.text(
                &rank.to_string(),
                (x_of(rank) - 24.0, py + ph + 4.0, 48.0, 22.0),
                Font::Small,
                TEXT_SOFT,
                DT_SINGLELINE | DT_VCENTER | DT_CENTER,
            );
        }
        self.text(
            "Rank",
            (px, py + ph + 26.0, pw, 24.0),
            Font::Small,
            TEXT_SOFT,
            DT_SINGLELINE | DT_VCENTER | DT_CENTER,
        );

        // The lines, the strongest server's on top, then the rank pointed at.
        let color = |l: &GraphLine| LINE_COLORS.get(l.color).copied().unwrap_or(GREY);
        for line in screen.lines.iter().rev() {
            let points: Vec<(f32, f32)> = line
                .points
                .iter()
                .map(|p| (x_of(p.rank), y_of(p.power as f64)))
                .collect();
            self.polyline(&points, argb(color(line)), 2.0);
        }
        if let Some(rank) = hover {
            self.fill_rect(x_of(rank), py, 1.0, ph, GREY);
            for line in screen.lines.iter().rev() {
                if let Some(p) = line.at(rank) {
                    let (x, y) = (x_of(rank), y_of(p.power as f64));
                    let ring = Some((argb(WHITE), 2.0));
                    self.circle(x, y, 5.0, Some(argb(color(line))), ring);
                }
            }
        }
        if screen.compare {
            self.graph_list(screen, hover, color);
        }
    }

    /// The servers beside the graph, strongest first: the colour of each one's line, its
    /// number, its hero power together, and at the rank pointed at.
    fn graph_list(
        &mut self,
        screen: &GraphScreen,
        hover: Option<usize>,
        color: impl Fn(&GraphLine) -> u32,
    ) {
        let x = GRAPH_WIDTH - MARGIN - LIST_W;
        let (total_x, at_x) = (x + 84.0, x + 156.0);
        let right = DT_SINGLELINE | DT_VCENTER | DT_RIGHT;
        let heading = hover.map(|r| format!("Rank {r}")).unwrap_or_default();
        for (text, x, width) in [("Total", total_x, 66.0), (&heading, at_x, 80.0)] {
            let rect = (x, PLOT_Y - 8.0, width, 24.0);
            self.text(text, rect, Font::Small, TEXT_SOFT, right);
        }
        let fit = ((PLOT_H - 20.0) / LIST_H) as usize;
        for (i, line) in screen.lines.iter().take(fit).enumerate() {
            let y = PLOT_Y + 20.0 + i as f32 * LIST_H;
            self.fill_rect(x, y, LIST_W, 1.0, BORDER);
            self.fill_rect(x + 4.0, y + LIST_H / 2.0 - 1.0, 16.0, 3.0, color(line));
            self.text(
                &line.server.to_string(),
                (x + 28.0, y, 56.0, LIST_H),
                Font::Label,
                if line.home { BLUE } else { TEXT },
                DT_SINGLELINE | DT_VCENTER,
            );
            let rect = (total_x, y, 66.0, LIST_H);
            self.text(&line.total, rect, Font::Body, TEXT, right);
            if let Some(p) = hover.and_then(|r| line.at(r)) {
                let rect = (at_x, y, 80.0, LIST_H);
                self.text(&power_text(p.power), rect, Font::Button, TEXT, right);
            }
        }
    }

    /// The whole window, onto a DC the size of the client area.
    pub fn screen(&mut self, screen: &Screen) {
        self.fill_rect(0.0, 0.0, WIDTH, HEIGHT, WHITE);

        // Header: the big mark, the headline, and the connection with its dot.
        let (bx, by) = (MARGIN + 6.0, HEADER_Y);
        self.mark(
            bx + BADGE / 2.0,
            by + BADGE / 2.0,
            BADGE / 2.0,
            screen.mark,
            true,
        );
        let tx = bx + BADGE + 18.0;
        let tw = WIDTH - MARGIN - tx;
        self.text(
            &screen.headline,
            (tx, by - 2.0, tw, 42.0),
            Font::Headline,
            TEXT,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        let dot = match screen.connection_mark {
            Mark::Done => GREEN,
            Mark::Failed => RED,
            Mark::Action => AMBER,
            Mark::Pending | Mark::Download | Mark::Off => GREY,
        };
        let cy = by + 52.0;
        self.graphics(|g| {
            let s = self.scale;
            // SAFETY: `g` is valid for this closure; the brush is deleted here.
            unsafe {
                let mut brush: HANDLE = std::ptr::null_mut();
                if GdipCreateSolidFill(argb(dot), &mut brush) == 0 {
                    GdipFillEllipse(g, brush, (tx + 1.0) * s, (cy - 5.0) * s, 10.0 * s, 10.0 * s);
                    GdipDeleteBrush(brush);
                }
            }
        });
        // Errors can be long: they wrap onto a second line.
        self.text(
            &screen.connection,
            (tx + 20.0, cy - 11.0, tw - 20.0, 40.0),
            Font::Body,
            TEXT_SOFT,
            DT_WORDBREAK | DT_END_ELLIPSIS,
        );

        // The rows, in a bordered card.
        let (cx, cw) = (MARGIN, WIDTH - 2.0 * MARGIN);
        self.rounded((cx, CARD_Y, cw, ROWS * ROW_H), 8.0, None, Some(BORDER));
        let rows = std::iter::once(&screen.sign_in).chain(&screen.rows).chain([
            &screen.tasks,
            &screen.trucks,
            &screen.season,
        ]);
        for (i, row) in rows.enumerate() {
            let y = CARD_Y + i as f32 * ROW_H;
            if i > 0 {
                self.fill_rect(cx + 1.0, y, cw - 2.0, 1.0, BORDER);
            }
            let label_w = 130.0;
            self.text(
                row.label,
                (cx + 20.0, y, label_w, ROW_H),
                Font::Label,
                TEXT,
                DT_SINGLELINE | DT_VCENTER,
            );
            let color = match row.mark {
                Mark::Done => GREEN_TEXT,
                Mark::Action => AMBER_TEXT,
                Mark::Failed => RED,
                Mark::Pending | Mark::Download | Mark::Off => TEXT_SOFT,
            };
            // The mark at the right edge, so every row's mark lines up; the text ends beside it.
            let right = cx + cw - 20.0;
            self.mark(right - 12.0, y + ROW_H / 2.0, 12.0, row.mark, false);
            let text_right = right - 24.0 - 10.0;
            let text_left = cx + 20.0 + label_w + 10.0;
            self.text(
                &row.text,
                (text_left, y, text_right - text_left, ROW_H),
                Font::Body,
                color,
                DT_SINGLELINE | DT_VCENTER | DT_RIGHT | DT_END_ELLIPSIS,
            );
        }

        // VS days.
        self.text(
            "VS scores",
            (MARGIN, VS_Y, 200.0, 24.0),
            Font::Label,
            TEXT,
            DT_SINGLELINE | DT_VCENTER,
        );
        if let Some(hint) = &screen.vs_hint {
            self.text(
                hint,
                (WIDTH / 2.0, VS_Y, WIDTH / 2.0 - MARGIN, 24.0),
                Font::Small,
                AMBER_TEXT,
                DT_SINGLELINE | DT_VCENTER | DT_RIGHT | DT_END_ELLIPSIS,
            );
        }
        let tile_w = (cw - 5.0 * TILE_GAP) / 6.0;
        for (d, day) in screen.vs_days.iter().enumerate() {
            let x = MARGIN + d as f32 * (tile_w + TILE_GAP);
            self.rounded((x, TILES_Y, tile_w, TILE_H), 6.0, None, Some(BORDER));
            self.text(
                DAY_NAMES[d],
                (x, TILES_Y + 10.0, tile_w, 24.0),
                Font::Body,
                TEXT,
                DT_SINGLELINE | DT_VCENTER | DT_CENTER,
            );
            let (mx, my) = (x + tile_w / 2.0, TILES_Y + 54.0);
            match day {
                Day::Loaded => self.mark(mx, my, 13.0, Mark::Done, false),
                Day::Today => self.mark(mx, my, 13.0, Mark::Pending, true),
                Day::Missing => self.mark(mx, my, 13.0, Mark::Action, false),
                Day::Gone => self.mark(mx, my, 13.0, Mark::Off, false),
                Day::Later => self.ring(mx, my, 12.0),
            }
        }

        // Footer: the version or an update, the debug log link, and the update button (a
        // child window).
        self.fill_rect(MARGIN, DIVIDER_Y, cw, 1.0, BORDER);
        let link = debug_link(screen.footer.button.is_some());
        self.text(
            "Debug log",
            link,
            Font::Small,
            BLUE,
            DT_SINGLELINE | DT_VCENTER | DT_RIGHT,
        );
        let mut x = MARGIN;
        let my = FOOTER_Y + FOOTER_H / 2.0;
        match screen.footer.mark {
            Some(Mark::Download) => {
                self.download_icon(x + 12.0, my, 22.0);
                x += 38.0;
            }
            Some(mark) => {
                self.mark(x + 12.0, my, 12.0, mark, false);
                x += 38.0;
            }
            None => {}
        }
        let (color, font) = match screen.footer.mark {
            None => (TEXT_SOFT, Font::Small),
            Some(Mark::Failed) => (RED, Font::Body),
            Some(_) => (TEXT, Font::Body),
        };
        let right = link.0 - 12.0;
        self.text(
            &screen.footer.text,
            (x, FOOTER_Y, right - x, FOOTER_H),
            font,
            color,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
    }

    /// The update button, solid blue, filling the DC's `rect` (device pixels).
    pub fn button(&mut self, rect: RECT, label: &str, state: ButtonState) {
        let s = self.scale;
        let (x, y) = (rect.left as f32 / s, rect.top as f32 / s);
        let (w, h) = (
            (rect.right - rect.left) as f32 / s,
            (rect.bottom - rect.top) as f32 / s,
        );
        self.fill_rect(x, y, w, h, WHITE);
        let fill = match (state.enabled, state.pressed) {
            (false, _) => BLUE_DISABLED,
            (true, true) => BLUE_PRESSED,
            (true, false) => BLUE,
        };
        self.rounded((x, y, w, h), 5.0, Some(fill), None);
        if state.focus {
            self.rounded(
                (x + 3.0, y + 3.0, w - 6.0, h - 6.0),
                3.0,
                None,
                Some(0xBFD8F8),
            );
        }
        self.text(
            label,
            (x, y, w, h),
            Font::Button,
            WHITE,
            DT_SINGLELINE | DT_VCENTER | DT_CENTER,
        );
    }
}

/// The app's icon at `size` pixels: a blue scan frame, four corners and a line across.
pub fn app_icon(size: i32) -> HANDLE {
    // SAFETY: the bitmap and its graphics are made, drawn on and released here; the icon is
    // a new handle the caller keeps for the process's life.
    unsafe {
        let mut bitmap: HANDLE = std::ptr::null_mut();
        if GdipCreateBitmapFromScan0(
            size,
            size,
            0,
            PIXEL_FORMAT_32BPP_ARGB,
            std::ptr::null_mut(),
            &mut bitmap,
        ) != 0
        {
            return std::ptr::null_mut();
        }
        let mut g: HANDLE = std::ptr::null_mut();
        if GdipGetImageGraphicsContext(bitmap, &mut g) == 0 {
            GdipSetSmoothingMode(g, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(g, PIXEL_OFFSET_HALF);
            let n = size as f32;
            let mut pen: HANDLE = std::ptr::null_mut();
            if GdipCreatePen1(argb(BLUE), (n * 0.11).max(1.5), UNIT_PIXEL, &mut pen) == 0 {
                GdipSetPenStartCap(pen, LINE_CAP_ROUND);
                GdipSetPenEndCap(pen, LINE_CAP_ROUND);
                GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
                let p = |x: f32, y: f32| PointF { x: x * n, y: y * n };
                let (a, b, l) = (0.12, 0.88, 0.30);
                for corner in [
                    [p(a, a + l), p(a, a), p(a + l, a)],
                    [p(b - l, a), p(b, a), p(b, a + l)],
                    [p(b, b - l), p(b, b), p(b - l, b)],
                    [p(a + l, b), p(a, b), p(a, b - l)],
                ] {
                    GdipDrawLines(g, pen, corner.as_ptr(), 3);
                }
                let line = [p(0.30, 0.5), p(0.70, 0.5)];
                GdipDrawLines(g, pen, line.as_ptr(), 2);
                GdipDeletePen(pen);
            }
            GdipDeleteGraphics(g);
        }
        let mut icon: HANDLE = std::ptr::null_mut();
        GdipCreateHICONFromBitmap(bitmap, &mut icon);
        GdipDisposeImage(bitmap);
        icon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_found_by_position() {
        let x = WIDTH / 2.0;
        assert_eq!(row_at(x, CARD_Y), Some(0));
        assert_eq!(row_at(x, CARD_Y + ROW_H - 1.0), Some(0));
        assert_eq!(row_at(x, CARD_Y + ROW_H), Some(1));
        assert_eq!(
            row_at(x, CARD_Y + ROWS * ROW_H - 1.0),
            Some(ROWS as usize - 1)
        );
        assert_eq!(row_at(x, CARD_Y + ROWS * ROW_H), None);
        assert_eq!(row_at(x, CARD_Y - 1.0), None);
        assert_eq!(row_at(MARGIN - 1.0, CARD_Y + 1.0), None);
        assert_eq!(row_at(WIDTH - MARGIN, CARD_Y + 1.0), None);
    }

    #[test]
    fn the_power_slider_snaps_to_whole_millions() {
        let (sx, sy, sw, _) = SLIDER;
        assert_eq!(slider_power(sx), 0);
        assert_eq!(slider_power(sx - 50.0), 0);
        assert_eq!(slider_power(sx + sw), POWER_MAX);
        assert_eq!(slider_power(sx + sw * 0.401), 40_000_000);
        assert_eq!(slider_power(slider_x(40_000_000)), 40_000_000);
        assert!(on_slider(sx - 2.0, sy + 1.0) && on_slider(sx + sw + 2.0, sy + 1.0));
        assert!(!on_slider(sx + sw / 2.0, sy - 1.0));
        assert!(!on_slider(MARGIN, sy + 1.0));
    }

    #[test]
    fn the_season_window_finds_its_servers() {
        let x = SEASON_WIDTH / 2.0;
        assert_eq!(server_line_at(x, SERVERS_Y, 8, 0), Some(0));
        assert_eq!(server_line_at(x, SERVERS_Y + 7.5 * SERVER_H, 8, 0), Some(7));
        assert_eq!(server_line_at(x, SERVERS_Y + 8.0 * SERVER_H, 9, 0), None);
        assert_eq!(server_line_at(x, SERVERS_Y - 1.0, 8, 0), None);
        assert_eq!(server_line_at(x, SERVERS_Y + SERVER_H, 1, 0), None);
        // Scrolled past the end of 9: the last 8 are in view.
        assert_eq!(server_line_at(x, SERVERS_Y, 9, 5), Some(1));
        assert_eq!(server_line_at(MARGIN - 1.0, SERVERS_Y, 8, 0), None);
        // The buttons on the right; "Graph" is on the server's line.
        let (gx, sx) = (GRAPH_BUTTON.0 + 1.0, SHOW_ALL.0 + 1.0);
        assert!(on_graph_button(gx) && !on_graph_button(x));
        assert_eq!(server_line_at(gx, SERVERS_Y, 8, 0), Some(0));
        assert!(on_show_all(sx, SHOW_ALL.1 + 1.0));
        assert!(!on_show_all(sx, SERVERS_Y) && !on_show_all(x, SHOW_ALL.1 + 1.0));
    }

    #[test]
    fn the_graph_finds_the_rank_pointed_at() {
        let (px, py, pw, _) = plot(true);
        let at = |x| graph_rank_at(x, py + 1.0, true, 200);
        assert_eq!((at(px), at(px + pw)), (Some(1), Some(200)));
        // A little past either end still counts.
        assert_eq!((at(px - 5.0), at(px + pw + 5.0)), (Some(1), Some(200)));
        assert_eq!(at(px + pw * 99.0 / 199.0), Some(100));
        assert_eq!((at(px - 20.0), at(px + pw + 20.0)), (None, None));
        assert_eq!(graph_rank_at(px, py - 1.0, true, 200), None);
        assert_eq!(graph_rank_at(px, py + 1.0, true, 0), None);
        assert_eq!(graph_rank_at(px, py + 1.0, true, 1), Some(1));
    }

    #[test]
    fn the_tasks_window_finds_its_switch_and_lines() {
        assert!(on_tasks_toggle(TASKS_WIDTH - MARGIN - 1.0, TOGGLE.1 + 1.0));
        assert!(!on_tasks_toggle(MARGIN, TOGGLE.1 + 1.0));
        let x = TASKS_WIDTH / 2.0;
        assert_eq!(task_line_at(x, LINES_Y, 2, 0), Some(0));
        assert_eq!(task_line_at(x, LINES_Y + LINE_H, 2, 0), Some(1));
        assert_eq!(task_line_at(x, LINES_Y + 2.0 * LINE_H, 2, 0), None);
        assert_eq!(task_line_at(x, LINES_Y - 1.0, 2, 0), None);
        // Scrolled 3 down a list of 9: the first line shown is the fourth.
        assert_eq!(task_line_at(x, LINES_Y, 9, 3), Some(3));
        // Scrolling stops once the last line is in view.
        assert_eq!(task_line_at(x, LINES_Y, 9, 50), Some(4));
        assert_eq!(
            task_line_at(x, LINES_Y + MAX_LINES as f32 * LINE_H, 9, 0),
            None
        );
    }
}

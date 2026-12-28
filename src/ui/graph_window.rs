//! The graph window: hero power by place in the ranking, for the server picked in the season
//! window or for all of them. Pointing at the graph reads off a place. A one-second timer
//! rereads the shared state and repaints. It opens in the middle of the screen and
//! stays where it is put. It runs on the status window's thread, through its message loop.

#![allow(clippy::upper_case_acronyms)]

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use crate::ui::dock;
use crate::ui::graph::{GraphScreen, Subject, graph_screen};
use crate::ui::paint::{self, HANDLE, Painter, RECT};
use crate::ui::window::{error_box, state, wide};

type HWND = HANDLE;
type WndProc = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;

#[repr(C)]
struct WNDCLASSEXW {
    size: u32,
    style: u32,
    wnd_proc: WndProc,
    cls_extra: i32,
    wnd_extra: i32,
    instance: HANDLE,
    icon: HANDLE,
    cursor: HANDLE,
    background: HANDLE,
    menu_name: *const u16,
    class_name: *const u16,
    icon_small: HANDLE,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HANDLE,
    erase: i32,
    paint: RECT,
    restore: i32,
    inc_update: i32,
    reserved: [u8; 32],
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    size: u32,
    flags: u32,
    hwnd: HWND,
    hover_time: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassExW(class: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: HWND,
        menu: HANDLE,
        instance: HANDLE,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn SendMessageW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn SetTimer(hwnd: HWND, id: usize, ms: u32, func: *const c_void) -> usize;
    fn KillTimer(hwnd: HWND, id: usize) -> i32;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: i32) -> i32;
    fn BeginPaint(hwnd: HWND, paint: *mut PAINTSTRUCT) -> HANDLE;
    fn EndPaint(hwnd: HWND, paint: *const PAINTSTRUCT) -> i32;
    fn TrackMouseEvent(event: *mut TRACKMOUSEEVENT) -> i32;
    fn LoadCursorW(instance: HANDLE, name: *const u16) -> HANDLE;
    fn AdjustWindowRect(rect: *mut RECT, style: u32, menu: i32) -> i32;
    fn GetDpiForSystem() -> u32;
    fn GetSystemMetrics(index: i32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: HANDLE) -> HANDLE;
    fn CreateCompatibleBitmap(hdc: HANDLE, width: i32, height: i32) -> HANDLE;
    fn SelectObject(hdc: HANDLE, object: HANDLE) -> HANDLE;
    fn DeleteObject(object: HANDLE) -> i32;
    fn DeleteDC(hdc: HANDLE) -> i32;
    fn BitBlt(
        dest: HANDLE,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        src: HANDLE,
        src_x: i32,
        src_y: i32,
        rop: u32,
    ) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HANDLE;
}

const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_MINIMIZEBOX: u32 = 0x0002_0000;
const WINDOW_STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;

const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETICON: u32 = 0x0080;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_MOUSELEAVE: u32 = 0x02A3;
const TME_LEAVE: u32 = 0x0002;

const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const SM_CXICON: i32 = 11;
const SM_CXSMICON: i32 = 49;
const SRCCOPY: u32 = 0x00CC_0020;
const CW_USEDEFAULT: i32 = 0x8000_0000_u32 as i32;
const IDC_ARROW: usize = 32512;
const TIMER_ID: usize = 1;

/// Window-thread data.
struct GraphUi {
    window: HWND,
    subject: Subject,
    scale: f32,
    /// What is painted now.
    shown: GraphScreen,
    /// The rank pointed at.
    hover: Option<usize>,
}

thread_local! {
    static GRAPH: RefCell<Option<GraphUi>> = const { RefCell::new(None) };
    static REGISTERED: Cell<bool> = const { Cell::new(false) };
}

/// Opens the window on `subject`, or if it is open, moves it to that and brings it to the front.
pub fn open(subject: Subject) {
    let window = GRAPH.with(|g| {
        let mut g = g.borrow_mut();
        let ui = g.as_mut()?;
        ui.subject = subject;
        ui.hover = None;
        Some(ui.window)
    });
    if let Some(window) = window {
        refresh();
        // SAFETY: the window belongs to this thread.
        unsafe {
            ShowWindow(window, SW_RESTORE);
            SetForegroundWindow(window);
        }
        return;
    }
    if let Err(err) = create(subject) {
        error_box(&format!("The graph can't be opened: {err}"));
    }
}

fn create(subject: Subject) -> Result<(), String> {
    // SAFETY: plain Win32 calls with valid, NUL-terminated strings and zeroed out-parameters;
    // every handle used comes from the call that created it, on this thread.
    unsafe {
        let scale = GetDpiForSystem() as f32 / 96.0;
        let px = |v: f32| (v * scale).round() as i32;
        let instance = GetModuleHandleW(std::ptr::null());
        let class_name = wide("LastWarHQScannerGraph");
        let (icon, small_icon) = (
            paint::app_icon(GetSystemMetrics(SM_CXICON)),
            paint::app_icon(GetSystemMetrics(SM_CXSMICON)),
        );
        if !REGISTERED.get() {
            let class = WNDCLASSEXW {
                size: size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                wnd_proc: window_proc,
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon,
                cursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW as *const u16),
                background: std::ptr::null_mut(),
                menu_name: std::ptr::null(),
                class_name: class_name.as_ptr(),
                icon_small: small_icon,
            };
            if RegisterClassExW(&class) == 0 {
                return Err("cannot register the window class".into());
            }
            REGISTERED.set(true);
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: px(paint::GRAPH_WIDTH),
            bottom: px(paint::GRAPH_HEIGHT),
        };
        AdjustWindowRect(&mut rect, WINDOW_STYLE, 0);
        let title = wide("LastWarHQ Scanner · Hero power graph");
        let window = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WINDOW_STYLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rect.right - rect.left,
            rect.bottom - rect.top,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null_mut(),
        );
        if window.is_null() {
            return Err("cannot create the window".into());
        }
        SendMessageW(window, WM_SETICON, 1, icon as isize);
        SendMessageW(window, WM_SETICON, 0, small_icon as isize);
        let shown = current_screen(subject);
        GRAPH.with(|g| {
            *g.borrow_mut() = Some(GraphUi {
                window,
                subject,
                scale,
                shown,
                hover: None,
            })
        });
        SetTimer(window, TIMER_ID, 1000, std::ptr::null());
        dock::centre(window);
        ShowWindow(window, SW_SHOW);
    }
    Ok(())
}

/// The graph of `subject` as of now.
fn current_screen(subject: Subject) -> GraphScreen {
    let s = state();
    graph_screen(&s.season, &s.rankings, s.home_server(), subject)
}

/// Rereads the shared state and repaints if the screen changed. The window data is not borrowed
/// while Windows is called, which may call the window procedure back.
fn refresh() {
    let Some(subject) = GRAPH.with(|g| g.borrow().as_ref().map(|u| u.subject)) else {
        return;
    };
    let next = current_screen(subject);
    let window = GRAPH.with(|g| {
        let mut g = g.borrow_mut();
        let ui = g.as_mut()?;
        if ui.shown == next {
            return None;
        }
        ui.shown = next;
        Some(ui.window)
    });
    if let Some(window) = window {
        // SAFETY: the window belongs to this thread.
        unsafe { InvalidateRect(window, std::ptr::null(), 0) };
    }
}

/// Paints the whole client area through an off-screen bitmap, so it never flickers.
fn paint_window(hwnd: HWND) {
    let Some((scale, screen, hover)) = GRAPH.with(|g| {
        g.borrow()
            .as_ref()
            .map(|u| (u.scale, u.shown.clone(), u.hover))
    }) else {
        return;
    };
    let (w, h) = (
        (paint::GRAPH_WIDTH * scale).round() as i32,
        (paint::GRAPH_HEIGHT * scale).round() as i32,
    );
    // SAFETY: BeginPaint/EndPaint pair on this window; the memory DC and bitmap are made,
    // used and deleted here, with the DC's original bitmap selected back first.
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mem = CreateCompatibleDC(hdc);
        let bitmap = CreateCompatibleBitmap(hdc, w, h);
        let old = SelectObject(mem, bitmap);
        Painter::new(mem, scale).graph(&screen, hover);
        BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteObject(bitmap);
        DeleteDC(mem);
        EndPaint(hwnd, &ps);
    }
}

/// Follows the mouse to the client-area point (device pixels), or off the window.
fn point_at(at: Option<(i32, i32)>) {
    let window = GRAPH.with(|g| {
        let mut g = g.borrow_mut();
        let ui = g.as_mut()?;
        let hover = at.and_then(|(x, y)| {
            let (x, y) = (x as f32 / ui.scale, y as f32 / ui.scale);
            paint::graph_rank_at(x, y, ui.shown.compare, ui.shown.ranks())
        });
        (hover != ui.hover).then(|| {
            ui.hover = hover;
            ui.window
        })
    });
    if let Some(window) = window {
        // SAFETY: the window belongs to this thread.
        unsafe { InvalidateRect(window, std::ptr::null(), 0) };
    }
}

fn destroyed() {
    if let Some(ui) = GRAPH.with(|g| g.borrow_mut().take()) {
        // SAFETY: the timer was made for this window, which is going.
        unsafe { KillTimer(ui.window, TIMER_ID) };
    }
}

/// The window procedure. A panic must not unwind into Windows (that aborts the process), so
/// one is caught, reported, and this window closed.
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        handle_message(hwnd, msg, wparam, lparam)
    })) {
        Ok(result) => result,
        Err(panic) => {
            let what = crate::app::panic_text(panic.as_ref());
            error_box(&format!(
                "The graph window hit an internal error and will close:\n{what}"
            ));
            // SAFETY: `hwnd` is this window.
            unsafe { DestroyWindow(hwnd) };
            0
        }
    }
}

fn handle_message(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    match msg {
        WM_TIMER => refresh(),
        WM_PAINT => {
            paint_window(hwnd);
            return 0;
        }
        // Painting covers the whole client area.
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT {
                size: size_of::<TRACKMOUSEEVENT>() as u32,
                flags: TME_LEAVE,
                hwnd,
                hover_time: 0,
            };
            // SAFETY: `track` is a valid request for this window, read during the call.
            unsafe { TrackMouseEvent(&mut track) };
            // The low and high words of `lparam` are the signed client x and y.
            point_at(Some((lparam as i16 as i32, (lparam >> 16) as i16 as i32)));
        }
        WM_MOUSELEAVE => point_at(None),
        WM_CLOSE => {
            // SAFETY: `hwnd` is this window.
            unsafe { DestroyWindow(hwnd) };
            return 0;
        }
        WM_DESTROY => destroyed(),
        _ => {}
    }
    // SAFETY: default handling for every message, with the arguments Windows passed.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

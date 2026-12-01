//! The preload's progress window (`victory.exe play`, the first start of a new
//! build, or F1's PRELOAD SHADERS): the step, how far it is and about how long is
//! left, with "Skip: compile while playing" and "Cancel", as foxhound's launcher
//! and VIctory-NVIDIA's `scripts\preload-window.ps1` show it. Drawn with GDI on a
//! thread of its own, before the title runs; `VICTORY_PRELOAD_WINDOW=0`: none,
//! the progress in the console alone.
//!
//! The preload runs as a child (`victory preload`) in a job object, with the
//! processes it starts in turn (`victory warm`): skipping or cancelling ends
//! them all, and what they did is kept.

use std::io::BufRead;
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER,
    DT_LEFT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, DeleteObject, DrawTextW, EndPaint, FillRect, FrameRect, HFONT,
    InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::TerminateProcess;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetThreadDpiAwarenessContext};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics,
    IDC_ARROW, LoadCursorW, MSG, PostQuitMessage, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW,
    SetForegroundWindow, SetTimer, ShowWindow, TranslateMessage, WM_CLOSE, WM_DESTROY, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_PAINT, WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
};

/// What the window's buttons asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    /// Nothing: the preload ran to its end (or ended by itself).
    None,
    /// "Skip: compile while playing": the game starts now.
    Skip,
    /// "Cancel" (or the window closed): the game does not start.
    Cancel,
}

/// How far the preload is, read from its lines ([`Progress::read`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Progress {
    /// 0 before the first step; 1 shaders, 2 pipelines, 3 the pipeline library.
    pub(crate) step: u8,
    pub(crate) done: u64,
    pub(crate) total: u64,
    /// When the step began, for the time left.
    began: Instant,
}

impl Progress {
    fn new() -> Self {
        Progress { step: 0, done: 0, total: 0, began: Instant::now() }
    }

    fn enter(&mut self, step: u8, total: u64) {
        if self.step != step {
            self.began = Instant::now();
            self.done = 0;
        }
        self.step = step;
        self.total = total;
    }

    /// Takes in one line of `victory preload` (translate.rs, warm.rs).
    pub(crate) fn read(&mut self, line: &str) {
        let line = line.trim();
        let words: Vec<&str> = line.split_whitespace().collect();
        let num = |w: Option<&&str>| w.and_then(|w| w.trim_end_matches([',', ';']).parse::<u64>().ok());
        if line.starts_with("translating ") && line.contains(" shaders of ") {
            // "translating <n> shaders of <file>": one line a file holding any.
            if let Some(n) = num(words.get(1)) {
                let total = if self.step == 1 { self.total + n } else { n };
                self.enter(1, total);
            }
        } else if line.contains(" shaders in the cache, ") {
            if let Some(n) = num(words.first()) {
                if self.step != 1 {
                    self.enter(1, self.total.max(n));
                }
                self.done = n.min(self.total.max(n));
                self.total = self.total.max(self.done);
            }
        } else if line.contains(" pipelines known, ") && line.contains(" to make") {
            // "<k> pipelines known, ... ; <n> to make, <j> processes"
            let at = words.iter().position(|w| *w == "to").filter(|&i| i > 0);
            if let Some(n) = at.and_then(|i| num(words.get(i - 1))) {
                self.enter(2, n);
            }
        } else if line.starts_with("into the pipeline library: ") {
            if let Some(n) = num(words.get(4)) {
                self.enter(3, n);
            }
        } else if words.len() >= 4 && words[1] == "of" && (self.step == 2 || self.step == 3) {
            // "<n> of <total>, <s> s" (pipelines) or "<n> of <total> in the library, <s> s"
            if let (Some(n), Some(total)) = (num(words.first()), num(words.get(2))) {
                self.total = total;
                self.done = n.min(total);
            }
        }
    }

    fn fraction(&self) -> f64 {
        if self.total == 0 { 0.0 } else { (self.done as f64 / self.total as f64).clamp(0.0, 1.0) }
    }

    /// "about 4 minutes left", once there is enough to go by.
    fn left(&self) -> String {
        let spent = self.began.elapsed().as_secs_f64();
        if self.done == 0 || spent < 3.0 || self.total <= self.done {
            return "working out the time left".to_owned();
        }
        let left = (self.total - self.done) as f64 * spent / self.done as f64;
        match left {
            s if s < 50.0 => "less than a minute left".to_owned(),
            s if s < 90.0 => "about a minute left".to_owned(),
            s => format!("about {} minutes left", (s / 60.0).round() as u64),
        }
    }

    /// The step's name and the line under the bar.
    fn texts(&self) -> (String, String) {
        let count = format!("{} of {}, {}.", grouped(self.done), grouped(self.total), self.left());
        match self.step {
            1 => (
                "Translating shaders (step 1 of 3)".to_owned(),
                format!("{count} Every shader of the title is translated once for each new victory.exe, so that the game does not stop to make one while you play."),
            ),
            2 => (
                "Compiling pipelines (step 2 of 3)".to_owned(),
                format!("{count} The graphics driver compiles the pipelines earlier runs used (after an update, or the first time from this folder)."),
            ),
            3 => (
                "Storing pipelines for loading (step 3 of 3)".to_owned(),
                format!("{count} Those the game makes while it loads, and the slow ones."),
            ),
            _ => ("Starting".to_owned(), "Looking for the title's shaders.".to_owned()),
        }
    }
}

/// 88553 as "88,553".
pub(crate) fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// What the window and the thread reading the preload share.
struct Shared {
    progress: Mutex<Progress>,
    choice: AtomicU8,
    finished: AtomicBool,
    /// The job the preload runs in, and the preload's own process (where the job
    /// could not be made), as `HANDLE`s.
    job: AtomicIsize,
    process: AtomicIsize,
    /// The button the pointer is over: 0 none, 1 skip, 2 cancel.
    hover: AtomicU8,
}

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

const CHOICE_NONE: u8 = 0;
const CHOICE_SKIP: u8 = 1;
const CHOICE_CANCEL: u8 = 2;

/// Runs `command` (a `victory preload`) with its lines in this console and, unless
/// `VICTORY_PRELOAD_WINDOW=0`, the progress window; returns how it ended and the
/// button pressed.
pub(crate) fn run(mut command: std::process::Command) -> (std::io::Result<std::process::ExitStatus>, Choice) {
    let window = std::env::var("VICTORY_PRELOAD_WINDOW").map_or(true, |v| v.trim() != "0");
    if !window {
        return (command.status(), Choice::None);
    }
    let shared = SHARED
        .get_or_init(|| {
            Arc::new(Shared {
                progress: Mutex::new(Progress::new()),
                choice: AtomicU8::new(CHOICE_NONE),
                finished: AtomicBool::new(false),
                job: AtomicIsize::new(0),
                process: AtomicIsize::new(0),
                hover: AtomicU8::new(0),
            })
        })
        .clone();
    let mut child = match command.stdout(std::process::Stdio::piped()).spawn() {
        Ok(child) => child,
        Err(e) => return (Err(e), Choice::None),
    };
    let process = child.as_raw_handle() as HANDLE;
    shared.process.store(process as isize, Ordering::SeqCst);
    // SAFETY: a job of our own with the limit set on it, the child's handle owned
    // by `child` for as long as this runs; the job's handle is closed below.
    let job = unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if !job.is_null() {
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let set = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if set == 0 || AssignProcessToJobObject(job, process) == 0 {
                CloseHandle(job);
                std::ptr::null_mut()
            } else {
                job
            }
        } else {
            job
        }
    };
    shared.job.store(job as isize, Ordering::SeqCst);
    let ui = std::thread::Builder::new().name("victory-preload-window".to_owned()).spawn(window_thread).ok();
    if let Some(out) = child.stdout.take() {
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            println!("{line}");
            if let Ok(mut p) = shared.progress.lock() {
                p.read(&line);
            }
        }
    }
    let status = child.wait();
    shared.finished.store(true, Ordering::SeqCst);
    if let Some(ui) = ui {
        let _ = ui.join();
    }
    shared.process.store(0, Ordering::SeqCst);
    let job = shared.job.swap(0, Ordering::SeqCst) as HANDLE;
    if !job.is_null() {
        // SAFETY: the job made above, closed once.
        unsafe { CloseHandle(job) };
    }
    let choice = match shared.choice.load(Ordering::SeqCst) {
        CHOICE_SKIP => Choice::Skip,
        CHOICE_CANCEL => Choice::Cancel,
        _ => Choice::None,
    };
    (status, choice)
}

/// Ends the preload and what it started (a button, or the window closed).
fn stop(shared: &Shared, choice: u8) {
    if shared.choice.compare_exchange(CHOICE_NONE, choice, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return;
    }
    let job = shared.job.load(Ordering::SeqCst) as HANDLE;
    let process = shared.process.load(Ordering::SeqCst) as HANDLE;
    // SAFETY: handles that stay open until `run` has seen the child end.
    unsafe {
        if !job.is_null() {
            TerminateJobObject(job, 1);
        } else if !process.is_null() {
            TerminateProcess(process, 1);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Client size at 96 dpi.
const WIDTH: i32 = 620;
const HEIGHT: i32 = 270;

/// The two buttons, at 96 dpi: skip, cancel.
fn buttons() -> [RECT; 2] {
    [
        RECT { left: 248, top: 206, right: 478, bottom: 244 },
        RECT { left: 490, top: 206, right: 592, bottom: 244 },
    ]
}

fn scaled(r: &RECT, dpi: i32) -> RECT {
    let s = |v: i32| v * dpi / 96;
    RECT { left: s(r.left), top: s(r.top), right: s(r.right), bottom: s(r.bottom) }
}

fn window_thread() {
    // SAFETY: a window of this thread, its class and message loop; every call
    // gets pointers to buffers that outlive it.
    unsafe {
        // This thread only: the layer sets the process's own awareness later.
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let dpi = GetDpiForSystem().max(96) as i32;
        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("VictoryPreloadWindow");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        RegisterClassExW(&wc);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = RECT { left: 0, top: 0, right: WIDTH * dpi / 96, bottom: HEIGHT * dpi / 96 };
        AdjustWindowRectEx(&mut r, style, 0, 0);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - h) / 2);
        let title = wide("VIctory-Best: getting ready");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            style,
            x.max(0),
            y.max(0),
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetTimer(hwnd, 1, 250, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

/// The button under a point of the client area, at the window's dpi.
fn button_at(lparam: LPARAM, dpi: i32) -> u8 {
    let (x, y) = ((lparam & 0xffff) as i16 as i32, ((lparam >> 16) & 0xffff) as i16 as i32);
    for (i, b) in buttons().iter().enumerate() {
        let b = scaled(b, dpi);
        if x >= b.left && x < b.right && y >= b.top && y < b.bottom {
            return i as u8 + 1;
        }
    }
    0
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(shared) = SHARED.get() else {
        // SAFETY: the default handling of a message of this window.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };
    // SAFETY: plain GDI and window calls on this thread's own window.
    unsafe {
        let dpi = GetDpiForSystem().max(96) as i32;
        match msg {
            WM_TIMER => {
                if shared.finished.load(Ordering::SeqCst) {
                    DestroyWindow(hwnd);
                } else {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                0
            }
            WM_MOUSEMOVE => {
                let over = button_at(lparam, dpi);
                if shared.hover.swap(over, Ordering::Relaxed) != over {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                0
            }
            WM_LBUTTONUP => {
                match button_at(lparam, dpi) {
                    1 => stop(shared, CHOICE_SKIP),
                    2 => stop(shared, CHOICE_CANCEL),
                    _ => {}
                }
                0
            }
            WM_CLOSE => {
                // As "Cancel"; the window goes once the preload has ended.
                stop(shared, CHOICE_CANCEL);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            WM_PAINT => {
                paint(hwnd, shared, dpi);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn font(height: i32, weight: i32, dpi: i32) -> HFONT {
    let face = wide("Segoe UI");
    // SAFETY: a font made from a NUL-terminated face name; deleted by the caller.
    unsafe {
        CreateFontW(
            -(height * dpi / 96),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            u32::from(DEFAULT_CHARSET),
            u32::from(OUT_DEFAULT_PRECIS),
            u32::from(CLIP_DEFAULT_PRECIS),
            u32::from(CLEARTYPE_QUALITY),
            0,
            face.as_ptr(),
        )
    }
}

fn paint(hwnd: HWND, shared: &Shared, dpi: i32) {
    let progress = shared.progress.lock().map(|p| p.clone()).unwrap_or_else(|_| Progress::new());
    let (step, detail) = if shared.choice.load(Ordering::SeqCst) != CHOICE_NONE {
        ("Stopping".to_owned(), "What is done is kept.".to_owned())
    } else {
        progress.texts()
    };
    let s = |v: i32| v * dpi / 96;
    // SAFETY: drawing into the paint DC of this window, with objects made and
    // deleted here.
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        let fill = |r: RECT, color: u32| {
            let brush = CreateSolidBrush(color);
            FillRect(dc, &r, brush);
            DeleteObject(brush);
        };
        fill(RECT { left: 0, top: 0, right: s(WIDTH), bottom: s(HEIGHT) }, rgb(27, 29, 35));
        SetBkMode(dc, TRANSPARENT as i32);
        let text = |t: &str, r: RECT, f: HFONT, color: u32, how: u32| {
            let old = SelectObject(dc, f);
            SetTextColor(dc, color);
            let mut r = r;
            let w: Vec<u16> = t.encode_utf16().collect();
            DrawTextW(dc, w.as_ptr(), w.len() as i32, &mut r, how);
            SelectObject(dc, old);
        };
        let (big, mid, small) = (font(30, 600, dpi), font(17, 400, dpi), font(14, 400, dpi));
        let white = rgb(240, 240, 240);
        text("Getting ready", RECT { left: s(28), top: s(20), right: s(592), bottom: s(64) }, big, white, DT_LEFT | DT_SINGLELINE);
        text(&step, RECT { left: s(28), top: s(74), right: s(592), bottom: s(98) }, mid, rgb(225, 225, 225), DT_LEFT | DT_SINGLELINE);
        let bar = RECT { left: s(28), top: s(106), right: s(592), bottom: s(122) };
        fill(bar, rgb(216, 218, 222));
        let filled = bar.left + ((bar.right - bar.left) as f64 * progress.fraction()) as i32;
        if filled > bar.left {
            fill(RECT { right: filled, ..bar }, rgb(30, 140, 50));
        }
        let detail = format!("{detail} Skip starts the game now: what is done is kept, the rest is made at the next start or as scenes need it.");
        text(&detail, RECT { left: s(28), top: s(130), right: s(592), bottom: s(198) }, small, rgb(200, 202, 208), DT_LEFT | DT_WORDBREAK);
        let hover = shared.hover.load(Ordering::Relaxed);
        for (i, (b, label)) in buttons().iter().zip(["Skip: compile while playing", "Cancel"]).enumerate() {
            let b = scaled(b, dpi);
            fill(b, if hover == i as u8 + 1 { rgb(58, 62, 72) } else { rgb(40, 43, 51) });
            let edge = CreateSolidBrush(rgb(110, 115, 128));
            FrameRect(dc, &b, edge);
            DeleteObject(edge);
            text(label, b, mid, white, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        for f in [big, mid, small] {
            DeleteObject(f);
        }
        EndPaint(hwnd, &ps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window follows the lines `victory preload` writes (translate.rs, warm.rs).
    #[test]
    fn the_steps_are_read_from_the_preloads_lines() {
        let mut p = Progress::new();
        p.read("Preloading shaders: every shader of the title is translated, then the pipelines the game");
        assert_eq!((p.step, p.done, p.total), (0, 0, 0));
        p.read("translating 25000 shaders of shaders.rpf");
        p.read("translating 812 shaders of game_scarlett_master.exe");
        assert_eq!((p.step, p.total), (1, 25812));
        p.read("2000 shaders in the cache, 3 s");
        assert_eq!((p.step, p.done, p.total), (1, 2000, 25812));
        p.read("88799 pipelines known, 0 made before (db26487930275ac6, on NVIDIA GeForce RTX 5070 Ti), 0 bad; 4552 to make, 10 processes");
        assert_eq!((p.step, p.done, p.total), (2, 0, 4552));
        p.read("1000 of 4552, 31 s");
        assert_eq!((p.step, p.done, p.total), (2, 1000, 4552));
        p.read("0 made in 0 s (0 have no host pipeline, 0 ended their process); ms each: median 0.0");
        assert_eq!((p.step, p.done), (2, 1000));
        p.read("into the pipeline library: 6903 pipelines (loading and slow ones), 10 threads");
        assert_eq!((p.step, p.done, p.total), (3, 0, 6903));
        p.read("4500 of 6903 in the library, 8 s");
        assert_eq!((p.step, p.done, p.total), (3, 4500, 6903));
        assert!((p.fraction() - 4500.0 / 6903.0).abs() < 1e-9);
    }

    #[test]
    fn counts_are_grouped_by_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(88553), "88,553");
        assert_eq!(grouped(1234567), "1,234,567");
    }
}

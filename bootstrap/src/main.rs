// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
// term under section 7(b) (preserve the author attributions) — see LICENSE and
// LICENSE-ADDITIONAL-TERMS.md at the root of this repository.

//! Tiny installer for ZombieBuddy_PRO — native Win32 UI.
//!
//! Downloads the current build from the same `launcher.json` the app itself
//! updates from, verifies its sha256, then starts it. On later runs it only
//! compares versions and launches, so the user keeps one small entry point.
//!
//! No GUI framework: the window, the progress bar and the button are plain
//! Win32 controls, and HTTPS goes through WinHTTP, both of which ship with
//! Windows. That keeps the binary in the hundreds of KB and makes it render
//! exactly like every other Windows dialog (system font, DPI aware, themed
//! progress bar).

#![windows_subsystem = "windows"]

use std::ffi::c_void;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::Mutex;

// OSS first; the GitHub release copy is only a mirror for users who cannot
// reach Aliyun. The VPS is not a download source (uplink too small).
const MANIFESTS: [&str; 2] = [
    "https://zbbin-launcher.oss-cn-beijing.aliyuncs.com/launcher.json",
    "https://github.com/wu-bao/ZombieBuddy_PRO/releases/download/zb-latest/launcher.json",
];

const WM_APP_REFRESH: u32 = 0x8000 + 1;
const WM_APP_CLOSE: u32 = 0x8000 + 2;

const ID_BUTTON: usize = 1;

// Control ids, so the refresh handler can reach them.
static HWND_MAIN: AtomicIsize = AtomicIsize::new(0);
static HWND_STATUS: AtomicIsize = AtomicIsize::new(0);
static HWND_DETAIL: AtomicIsize = AtomicIsize::new(0);
static HWND_NOTES: AtomicIsize = AtomicIsize::new(0);
static HWND_BAR: AtomicIsize = AtomicIsize::new(0);
static HWND_BUTTON: AtomicIsize = AtomicIsize::new(0);

static CANCEL: AtomicU32 = AtomicU32::new(0);

/// UI scale in 1/1000 units. The design below is laid out for 96 dpi at 2x;
/// higher system DPI multiplies it again and the window is clamped to the work
/// area so it always fits a laptop screen.
static SCALE_MILLI: AtomicU32 = AtomicU32::new(2000);

/// Everything the worker thread wants the UI thread to show.
struct Phase {
    status: String,
    detail: String,
    notes: String,
    pct: u32,
    running: bool,
    error: Option<String>,
    error_shown: bool,
    done: bool,
}

static PHASE: Mutex<Phase> = Mutex::new(Phase {
    status: String::new(),
    detail: String::new(),
    notes: String::new(),
    pct: 0,
    running: false,
    error: None,
    error_shown: false,
    done: false,
});

// ---------------------------------------------------------------------------
// Win32 bindings
// ---------------------------------------------------------------------------

type Hwnd = isize;
type Hinstance = isize;
type Hbrush = isize;

#[repr(C)]
struct WndClassW {
    style: u32,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: Hinstance,
    h_icon: isize,
    h_cursor: isize,
    hbr_background: Hbrush,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt_x: i32,
    pt_y: i32,
}

#[repr(C)]
struct InitCommonControlsEx {
    dw_size: u32,
    dw_icc: u32,
}

const WS_CHILD: u32 = 0x4000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_MINIMIZEBOX: u32 = 0x0002_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const BS_PUSHBUTTON: u32 = 0;
const PBS_SMOOTH: u32 = 0x0000_0001;
const SS_LEFT: u32 = 0x0000_0000;
const SW_SHOW: i32 = 5;
const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_COMMAND: u32 = 0x0111;
const WM_SETFONT: u32 = 0x0030;
const PBM_SETPOS: u32 = 0x0402;
const PBM_SETRANGE32: u32 = 0x0406;
const COLOR_WINDOW: usize = 5;
const IDC_ARROW: usize = 32512;
const DEFAULT_CHARSET: u32 = 1;
const CLEARTYPE_QUALITY: u32 = 5;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const MB_OK: u32 = 0x0000_0000;
const MB_ICONERROR: u32 = 0x0000_0010;
const ICC_PROGRESS_CLASS: u32 = 0x0000_0020;
const SPI_GETWORKAREA: u32 = 0x0030;

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Hwnd,
        menu: isize,
        instance: Hinstance,
        param: *mut c_void,
    ) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(hwnd: Hwnd) -> i32;
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    fn UpdateWindow(hwnd: Hwnd) -> i32;
    fn SendMessageW(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn PostMessageW(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn SetWindowTextW(hwnd: Hwnd, text: *const u16) -> i32;
    fn EnableWindow(hwnd: Hwnd, enable: i32) -> i32;
    fn MessageBoxW(hwnd: Hwnd, text: *const u16, caption: *const u16, kind: u32) -> i32;
    fn LoadCursorW(instance: Hinstance, name: *const u16) -> isize;
    fn SetProcessDPIAware() -> i32;
    fn GetDpiForSystem() -> u32;
    fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, win_ini: u32) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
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
    ) -> isize;
}

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(icc: *const InitCommonControlsEx) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Hinstance;
}

// WinHTTP
#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access_type: u32,
        proxy: *const u16,
        proxy_bypass: *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpConnect(session: *mut c_void, host: *const u16, port: u16, reserved: u32)
        -> *mut c_void;
    fn WinHttpOpenRequest(
        connect: *mut c_void,
        verb: *const u16,
        object: *const u16,
        version: *const u16,
        referrer: *const u16,
        accept_types: *const *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpSetTimeouts(
        handle: *mut c_void,
        resolve: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpSetOption(handle: *mut c_void, option: u32, buffer: *mut c_void, len: u32) -> i32;
    fn WinHttpSendRequest(
        request: *mut c_void,
        headers: *const u16,
        headers_len: u32,
        optional: *mut c_void,
        optional_len: u32,
        total_len: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: *mut c_void, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: *mut c_void,
        info_level: u32,
        name: *const u16,
        buffer: *mut c_void,
        buffer_len: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(
        request: *mut c_void,
        buffer: *mut c_void,
        to_read: u32,
        read: *mut u32,
    ) -> i32;
    fn WinHttpCloseHandle(handle: *mut c_void) -> i32;
}

const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_CONTENT_LENGTH: u32 = 5;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const WINHTTP_OPTION_REDIRECT_POLICY: u32 = 110;
const WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS: u32 = 2;
const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn last_err(what: &str) -> String {
    format!("{what}失败（WinHTTP 错误 {}）", std::io::Error::last_os_error())
}

// ---------------------------------------------------------------------------
// entry point
// ---------------------------------------------------------------------------

fn main() {
    unsafe {
        SetProcessDPIAware();
        let controls = InitCommonControlsEx {
            dw_size: std::mem::size_of::<InitCommonControlsEx>() as u32,
            dw_icc: ICC_PROGRESS_CLASS,
        };
        InitCommonControlsEx(&controls);
    }

    if let Err(err) = unsafe { create_window() } {
        unsafe { ui_error(&err) };
        std::process::exit(1);
    }
}

/// 960x540 at 96 dpi is the design size: twice the old dialog, still readable
/// on a 1366x768 laptop. Higher DPI scales it up, and a work-area clamp keeps
/// the bottom controls on screen.
unsafe fn design_scale() -> f64 {
    let dpi = GetDpiForSystem();
    let dpi = if dpi == 0 { 96 } else { dpi } as f64;
    // Follow the system DPI, but never balloon past 1.6x: a 300% desktop must
    // still get a dialog, not a wall.
    let mut scale = (dpi / 96.0).clamp(1.0, 1.6);

    let mut work: Rect = std::mem::zeroed();
    if SystemParametersInfoW(
        SPI_GETWORKAREA,
        0,
        &mut work as *mut Rect as *mut c_void,
        0,
    ) != 0
    {
        let width = (work.right - work.left) as f64;
        let height = (work.bottom - work.top) as f64;
        let fit = (width * 0.85 / 760.0).min(height * 0.85 / 460.0);
        if fit > 0.0 && scale > fit {
            scale = fit;
        }
    }
    scale.max(0.55)
}

unsafe fn create_window() -> Result<(), String> {
    let scale = design_scale();
    SCALE_MILLI.store((scale * 1000.0) as u32, Ordering::SeqCst);
    let instance = GetModuleHandleW(std::ptr::null());
    let class_name = wide("ZombieBuddySetupWnd");
    let class = WndClassW {
        style: 0,
        lpfn_wnd_proc: Some(wnd_proc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance: instance,
        h_icon: 0,
        h_cursor: LoadCursorW(0, IDC_ARROW as *const u16),
        hbr_background: (COLOR_WINDOW + 1) as Hbrush,
        lpsz_menu_name: std::ptr::null(),
        lpsz_class_name: class_name.as_ptr(),
    };
    if RegisterClassW(&class) == 0 {
        return Err("注册窗口类失败".to_string());
    }

    let hwnd = CreateWindowExW(
        0,
        class_name.as_ptr(),
        wide("ZombieBuddy_PRO 安装程序").as_ptr(),
        WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
        0x8000_0000u32 as i32, // CW_USEDEFAULT
        0x8000_0000u32 as i32,
        (760.0 * scale) as i32,
        (460.0 * scale) as i32,
        0,
        0,
        instance,
        std::ptr::null_mut(),
    );
    if hwnd == 0 {
        return Err("创建窗口失败".to_string());
    }
    HWND_MAIN.store(hwnd, Ordering::SeqCst);

    ShowWindow(hwnd, SW_SHOW);
    UpdateWindow(hwnd);
    start_install();

    let mut msg: Msg = std::mem::zeroed();
    while GetMessageW(&mut msg, 0, 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    Ok(())
}

unsafe extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize {
    match msg {
        WM_CREATE => {
            build_controls(hwnd);
            refresh_ui(hwnd);
            0
        }
        WM_COMMAND if w_param & 0xFFFF == ID_BUTTON => {
            let running = PHASE.lock().map(|p| p.running).unwrap_or(false);
            if running {
                // cancel: the worker only reads a flag between chunks, and the
                // partial file is disposable, so leaving immediately is safest
                CANCEL.store(1, Ordering::SeqCst);
                std::process::exit(0);
            }
            start_install();
            0
        }
        WM_APP_REFRESH => {
            refresh_ui(hwnd);
            0
        }
        WM_APP_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

unsafe fn build_controls(hwnd: Hwnd) {
    let instance = GetModuleHandleW(std::ptr::null());
    let scale = SCALE_MILLI.load(Ordering::SeqCst) as f64 / 1000.0;
    let sc = |v: i32| (v as f64 * scale).round() as i32;
    let font = |px: i32, weight: i32| {
        CreateFontW(
            -sc(px),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            CLEARTYPE_QUALITY,
            0,
            wide("Segoe UI").as_ptr(),
        )
    };
    let body = font(16, FW_NORMAL);
    let title_font = font(30, FW_SEMIBOLD);
    let small = font(13, FW_NORMAL);

    let child = |class: &str, text: &str, style: u32, x: i32, y: i32, w: i32, h: i32| {
        CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(text).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            sc(x),
            sc(y),
            sc(w),
            sc(h),
            hwnd,
            0,
            instance,
            std::ptr::null_mut(),
        )
    };

    let title = child("STATIC", "ZombieBuddy_PRO", SS_LEFT, 40, 26, 680, 46);
    SendMessageW(title, WM_SETFONT, title_font as usize, 1);

    let status = child("STATIC", "准备中…", SS_LEFT, 40, 78, 680, 26);
    SendMessageW(status, WM_SETFONT, body as usize, 1);
    HWND_STATUS.store(status, Ordering::SeqCst);

    let bar = child("msctls_progress32", "", PBS_SMOOTH, 40, 116, 680, 16);
    SendMessageW(bar, PBM_SETRANGE32, 0, 1000);
    HWND_BAR.store(bar, Ordering::SeqCst);

    let detail = child("STATIC", "", SS_LEFT, 40, 140, 680, 22);
    SendMessageW(detail, WM_SETFONT, small as usize, 1);
    HWND_DETAIL.store(detail, Ordering::SeqCst);

    // Fixed pitch instead of the release notes: this window is the first thing
    // a new user sees, and a changelog means nothing before the first install.
    let pitch = child(
        "STATIC",
        "ZombieBuddy_PRO 是为小白而生的 ZombieBuddy 一键安装器。
快速 · 方便 · 简单",
        SS_LEFT,
        40,
        178,
        680,
        52,
    );
    SendMessageW(pitch, WM_SETFONT, small as usize, 1);
    HWND_NOTES.store(pitch, Ordering::SeqCst);

    let button = CreateWindowExW(
        0,
        wide("BUTTON").as_ptr(),
        wide("取消").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
        sc(600),
        sc(372),
        sc(96),
        sc(34),
        hwnd,
        ID_BUTTON as isize,
        instance,
        std::ptr::null_mut(),
    );
    SendMessageW(button, WM_SETFONT, body as usize, 1);
    HWND_BUTTON.store(button, Ordering::SeqCst);
}

unsafe fn refresh_ui(hwnd: Hwnd) {
    let (status, detail, notes, pct, error, done) = {
        let mut phase = match PHASE.lock() {
            Ok(p) => p,
            Err(_) => return,
        };
        let error = if phase.error.is_some() && !phase.error_shown {
            phase.error_shown = true;
            phase.error.clone()
        } else {
            None
        };
        (
            phase.status.clone(),
            phase.detail.clone(),
            phase.notes.clone(),
            phase.pct,
            error,
            phase.done,
        )
    };

    let h_status = HWND_STATUS.load(Ordering::SeqCst);
    let h_detail = HWND_DETAIL.load(Ordering::SeqCst);
    let h_notes = HWND_NOTES.load(Ordering::SeqCst);
    let h_bar = HWND_BAR.load(Ordering::SeqCst);

    if h_status != 0 {
        SetWindowTextW(h_status, wide(&status).as_ptr());
    }
    if h_detail != 0 {
        SetWindowTextW(h_detail, wide(&detail).as_ptr());
    }
    let _ = (h_notes, notes); // the slogan is fixed; release notes stay in the app
    if h_bar != 0 {
        SendMessageW(h_bar, PBM_SETPOS, pct as usize, 0);
    }

    if let Some(message) = error {
        let button = HWND_BUTTON.load(Ordering::SeqCst);
        if button != 0 {
            EnableWindow(button, 1);
            SetWindowTextW(button, wide("重试").as_ptr());
        }
        let _ = hwnd;
        MessageBoxW(
            hwnd,
            wide(&message).as_ptr(),
            wide("安装失败").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }

    if done {
        PostMessageW(hwnd, WM_APP_CLOSE, 0, 0);
    }
}

// ---------------------------------------------------------------------------
// install flow (worker thread)
// ---------------------------------------------------------------------------

fn start_install() {
    CANCEL.store(0, Ordering::SeqCst);
    {
        let mut phase = PHASE.lock().unwrap();
        *phase = Phase {
            status: "正在检查更新…".to_string(),
            detail: String::new(),
            notes: String::new(),
            pct: 0,
            running: true,
            error: None,
            error_shown: false,
            done: false,
        };
    }
    signal_refresh();

    std::thread::spawn(|| match install() {
        Ok(()) => {
            if let Ok(mut phase) = PHASE.lock() {
                phase.running = false;
                phase.done = true;
            }
            signal_refresh();
            std::thread::sleep(std::time::Duration::from_millis(600));
            let hwnd = HWND_MAIN.load(Ordering::SeqCst);
            if hwnd != 0 {
                unsafe { PostMessageW(hwnd, WM_APP_CLOSE, 0, 0) };
            }
        }
        Err(err) => {
            if let Ok(mut phase) = PHASE.lock() {
                phase.running = false;
                phase.error = Some(err);
            }
            signal_refresh();
        }
    });
}

fn signal_refresh() {
    let hwnd = HWND_MAIN.load(Ordering::SeqCst);
    if hwnd != 0 {
        unsafe { PostMessageW(hwnd, WM_APP_REFRESH, 0, 0) };
    }
}

fn set_status(status: &str, detail: &str) {
    if let Ok(mut phase) = PHASE.lock() {
        phase.status = status.to_string();
        if !detail.is_empty() {
            phase.detail = detail.to_string();
        }
    }
    signal_refresh();
}

fn set_pct(pct: u32) {
    if let Ok(mut phase) = PHASE.lock() {
        phase.pct = pct.min(1000);
    }
    signal_refresh();
}

fn install() -> Result<(), String> {
    let dir = app_dir()?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败：{e}"))?;
    // Clean leftovers before the download: doing it later would delete the file
    // this run just fetched.
    remove_stale_builds(&dir);

    let exe = dir.join("ZombieBuddy_PRO.exe");
    let version_file = dir.join("version.txt");
    let local = fs::read_to_string(&version_file).unwrap_or_default();
    let local = local.trim().to_string();

    let manifest = fetch_manifest()?;

    if exe.is_file() && local == manifest.version {
        set_status("已是最新版本，正在启动…", &format!("版本 {}", manifest.version));
        set_pct(1000);
        return launch(&exe);
    }

    let headline = if local.is_empty() {
        format!("正在安装 {}", manifest.version)
    } else {
        format!("正在更新 {} → {}", local, manifest.version)
    };
    set_status(&headline, "连接下载源…");

    let staged = dir.join("ZombieBuddy_PRO.new.exe");
    let _ = fs::remove_file(&staged);

    download(&manifest.url, &staged, &headline)?;

    if let Some(expected) = manifest.sha256.as_deref() {
        set_status(&headline, "校验文件…");
        let actual = sha256_file(&staged)?;
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = fs::remove_file(&staged);
            return Err("下载文件校验失败（sha256 不匹配），请重试".to_string());
        }
    }

    let size = fs::metadata(&staged).map(|m| m.len()).unwrap_or(0);
    if size < 1024 * 1024 {
        let _ = fs::remove_file(&staged);
        return Err(format!("下载的文件不完整（{size} 字节）"));
    }

    set_status(&headline, "正在安装…");
    // A running exe cannot be overwritten, but it can be renamed. The rename
    // target must be unique: a previous version may still be running from
    // ZombieBuddy_PRO.old.exe, and Windows refuses to replace a locked file.
    if exe.is_file() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let old = dir.join(format!("ZombieBuddy_PRO.old.{stamp}.exe"));
        rename_with_retry(&exe, &old).map_err(|e| {
            format!("替换旧版本失败：{e}\n\n请先关闭正在运行的 ZombieBuddy_PRO，然后点「重试」。")
        })?;
    }
    fs::rename(&staged, &exe).map_err(|e| format!("安装失败：{e}"))?;
    let _ = fs::write(&version_file, &manifest.version);

    set_pct(1000);
    set_status("安装完成，正在启动…", "");
    launch(&exe)
}

/// Best effort: drop leftovers from previous installs. Files still mapped by a
/// running process simply stay put; the rename target is timestamped, so they
/// never block the install.
fn remove_stale_builds(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("ZombieBuddy_PRO.old") || name.ends_with(".new.exe") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// A virus scanner or a still-mapped image can hold the handle for a moment;
/// three short attempts cover that without turning it into a hang.
fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut last = None;
    for attempt in 0..3 {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(err) => {
                last = Some(err);
                if attempt < 2 {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            }
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("rename failed")))
}

fn app_dir() -> Result<PathBuf, String> {
    let base = std::env::var("LOCALAPPDATA").map_err(|_| "找不到 LOCALAPPDATA".to_string())?;
    Ok(Path::new(&base).join("ZombieBuddy_PRO").join("app"))
}

struct Manifest {
    version: String,
    url: String,
    sha256: Option<String>,
}

/// `ZB_SETUP_MANIFEST` pins a single manifest, which is what the UI preview
/// uses to point the dialog at a throttled local server.
fn manifest_urls() -> Vec<String> {
    match std::env::var("ZB_SETUP_MANIFEST") {
        Ok(url) if !url.trim().is_empty() => vec![url],
        _ => MANIFESTS.iter().map(|url| url.to_string()).collect(),
    }
}

fn fetch_manifest() -> Result<Manifest, String> {
    let mut last = String::from("所有镜像都无法访问");
    for url in manifest_urls() {
        let url = url.as_str();
        let mut body = Vec::new();
        let result = http_get(url, |chunk, _, _| {
            body.extend_from_slice(chunk);
            body.len() < 1024 * 1024
        });
        match result {
            Ok(()) => {
                let text = String::from_utf8(body).map_err(|_| "清单不是 UTF-8".to_string())?;
                return parse_manifest(&text);
            }
            Err(err) => last = err,
        }
    }
    Err(last)
}

/// Stream `url` into `dest`, posting progress to the UI.
fn download(url: &str, dest: &Path, headline: &str) -> Result<(), String> {
    let mut file = File::create(dest).map_err(|e| format!("无法写入临时文件：{e}"))?;
    let mut last_pct = u32::MAX;
    let result = http_get(url, |chunk, received, total| {
        if CANCEL.load(Ordering::SeqCst) == 1 {
            return false;
        }
        if file.write_all(chunk).is_err() {
            return false;
        }
        let pct = match total {
            Some(total) if total > 0 => ((received as u128 * 1000) / total as u128) as u32,
            _ => 0,
        };
        if pct != last_pct || received == 0 {
            last_pct = pct;
            let detail = match total {
                Some(total) => format!("{:.1} / {:.1} MB", received as f64 / 1e6, total as f64 / 1e6),
                None => format!("{:.1} MB", received as f64 / 1e6),
            };
            if let Ok(mut phase) = PHASE.lock() {
                phase.status = headline.to_string();
                phase.detail = detail;
            }
            set_pct(pct);
        }
        true
    });

    if let Err(err) = result {
        let _ = fs::remove_file(dest);
        if err == "cancelled" {
            return Err(err);
        }
        return Err(format!("下载失败：{err}"));
    }
    if !dest.is_file() {
        return Err("下载没有产生文件".to_string());
    }
    Ok(())
}

/// One HTTPS GET. `on_chunk` gets (bytes, received so far, total if known) and
/// returns false to abort. Non-2xx responses and transport failures are errors.
fn http_get(
    url: &str,
    mut on_chunk: impl FnMut(&[u8], u64, Option<u64>) -> bool,
) -> Result<(), String> {
    let (host, path, port, secure) = split_url(url)?;

    unsafe {
        let session = WinHttpOpen(
            wide("ZombieBuddySetup/0.2").as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if session.is_null() {
            return Err(last_err("打开网络"));
        }
        WinHttpSetTimeouts(session, 10_000, 10_000, 15_000, 30_000);

        let connect = WinHttpConnect(session, wide(&host).as_ptr(), port, 0);
        if connect.is_null() {
            WinHttpCloseHandle(session);
            return Err(last_err("连接"));
        }

        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let request = WinHttpOpenRequest(
            connect,
            wide("GET").as_ptr(),
            wide(&path).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            flags,
        );
        if request.is_null() {
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err(last_err("创建请求"));
        }

        // GitHub release URLs redirect to a CDN; the default policy refuses
        // cross-host redirects.
        let mut policy = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
        WinHttpSetOption(
            request,
            WINHTTP_OPTION_REDIRECT_POLICY,
            &mut policy as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        );

        let ok = WinHttpSendRequest(
            request,
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            0,
            0,
            0,
        ) != 0
            && WinHttpReceiveResponse(request, std::ptr::null_mut()) != 0;

        if !ok {
            WinHttpCloseHandle(request);
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err(last_err("请求"));
        }

        let mut status: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut u32 as *mut c_void,
            &mut len,
            std::ptr::null_mut(),
        );
        if !(200..300).contains(&status) {
            WinHttpCloseHandle(request);
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err(format!("服务器返回 HTTP {status}"));
        }

        let mut total: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        let has_total = WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut total as *mut u32 as *mut c_void,
            &mut len,
            std::ptr::null_mut(),
        ) != 0
            && total > 0;
        let total = if has_total { Some(total as u64) } else { None };

        let mut received: u64 = 0;
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            if CANCEL.load(Ordering::SeqCst) == 1 {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connect);
                WinHttpCloseHandle(session);
                return Err("cancelled".to_string());
            }
            let mut read: u32 = 0;
            let ok = WinHttpReadData(
                request,
                buffer.as_mut_ptr() as *mut c_void,
                buffer.len() as u32,
                &mut read,
            ) != 0;
            if !ok {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connect);
                WinHttpCloseHandle(session);
                return Err(last_err("读取数据"));
            }
            if read == 0 {
                break;
            }
            received += read as u64;
            if !on_chunk(&buffer[..read as usize], received, total) {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connect);
                WinHttpCloseHandle(session);
                return Err("cancelled".to_string());
            }
        }

        WinHttpCloseHandle(request);
        WinHttpCloseHandle(connect);
        WinHttpCloseHandle(session);
        Ok(())
    }
}

fn split_url(url: &str) -> Result<(String, String, u16, bool), String> {
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| format!("不支持的地址：{url}"))?;
    let secure = scheme.eq_ignore_ascii_case("https");
    let (host_port, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((host, port)) => (
            host,
            port.parse::<u16>()
                .map_err(|_| format!("端口无效：{url}"))?,
        ),
        None => (host_port, if secure { 443 } else { 80 }),
    };
    Ok((host.to_string(), path.to_string(), port, secure))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let data = fs::read(path).map_err(|e| format!("读取文件失败：{e}"))?;
    Ok(hex(&sha256(&data)))
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0xF) as usize] as char);
    }
    out
}

/// SHA-256 (FIPS 180-4). A crate would be one dependency for 60 lines.
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let mut message = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in message.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn launch(exe: &Path) -> Result<(), String> {
    let mut child = spawn_detached(exe).map_err(|e| format!("启动失败：{e}"))?;
    // give it a moment so its window is up before this installer disappears
    std::thread::sleep(std::time::Duration::from_millis(900));
    let _ = child.try_wait();
    Ok(())
}

/// Start the launcher so it survives this process exiting.
///
/// No inherited stdio (a shell or CI pipe would otherwise block on it), and a
/// breakaway from the parent job object when the OS allows it. Some sandboxes
/// forbid breakaway with ERROR_ACCESS_DENIED; there we fall back to a plain
/// spawn, which is fine for a normal double-click launch.
fn spawn_detached(exe: &Path) -> std::io::Result<std::process::Child> {
    fn build(exe: &Path, flags: Option<u32>) -> std::io::Result<std::process::Child> {
        let mut cmd = Command::new(exe);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(flags) = flags {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(flags);
        }
        cmd.spawn()
    }

    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    match build(exe, Some(CREATE_BREAKAWAY_FROM_JOB)) {
        Ok(child) => Ok(child),
        // job without breakaway permission: launch attached instead
        Err(err) if err.raw_os_error() == Some(5) => build(exe, None),
        Err(err) => Err(err),
    }
}

/// Minimal reader for the fields we need. The manifest is generated by the
/// release job, so a full JSON parser would only add weight.
fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let version = field(text, "version").ok_or("清单缺少 version")?;
    let url = field(text, "url").ok_or("清单缺少 url")?;
    Ok(Manifest {
        version,
        url,
        sha256: field(text, "sha256"),
    })
}

fn field(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let colon = rest.find(':')? + 1;
    let rest = rest[colon..].trim_start();
    let rest = rest.strip_prefix('"')?;

    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

unsafe fn ui_error(message: &str) {
    MessageBoxW(
        0,
        wide(message).as_ptr(),
        wide("ZombieBuddy_PRO 安装程序").as_ptr(),
        MB_OK | MB_ICONERROR,
    );
}

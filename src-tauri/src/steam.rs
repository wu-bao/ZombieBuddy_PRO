// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
// term under section 7(b) (preserve the author attributions) — see LICENSE and
// LICENSE-ADDITIONAL-TERMS.md at the root of this repository.

//! Steam installation discovery.
//!
//! Lookup order (most reliable first):
//!   1. Registry `SteamPath` (HKCU, then HKLM / WOW6432Node)
//!   2. Every library listed in `steamapps/libraryfolders.vdf`
//!   3. Registry uninstall entry for the app (`InstallLocation`)
//!   4. Last-resort scan of common drive-root layouts

use std::path::{Path, PathBuf};

use crate::vdf;

pub const PZ_APP_ID: &str = "108600";

#[cfg(windows)]
pub fn detect_steam_path() -> Result<PathBuf, String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE};
    use winreg::RegKey;

    let attempts = [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam"),
        (HKEY_LOCAL_MACHINE, r"Software\Valve\Steam"),
        (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Valve\Steam"),
    ];

    for (root, subkey) in attempts {
        let hk = RegKey::predef(root);
        if let Ok(key) = hk.open_subkey_with_flags(subkey, KEY_QUERY_VALUE) {
            if let Ok(path) = key.get_value::<String, _>("SteamPath") {
                let p = PathBuf::from(path);
                if p.is_dir() {
                    return Ok(p);
                }
            }
        }
    }
    Err("could not find Steam installation in registry".into())
}

#[cfg(not(windows))]
pub fn detect_steam_path() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or("no home directory")?;
    let candidates = [
        home.join(".steam/steam"),
        home.join(".local/share/Steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ];
    candidates
        .into_iter()
        .find(|p| p.is_dir())
        .ok_or_else(|| "could not find Steam installation".to_string())
}

/// Whether the Steam client process is currently running.
///
/// Walks a Toolhelp process snapshot (~1ms) instead of spawning `tasklist`
/// (~200ms). Steam rewrites `localconfig.vdf` on exit, so launch options
/// edited while it is open are silently lost.
#[cfg(windows)]
pub fn steam_running() -> bool {
    use std::ffi::c_void;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
        fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    let invalid = usize::MAX as *mut c_void;

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == invalid || snapshot.is_null() {
            return false;
        }

        let mut entry: ProcessEntry32W = std::mem::zeroed();
        entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;

        let mut running = false;
        let mut has_entry = Process32FirstW(snapshot, &mut entry) != 0;
        while has_entry {
            let len = entry
                .sz_exe_file
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.sz_exe_file.len());
            let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
            if name.eq_ignore_ascii_case("steam.exe") {
                running = true;
                break;
            }
            has_entry = Process32NextW(snapshot, &mut entry) != 0;
        }

        CloseHandle(snapshot);
        running
    }
}

#[cfg(not(windows))]
pub fn steam_running() -> bool {
    std::process::Command::new("pgrep")
        .args(["-x", "steam"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// All Steam library roots (the folders that contain `steamapps`).
pub fn library_paths(steam_path: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam_path.to_path_buf()];
    let vdf_path = steam_path.join("steamapps").join("libraryfolders.vdf");
    if let Ok(content) = std::fs::read_to_string(&vdf_path) {
        for path in vdf::parse_library_paths(&content) {
            let p = PathBuf::from(path);
            if p.is_dir() && !libs.iter().any(|x| x == &p) {
                libs.push(p);
            }
        }
    }
    libs
}

/// Candidate Steam roots from environment variables and well-known paths.
pub fn env_steam_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(value) = std::env::var("STEAM_PATH") {
        out.push(PathBuf::from(value));
    }
    for key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(value) = std::env::var(key) {
            out.push(PathBuf::from(value).join("Steam"));
        }
    }
    out.into_iter().filter(|path| path.is_dir()).collect()
}

/// Every `.lnk` target found on the desktop and in the Start Menu.
#[cfg(windows)]
pub fn shortcut_targets() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        dirs.push(PathBuf::from(profile).join("Desktop"));
    }
    if let Some(public) = std::env::var_os("PUBLIC") {
        dirs.push(PathBuf::from(public).join("Desktop"));
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(programdata) = std::env::var_os("ProgramData") {
        dirs.push(PathBuf::from(programdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }

    let mut targets = Vec::new();
    for dir in dirs {
        collect_shortcuts(&dir, &mut targets, 0);
    }
    targets
}

#[cfg(not(windows))]
pub fn shortcut_targets() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(windows)]
fn collect_shortcuts(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_shortcuts(&path, out, depth + 1);
            continue;
        }
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
        {
            continue;
        }
        // Only bother parsing shortcuts whose name hints at what we want: the
        // lnk parser panics on some malformed files, and this keeps the blast
        // radius (and the scan time) small.
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if !(name.contains("zomboid") || name.contains("steam") || name.contains("project")) {
            continue;
        }
        if let Some(target) = read_shortcut_target(&path) {
            out.push(target);
        }
    }
}

#[cfg(windows)]
fn read_shortcut_target(path: &Path) -> Option<PathBuf> {
    let owned = path.to_path_buf();
    std::panic::catch_unwind(move || {
        let link = lnk::ShellLink::open(&owned).ok()?;
        let info = link.link_info().as_ref()?;
        info.local_base_path_unicode()
            .as_ref()
            .or_else(|| info.local_base_path().as_ref())
            .map(|value| PathBuf::from(value.as_str()))
    })
    .unwrap_or(None)
}

/// Map a shortcut target to the Project Zomboid folder it points at.
fn pz_dir_from_target(target: &Path) -> Option<PathBuf> {
    if target.is_dir() && is_pz_dir(target) {
        return Some(target.to_path_buf());
    }
    let name = target.file_name()?.to_string_lossy().to_ascii_lowercase();
    if name == "projectzomboid64.exe" || name == "projectzomboid.exe" {
        return target.parent().map(Path::to_path_buf);
    }
    None
}

fn is_steam_exe(target: &Path) -> bool {
    target
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("steam.exe"))
}

/// Collect every plausible `steamapps/common/ProjectZomboid` path.
fn candidate_pz_dirs(steam_path: &Path) -> Vec<PathBuf> {
    fn add_steam_root(candidates: &mut Vec<PathBuf>, root: &Path) {
        for library in library_paths(root) {
            candidates.push(
                library
                    .join("steamapps")
                    .join("common")
                    .join("ProjectZomboid"),
            );
        }
    }

    let mut candidates = Vec::new();

    add_steam_root(&mut candidates, steam_path);
    for root in env_steam_paths() {
        add_steam_root(&mut candidates, &root);
    }

    if let Some(location) = registry_install_location(PZ_APP_ID) {
        candidates.push(location);
    }

    for target in shortcut_targets() {
        if let Some(dir) = pz_dir_from_target(&target) {
            candidates.push(dir);
        }
        if is_steam_exe(&target) {
            if let Some(parent) = target.parent() {
                add_steam_root(&mut candidates, parent);
            }
        }
    }

    candidates.extend(scan_drive_candidates());
    candidates
}

/// Build an explicit path -> (steam root, pz dir) resolution for manual input.
pub fn resolve_manual_input(input: &str) -> Result<(Option<PathBuf>, Option<PathBuf>), String> {
    let trimmed = input.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err("empty path".into());
    }
    let path = PathBuf::from(trimmed);

    if path.is_file() {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
        {
            if let Some(target) = read_shortcut_target(&path) {
                return resolve_manual_input(&target.display().to_string());
            }
            return Err("could not read shortcut target".into());
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if name == "projectzomboid64.exe" || name == "projectzomboid.exe" {
            if let Some(parent) = path.parent() {
                return Ok((None, Some(parent.to_path_buf())));
            }
        }
        if name == "steam.exe" {
            if let Some(parent) = path.parent() {
                return Ok((Some(parent.to_path_buf()), None));
            }
        }
        return Err("unrecognised file".into());
    }

    if path.is_dir() {
        if is_pz_dir(&path) {
            return Ok((None, Some(path)));
        }
        if path.join("steamapps").is_dir() {
            return Ok((Some(path), None));
        }
        // Maybe the user picked a folder containing the game one level down.
        let nested = path.join("ProjectZomboid");
        if is_pz_dir(&nested) {
            return Ok((None, Some(nested)));
        }
    }

    Err("path does not look like Steam or Project Zomboid".into())
}

/// Locate the Project Zomboid client install ("ProjectZomboid" folder).
/// Every source is probed in parallel.
pub fn find_pz(steam_path: &Path) -> Result<PathBuf, String> {
    let mut candidates = candidate_pz_dirs(steam_path);
    candidates.sort();
    candidates.dedup();

    let hit = std::thread::scope(|scope| {
        let handles: Vec<_> = candidates
            .into_iter()
            .map(|candidate| {
                scope.spawn(move || is_pz_dir(&candidate).then_some(candidate))
            })
            .collect();
        handles
            .into_iter()
            .find_map(|handle| handle.join().ok().flatten())
    });

    hit.ok_or_else(|| "could not find Project Zomboid installation".into())
}

pub fn is_pz_dir(path: &Path) -> bool {
    path.join("ProjectZomboid64.json").is_file()
}

#[cfg(windows)]
fn registry_install_location(app_id: &str) -> Option<PathBuf> {
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };
    use winreg::RegKey;

    let subkey = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Steam App {app_id}");
    let attempts = [
        (HKEY_CURRENT_USER, KEY_QUERY_VALUE),
        (HKEY_CURRENT_USER, KEY_QUERY_VALUE | KEY_WOW64_32KEY),
        (HKEY_CURRENT_USER, KEY_QUERY_VALUE | KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE),
        (HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE | KEY_WOW64_32KEY),
        (HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE | KEY_WOW64_64KEY),
    ];

    for (root, access) in attempts {
        let hk = RegKey::predef(root);
        if let Ok(key) = hk.open_subkey_with_flags(&subkey, access) {
            if let Ok(location) = key.get_value::<String, _>("InstallLocation") {
                if !location.trim().is_empty() {
                    return Some(PathBuf::from(location));
                }
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn registry_install_location(_app_id: &str) -> Option<PathBuf> {
    None
}

/// Fallback: scan drive roots for conventional Steam library layouts.
fn scan_drive_candidates() -> Vec<PathBuf> {
    let relative_candidates = [
        r"SteamLibrary\steamapps\common\ProjectZomboid",
        r"Steam\steamapps\common\ProjectZomboid",
        r"Games\SteamLibrary\steamapps\common\ProjectZomboid",
        r"Program Files (x86)\Steam\steamapps\common\ProjectZomboid",
        r"Program Files\Steam\steamapps\common\ProjectZomboid",
    ];

    let mut out = Vec::new();

    #[cfg(windows)]
    {
        for letter in b'A'..=b'Z' {
            let root = format!("{}:\\", letter as char);
            let root_path = Path::new(&root);
            if !root_path.is_dir() {
                continue;
            }
            for rel in relative_candidates {
                out.push(root_path.join(rel));
            }
        }
    }

    #[cfg(not(windows))]
    {
        if let Some(home) = dirs::home_dir() {
            for rel in relative_candidates {
                out.push(home.join(rel));
            }
        }
    }

    out
}

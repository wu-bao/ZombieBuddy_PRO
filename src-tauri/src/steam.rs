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

/// Locate the Project Zomboid client install ("ProjectZomboid" folder).
/// Every library is probed in parallel.
pub fn find_pz(steam_path: &Path) -> Result<PathBuf, String> {
    let libs = library_paths(steam_path);

    let hit = std::thread::scope(|scope| {
        let handles: Vec<_> = libs
            .iter()
            .map(|lib| {
                scope.spawn(move || {
                    let candidate = lib
                        .join("steamapps")
                        .join("common")
                        .join("ProjectZomboid");
                    is_pz_dir(&candidate).then_some(candidate)
                })
            })
            .collect();
        handles
            .into_iter()
            .find_map(|handle| handle.join().ok().flatten())
    });

    if let Some(path) = hit {
        return Ok(path);
    }

    if let Some(from_registry) = registry_install_location(PZ_APP_ID) {
        if is_pz_dir(&from_registry) {
            return Ok(from_registry);
        }
    }

    if let Some(found) = scan_drives() {
        return Ok(found);
    }

    Err("could not find Project Zomboid installation".into())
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
fn scan_drives() -> Option<PathBuf> {
    let relative_candidates = [
        r"SteamLibrary\steamapps\common\ProjectZomboid",
        r"Steam\steamapps\common\ProjectZomboid",
        r"Games\SteamLibrary\steamapps\common\ProjectZomboid",
        r"Program Files (x86)\Steam\steamapps\common\ProjectZomboid",
        r"Program Files\Steam\steamapps\common\ProjectZomboid",
    ];

    #[cfg(windows)]
    {
        for letter in b'A'..=b'Z' {
            let root = format!("{}:\\", letter as char);
            let root_path = Path::new(&root);
            if !root_path.is_dir() {
                continue;
            }
            for rel in relative_candidates {
                let candidate = root_path.join(rel);
                if is_pz_dir(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }

    #[cfg(not(windows))]
    {
        let home = dirs::home_dir()?;
        for rel in relative_candidates {
            let candidate = home.join(rel);
            if is_pz_dir(&candidate) {
                return Some(candidate);
            }
        }
    }

    None
}

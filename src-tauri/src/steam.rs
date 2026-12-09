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
/// Steam rewrites `localconfig.vdf` on exit, so launch options edited while it
/// is open are silently lost — the launcher warns about this.
pub fn steam_running() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let output = std::process::Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq steam.exe", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Ok(output) = output {
            let text = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
            return text.contains("steam.exe");
        }
        false
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("pgrep")
            .args(["-x", "steam"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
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
pub fn find_pz(steam_path: &Path) -> Result<PathBuf, String> {
    let libs = library_paths(steam_path);

    for lib in &libs {
        let candidate = lib
            .join("steamapps")
            .join("common")
            .join("ProjectZomboid");
        if is_pz_dir(&candidate) {
            return Ok(candidate);
        }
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

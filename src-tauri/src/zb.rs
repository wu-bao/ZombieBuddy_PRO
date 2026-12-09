//! ZombieBuddy discovery, file installation, and install/uninstall orchestration.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::config;
use crate::steam;
use crate::vdf;

pub const STABLE_MOD_ID: &str = "3619862853";
pub const BETA_MOD_ID: &str = "3812624292";
pub const ZB_FILES: [&str; 2] = ["zbNative.dll", "ZombieBuddy.jar"];
pub const LAUNCH_OPTIONS: &str = "-agentlib:zbNative --";
const MAX_DOWNLOAD_BYTES: u64 = 64 * 1024 * 1024;

/// HTTP agent with sane timeouts: a dead mirror must fail fast instead of
/// leaving the launcher stuck on a spinner.
fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(180)))
        .build()
        .into()
}

/// Locate the `.../mods/ZombieBuddy/libs` folder of a subscribed ZombieBuddy
/// Workshop item, searching every Steam library (content lives in whichever
/// library the game is installed in).
pub fn find_zb_libs(steam_path: &Path) -> Result<PathBuf, String> {
    let libs = steam::library_paths(steam_path);
    for mod_id in [STABLE_MOD_ID, BETA_MOD_ID] {
        for lib in &libs {
            let candidate = lib
                .join("steamapps")
                .join("workshop")
                .join("content")
                .join("108600")
                .join(mod_id)
                .join("mods")
                .join("ZombieBuddy")
                .join("libs");
            if ZB_FILES.iter().all(|f| candidate.join(f).is_file()) {
                return Ok(candidate);
            }
        }
    }
    Err(format!(
        "ZombieBuddy not found in Workshop. Subscribe to the stable ({STABLE_MOD_ID}) or beta ({BETA_MOD_ID}) item first."
    ))
}

pub fn copy_files(pz_path: &Path, zb_libs: &Path) -> Result<(), String> {
    for file in ZB_FILES {
        let src = zb_libs.join(file);
        let dst = pz_path.join(file);
        std::fs::copy(&src, &dst).map_err(|e| {
            format!(
                "copying {} -> {}: {e}",
                src.display(),
                dst.display()
            )
        })?;
    }
    Ok(())
}

pub fn remove_files(pz_path: &Path) -> Result<(), String> {
    for file in ZB_FILES {
        let path = pz_path.join(file);
        if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|e| format!("removing {}: {e}", path.display()))?;
        }
    }
    Ok(())
}

pub fn json_path(pz_path: &Path) -> PathBuf {
    pz_path.join("ProjectZomboid64.json")
}

pub fn bat_path(pz_path: &Path) -> PathBuf {
    pz_path.join("ProjectZomboid64.bat")
}

pub fn installed_files(pz_path: &Path) -> Vec<&'static str> {
    ZB_FILES
        .into_iter()
        .filter(|f| pz_path.join(f).is_file())
        .collect()
}

/// All `localconfig.vdf` files (one per Steam user profile).
pub fn steam_localconfigs(steam_path: &Path) -> Vec<PathBuf> {
    let userdata = steam_path.join("userdata");
    let Ok(entries) = std::fs::read_dir(&userdata) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let config = entry.path().join("config").join("localconfig.vdf");
        if config.is_file() {
            out.push(config);
        }
    }
    out
}

fn add_launch_options(options: &str) -> String {
    let options = options.trim();
    if options.is_empty() {
        return LAUNCH_OPTIONS.to_string();
    }
    if let Some(idx) = options.find("%command%") {
        // Only tokens after %command% reach the game.
        let split = idx + "%command%".len();
        let rest = options[split..].trim();
        let mut out = format!("{} {}", &options[..split], LAUNCH_OPTIONS);
        if !rest.is_empty() {
            out.push(' ');
            out.push_str(rest);
        }
        return out;
    }
    format!("{LAUNCH_OPTIONS} {options}")
}

fn strip_launch_options(options: &str) -> (String, bool) {
    let tokens: Vec<&str> = options.split_whitespace().collect();
    let mut out: Vec<&str> = Vec::with_capacity(tokens.len());
    let mut changed = false;
    let mut i = 0;
    while i < tokens.len() {
        let token = tokens[i];
        if token == "-agentlib:zbNative" || token.starts_with("-agentlib:zbNative=") {
            changed = true;
            i += 1;
            // Drop the separator that belongs to our launch-options form.
            if i < tokens.len() && tokens[i] == "--" {
                i += 1;
            }
            continue;
        }
        out.push(token);
        i += 1;
    }
    (out.join(" "), changed)
}

fn has_launch_options(options: &str) -> bool {
    strip_launch_options(options).1
}

#[derive(Debug, Default, serde::Serialize)]
pub struct InstallReport {
    pub copied: bool,
    pub json_changed: bool,
    pub bat_changed: bool,
    pub steam_changed: bool,
    pub log: Vec<String>,
}

pub fn install(pz_path: &Path, steam_path: &Path, targets: &[String]) -> Result<InstallReport, String> {
    let mut report = InstallReport::default();

    // Prefer the subscribed Workshop copy, but allow installing when the two
    // binaries are already in the game root (e.g. fetched from the release).
    match find_zb_libs(steam_path) {
        Ok(zb_libs) => {
            report
                .log
                .push(format!("ZombieBuddy files: {}", zb_libs.display()));
            copy_files(pz_path, &zb_libs)?;
            report.copied = true;
            report.log.push(format!(
                "copied {} to {}",
                ZB_FILES.join(", "),
                pz_path.display()
            ));
        }
        Err(_) if installed_files(pz_path).len() == ZB_FILES.len() => {
            report.log.push(format!(
                "{} already present in game root (Workshop copy not needed)",
                ZB_FILES.join(", ")
            ));
        }
        Err(err) => {
            return Err(format!(
                "{err}\nTip: click \"Check for updates\" to fetch the binaries from GitHub, then install again."
            ));
        }
    }

    let want = |name: &str| targets.iter().any(|t| t == name);

    if want("json") {
        let path = json_path(pz_path);
        report.json_changed = config::patch_json(&path, true)?;
        report.log.push(format!(
            "ProjectZomboid64.json: {}",
            if report.json_changed { "patched" } else { "already patched" }
        ));
    }

    if want("bat") {
        let path = bat_path(pz_path);
        if path.is_file() {
            report.bat_changed = config::patch_bat(&path, true)?;
            report.log.push(format!(
                "ProjectZomboid64.bat: {}",
                if report.bat_changed { "patched" } else { "already patched" }
            ));
        } else {
            report.log.push("ProjectZomboid64.bat not found (skipped)".into());
        }
    }

    if want("steam") {
        if steam::steam_running() {
            report.log.push(
                "warning: Steam is running — launch options are rewritten when Steam exits. Close Steam, install again, then reopen it."
                    .into(),
            );
        }
        let configs = steam_localconfigs(steam_path);
        if configs.is_empty() {
            report
                .log
                .push("no Steam user configs found (launch options skipped)".into());
        }
        for config_path in configs {
            let content = std::fs::read_to_string(&config_path)
                .map_err(|e| format!("reading {}: {e}", config_path.display()))?;
            let current = vdf::get_launch_options(&content, steam::PZ_APP_ID).unwrap_or_default();
            if has_launch_options(&current) {
                report.log.push(format!(
                    "Steam launch options already patched: {}",
                    config_path.display()
                ));
                continue;
            }
            let updated = add_launch_options(&current);
            if let Some(new_content) = vdf::set_launch_options(&content, steam::PZ_APP_ID, &updated) {
                std::fs::write(&config_path, new_content)
                    .map_err(|e| format!("writing {}: {e}", config_path.display()))?;
                report.steam_changed = true;
                report.log.push(format!(
                    "Steam launch options: {} -> \"{}\"",
                    config_path.display(),
                    updated
                ));
            } else {
                report.log.push(format!(
                    "app {} not found in {} (start the game once via Steam first)",
                    steam::PZ_APP_ID,
                    config_path.display()
                ));
            }
        }
    }

    Ok(report)
}

pub fn uninstall(pz_path: &Path, steam_path: &Path) -> Result<InstallReport, String> {
    let mut report = InstallReport::default();

    remove_files(pz_path)?;
    report.copied = false;
    report.log.push("removed zbNative.dll, ZombieBuddy.jar".into());

    let json = json_path(pz_path);
    if json.is_file() {
        report.json_changed = config::patch_json(&json, false)?;
        report.log.push(format!(
            "ProjectZomboid64.json: {}",
            if report.json_changed { "unpatched" } else { "was not patched" }
        ));
    }

    let bat = bat_path(pz_path);
    if bat.is_file() {
        report.bat_changed = config::patch_bat(&bat, false)?;
        report.log.push(format!(
            "ProjectZomboid64.bat: {}",
            if report.bat_changed { "unpatched" } else { "was not patched" }
        ));
    }

    for config_path in steam_localconfigs(steam_path) {
        let content = std::fs::read_to_string(&config_path)
            .map_err(|e| format!("reading {}: {e}", config_path.display()))?;
        let current = vdf::get_launch_options(&content, steam::PZ_APP_ID).unwrap_or_default();
        let (stripped, changed) = strip_launch_options(&current);
        if !changed {
            continue;
        }
        if let Some(new_content) = vdf::set_launch_options(&content, steam::PZ_APP_ID, &stripped) {
            std::fs::write(&config_path, new_content)
                .map_err(|e| format!("writing {}: {e}", config_path.display()))?;
            report.steam_changed = true;
            report.log.push(format!(
                "Steam launch options: {} -> \"{}\"",
                config_path.display(),
                stripped
            ));
        }
    }

    Ok(report)
}

/// Launch the client directly (falls back to the bat launcher).
pub fn launch(pz_path: &Path) -> Result<String, String> {
    let exe = pz_path.join("ProjectZomboid64.exe");
    if exe.is_file() {
        std::process::Command::new(&exe)
            .current_dir(pz_path)
            .spawn()
            .map_err(|e| format!("starting {}: {e}", exe.display()))?;
        return Ok(format!("started {}", exe.display()));
    }

    let bat = pz_path.join("ProjectZomboid64.bat");
    if bat.is_file() {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &bat.to_string_lossy()])
            .current_dir(pz_path)
            .spawn()
            .map_err(|e| format!("starting {}: {e}", bat.display()))?;
        return Ok(format!("started {}", bat.display()));
    }

    Err("ProjectZomboid64.exe / .bat not found".into())
}

/// Prepend an optional proxy prefix (e.g. `https://gh-proxy.com`) to a URL.
pub fn with_proxy(url: &str, proxy: Option<&str>) -> String {
    match proxy.map(str::trim).filter(|p| !p.is_empty()) {
        Some(prefix) => format!("{}/{}", prefix.trim_end_matches('/'), url),
        None => url.to_string(),
    }
}

/// Download `zbNative.dll` and `ZombieBuddy.jar` from `<base_url>/<file>` and
/// write them into the game root. ZombieBuddy is MIT-licensed, so self-hosting
/// the two binaries is allowed.
///
/// Returns one log line per file, including its sha256 so a launcher can pin
/// hashes later.
pub fn download_files(
    pz_path: &Path,
    base_url: &str,
    proxy: Option<&str>,
) -> Result<Vec<String>, String> {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("download URL is empty".into());
    }

    let mut log = Vec::new();
    let agent = http_agent();
    for file in ZB_FILES {
        let url = with_proxy(&format!("{base}/{file}"), proxy);
        let mut response = agent
            .get(&url)
            .call()
            .map_err(|e| format!("GET {url}: {e}"))?;

        let bytes = response
            .body_mut()
            .with_config()
            .limit(MAX_DOWNLOAD_BYTES)
            .read_to_vec()
            .map_err(|e| format!("reading {url}: {e}"))?;

        if bytes.is_empty() {
            return Err(format!("{url} returned an empty body"));
        }

        let digest = format!("{:x}", Sha256::digest(&bytes));
        let dest = pz_path.join(file);
        std::fs::write(&dest, &bytes)
            .map_err(|e| format!("writing {}: {e}", dest.display()))?;

        log.push(format!(
            "{file}: {} bytes, sha256={digest} -> {}",
            bytes.len(),
            dest.display()
        ));
    }
    Ok(log)
}

#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub files: HashMap<String, ManifestFile>,
}

#[derive(Debug, Deserialize)]
pub struct ManifestFile {
    pub sha256: String,
    #[allow(dead_code)]
    pub size: Option<u64>,
    pub url: String,
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Incrementally sync the two ZombieBuddy binaries from a manifest
/// (`update.json`), downloading only the files whose sha256 differs.
pub fn sync_from_manifest(
    pz_path: &Path,
    manifest_url: &str,
    proxy: Option<&str>,
) -> Result<(String, Vec<String>), String> {
    let manifest_url = with_proxy(manifest_url, proxy);
    let agent = http_agent();
    let mut response = agent
        .get(&manifest_url)
        .call()
        .map_err(|e| format!("GET {manifest_url}: {e}"))?;
    let text = response
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("reading {manifest_url}: {e}"))?;
    let manifest: Manifest = serde_json::from_str(&text)
        .map_err(|e| format!("parsing manifest {manifest_url}: {e}"))?;

    let mut log = Vec::new();
    log.push(format!("manifest version: {}", manifest.version));

    for name in ZB_FILES {
        let Some(file) = manifest.files.get(name) else {
            return Err(format!("manifest is missing {name}"));
        };
        let expected = file.sha256.to_ascii_lowercase();
        let local = pz_path.join(name);

        if local.is_file() {
            if let Ok(bytes) = std::fs::read(&local) {
                if sha256_hex(&bytes) == expected {
                    log.push(format!("{name}: up to date"));
                    continue;
                }
            }
        }

        let file_url = with_proxy(&file.url, proxy);
        let mut resp = agent
            .get(&file_url)
            .call()
            .map_err(|e| format!("GET {file_url}: {e}"))?;
        let bytes = resp
            .body_mut()
            .with_config()
            .limit(MAX_DOWNLOAD_BYTES)
            .read_to_vec()
            .map_err(|e| format!("reading {file_url}: {e}"))?;

        let actual = sha256_hex(&bytes);
        if actual != expected {
            return Err(format!(
                "{name}: sha256 mismatch (expected {expected}, got {actual})"
            ));
        }

        std::fs::write(&local, &bytes)
            .map_err(|e| format!("writing {}: {e}", local.display()))?;
        log.push(format!(
            "{name}: updated ({} bytes, sha256={actual})",
            bytes.len()
        ));
    }

    Ok((manifest.version, log))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hex_matches_known_vector() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn proxy_prefixing() {
        assert_eq!(with_proxy("https://a/b", None), "https://a/b");
        assert_eq!(with_proxy("https://a/b", Some("")), "https://a/b");
        assert_eq!(
            with_proxy("https://a/b", Some("https://gh-proxy.com/")),
            "https://gh-proxy.com/https://a/b"
        );
    }

    #[test]
    fn parses_manifest() {
        let manifest: Manifest = serde_json::from_str(
            r#"{"version":"v2.3.4","files":{"zbNative.dll":{"sha256":"AA","url":"https://x/dll"},"ZombieBuddy.jar":{"sha256":"BB","size":12,"url":"https://x/jar"}}}"#,
        )
        .unwrap();
        assert_eq!(manifest.version, "v2.3.4");
        assert_eq!(manifest.files["zbNative.dll"].sha256, "AA");
        assert!(manifest.files.contains_key("ZombieBuddy.jar"));
    }
}

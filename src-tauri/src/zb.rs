// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
// term under section 7(b) (preserve the author attributions) — see LICENSE and
// LICENSE-ADDITIONAL-TERMS.md at the root of this repository.

//! ZombieBuddy discovery, file installation, and install/uninstall orchestration.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::config;
use crate::steam;
use crate::vdf;

pub const STABLE_MOD_ID: &str = "3619862853";
pub const BETA_MOD_ID: &str = "3812624292";
pub const ZB_FILES: [&str; 2] = ["zbNative.dll", "ZombieBuddy.jar"];

const MAX_DOWNLOAD_BYTES: u64 = 64 * 1024 * 1024;
/// A mirror that stops sending bytes for this long is abandoned so the next
/// one can be tried instead of waiting out the 180s exchange budget.
const STALL_TIMEOUT: Duration = Duration::from_secs(30);

/// Test switch: when set, every outbound request fails on the spot so the
/// offline paths (manual path pick, error hints, mirror fallback) can be
/// exercised without touching the machine's real connectivity.
static NET_OFF: AtomicBool = AtomicBool::new(false);

pub fn set_net_off(off: bool) {
    NET_OFF.store(off, Ordering::Relaxed);
}

pub fn net_off() -> bool {
    NET_OFF.load(Ordering::Relaxed)
}

fn guard_net() -> Result<(), String> {
    if net_off() {
        Err("network disabled (test switch)".to_string())
    } else {
        Ok(())
    }
}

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

/// Install user-picked binaries straight into the game root. Either path may be
/// `None`; the destination name is always the canonical one, so a renamed copy
/// of the same file still lands where the game expects it.
pub fn apply_local_files(
    pz_path: &Path,
    dll: Option<&str>,
    jar: Option<&str>,
) -> Result<Vec<String>, String> {
    if dll.is_none() && jar.is_none() {
        return Err("no local file selected".into());
    }

    // read and sanity-check first, write afterwards: a bad second file must not
    // leave a new dll paired with an older jar
    let mut staged: Vec<(&'static str, Vec<u8>, String)> = Vec::new();
    for (src, dest_name) in [(dll, ZB_FILES[0]), (jar, ZB_FILES[1])] {
        let Some(src) = src else { continue };
        let src_path = Path::new(src);
        if !src_path.is_file() {
            return Err(format!("{} is not a file", src_path.display()));
        }
        let bytes = std::fs::read(src_path)
            .map_err(|e| format!("reading {}: {e}", src_path.display()))?;
        if bytes.is_empty() {
            return Err(format!("{} is empty", src_path.display()));
        }
        staged.push((dest_name, bytes, src_path.display().to_string()));
    }

    let mut log = Vec::new();
    for (dest_name, bytes, source) in staged {
        atomic_write(&pz_path.join(dest_name), &bytes)?;
        log.push(format!("{dest_name}: {} bytes from {source}", bytes.len()));
    }
    Ok(log)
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

fn backup_once(path: &Path) {
    if !path.is_file() {
        return;
    }
    let name = format!(
        "{}.zb.bak",
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    let backup = path.with_file_name(name);
    if !backup.exists() {
        let _ = std::fs::copy(path, &backup);
    }
}

/// `%USERPROFILE%\Zomboid\Viewpoint shaderpacks` — where the 3D renderer looks
/// for Minecraft shaderpack zips. Creating it up front saves the tutorial step.
pub fn shaderpack_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join("Zomboid").join("Viewpoint shaderpacks"))
}

pub fn ensure_shaderpacks() {
    if let Some(dir) = shaderpack_dir() {
        let _ = std::fs::create_dir_all(dir);
    }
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

fn add_launch_options(options: &str, agent: &str, debug: bool) -> String {
    let launch = if debug {
        format!("{agent} -- -debug")
    } else {
        format!("{agent} --")
    };
    // Drop our previous form first: without this every reinstall stacked
    // another -agentlib line instead of replacing the old one.
    let (stripped, _) = strip_launch_options(options);
    let options = stripped.trim();
    if options.is_empty() {
        return launch;
    }
    if let Some(idx) = options.find("%command%") {
        // Only tokens after %command% reach the game.
        let split = idx + "%command%".len();
        let rest = options[split..].trim();
        let mut out = format!("{} {}", &options[..split], launch);
        if !rest.is_empty() {
            out.push(' ');
            out.push_str(rest);
        }
        return out;
    }
    format!("{launch} {options}")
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

#[derive(Debug, Default, serde::Serialize)]
pub struct InstallReport {
    pub copied: bool,
    pub json_changed: bool,
    pub bat_changed: bool,
    pub steam_changed: bool,
    pub log: Vec<String>,
}

pub fn install(
    pz_path: &Path,
    steam_path: &Path,
    targets: &[String],
    agent: &str,
    debug: bool,
    heap_mb: Option<(u64, u64)>,
) -> Result<InstallReport, String> {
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

    // Keep the shipped launchers intact: the first install leaves a .zb.bak so
    // the user (or a support call) can always diff what we changed.
    if want("json") {
        backup_once(&json_path(pz_path));
    }
    if want("bat") {
        backup_once(&bat_path(pz_path));
    }

    ensure_shaderpacks();

    if want("json") {
        let path = json_path(pz_path);
        report.json_changed = config::patch_json(&path, true, agent, heap_mb)?;
        report.log.push(format!(
            "ProjectZomboid64.json: {}",
            if report.json_changed { "patched" } else { "already patched" }
        ));
    }

    if want("bat") {
        let path = bat_path(pz_path);
        if path.is_file() {
            report.bat_changed = config::patch_bat(&path, true, agent, heap_mb)?;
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
            // Compare the rendered result instead of "an agent arg exists": a
            // policy change has to reach the existing entry point too.
            let updated = add_launch_options(&current, agent, debug);
            if updated == current {
                report.log.push(format!(
                    "Steam launch options already patched: {}",
                    config_path.display()
                ));
                continue;
            }
            if let Some(new_content) = vdf::set_launch_options(&content, steam::PZ_APP_ID, &updated) {
                // Steam may hold the file open; a failure here must not abort the
                // whole install (json/bat are the primary entry points).
                match std::fs::write(&config_path, new_content) {
                    Ok(()) => {
                        report.steam_changed = true;
                        report.log.push(format!(
                            "Steam launch options: {} -> \"{}\"",
                            config_path.display(),
                            updated
                        ));
                    }
                    Err(e) => report.log.push(format!(
                        "warning: could not write {}: {e} (close Steam and retry)",
                        config_path.display()
                    )),
                }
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
        report.json_changed = config::patch_json(&json, false, "", None)?;
        report.log.push(format!(
            "ProjectZomboid64.json: {}",
            if report.json_changed { "unpatched" } else { "was not patched" }
        ));
    }

    let bat = bat_path(pz_path);
    if bat.is_file() {
        report.bat_changed = config::patch_bat(&bat, false, "", None)?;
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
    guard_net()?;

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

/// `(file_name, bytes_received, total_bytes_if_known)`
pub type ProgressFn<'a> = dyn Fn(&str, u64, Option<u64>) + Sync + 'a;

/// Per-file chunk cache: `%LOCALAPPDATA%\ZombieBuddy_PRO\chunks\<sha>\`.
/// Chunks are keyed by the manifest hash, so a half-finished download from one
/// mirror is reused by the next one without re-fetching a single byte.
fn chunk_cache_dir(key: &str) -> Option<PathBuf> {
    dirs::cache_dir().map(|dir| dir.join("ZombieBuddy_PRO").join("chunks").join(key))
}

fn read_cached_chunk(path: &Path, expected: u64) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() != expected {
        return None;
    }
    std::fs::read(path).ok()
}

fn write_cached_chunk(path: &Path, bytes: &[u8]) {
    let Some(dir) = path.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let tmp = path.with_extension("part.tmp");
    if std::fs::write(&tmp, bytes).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return;
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// Replace `dest` with `bytes` through a temporary file in the same folder, so
/// a crash or a full disk can never leave a truncated binary behind.
fn atomic_write(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    let Some(name) = dest.file_name().and_then(|n| n.to_str()) else {
        return Err(format!("bad destination {}", dest.display()));
    };
    let tmp = dest.with_file_name(format!("{name}.incoming"));
    std::fs::write(&tmp, bytes).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("writing {}: {e}", tmp.display())
    })?;
    std::fs::rename(&tmp, dest).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("replacing {}: {e}", dest.display())
    })
}

/// Stream one file into memory, reporting progress as it arrives.
fn fetch_with_progress(
    agent: &ureq::Agent,
    url: &str,
    name: &str,
    progress: &ProgressFn<'_>,
    cache: Option<&Path>,
) -> Result<Vec<u8>, String> {
    // Large files are split into Range chunks and fetched concurrently: a
    // single mirror connection is typically throttled to a few hundred KB/s.
    if let Some(total) = probe_total(agent, url) {
        if total > 1_500_000 {
            return fetch_ranges(agent, url, name, total, progress, cache);
        }
    }
    fetch_whole(agent, url, name, progress)
}

/// Ask for one byte and read the total size out of `Content-Range`.
fn probe_total(agent: &ureq::Agent, url: &str) -> Option<u64> {
    let response = agent.get(url).header("Range", "bytes=0-0").call().ok()?;
    if response.status().as_u16() != 206 {
        return None;
    }
    let header = response.headers().get("content-range")?.to_str().ok()?;
    header.rsplit('/').next()?.trim().parse().ok()
}

fn read_into(
    reader: &mut impl Read,
    out: &mut Vec<u8>,
    on_bytes: &mut dyn FnMut(usize),
) -> Result<(), String> {
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        out.extend_from_slice(&buffer[..read]);
        on_bytes(read);
    }
    Ok(())
}

/// Messages a download worker sends back to the thread that owns the progress
/// callback (the callback borrows the app handle, so it cannot move into the
/// worker itself).
enum Msg {
    Total(u64),
    Bytes(u64),
    Done(usize, Result<Vec<u8>, String>),
}

fn fetch_whole(
    agent: &ureq::Agent,
    url: &str,
    name: &str,
    progress: &ProgressFn<'_>,
) -> Result<Vec<u8>, String> {
    let (tx, rx) = mpsc::channel::<Msg>();
    let agent = agent.clone();
    let request_url = url.to_string();

    std::thread::spawn(move || {
        let result = (|| -> Result<Vec<u8>, String> {
            let mut response = agent
                .get(&request_url)
                .call()
                .map_err(|e| format!("GET {request_url}: {e}"))?;
            let total = response
                .headers()
                .get("content-length")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok());
            if let Some(total) = total {
                let _ = tx.send(Msg::Total(total));
            }
            let mut bytes = Vec::with_capacity(total.unwrap_or(0) as usize);
            let mut reader = response.body_mut().as_reader();
            read_into(&mut reader, &mut bytes, &mut |n| {
                let _ = tx.send(Msg::Bytes(n as u64));
            })
            .map_err(|e| format!("reading {request_url}: {e}"))?;
            Ok(bytes)
        })();
        let _ = tx.send(Msg::Done(0, result));
    });

    let mut received: u64 = 0;
    let mut total: Option<u64> = None;
    let mut last = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(Msg::Total(value)) => total = Some(value),
            Ok(Msg::Bytes(delta)) => {
                received += delta;
                last = Instant::now();
                progress(name, received, total);
                if received > MAX_DOWNLOAD_BYTES {
                    return Err(format!("{url}: exceeded {MAX_DOWNLOAD_BYTES} bytes"));
                }
            }
            Ok(Msg::Done(_, result)) => return result,
            Err(RecvTimeoutError::Timeout) => {
                if last.elapsed() >= STALL_TIMEOUT {
                    return Err(format!(
                        "{name}: no data for {}s, giving up on {url}",
                        STALL_TIMEOUT.as_secs()
                    ));
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(format!("{name}: download worker failed"));
            }
        }
    }
}

fn fetch_ranges(
    agent: &ureq::Agent,
    url: &str,
    name: &str,
    total: u64,
    progress: &ProgressFn<'_>,
    cache: Option<&Path>,
) -> Result<Vec<u8>, String> {
    const CHUNK: u64 = 2 * 1024 * 1024;
    if total > MAX_DOWNLOAD_BYTES {
        return Err(format!("{url}: exceeded {MAX_DOWNLOAD_BYTES} bytes"));
    }

    let chunks: Vec<(u64, u64)> = (0..total)
        .step_by(CHUNK as usize)
        .map(|start| (start, (start + CHUNK - 1).min(total - 1)))
        .collect();

    let (tx, rx) = mpsc::channel::<Msg>();
    for (index, &(start, end)) in chunks.iter().enumerate() {
        let agent = agent.clone();
        let request_url = url.to_string();
        let tx = tx.clone();
        let part_path = cache.map(|dir| dir.join(format!("{start}-{end}.part")));

        std::thread::spawn(move || {
            let result = (|| -> Result<Vec<u8>, String> {
                let wanted = end - start + 1;
                if let Some(path) = part_path.as_deref() {
                    if let Some(bytes) = read_cached_chunk(path, wanted) {
                        let _ = tx.send(Msg::Bytes(bytes.len() as u64));
                        return Ok(bytes);
                    }
                }

                let mut response = agent
                    .get(&request_url)
                    .header("Range", format!("bytes={start}-{end}"))
                    .call()
                    .map_err(|e| format!("GET {request_url} [{start}-{end}]: {e}"))?;
                if response.status().as_u16() != 206 {
                    return Err(format!(
                        "{request_url}: range request rejected (status {})",
                        response.status()
                    ));
                }

                let mut part = Vec::with_capacity(wanted as usize);
                let mut reader = response.body_mut().as_reader();
                read_into(&mut reader, &mut part, &mut |n| {
                    let _ = tx.send(Msg::Bytes(n as u64));
                })
                .map_err(|e| format!("reading {request_url} [{start}-{end}]: {e}"))?;

                if part.len() as u64 != wanted {
                    return Err(format!(
                        "{request_url} [{start}-{end}]: short read ({} bytes)",
                        part.len()
                    ));
                }
                if let Some(path) = part_path.as_deref() {
                    write_cached_chunk(path, &part);
                }
                Ok(part)
            })();
            let _ = tx.send(Msg::Done(index, result));
        });
    }
    drop(tx);

    let mut parts: Vec<Option<Vec<u8>>> = vec![None; chunks.len()];
    let mut done = 0usize;
    let mut received: u64 = 0;
    let mut last: Vec<Instant> = vec![Instant::now(); chunks.len()];

    while done < chunks.len() {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(Msg::Total(_)) => {}
            Ok(Msg::Bytes(delta)) => {
                received += delta;
                last.iter_mut().for_each(|stamp| *stamp = Instant::now());
                progress(name, received, Some(total));
            }
            Ok(Msg::Done(index, result)) => {
                done += 1;
                last[index] = Instant::now();
                parts[index] = Some(result?);
            }
            Err(RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                let stalled = (0..chunks.len())
                    .find(|&i| parts[i].is_none() && now.duration_since(last[i]) >= STALL_TIMEOUT);
                if let Some(index) = stalled {
                    let (start, end) = chunks[index];
                    return Err(format!(
                        "{name}: stalled on bytes {start}-{end} for {}s, giving up on {url}",
                        STALL_TIMEOUT.as_secs()
                    ));
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(format!("{name}: download worker failed"));
            }
        }
    }

    let mut bytes = Vec::with_capacity(total as usize);
    for part in parts {
        bytes.extend_from_slice(&part.ok_or_else(|| format!("{name}: chunk missing"))?);
    }
    if bytes.len() as u64 != total {
        return Err(format!(
            "{url}: assembled {} bytes, expected {total}",
            bytes.len()
        ));
    }
    Ok(bytes)
}

/// Incrementally sync the two ZombieBuddy binaries from a manifest
/// (`update.json`), downloading only the files whose sha256 differs. The two
/// files are fetched in parallel.
pub fn sync_from_manifest(
    pz_path: &Path,
    manifest_url: &str,
    proxy: Option<&str>,
    progress: &ProgressFn<'_>,
) -> Result<(String, Vec<String>), String> {
    let manifest_url = with_proxy(manifest_url, proxy);
    guard_net()?;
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

    let mut up_to_date: Vec<&'static str> = Vec::new();
    let mut pending: Vec<(&'static str, String)> = Vec::new();

    for name in ZB_FILES {
        let Some(file) = manifest.files.get(name) else {
            return Err(format!("manifest is missing {name}"));
        };
        let expected = file.sha256.to_ascii_lowercase();
        let local = pz_path.join(name);

        if local.is_file() {
            if let Ok(bytes) = std::fs::read(&local) {
                if sha256_hex(&bytes) == expected {
                    up_to_date.push(name);
                    continue;
                }
            }
        }
        pending.push((name, with_proxy(&file.url, proxy)));
    }

    // Fetch the missing files concurrently.
    let fetched: Vec<Result<(&'static str, Vec<u8>), String>> = if pending.is_empty() {
        Vec::new()
    } else {
        let agent_ref = &agent;
        std::thread::scope(|scope| {
            let handles: Vec<_> = pending
                .iter()
                .map(|(name, url)| {
                    // chunks are cached under the manifest hash, so a retry on
                    // another mirror resumes where this one stopped
                    let cache = manifest
                        .files
                        .get(*name)
                        .and_then(|file| chunk_cache_dir(&file.sha256.to_ascii_lowercase()));
                    scope.spawn(move || {
                        fetch_with_progress(
                            agent_ref,
                            url.as_str(),
                            *name,
                            progress,
                            cache.as_deref(),
                        )
                        .map(|bytes| (*name, bytes))
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .unwrap_or_else(|_| Err("download thread panicked".to_string()))
                })
                .collect()
        })
    };

    let mut downloaded: HashMap<&'static str, Vec<u8>> = HashMap::new();
    for result in fetched {
        let (name, bytes) = result?;
        downloaded.insert(name, bytes);
    }

    // verify everything before touching the game folder: one bad file must not
    // leave the pair half updated (a new dll next to an old jar breaks the mod)
    let mut ready: Vec<(&'static str, Vec<u8>, String)> = Vec::new();
    for name in ZB_FILES {
        if up_to_date.contains(&name) {
            log.push(format!("{name}: up to date"));
            continue;
        }

        let Some(bytes) = downloaded.remove(name) else {
            return Err(format!("{name}: download result missing"));
        };
        let file = manifest
            .files
            .get(name)
            .ok_or_else(|| format!("manifest is missing {name}"))?;
        let expected = file.sha256.to_ascii_lowercase();
        let actual = sha256_hex(&bytes);
        if actual != expected {
            return Err(format!(
                "{name}: sha256 mismatch (expected {expected}, got {actual})"
            ));
        }
        ready.push((name, bytes, actual));
    }

    for (name, bytes, actual) in ready {
        atomic_write(&pz_path.join(name), &bytes)?;
        if let Some(file) = manifest.files.get(name) {
            if let Some(dir) = chunk_cache_dir(&file.sha256.to_ascii_lowercase()) {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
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

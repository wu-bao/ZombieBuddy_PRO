// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
// term under section 7(b) (preserve the author attributions) — see LICENSE and
// LICENSE-ADDITIONAL-TERMS.md at the root of this repository.

mod config;
mod steam;
mod vdf;
mod zb;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::{Emitter, Manager};

#[derive(Debug, Default, Serialize)]
struct DetectResult {
    steam_path: Option<String>,
    pz_path: Option<String>,
    zb_libs: Option<String>,
    files_installed: Vec<String>,
    json_patched: bool,
    bat_patched: bool,
    steam_patched: bool,
    steam_running: bool,
    steam_config_found: bool,
    steam_launch_options: Option<String>,
    /// Agent argument already injected by any entry point, reused by the UI.
    agent: Option<String>,
    manual: bool,
    game_version: Option<String>,
    errors: Vec<String>,
}

// ---------------------------------------------------------------------------
// manual path configuration (%APPDATA%/ZombieBuddy_PRO/paths.json)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize)]
struct PathsConfig {
    steam: Option<String>,
    pz: Option<String>,
}

fn config_file() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("ZombieBuddy_PRO").join("paths.json"))
}

fn load_paths() -> PathsConfig {
    config_file()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_paths(paths: &PathsConfig) -> Result<(), String> {
    let Some(path) = config_file() else {
        return Err("no config directory".into());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("creating config dir: {e}"))?;
    }
    let text = serde_json::to_string_pretty(paths).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("writing config: {e}"))
}

fn clear_paths() -> Result<(), String> {
    let Some(path) = config_file() else {
        return Ok(());
    };
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|e| format!("removing config: {e}"))?;
    }
    Ok(())
}

/// The only place Project Zomboid prints a human readable build number is the
/// console log, rewritten on every launch:
/// `LOG : General f:0> version=42.22.2 3d39148846 integrity=pending demo=false`
/// Both `integrity=` and `demo=` are required so the JVM/OS version lines that
/// also contain `version=` cannot be mistaken for the game build.
fn read_game_version() -> Option<String> {
    let home = dirs::home_dir()?;
    let text = std::fs::read_to_string(home.join("Zomboid").join("console.txt")).ok()?;
    for line in text.lines().take(600) {
        if !line.contains("integrity=") && !line.contains("demo=") {
            continue;
        }
        let Some(index) = line.find("version=") else {
            continue;
        };
        let token = line[index + "version=".len()..]
            .split_whitespace()
            .next()
            .unwrap_or("");
        let mut chars = token.chars();
        if chars.next().is_some_and(|c| c.is_ascii_digit())
            && token.contains('.')
            && token.chars().all(|c| c.is_ascii_digit() || c == '.')
        {
            return Some(token.to_string());
        }
    }
    None
}

fn fill_pz_fields(out: &mut DetectResult, pz_path: &Path, steam_path: Option<&Path>) {
    out.pz_path = Some(pz_path.display().to_string());
    out.game_version = read_game_version();

    out.files_installed = zb::installed_files(pz_path)
        .into_iter()
        .map(str::to_string)
        .collect();

    let json = zb::json_path(pz_path);
    out.json_patched = config::json_has_agent(&json);

    let bat = zb::bat_path(pz_path);
    out.bat_patched = bat.is_file() && config::bat_has_agent(&bat);

    if let Some(steam_path) = steam_path {
        if let Ok(lib_path) = zb::find_zb_libs(steam_path) {
            out.zb_libs = Some(lib_path.display().to_string());
        }
        for config_path in zb::steam_localconfigs(steam_path) {
            if let Ok(content) = std::fs::read_to_string(&config_path) {
                if vdf::has_app(&content, steam::PZ_APP_ID) {
                    out.steam_config_found = true;
                }
                if let Some(options) = vdf::get_launch_options(&content, steam::PZ_APP_ID) {
                    // The written argument carries a policy suffix
                    // (`-agentlib:zbNative=policy=prompt`), so an exact match
                    // never fires and Steam stayed "not installed" forever.
                    out.steam_patched =
                        options.split_whitespace().any(|t| t.starts_with(config::LAUNCH_ARG));
                    out.steam_launch_options = Some(options);
                    break;
                }
            }
        }
    }

    out.steam_running = steam::steam_running();

    // Adding one more injection point must not reset the options of the first
    // install, so the current agent argument is reported back to the UI. The
    // json entry wins, then the bat, then the Steam launch options.
    out.agent = config::current_agent(&json)
        .or_else(|| config::bat_current_agent(&bat))
        .or_else(|| {
            out.steam_launch_options
                .as_deref()
                .and_then(|options| {
                    options
                        .split_whitespace()
                        .find(|token| token.starts_with(config::LAUNCH_ARG))
                })
                .map(str::to_string)
        });
}

fn detect_inner() -> DetectResult {
    let started = std::time::Instant::now();
    let mut out = DetectResult::default();
    let saved = load_paths();

    // A manually configured game path wins over any scanning.
    if let Some(saved_pz) = saved.pz.as_deref() {
        let path = PathBuf::from(saved_pz);
        if steam::is_pz_dir(&path) {
            out.manual = true;
            out.steam_path = saved
                .steam
                .clone()
                .or_else(|| steam::detect_steam_path().ok().map(|p| p.display().to_string()));
            let steam_path = out.steam_path.clone().map(PathBuf::from);
            fill_pz_fields(&mut out, &path, steam_path.as_deref());
            eprintln!("[zb] detect (manual path) took {:?}", started.elapsed());
            return out;
        }
    }

    let steam_path = match steam::detect_steam_path() {
        Ok(p) => {
            out.steam_path = Some(p.display().to_string());
            p
        }
        Err(e) => {
            out.errors.push(e);
            return out;
        }
    };

    // The registry / library scan and the process check are independent.
    let (pz_path, steam_running) = std::thread::scope(|scope| {
        let pz = scope.spawn(|| steam::find_pz(&steam_path));
        let running = scope.spawn(steam::steam_running);
        (
            pz.join().unwrap_or_else(|_| Err("find_pz panicked".to_string())),
            running.join().unwrap_or(false),
        )
    });
    out.steam_running = steam_running;

    let pz_path: PathBuf = match pz_path {
        Ok(p) => p,
        Err(e) => {
            out.errors.push(e);
            return out;
        }
    };
    fill_pz_fields(&mut out, &pz_path, Some(&steam_path));

    eprintln!("[zb] detect took {:?}", started.elapsed());
    out
}

/// Resolve a user-supplied path (Steam folder, game folder, exe or .lnk) and
/// persist it, then return a fresh detection result.
#[tauri::command]
async fn set_manual_path(input: String) -> Result<DetectResult, String> {
    blocking(move || {
        let (steam, pz) = steam::resolve_manual_input(&input)?;
        let (steam_root, pz_path) = match (steam, pz) {
            (Some(steam_root), Some(pz)) => (Some(steam_root), pz),
            (Some(steam_root), None) => {
                let found = steam::find_pz(&steam_root)?;
                (Some(steam_root), found)
            }
            (None, Some(pz)) => (None, pz),
            (None, None) => return Err("unrecognised path".into()),
        };

        save_paths(&PathsConfig {
            steam: steam_root.map(|p| p.display().to_string()),
            pz: Some(pz_path.display().to_string()),
        })?;

        Ok(detect_inner())
    })
    .await
}

#[tauri::command]
async fn clear_manual_path() -> Result<DetectResult, String> {
    blocking(|| {
        clear_paths()?;
        Ok(detect_inner())
    })
    .await
}

/// Run a blocking (disk / network) task off the IPC thread so the UI stays
/// responsive while downloading or patching.
async fn blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("background task failed: {e}"))?
}

/// Cheap live check used by the UI to react when Steam is closed.
#[tauri::command]
fn steam_running() -> bool {
    steam::steam_running()
}

/// Test switch: fake "no network" for this app only, without touching the
/// machine's real connectivity.
#[tauri::command]
fn set_net_off(off: bool) -> bool {
    zb::set_net_off(off);
    zb::net_off()
}

#[tauri::command]
fn net_off() -> bool {
    zb::net_off()
}

/// Announcement window: loads a bundled page (`promo/index.html`), or a remote
/// one when the string starts with http. Re-used if it is already open, so the
/// same page never stacks up twice.
const PROMO_LABEL: &str = "promo";

#[tauri::command]
async fn open_promo(app: tauri::AppHandle, url: Option<String>) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(PROMO_LABEL) {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    let target = url.unwrap_or_else(|| "promo/index.html".to_string());
    let webview_url = if target.starts_with("http://") || target.starts_with("https://") {
        tauri::WebviewUrl::External(
            target
                .parse()
                .map_err(|e| format!("bad promo URL {target}: {e}"))?,
        )
    } else {
        tauri::WebviewUrl::App(target.into())
    };

    tauri::WebviewWindowBuilder::new(&app, PROMO_LABEL, webview_url)
        .title("ZombieBuddy")
        .inner_size(760.0, 620.0)
        .min_inner_size(480.0, 360.0)
        .center()
        .build()
        .map_err(|e| format!("opening promo window: {e}"))?;
    Ok(())
}

/// Debug console. A separate window on purpose: it stays usable while the main
/// window is busy installing, and every control in it is a real mouse target.
const DEBUG_LABEL: &str = "debug";

#[tauri::command]
async fn open_debug_window(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(DEBUG_LABEL) {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    tauri::WebviewWindowBuilder::new(
        &app,
        DEBUG_LABEL,
        tauri::WebviewUrl::App("debug.html".into()),
    )
    .title("ZombieBuddy 调试台")
    .inner_size(760.0, 600.0)
    .min_inner_size(560.0, 440.0)
    .center()
    .build()
    .map_err(|e| format!("opening debug window: {e}"))?;
    Ok(())
}

#[tauri::command]
fn restart_app(app: tauri::AppHandle) {
    app.restart();
}

#[tauri::command]
async fn detect() -> DetectResult {
    tauri::async_runtime::spawn_blocking(detect_inner)
        .await
        .unwrap_or_else(|e| DetectResult {
            errors: vec![format!("detect task failed: {e}")],
            ..Default::default()
        })
}

#[tauri::command]
async fn install(
    targets: Vec<String>,
    policy: Option<String>,
    debug: Option<bool>,
    allow_unsigned: Option<bool>,
    experimental: Option<bool>,
    memory_mb: Option<u64>,
    memory_min_mb: Option<u64>,
) -> Result<zb::InstallReport, String> {
    let agent = config::agent_arg(
        policy.as_deref().unwrap_or("default"),
        allow_unsigned.unwrap_or(true),
        experimental.unwrap_or(false),
    );
    let debug = debug.unwrap_or(false);
    let heap = memory_mb.map(|max| (memory_min_mb.unwrap_or(3072), max));
    blocking(move || {
        let started = std::time::Instant::now();
        eprintln!("[zb] install start: {targets:?}");
        let steam_path = steam::detect_steam_path()?;
        eprintln!("[zb] install: steam path in {:?}", started.elapsed());
        let pz_path = steam::find_pz(&steam_path)?;
        eprintln!("[zb] install: pz path in {:?} -> {}", started.elapsed(), pz_path.display());
        let report = zb::install(&pz_path, &steam_path, &targets, &agent, debug, heap);
        eprintln!("[zb] install done in {:?}", started.elapsed());
        report
    })
    .await
}

#[tauri::command]
async fn uninstall() -> Result<zb::InstallReport, String> {
    blocking(|| {
        let steam_path = steam::detect_steam_path()?;
        let pz_path = steam::find_pz(&steam_path)?;
        zb::uninstall(&pz_path, &steam_path)
    })
    .await
}

#[tauri::command]
async fn launch() -> Result<String, String> {
    blocking(|| {
        let steam_path = steam::detect_steam_path()?;
        let pz_path = steam::find_pz(&steam_path)?;
        zb::launch(&pz_path)
    })
    .await
}

/// Open the ZombieBuddy Workshop page in the Steam client.
#[tauri::command]
async fn open_zb_page() -> Result<String, String> {
    blocking(|| {
        const URL: &str = "steam://url/CommunityFilePage/3619862853";
        #[cfg(windows)]
        {
            std::process::Command::new("cmd")
                .args(["/C", "start", "", URL])
                .spawn()
                .map_err(|e| format!("opening Steam page: {e}"))?;
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(URL)
                .spawn()
                .map_err(|e| format!("opening Steam page: {e}"))?;
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            std::process::Command::new("xdg-open")
                .arg(URL)
                .spawn()
                .map_err(|e| format!("opening Steam page: {e}"))?;
        }
        Ok("opened Steam Workshop page (subscribe there, then wait for download)".to_string())
    })
    .await
}

/// Copy `zbNative.dll` + `ZombieBuddy.jar` from the (already downloaded)
/// Workshop folder into the game root.
#[tauri::command]
async fn import_zb() -> Result<String, String> {
    blocking(|| {
        let steam_path = steam::detect_steam_path()?;
        let libs = zb::find_zb_libs(&steam_path)?;
        let pz_path = steam::find_pz(&steam_path)?;
        zb::copy_files(&pz_path, &libs)?;
        Ok(format!(
            "imported {} into {}\nsource: {}",
            zb::ZB_FILES.join(", "),
            pz_path.display(),
            libs.display()
        ))
    })
    .await
}

/// Copy user-supplied binaries into the game root, skipping the download
/// entirely. Either file may be omitted; the name is normalised to the
/// canonical one so a renamed build still lands correctly.
#[tauri::command]
async fn apply_local_files(dll: Option<String>, jar: Option<String>) -> Result<Vec<String>, String> {
    blocking(move || {
        let steam_path = steam::detect_steam_path()?;
        let pz_path = steam::find_pz(&steam_path)?;
        zb::apply_local_files(&pz_path, dll.as_deref(), jar.as_deref())
    })
    .await
}

/// Download the two ZombieBuddy binaries from a self-hosted base URL.
#[tauri::command]
async fn download_zb(base_url: String, proxy: Option<String>) -> Result<Vec<String>, String> {
    blocking(move || {
        let steam_path = steam::detect_steam_path()?;
        let pz_path = steam::find_pz(&steam_path)?;
        zb::download_files(&pz_path, &base_url, proxy.as_deref())
    })
    .await
}

/// Incrementally update the binaries from an `update.json` manifest. The two
/// files are fetched in parallel and progress is streamed as `zb-progress`.
#[tauri::command]
async fn sync_update(
    app: tauri::AppHandle,
    manifest_url: String,
    proxy: Option<String>,
) -> Result<Vec<String>, String> {
    blocking(move || {
        let steam_path = steam::detect_steam_path()?;
        let pz_path = steam::find_pz(&steam_path)?;

        let progress = |file: &str, received: u64, total: Option<u64>| {
            let _ = app.emit(
                "zb-progress",
                serde_json::json!({
                    "file": file,
                    "received": received,
                    "total": total,
                }),
            );
        };

        let started = std::time::Instant::now();
        eprintln!("[zb] sync start: {manifest_url}");
        let (version, mut log) =
            zb::sync_from_manifest(&pz_path, &manifest_url, proxy.as_deref(), &progress)
                .map_err(|e| {
                    eprintln!("[zb] sync failed in {:?}: {e}", started.elapsed());
                    e
                })?;
        eprintln!("[zb] sync done in {:?} -> {version}", started.elapsed());
        log.insert(0, format!("version: {version}"));
        Ok(log)
    })
    .await
}

/// Delete the two installed binaries (the next sync will fetch them again).
#[tauri::command]
async fn delete_zb() -> Result<Vec<String>, String> {
    blocking(|| {
        let steam_path = steam::detect_steam_path()?;
        let pz_path = steam::find_pz(&steam_path)?;
        zb::remove_files(&pz_path)?;
        Ok(vec![format!(
            "removed {} from {}",
            zb::ZB_FILES.join(", "),
            pz_path.display()
        )])
    })
    .await
}

// ---------------------------------------------------------------------------
// self update
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize, Clone)]
struct HistoryEntry {
    version: String,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct LauncherManifest {
    version: String,
    url: String,
    #[serde(default)]
    sha256: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    /// Newest first. Lets one update show every release the user skipped.
    #[serde(default)]
    history: Vec<HistoryEntry>,
}

/// Gitee's public release API (`/repos/{owner}/{repo}/releases/latest`). It needs
/// no token for public repositories and is much faster than GitHub inside China.
#[derive(Deserialize)]
struct GiteeAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GiteeRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GiteeAsset>,
}

/// Turn a Gitee release into the same manifest shape used everywhere else.
/// The checksum, when present, is a sibling `<exe>.sha256` asset containing
/// a single hash (or `hash  filename`, like `sha256sum` prints).
fn manifest_from_gitee(
    release: &GiteeRelease,
    agent: &ureq::Agent,
    proxy: Option<&str>,
) -> Result<LauncherManifest, String> {
    let exe = release
        .assets
        .iter()
        .find(|asset| asset.name.to_ascii_lowercase().ends_with(".exe"))
        .ok_or_else(|| format!("gitee release {} has no .exe asset", release.tag_name))?;

    let sha256 = release
        .assets
        .iter()
        .find(|asset| asset.name.to_ascii_lowercase().ends_with(".sha256"))
        .and_then(|asset| {
            let url = zb::with_proxy(&asset.browser_download_url, proxy);
            agent.get(&url).call().ok().and_then(|mut response| {
                let text = response
                    .body_mut()
                    .with_config()
                    .limit(4096)
                    .read_to_string()
                    .ok()?;
                text.split_whitespace().next().map(str::to_string)
            })
        });

    Ok(LauncherManifest {
        version: release.tag_name.trim_start_matches('v').to_string(),
        url: exe.browser_download_url.clone(),
        sha256,
        notes: release.body.clone(),
        history: Vec::new(),
    })
}

fn version_parts(text: &str) -> Vec<u32> {
    text.trim()
        .trim_start_matches('v')
        .split(['.', '-', '+'])
        .map(|part| {
            part.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .unwrap_or(0)
        })
        .collect()
}

fn is_newer(remote: &str, local: &str) -> bool {
    let a = version_parts(remote);
    let b = version_parts(local);
    for index in 0..a.len().max(b.len()) {
        let left = *a.get(index).unwrap_or(&0);
        let right = *b.get(index).unwrap_or(&0);
        if left != right {
            return left > right;
        }
    }
    false
}

fn update_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("ZombieBuddy_PRO").join("update"))
}

#[derive(Debug, Serialize, Deserialize)]
struct PendingUpdate {
    version: String,
    file: String,
    sha256: String,
}

fn read_pending() -> Option<(PendingUpdate, PathBuf)> {
    let dir = update_dir()?;
    let text = std::fs::read_to_string(dir.join("pending.json")).ok()?;
    let pending: PendingUpdate = serde_json::from_str(&text).ok()?;
    let file = dir.join(&pending.file);
    if !file.is_file() {
        return None;
    }
    Some((pending, file))
}

/// Build the changelog shown for one update. Release notes are terse and this
/// project ships often, so a single-version jump reads as one line and a larger
/// jump lists every release in between instead of only the newest one.
fn update_summary(manifest: &LauncherManifest, current: &str) -> String {
    let mut between: Vec<&HistoryEntry> = manifest
        .history
        .iter()
        .filter(|entry| is_newer(&entry.version, current))
        .filter(|entry| !is_newer(&entry.version, &manifest.version))
        .collect();
    between.sort_by(|a, b| {
        let left = version_parts(&a.version);
        let right = version_parts(&b.version);
        left.cmp(&right)
    });
    between.dedup_by(|a, b| a.version == b.version);

    let fallback = || manifest.notes.clone().unwrap_or_default();

    if between.is_empty() {
        let notes = fallback();
        if notes.trim().is_empty() {
            return format!("从 {current} 升级到 {}", manifest.version);
        }
        return format!("从 {current} 升级到 {}

{notes}", manifest.version);
    }

    if between.len() == 1 {
        let entry = between[0];
        let notes = entry.notes.clone().unwrap_or_else(fallback);
        return format!("从 {current} 升级到 {}

{notes}", entry.version);
    }

    let mut out = format!(
        "从 {current} 跨越 {} 个版本更新到 {}",
        between.len(),
        manifest.version
    );
    for entry in between {
        let notes = entry.notes.clone().unwrap_or_default();
        out.push_str(&format!("

{}
{}", entry.version, notes.trim()));
    }
    out
}

/// Fetch `launcher.json` and, when it advertises a newer build, download it into
/// the update folder and write `pending.json`. Nothing is swapped while the app
/// runs: the next launch applies it, so a failed download can never leave a
/// half-written executable behind.
#[tauri::command]
async fn self_update(
    app: tauri::AppHandle,
    manifest_url: String,
    proxy: Option<String>,
) -> Result<Option<String>, String> {
    blocking(move || {
        let url = zb::with_proxy(&manifest_url, proxy.as_deref());
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(10)))
            .timeout_global(Some(std::time::Duration::from_secs(180)))
            .build()
            .into();

        let mut response = agent
            .get(&url)
            .call()
            .map_err(|e| format!("GET {url}: {e}"))?;
        let text = response
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_to_string()
            .map_err(|e| format!("reading {url}: {e}"))?;
        let manifest: LauncherManifest = if text.contains("\"tag_name\"") {
            let release: GiteeRelease = serde_json::from_str(&text)
                .map_err(|e| format!("parsing gitee release {url}: {e}"))?;
            manifest_from_gitee(&release, &agent, proxy.as_deref())?
        } else {
            serde_json::from_str(&text).map_err(|e| format!("parsing {url}: {e}"))?
        };

        let current = app.package_info().version.to_string();
        if !is_newer(&manifest.version, &current) {
            return Ok(None);
        }

        let dir = update_dir().ok_or("no config directory")?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;

        let summary = update_summary(&manifest, &current);

        let _ = app.emit(
            "launcher-update",
            serde_json::json!({
                "phase": "found",
                "version": manifest.version,
                "notes": summary,
            }),
        );

        let download_url = zb::with_proxy(&manifest.url, proxy.as_deref());
        let mut response = agent
            .get(&download_url)
            .call()
            .map_err(|e| format!("GET {download_url}: {e}"))?;
        let total = response
            .headers()
            .get("content-length")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok());

        let mut bytes: Vec<u8> = Vec::new();
        {
            let mut reader = response.body_mut().as_reader();
            let mut buffer = [0u8; 64 * 1024];
            let mut received: u64 = 0;
            loop {
                let read = reader
                    .read(&mut buffer)
                    .map_err(|e| format!("reading {download_url}: {e}"))?;
                if read == 0 {
                    break;
                }
                bytes.extend_from_slice(&buffer[..read]);
                received += read as u64;
                let _ = app.emit(
                    "launcher-update",
                    serde_json::json!({
                        "phase": "progress",
                        "received": received,
                        "total": total,
                    }),
                );
            }
        }

        if bytes.len() > 128 * 1024 * 1024 {
            return Err(format!("{download_url}: unexpected size {} bytes", bytes.len()));
        }
        let actual = format!("{:x}", Sha256::digest(&bytes));
        if let Some(expected) = manifest.sha256.as_deref() {
            if !actual.eq_ignore_ascii_case(expected.trim()) {
                return Err(format!("{download_url}: sha256 mismatch (got {actual})"));
            }
        }

        let file_name = "ZombieBuddy_PRO.exe".to_string();
        let staged = dir.join(&file_name);
        std::fs::write(&staged, &bytes).map_err(|e| format!("writing {}: {e}", staged.display()))?;

        let pending = PendingUpdate {
            version: manifest.version.clone(),
            file: file_name,
            sha256: actual,
        };
        let text = serde_json::to_string_pretty(&pending).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("pending.json"), text)
            .map_err(|e| format!("writing pending.json: {e}"))?;

        let _ = app.emit(
            "launcher-update",
            serde_json::json!({
                "phase": "done",
                "version": manifest.version,
                "notes": update_summary(&manifest, &current),
            }),
        );

        Ok(Some(manifest.version))
    })
    .await
}

#[derive(serde::Serialize)]
struct SourceProbe {
    ok: bool,
    ms: u64,
    status: Option<u16>,
    bytes: usize,
    error: Option<String>,
}

/// Timing probe for one mirror: a real GET of its manifest, measured. The debug
/// console ranks the sources with it; nothing touches the download cache.
#[tauri::command]
async fn probe_source(url: String, proxy: Option<String>) -> Result<SourceProbe, String> {
    blocking(move || {
        let target = zb::with_proxy(&url, proxy.as_deref());
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(6)))
            .timeout_global(Some(std::time::Duration::from_secs(15)))
            .build()
            .into();
        let started = std::time::Instant::now();
        Ok(match agent.get(&target).call() {
            Ok(mut response) => {
                let status = response.status().as_u16();
                let bytes = response
                    .body_mut()
                    .with_config()
                    .limit(2 * 1024 * 1024)
                    .read_to_vec()
                    .map(|body| body.len())
                    .unwrap_or(0);
                SourceProbe {
                    ok: (200..300).contains(&status),
                    ms: started.elapsed().as_millis() as u64,
                    status: Some(status),
                    bytes,
                    error: None,
                }
            }
            Err(err) => SourceProbe {
                ok: false,
                ms: started.elapsed().as_millis() as u64,
                status: None,
                bytes: 0,
                error: Some(err.to_string()),
            },
        })
    })
    .await
}

/// Plain text fetch used by the announcement manifest: same mirrors, same
/// offline switch as everything else, so it can never stall the UI.
#[tauri::command]
async fn fetch_promo(manifest_url: String, proxy: Option<String>) -> Result<String, String> {
    blocking(move || {
        let url = zb::with_proxy(&manifest_url, proxy.as_deref());
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(8)))
            .timeout_global(Some(std::time::Duration::from_secs(20)))
            .build()
            .into();
        let mut response = agent
            .get(&url)
            .call()
            .map_err(|e| format!("GET {url}: {e}"))?;
        response
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_to_string()
            .map_err(|e| format!("reading {url}: {e}"))
    })
    .await
}

/// Is there a verified download waiting to be applied?
#[tauri::command]
fn pending_update() -> bool {
    let Some((pending, file)) = read_pending() else {
        return false;
    };
    match std::fs::read(&file) {
        Ok(bytes) => format!("{:x}", Sha256::digest(&bytes)).eq_ignore_ascii_case(&pending.sha256),
        Err(_) => false,
    }
}

/// Swap the staged executable in and restart. The running image is renamed to
/// `.old.exe` first (Windows allows renaming a running exe but not overwriting
/// it), the fresh copy takes its place, and the new process deletes the leftover.
#[tauri::command]
async fn apply_pending_update(app: tauri::AppHandle) -> Result<(), String> {
    blocking(move || {
        let (_, staged) = read_pending().ok_or("no pending update")?;
        let exe = std::env::current_exe().map_err(|e| format!("locating exe: {e}"))?;
        let old = exe.with_extension("old.exe");

        let _ = std::fs::remove_file(&old);
        std::fs::rename(&exe, &old).map_err(|e| format!("renaming {}: {e}", exe.display()))?;
        std::fs::copy(&staged, &exe).map_err(|e| {
            // put the original back so the app is never left without an exe
            let _ = std::fs::rename(&old, &exe);
            format!("copying {}: {e}", staged.display())
        })?;

        if let Some(dir) = update_dir() {
            let _ = std::fs::remove_file(dir.join("pending.json"));
            let _ = std::fs::remove_file(&staged);
        }

        std::process::Command::new(&exe)
            .spawn()
            .map_err(|e| format!("restarting {}: {e}", exe.display()))?;
        app.exit(0);
        Ok(())
    })
    .await
}

/// A freshly swapped build leaves `<name>.old.exe` behind: drop it on startup.
fn cleanup_previous_build() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let old = exe.with_extension("old.exe");
    if old.is_file() {
        let _ = std::fs::remove_file(&old);
    }
}

/// One launcher per session, newest wins.
///
/// A second copy would fight the first over the same config files and both
/// would offer self-updates, so the new process terminates every older copy of
/// itself and takes over. Only same-named executables are touched.
#[cfg(windows)]
fn acquire_single_instance() -> bool {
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

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(attributes: *const c_void, owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> *mut c_void;
        fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> *mut c_void;
        fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
        fn GetCurrentProcessId() -> u32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }

    const ERROR_ALREADY_EXISTS: u32 = 183;
    const MB_OK: u32 = 0;
    const MB_ICONWARNING: u32 = 0x30;
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const PROCESS_TERMINATE: u32 = 0x0001;

    // Debug builds are zombiebuddy-pro.exe while release builds are
    // ZombieBuddy_PRO.exe; comparing the normalised stem lets either one take
    // over from the other.
    fn normalise(text: &str) -> Vec<u16> {
        text.trim_end_matches(".exe")
            .to_lowercase()
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric())
            .collect::<String>()
            .encode_utf16()
            .collect()
    }

    let own_name = normalise(
        &std::env::current_exe()
            .ok()
            .and_then(|path| path.file_name().map(|name| name.to_string_lossy().to_string()))
            .unwrap_or_else(|| "ZombieBuddy_PRO.exe".to_string()),
    );

    unsafe fn kill_others(name: &[u16]) -> usize {
      unsafe {
        let me = GetCurrentProcessId();
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot.is_null() {
            return 0;
        }

        let mut killed = 0;
        let mut entry: ProcessEntry32W = std::mem::zeroed();
        entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;

        let mut ok = Process32FirstW(snapshot, &mut entry) != 0;
        while ok {
            let end = entry
                .sz_exe_file
                .iter()
                .position(|&ch| ch == 0)
                .unwrap_or(entry.sz_exe_file.len());
            let candidate: String = entry.sz_exe_file[..end]
                .iter()
                .filter(|&&ch| ch != 0)
                .map(|&ch| char::from_u32(ch as u32).unwrap_or('?'))
                .collect();
            let candidate = normalise(&candidate);
            let same = candidate == name;

            if same && entry.th32_process_id != me {
                let process = OpenProcess(PROCESS_TERMINATE, 0, entry.th32_process_id);
                if !process.is_null() {
                    if TerminateProcess(process, 1) != 0 {
                        killed += 1;
                    }
                    CloseHandle(process);
                }
            }

            entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
            ok = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
        killed
      }
    }

    let mut name: Vec<u16> = "Global\\ZombieBuddy_PRO_SingleInstance".encode_utf16().collect(); name.push(0);
    unsafe {
        let mut handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            return true; // cannot tell; let the app start rather than block it
        }

        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);

            let killed = kill_others(&own_name);
            eprintln!("[zb] single instance: terminated {killed} older copy(ies)");

            // Wait for the old process to let go of the mutex.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            loop {
                handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
                if handle.is_null() {
                    return true;
                }
                if GetLastError() != ERROR_ALREADY_EXISTS {
                    return true;
                }
                CloseHandle(handle);
                if std::time::Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }

            let text: Vec<u16> = "旧版本无法自动关闭，请手动结束 ZombieBuddy_PRO 后重试。\0"
                .encode_utf16()
                .collect();
            let caption: Vec<u16> = "ZombieBuddy_PRO\0".encode_utf16().collect();
            MessageBoxW(0, text.as_ptr(), caption.as_ptr(), MB_OK | MB_ICONWARNING);
            return false;
        }
    }
    true
}

#[cfg(not(windows))]
fn acquire_single_instance() -> bool {
    true
}

// ---------------------------------------------------------------------------
// where am I running from
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
struct RuntimeInfo {
    /// Full path of the running executable.
    exe: String,
    dir: String,
    /// "installer" for the tiny downloader, "full" for the real client.
    kind: String,
    /// Body downloaded by the installer (only meaningful for "installer").
    install_exe: Option<String>,
    desktop: Option<String>,
    downloads: Option<String>,
    on_desktop: bool,
    in_downloads: bool,
    /// True for `cargo run` / `tauri dev` builds; the UI marks itself.
    debug: bool,
    /// Physical memory in GB, for the memory slider range.
    ram_gb: u64,
}

#[cfg(windows)]
mod shell {
    use std::ffi::c_void;

    #[repr(C)]
    struct Guid {
        d1: u32,
        d2: u16,
        d3: u16,
        d4: [u8; 8],
    }

    const DESKTOP: Guid = Guid {
        d1: 0xB4BFCC3A,
        d2: 0xDB2C,
        d3: 0x424C,
        d4: [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41],
    };
    const DOWNLOADS: Guid = Guid {
        d1: 0x374DE290,
        d2: 0x123F,
        d3: 0x4565,
        d4: [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B],
    };

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetKnownFolderPath(
            id: *const Guid,
            flags: u32,
            token: isize,
            path: *mut *mut u16,
        ) -> i32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(ptr: *mut c_void);
    }

    fn known_folder(id: &Guid) -> Option<String> {
        unsafe {
            let mut raw: *mut u16 = std::ptr::null_mut();
            let hr = SHGetKnownFolderPath(id, 0, 0, &mut raw);
            if hr != 0 || raw.is_null() {
                return None;
            }
            let mut len = 0;
            while *raw.add(len) != 0 {
                len += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(raw, len));
            CoTaskMemFree(raw as *mut c_void);
            Some(text)
        }
    }

    /// Real shell folders, so a relocated desktop (D:\桌面, no "Desktop" in the
    /// path) is still recognised.
    pub fn desktop_dir() -> Option<String> {
        known_folder(&DESKTOP)
    }

    pub fn downloads_dir() -> Option<String> {
        known_folder(&DOWNLOADS)
    }
}

#[cfg(not(windows))]
mod shell {
    pub fn desktop_dir() -> Option<String> {
        None
    }
    pub fn downloads_dir() -> Option<String> {
        None
    }
}

fn same_dir(left: &str, right: &str) -> bool {
    let norm = |value: &str| value.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    norm(left) == norm(right)
}

#[tauri::command]
fn runtime_info() -> RuntimeInfo {
    let exe = std::env::current_exe().unwrap_or_default();
    let exe_text = exe.to_string_lossy().to_string();
    let dir = exe
        .parent()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default();

    let small = std::fs::metadata(&exe)
        .map(|meta| meta.len() < 1_000_000)
        .unwrap_or(false);
    let named_setup = exe
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase().contains("setup"))
        .unwrap_or(false);

    let install_dir = dirs::data_local_dir()
        .map(|base| base.join("ZombieBuddy_PRO").join("app"));
    let install_exe = install_dir
        .as_ref()
        .map(|dir| dir.join("ZombieBuddy_PRO.exe"))
        .filter(|path| path.is_file())
        .map(|path| path.to_string_lossy().to_string());

    // The client the installer drops into LocalAppData still counts as "came
    // from the installer": its folder is temporary and easy to lose track of.
    let in_install_dir = install_dir
        .as_ref()
        .map(|candidate| same_dir(&dir, &candidate.to_string_lossy()))
        .unwrap_or(false);
    let kind = if small || named_setup || in_install_dir {
        "installer"
    } else {
        "full"
    };

    let desktop = shell::desktop_dir();
    let downloads = shell::downloads_dir();
    let haystack = dir.to_lowercase();
    let mentions_download = haystack.contains("download") || haystack.contains("下载");

    RuntimeInfo {
        on_desktop: desktop
            .as_deref()
            .map(|d| same_dir(&dir, d))
            .unwrap_or(false),
        in_downloads: downloads
            .as_deref()
            .map(|d| same_dir(&dir, d))
            .unwrap_or(false)
            || mentions_download,
        exe: exe_text,
        dir,
        kind: kind.to_string(),
        install_exe,
        desktop,
        downloads,
        debug: cfg!(debug_assertions),
        ram_gb: config::total_ram_mb().map(|mb| mb / 1024).unwrap_or(16).max(4),
    }
}

/// Reveal a file (or open a folder) in Explorer.
#[tauri::command]
fn open_folder(path: String) {
    let target = PathBuf::from(&path);
    let mut command = std::process::Command::new("explorer.exe");
    if target.is_file() {
        command.arg("/select,").arg(&path);
    } else {
        command.arg(&path);
    }
    let _ = command.spawn();
}

/// Open (and create) the shaderpack folder the 3D renderer reads.
#[tauri::command]
fn open_shader_dir() -> Result<String, String> {
    zb::ensure_shaderpacks();
    let dir = zb::shaderpack_dir().ok_or("找不到用户目录")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建光影目录失败：{e}"))?;
    let _ = std::process::Command::new("explorer.exe").arg(&dir).spawn();
    Ok(dir.to_string_lossy().to_string())
}

/// ZombieBuddy's own switches from `%USERPROFILE%\.zombie_buddy\config.json`.
#[tauri::command]
fn zb_flags() -> config::ZbFlags {
    config::read_zb_flags()
}

#[tauri::command]
fn set_zb_flags(auto_fix_mod_order: bool, fix_approval_dialog_cursor: bool) -> Result<(), String> {
    config::write_zb_flags(&config::ZbFlags {
        auto_fix_mod_order,
        fix_approval_dialog_cursor,
    })
}

/// Forget the "allow this jar" answers so the approval dialog shows again.
/// ZombieBuddy stores them in `%USERPROFILE%\.zombie_buddy\mod_approvals.json`,
/// a sibling of the `Zomboid` folder (the tutorial calls it "the zombie buddy
/// folder next to Zomboid"). Some builds used a dotless name, and a json under
/// `Zomboid\zombiebuddy` has been seen in the wild, so all three are swept.
#[tauri::command]
fn reset_mod_approval() -> Result<usize, String> {
    let home = dirs::home_dir().ok_or("找不到用户目录")?;
    let mut removed = 0;

    fn clear_json(dir: &std::path::Path, removed: &mut usize) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                && std::fs::remove_file(&path).is_ok()
            {
                *removed += 1;
            }
        }
    }

    // Siblings of `Zomboid`: `.zombie_buddy` (current) and `zombie_buddy` (older).
    if let Ok(entries) = std::fs::read_dir(&home) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if name.starts_with("zombie") || name.starts_with(".zombie") {
                clear_json(&path, &mut removed);
            }
        }
    }

    // Legacy: a json inside the game's own `Zomboid` folder.
    let zomboid = home.join("Zomboid");
    if let Ok(entries) = std::fs::read_dir(&zomboid) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if name.contains("zombie") {
                clear_json(&path, &mut removed);
            }
        }
    }

    Ok(removed)
}

/// Copy a file to the desktop and return the new path.
#[tauri::command]
fn place_on_desktop(path: String) -> Result<String, String> {
    let desktop = shell::desktop_dir().ok_or("找不到桌面目录")?;
    let source = PathBuf::from(&path);
    let name = source
        .file_name()
        .ok_or_else(|| "路径没有文件名".to_string())?;
    let target = Path::new(&desktop).join(name);
    let parent = source
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    if same_dir(&parent, &desktop) {
        return Ok(target.to_string_lossy().to_string());
    }
    std::fs::copy(&source, &target).map_err(|e| format!("复制到桌面失败：{e}"))?;
    Ok(target.to_string_lossy().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Debug builds only: open the WebView2 DevTools protocol on loopback so UI
    // automation (scripts/zb-ui.mjs) can screenshot, click and run script in the
    // real webview without ever activating the window. Release builds never do.
    #[cfg(debug_assertions)]
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        // SAFETY: runs at the top of run(), before any thread is spawned.
        unsafe {
            std::env::set_var(
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                "--remote-debugging-port=9333",
            );
        }
    }

    if !acquire_single_instance() {
        return;
    }
    cleanup_previous_build();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // A frameless window whose title bar ends up off-screen cannot be
            // dragged back, so clamp it onto the monitor before showing. The
            // position can be stale after a monitor is unplugged or its layout
            // changes.
            if let Some(win) = app.get_webview_window("main") {
                if let (Ok(Some(monitor)), Ok(pos), Ok(size)) = (
                    win.current_monitor(),
                    win.outer_position(),
                    win.outer_size(),
                ) {
                    let area = monitor.position();
                    let screen = monitor.size();
                    let max_x = area.x + screen.width as i32 - size.width as i32;
                    let max_y = area.y + screen.height as i32 - size.height as i32;
                    let x = pos.x.clamp(area.x, max_x.max(area.x));
                    let y = pos.y.clamp(area.y, max_y.max(area.y));
                    if x != pos.x || y != pos.y {
                        let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
                    }
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            detect,
            install,
            uninstall,
            launch,
            open_zb_page,
            import_zb,
            download_zb,
            apply_local_files,
            sync_update,
            delete_zb,
            set_manual_path,
            clear_manual_path,
            steam_running,
            open_promo,
            open_debug_window,
            restart_app,
            runtime_info,
            open_folder,
            open_shader_dir,
            reset_mod_approval,
            zb_flags,
            set_zb_flags,
            place_on_desktop,
            set_net_off,
            net_off,
            self_update,
            pending_update,
            apply_pending_update,
            fetch_promo,
            probe_source
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

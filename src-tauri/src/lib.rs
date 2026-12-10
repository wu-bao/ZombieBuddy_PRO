mod config;
mod steam;
mod vdf;
mod zb;

use serde::{Deserialize, Serialize};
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
    manual: bool,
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

fn fill_pz_fields(out: &mut DetectResult, pz_path: &Path, steam_path: Option<&Path>) {
    out.pz_path = Some(pz_path.display().to_string());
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
                    out.steam_patched =
                        options.split_whitespace().any(|t| t == "-agentlib:zbNative");
                    out.steam_launch_options = Some(options);
                    break;
                }
            }
        }
    }

    out.steam_running = steam::steam_running();
}

fn detect_inner() -> DetectResult {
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
async fn install(targets: Vec<String>) -> Result<zb::InstallReport, String> {
    blocking(move || {
        let steam_path = steam::detect_steam_path()?;
        let pz_path = steam::find_pz(&steam_path)?;
        zb::install(&pz_path, &steam_path, &targets)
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

        let (version, mut log) =
            zb::sync_from_manifest(&pz_path, &manifest_url, proxy.as_deref(), &progress)?;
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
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
            set_net_off,
            net_off
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

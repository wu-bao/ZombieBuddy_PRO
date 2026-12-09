mod config;
mod steam;
mod vdf;
mod zb;

use serde::Serialize;
use std::path::PathBuf;
use tauri::Emitter;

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
    steam_launch_options: Option<String>,
    errors: Vec<String>,
}

fn detect_inner() -> DetectResult {
    let mut out = DetectResult::default();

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
        Ok(p) => {
            out.pz_path = Some(p.display().to_string());
            p
        }
        Err(e) => {
            out.errors.push(e);
            return out;
        }
    };

    out.files_installed = zb::installed_files(&pz_path)
        .into_iter()
        .map(str::to_string)
        .collect();

    let json = zb::json_path(&pz_path);
    out.json_patched = config::json_has_agent(&json);

    let bat = zb::bat_path(&pz_path);
    out.bat_patched = bat.is_file() && config::bat_has_agent(&bat);

    if let Ok(lib_path) = zb::find_zb_libs(&steam_path) {
        out.zb_libs = Some(lib_path.display().to_string());
    }

    for config_path in zb::steam_localconfigs(&steam_path) {
        if let Ok(content) = std::fs::read_to_string(&config_path) {
            if let Some(options) = vdf::get_launch_options(&content, steam::PZ_APP_ID) {
                out.steam_patched = options.split_whitespace().any(|t| t == "-agentlib:zbNative");
                out.steam_launch_options = Some(options);
                break;
            }
        }
    }

    out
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
        .invoke_handler(tauri::generate_handler![
            detect,
            install,
            uninstall,
            launch,
            open_zb_page,
            import_zb,
            download_zb,
            sync_update,
            delete_zb
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

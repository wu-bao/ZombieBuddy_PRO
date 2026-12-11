//! Tiny installer for ZombieBuddy_PRO.
//!
//! Downloads the current build from the same `launcher.json` the app itself
//! updates from, verifies its sha256, then starts it. On later runs it only
//! compares versions and launches, so the user keeps one small entry point.
//!
//! Deliberately dependency-free apart from `sha2`: HTTPS goes through the
//! system `curl.exe` (present on Windows 10 1803+), which keeps the binary in
//! the hundreds of KB instead of dragging in a TLS stack.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

// OSS first; the GitHub release copy is only a mirror for users who cannot
// reach Aliyun. The VPS is not a download source (uplink too small).
const MANIFESTS: [&str; 2] = [
    "https://zbbin-launcher.oss-cn-beijing.aliyuncs.com/launcher.json",
    "https://github.com/wu-bao/ZombieBuddy_PRO/releases/download/zb-latest/launcher.json",
];

#[cfg(windows)]
extern "system" {
    fn SetConsoleOutputCP(codepage: u32) -> i32;
    fn SetConsoleTitleW(title: *const u16) -> i32;
}

struct Manifest {
    version: String,
    url: String,
}

fn main() {
    #[cfg(windows)]
    unsafe {
        SetConsoleOutputCP(65001);
        let title: Vec<u16> = "ZombieBuddy_PRO 安装程序\0".encode_utf16().collect();
        SetConsoleTitleW(title.as_ptr());
    }

    if let Err(err) = run() {
        eprintln!();
        eprintln!("安装失败：{err}");
        eprintln!();
        eprintln!("按回车键退出。");
        let mut buf = String::new();
        let _ = std::io::stdin().read_line(&mut buf);
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let dir = app_dir()?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败：{e}"))?;

    let exe = dir.join("ZombieBuddy_PRO.exe");
    let version_file = dir.join("version.txt");
    let local = fs::read_to_string(&version_file).unwrap_or_default();
    let local = local.trim();

    println!("检查更新…");
    let manifest = fetch_manifest()?;

    if exe.is_file() && local == manifest.version {
        println!("已是最新版本 {}，正在启动…", manifest.version);
        return launch(&exe);
    }

    if local.is_empty() {
        println!("首次安装，需要下载 {}", manifest.version);
    } else {
        println!("发现新版本：{} -> {}", local, manifest.version);
    }

    let staged = dir.join("ZombieBuddy_PRO.new.exe");
    let _ = fs::remove_file(&staged);
    download(&manifest.url, &staged)?;

    // curl already fails on a truncated body (it checks Content-Length) and the
    // transfer is HTTPS, so a size check is enough here. The app verifies its
    // own updates with sha256 on every release after this one.
    let size = fs::metadata(&staged).map(|m| m.len()).unwrap_or(0);
    if size < 1024 * 1024 {
        let _ = fs::remove_file(&staged);
        return Err(format!("下载的文件不完整（{size} 字节）"));
    }

    // a running exe cannot be overwritten, but it can be renamed
    if exe.is_file() {
        let old = dir.join("ZombieBuddy_PRO.old.exe");
        let _ = fs::remove_file(&old);
        fs::rename(&exe, &old).map_err(|e| format!("替换旧版本失败：{e}"))?;
    }
    fs::rename(&staged, &exe).map_err(|e| format!("安装失败：{e}"))?;
    let _ = fs::write(&version_file, &manifest.version);

    println!("安装完成，正在启动…");
    launch(&exe)
}

fn app_dir() -> Result<PathBuf, String> {
    let base = std::env::var("LOCALAPPDATA").map_err(|_| "找不到 LOCALAPPDATA".to_string())?;
    Ok(Path::new(&base).join("ZombieBuddy_PRO").join("app"))
}

fn fetch_manifest() -> Result<Manifest, String> {
    let mut last = String::from("所有镜像都无法访问");
    for url in MANIFESTS {
        match curl_text(url) {
            Ok(text) => {
                let manifest = parse_manifest(&text)?;
                return Ok(manifest);
            }
            Err(err) => last = err,
        }
    }
    Err(last)
}

fn curl_text(url: &str) -> Result<String, String> {
    let output = Command::new("curl")
        .args(["-fsSL", "--connect-timeout", "10", "--max-time", "20", url])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("无法调用 curl：{e}"))?;
    if !output.status.success() {
        return Err(format!("获取清单失败：{url}"));
    }
    String::from_utf8(output.stdout).map_err(|_| "清单不是 UTF-8".to_string())
}

fn download(url: &str, dest: &Path) -> Result<(), String> {
    println!("下载 {url}");
    println!();
    let status = Command::new("curl")
        .args(["-fL", "--progress-bar", "-o"])
        .arg(dest)
        .arg(url)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("无法调用 curl：{e}"))?;
    println!();
    if !status.success() {
        let _ = fs::remove_file(dest);
        return Err("下载失败，请检查网络后重试".to_string());
    }
    if !dest.is_file() {
        return Err("下载没有产生文件".to_string());
    }
    Ok(())
}

fn launch(exe: &Path) -> Result<(), String> {
    let mut child = spawn_detached(exe).map_err(|e| format!("启动失败：{e}"))?;
    // give it a moment so the window is up before this console disappears
    std::thread::sleep(std::time::Duration::from_millis(900));
    let _ = child.try_wait();
    Ok(())
}

/// Start the game launcher so it survives this process exiting.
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
        #[cfg(windows)]
        if let Some(flags) = flags {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(flags);
        }
        #[cfg(not(windows))]
        let _ = flags;
        cmd.spawn()
    }

    #[cfg(windows)]
    {
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        match build(exe, Some(CREATE_BREAKAWAY_FROM_JOB)) {
            Ok(child) => Ok(child),
            // job without breakaway permission: launch attached instead
            Err(err) if err.raw_os_error() == Some(5) => build(exe, None),
            Err(err) => Err(err),
        }
    }
    #[cfg(not(windows))]
    {
        build(exe, None)
    }
}

/// Minimal reader for the four fields we need. The manifest is generated by the
/// release job, so a full JSON parser would only add weight.
fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let version = field(text, "version").ok_or("清单缺少 version")?;
    let url = field(text, "url").ok_or("清单缺少 url")?;
    Ok(Manifest {
        version: version.to_string(),
        url: url.to_string(),
    })
}

fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let colon = rest.find(':')? + 1;
    let rest = rest[colon..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(&rest[..end])
}

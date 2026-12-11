//! Edits to the two launcher entry points:
//!   * `ProjectZomboid64.json` — `vmArgs` array
//!   * `ProjectZomboid64.bat`  — `SET _JAVA_OPTIONS=` line

use std::path::Path;

use serde_json::Value;

pub const LAUNCH_ARG: &str = "-agentlib:zbNative";

/// Same agent with the "trust everything" policy. The approval dialog that the
/// default policy shows after every mod update is known to freeze (clicks stop
/// registering), so the installer opts out of it.
pub const LAUNCH_ARG_TRUST: &str = "-agentlib:zbNative=policy=allow-all";

const BAT_ASSIGNMENT: &str = "SET _JAVA_OPTIONS=";

/// Half of physical memory, clamped to what the JVM and a 3D modpack can use.
/// 3 GB (the game default) is what makes ViewPoint drop back to the god view.
pub fn heap_mb() -> u64 {
    let total = total_ram_mb().unwrap_or(16 * 1024);
    (total / 2).clamp(4096, 8192)
}

#[cfg(windows)]
fn total_ram_mb() -> Option<u64> {
    #[repr(C)]
    struct MemStatus {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page: u64,
        avail_page: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemStatus) -> i32;
    }

    let mut status = MemStatus {
        length: std::mem::size_of::<MemStatus>() as u32,
        memory_load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page: 0,
        avail_page: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    (ok != 0).then_some(status.total_phys / (1024 * 1024))
}

#[cfg(not(windows))]
fn total_ram_mb() -> Option<u64> {
    None
}

fn heap_arg() -> String {
    format!("-Xmx{}m", heap_mb())
}

fn is_heap_arg(arg: &str) -> bool {
    arg.starts_with("-Xmx")
}

/// Replace whatever `-Xmx` the game shipped with; `None` means "add one".
fn rewrite_heap(args: &mut Vec<serde_json::Value>) {
    let target = heap_arg();
    let mut found = false;
    for arg in args.iter_mut() {
        if let Some(text) = arg.as_str() {
            if is_heap_arg(text) {
                *arg = serde_json::Value::String(target.clone());
                found = true;
                break;
            }
        }
    }
    if !found {
        args.push(serde_json::Value::String(target));
    }
}

fn is_agent_arg(arg: &str) -> bool {
    let arg = arg.trim();
    arg == LAUNCH_ARG || arg.starts_with(&format!("{LAUNCH_ARG}="))
}

// ---------------------------------------------------------------------------
// JSON launcher
// ---------------------------------------------------------------------------

fn read_json(path: &Path) -> Result<Value, String> {
    let content =
        std::fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    serde_json::from_str(&content).map_err(|e| format!("parsing {}: {e}", path.display()))
}

fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    let mut output =
        serde_json::to_string_pretty(value).map_err(|e| format!("serializing JSON: {e}"))?;
    output.push('\n');
    std::fs::write(path, output).map_err(|e| format!("writing {}: {e}", path.display()))
}

pub fn json_has_agent(path: &Path) -> bool {
    let Ok(value) = read_json(path) else {
        return false;
    };
    value
        .get("vmArgs")
        .and_then(Value::as_array)
        .map(|args| args.iter().any(|a| a.as_str().is_some_and(is_agent_arg)))
        .unwrap_or(false)
}

/// Returns `Ok(true)` when the file was changed.
pub fn patch_json(path: &Path, install: bool) -> Result<bool, String> {
    let mut value = read_json(path)?;
    let Some(args) = value.get_mut("vmArgs").and_then(Value::as_array_mut) else {
        return Err(format!(
            "{} has no vmArgs array (unexpected launcher format)",
            path.display()
        ));
    };

    if install {
        let had_agent = args.iter().any(|a| a.as_str().is_some_and(is_agent_arg));
        if !had_agent {
            args.insert(0, Value::String(LAUNCH_ARG_TRUST.to_string()));
        }
        rewrite_heap(args);
        write_json(path, &value)?;
        Ok(!had_agent)
    } else {
        let before = args.len();
        args.retain(|a| !a.as_str().is_some_and(is_agent_arg));
        if args.len() == before {
            return Ok(false);
        }
        write_json(path, &value)?;
        Ok(true)
    }
}

// ---------------------------------------------------------------------------
// BAT launcher
// ---------------------------------------------------------------------------

struct BatContent {
    lines: Vec<String>,
    newline: &'static str,
}

fn read_bat(path: &Path) -> Result<BatContent, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    let content = String::from_utf8_lossy(&bytes).into_owned();
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else if content.contains('\r') {
        "\r"
    } else {
        "\n"
    };
    let lines = content
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(str::to_string)
        .collect();
    Ok(BatContent { lines, newline })
}

fn write_bat(path: &Path, bat: &BatContent) -> Result<(), String> {
    let content = bat.lines.join(bat.newline);
    std::fs::write(path, content).map_err(|e| format!("writing {}: {e}", path.display()))
}

/// Split a `SET _JAVA_OPTIONS=` line into the value part.
fn assignment_value(line: &str) -> Option<String> {
    let trimmed = line.trim_start_matches([' ', '\t']);
    let upper = trimmed.to_ascii_uppercase();
    if upper.starts_with(BAT_ASSIGNMENT) {
        Some(trimmed[BAT_ASSIGNMENT.len()..].trim().to_string())
    } else {
        None
    }
}

pub fn bat_has_agent(path: &Path) -> bool {
    let Ok(bat) = read_bat(path) else {
        return false;
    };
    bat.lines
        .iter()
        .find_map(|line| assignment_value(line))
        .map(|value| value.split_whitespace().any(is_agent_arg))
        .unwrap_or(false)
}


/// The bat drives java.exe directly, so its `-Xmx` needs the same treatment as
/// the JSON vmArgs.
fn rewrite_bat_heap(bat: &mut BatContent) -> bool {
    let target = heap_arg();
    let mut changed = false;
    for line in bat.lines.iter_mut() {
        let Some(pos) = line.find("-Xmx") else {
            continue;
        };
        let rest = &line[pos + 4..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            continue;
        }
        let unit = rest.chars().nth(digits.len());
        if !matches!(unit, Some('m' | 'M' | 'g' | 'G')) {
            continue;
        }
        let end = (pos + 4 + digits.len() + 1).min(line.len());
        line.replace_range(pos..end, &target);
        changed = true;
    }
    changed
}

/// Returns `Ok(true)` when the file was changed.
pub fn patch_bat(path: &Path, install: bool) -> Result<bool, String> {
    let mut bat = read_bat(path)?;

    let position = bat
        .lines
        .iter()
        .position(|line| assignment_value(line).is_some());

    if install {
        let mut changed = rewrite_bat_heap(&mut bat);
        match position {
            Some(idx) => {
                let current = assignment_value(&bat.lines[idx]).unwrap_or_default();
                if !current.split_whitespace().any(is_agent_arg) {
                    let new_value = if current.is_empty() {
                        LAUNCH_ARG_TRUST.to_string()
                    } else {
                        format!("{LAUNCH_ARG_TRUST} {current}")
                    };
                    let indent: String = bat.lines[idx]
                        .chars()
                        .take_while(|c| *c == ' ' || *c == '\t')
                        .collect();
                    bat.lines[idx] = format!("{indent}{BAT_ASSIGNMENT}{new_value}");
                    changed = true;
                }
            }
            None => {
                bat.lines
                    .insert(0, format!("{BAT_ASSIGNMENT}{LAUNCH_ARG_TRUST}"));
                changed = true;
            }
        }
        if changed {
            write_bat(path, &bat)?;
        }
        Ok(changed)
    } else {
        let Some(idx) = position else {
            return Ok(false);
        };
        let current = assignment_value(&bat.lines[idx]).unwrap_or_default();
        let filtered: Vec<&str> = current
            .split_whitespace()
            .filter(|arg| !is_agent_arg(arg))
            .collect();
        if filtered.len() == current.split_whitespace().count() {
            return Ok(false);
        }
        if filtered.is_empty() {
            bat.lines.remove(idx);
        } else {
            let indent: String = bat.lines[idx]
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            bat.lines[idx] = format!("{indent}{BAT_ASSIGNMENT}{}", filtered.join(" "));
        }
        write_bat(path, &bat)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str, content: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("pz-launcher-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn json_patch_is_idempotent_and_reversible() {
        let path = temp_file(
            "launcher.json",
            r#"{"mainClass":"x","vmArgs":["-A"],"classpath":[]}"#,
        );

        assert!(patch_json(&path, true).unwrap());
        assert!(!patch_json(&path, true).unwrap()); // second call is a no-op
        assert!(json_has_agent(&path));

        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["vmArgs"][0], "-agentlib:zbNative=policy=allow-all");

        assert!(patch_json(&path, false).unwrap());
        assert!(!json_has_agent(&path));
    }

    #[test]
    fn bat_patch_prepends_and_removes_preserving_crlf() {
        let path = temp_file(
            "launcher.bat",
            "@echo off\r\n\"java.exe\" -cp x Main\r\n",
        );

        assert!(patch_bat(&path, true).unwrap());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.starts_with("SET _JAVA_OPTIONS=-agentlib:zbNative=policy=allow-all"));
        assert!(content.contains("\r\n"));

        assert!(patch_bat(&path, false).unwrap());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(!content.contains("SET _JAVA_OPTIONS"));
    }
}

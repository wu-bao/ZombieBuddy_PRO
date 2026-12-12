// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
// term under section 7(b) (preserve the author attributions) — see LICENSE and
// LICENSE-ADDITIONAL-TERMS.md at the root of this repository.

//! Edits to the two launcher entry points:
//!   * `ProjectZomboid64.json` — `vmArgs` array
//!   * `ProjectZomboid64.bat`  — `SET _JAVA_OPTIONS=` line

use std::path::Path;

use serde_json::Value;

pub const LAUNCH_ARG: &str = "-agentlib:zbNative";

/// Build the agent argument from the policy the user picked on the config page.
/// `default` keeps the stock behaviour (approve every new jar), `allow` trusts
/// everything, `deny` loads nothing new. `debug` appends the JVM debug flag.
pub fn agent_arg(policy: &str, allow_unsigned: bool, experimental: bool) -> String {
    let mut params: Vec<String> = Vec::new();
    match policy {
        "allow" => params.push("policy=allow-all".to_string()),
        "deny" => params.push("policy=deny-new".to_string()),
        _ => params.push("policy=prompt".to_string()),
    }
    if !allow_unsigned {
        params.push("allow_unsigned_mods=false".to_string());
    }
    if experimental {
        params.push("experimental".to_string());
    }
    format!("{LAUNCH_ARG}={}", params.join(","))
}

/// `None` means "half the installed RAM"; the caller can pin a size instead.
pub fn heap_args(heap: Option<(u64, u64)>) -> (String, String) {
    let (min, max) = match heap {
        Some((min, max)) => (min.min(max), max),
        None => {
            let half = heap_mb();
            (half / 2, half)
        }
    };
    (format!("-Xms{min}m"), format!("-Xmx{max}m"))
}


const BAT_ASSIGNMENT: &str = "SET _JAVA_OPTIONS=";

/// Half of physical memory, clamped to what the JVM and a 3D modpack can use.
/// 3 GB (the game default) is what makes ViewPoint drop back to the god view.
pub fn heap_mb() -> u64 {
    let total = total_ram_mb().unwrap_or(16 * 1024);
    (total / 2).clamp(4096, 8192)
}

#[cfg(windows)]
pub fn total_ram_mb() -> Option<u64> {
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
pub fn total_ram_mb() -> Option<u64> {
    None
}

fn is_heap_arg(arg: &str) -> bool {
    arg.starts_with("-Xmx")
}

/// Replace whatever `-Xmx` the game shipped with; `None` means "add one".
fn rewrite_heap(args: &mut Vec<serde_json::Value>, heap: Option<(u64, u64)>) {
    let (min_arg, max_arg) = heap_args(heap);
    args.retain(|arg| {
        arg.as_str()
            .map(|text| !is_heap_arg(text) && !text.starts_with("-Xms"))
            .unwrap_or(true)
    });
    args.push(serde_json::Value::String(min_arg));
    args.push(serde_json::Value::String(max_arg));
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

/// The agent argument already present in `vmArgs`, if any. The UI reuses it so
/// adding one more injection point does not reset the policy the user picked
/// on an earlier install.
pub fn current_agent(path: &Path) -> Option<String> {
    let value = read_json(path).ok()?;
    value
        .get("vmArgs")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(Value::as_str)
        .find(|a| is_agent_arg(*a))
        .map(str::to_string)
}

/// Returns `Ok(true)` when the file was changed.
pub fn patch_json(path: &Path, install: bool, arg: &str, heap: Option<(u64, u64)>) -> Result<bool, String> {
    let mut value = read_json(path)?;
    if value.get("vmArgs").and_then(Value::as_array).is_none() {
        return Err(format!(
            "{} has no vmArgs array (unexpected launcher format)",
            path.display()
        ));
    }
    let before = value.get("vmArgs").cloned().unwrap_or(Value::Null);

    {
        let args = value
            .get_mut("vmArgs")
            .and_then(Value::as_array_mut)
            .expect("checked above");

        if install {
            // Replace whatever agent argument is there: switching policy (or
            // the debug flag) has to overwrite the old value instead of keeping
            // it because "an agent arg already exists".
            args.retain(|a| !a.as_str().is_some_and(is_agent_arg));
            args.insert(0, Value::String(arg.to_string()));
            rewrite_heap(args, heap);
        } else {
            args.retain(|a| !a.as_str().is_some_and(is_agent_arg));
        }
    }

    let changed = value.get("vmArgs") != Some(&before);
    if changed {
        write_json(path, &value)?;
    }
    Ok(changed)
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
    bat_current_agent(path).is_some()
}

/// The agent argument already present in the bat's `_JAVA_OPTIONS`.
pub fn bat_current_agent(path: &Path) -> Option<String> {
    let bat = read_bat(path).ok()?;
    bat.lines
        .iter()
        .find_map(|line| assignment_value(line))
        .and_then(|value| {
            value
                .split_whitespace()
                .find(|token| is_agent_arg(*token))
                .map(str::to_string)
        })
}


/// The bat drives java.exe directly, so its `-Xms`/`-Xmx` need the same
/// treatment as the JSON vmArgs.
fn rewrite_bat_heap(bat: &mut BatContent, heap: Option<(u64, u64)>) -> bool {
    let (min_arg, max_arg) = heap_args(heap);
    let mut changed = false;
    for line in bat.lines.iter_mut() {
        let mut rebuilt = String::with_capacity(line.len());
        let mut cursor = 0usize;
        while let Some(offset) = line[cursor..].find("-Xm") {
            let start = cursor + offset;
            let target = match line[start + 3..].chars().next() {
                Some('s' | 'S') => &min_arg,
                Some('x' | 'X') => &max_arg,
                // `-Xm` on anything else is not a heap flag: keep one byte, rescan
                _ => {
                    rebuilt.push_str(&line[cursor..=start]);
                    cursor = start + 1;
                    continue;
                }
            };
            let body = &line[start + 4..];
            let digits = body.chars().take_while(|c| c.is_ascii_digit()).count();
            if digits == 0 || !matches!(body.chars().nth(digits), Some('m' | 'M' | 'g' | 'G')) {
                rebuilt.push_str(&line[cursor..=start]);
                cursor = start + 1;
                continue;
            }
            rebuilt.push_str(&line[cursor..start]);
            rebuilt.push_str(target);
            cursor = start + 4 + digits + 1;
            changed = true;
        }
        rebuilt.push_str(&line[cursor..]);
        *line = rebuilt;
    }
    changed
}

/// Returns `Ok(true)` when the file was changed.
pub fn patch_bat(path: &Path, install: bool, arg: &str, heap: Option<(u64, u64)>) -> Result<bool, String> {
    let mut bat = read_bat(path)?;
    let before = bat.lines.join(bat.newline);
    let position = bat
        .lines
        .iter()
        .position(|line| assignment_value(line).is_some());

    if install {
        rewrite_bat_heap(&mut bat, heap);
        match position {
            Some(idx) => {
                let current = assignment_value(&bat.lines[idx]).unwrap_or_default();
                let kept: Vec<&str> = current
                    .split_whitespace()
                    .filter(|token| !is_agent_arg(token))
                    .collect();
                let mut value = arg.to_string();
                if !kept.is_empty() {
                    value.push(' ');
                    value.push_str(&kept.join(" "));
                }
                let indent: String = bat.lines[idx]
                    .chars()
                    .take_while(|c| *c == ' ' || *c == '\t')
                    .collect();
                bat.lines[idx] = format!("{indent}{BAT_ASSIGNMENT}{value}");
            }
            None => {
                bat.lines.insert(0, format!("{BAT_ASSIGNMENT}{arg}"));
            }
        }
        if bat.lines.join(bat.newline) == before {
            return Ok(false);
        }
        write_bat(path, &bat)?;
        Ok(true)
    } else {
        let Some(idx) = position else {
            return Ok(false);
        };
        let current = assignment_value(&bat.lines[idx]).unwrap_or_default();
        let filtered: Vec<&str> = current
            .split_whitespace()
            .filter(|arg| !is_agent_arg(arg))
            .collect();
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

        assert!(patch_json(&path, true, "-agentlib:zbNative=policy=allow-all", None).unwrap());
        assert!(!patch_json(&path, true, "-agentlib:zbNative=policy=allow-all", None).unwrap()); // second call is a no-op
        assert!(json_has_agent(&path));

        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["vmArgs"][0], "-agentlib:zbNative=policy=allow-all");

        assert!(patch_json(&path, false, "", None).unwrap());
        assert!(!json_has_agent(&path));
    }

    #[test]
    fn bat_patch_prepends_and_removes_preserving_crlf() {
        let path = temp_file(
            "launcher.bat",
            "@echo off\r\n\"java.exe\" -cp x Main\r\n",
        );

        assert!(patch_bat(&path, true, "-agentlib:zbNative=policy=allow-all", None).unwrap());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.starts_with("SET _JAVA_OPTIONS=-agentlib:zbNative=policy=allow-all"));
        assert!(content.contains("\r\n"));

        assert!(patch_bat(&path, false, "", None).unwrap());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(!content.contains("SET _JAVA_OPTIONS"));
    }

    #[test]
    fn bat_heap_flags_follow_the_slider() {
        let path = temp_file(
            "heap.bat",
            "@echo off\r\nSET _JAVA_OPTIONS=-Xms2g -Xmx4g -Dfoo=bar\r\n\"java.exe\" -cp x Main\r\n",
        );

        assert!(patch_bat(
            &path,
            true,
            "-agentlib:zbNative=policy=prompt",
            Some((3072, 7168))
        )
        .unwrap());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("-Xms3072m"), "{content}");
        assert!(content.contains("-Xmx7168m"), "{content}");
        assert!(content.contains("-Dfoo=bar"), "{content}");
        assert!(!content.contains("-Xms2g"), "{content}");
        assert!(!content.contains("-Xmx4g"), "{content}");
    }
}

// ---------------------------------------------------------------------------
// ZombieBuddy's own config.json (`%USERPROFILE%\.zombie_buddy\config.json`)
// ---------------------------------------------------------------------------

/// The two switches ZombieBuddy reads from its own config file. They are not
/// launch arguments, so changing them takes effect on the next game start
/// without reinstalling anything.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ZbFlags {
    #[serde(default)]
    pub auto_fix_mod_order: bool,
    #[serde(default)]
    pub fix_approval_dialog_cursor: bool,
}

/// `Agent.configDir()` resolves to the `config_dir` argument when given, and to
/// `%USERPROFILE%\.zombie_buddy` otherwise. We never pass that argument, so the
/// default path is the one to edit.
pub fn zb_config_path() -> Option<std::path::PathBuf> {
    Some(dirs::home_dir()?.join(".zombie_buddy").join("config.json"))
}

pub fn read_zb_flags() -> ZbFlags {
    let Some(path) = zb_config_path() else {
        return ZbFlags::default();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return ZbFlags::default();
    };
    serde_json::from_str::<ZbFlags>(&text).unwrap_or_default()
}

/// Only the two flags are touched: `trusted_authors` and `preload_mods` belong
/// to the game and must survive a launcher-side edit.
pub fn write_zb_flags(flags: &ZbFlags) -> Result<(), String> {
    let path = zb_config_path().ok_or("找不到用户目录")?;

    let mut root: Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| Value::Object(Default::default()));
    if !root.is_object() {
        root = Value::Object(Default::default());
    }

    let Some(obj) = root.as_object_mut() else {
        return Err("config.json 不是对象".into());
    };
    obj.insert(
        "auto_fix_mod_order".into(),
        Value::Bool(flags.auto_fix_mod_order),
    );
    obj.insert(
        "fix_approval_dialog_cursor".into(),
        Value::Bool(flags.fix_approval_dialog_cursor),
    );

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建 {}: {e}", parent.display()))?;
    }
    let mut output =
        serde_json::to_string_pretty(&root).map_err(|e| format!("serializing config: {e}"))?;
    output.push('\n');
    std::fs::write(&path, output).map_err(|e| format!("写入 {}: {e}", path.display()))
}

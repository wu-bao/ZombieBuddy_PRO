//! Edits to the two launcher entry points:
//!   * `ProjectZomboid64.json` — `vmArgs` array
//!   * `ProjectZomboid64.bat`  — `SET _JAVA_OPTIONS=` line

use std::path::Path;

use serde_json::Value;

pub const LAUNCH_ARG: &str = "-agentlib:zbNative";

const BAT_ASSIGNMENT: &str = "SET _JAVA_OPTIONS=";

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
        if args.iter().any(|a| a.as_str().is_some_and(is_agent_arg)) {
            return Ok(false);
        }
        args.insert(0, Value::String(LAUNCH_ARG.to_string()));
        write_json(path, &value)?;
        Ok(true)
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

/// Returns `Ok(true)` when the file was changed.
pub fn patch_bat(path: &Path, install: bool) -> Result<bool, String> {
    let mut bat = read_bat(path)?;

    let position = bat
        .lines
        .iter()
        .position(|line| assignment_value(line).is_some());

    if install {
        match position {
            Some(idx) => {
                let current = assignment_value(&bat.lines[idx]).unwrap_or_default();
                if current.split_whitespace().any(is_agent_arg) {
                    return Ok(false);
                }
                let new_value = if current.is_empty() {
                    LAUNCH_ARG.to_string()
                } else {
                    format!("{LAUNCH_ARG} {current}")
                };
                let indent: String = bat.lines[idx]
                    .chars()
                    .take_while(|c| *c == ' ' || *c == '\t')
                    .collect();
                bat.lines[idx] = format!("{indent}{BAT_ASSIGNMENT}{new_value}");
                write_bat(path, &bat)?;
                Ok(true)
            }
            None => {
                bat.lines.insert(0, format!("{BAT_ASSIGNMENT}{LAUNCH_ARG}"));
                write_bat(path, &bat)?;
                Ok(true)
            }
        }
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
        assert_eq!(value["vmArgs"][0], "-agentlib:zbNative");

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
        assert!(content.starts_with("SET _JAVA_OPTIONS=-agentlib:zbNative"));
        assert!(content.contains("\r\n"));

        assert!(patch_bat(&path, false).unwrap());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(!content.contains("SET _JAVA_OPTIONS"));
    }
}

// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
// term under section 7(b) (preserve the author attributions) — see LICENSE and
// LICENSE-ADDITIONAL-TERMS.md at the root of this repository.

//! Minimal VDF (Valve Data Format) helpers.
//!
//! We deliberately avoid a full parser: both files we touch are line-oriented in
//! practice, and a line-level edit preserves the original formatting (indentation,
//! key ordering) better than re-serializing the whole tree.

/// Unescape a VDF string value (`\\` -> `\`, `\"` -> `"`).
pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Escape a VDF string value (`\` -> `\\`, `"` -> `\"`).
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out
}

/// Extract every `"path" "<value>"` entry from a `libraryfolders.vdf`.
pub fn parse_library_paths(content: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("\"path\"") {
            if let Some(value) = second_quoted(trimmed) {
                paths.push(unescape(&value));
            }
        }
    }
    paths
}

/// Return the quoted value that follows a quoted key on the same line.
fn second_quoted(line: &str) -> Option<String> {
    let mut iter = QuotedIter::new(line);
    let _key = iter.next()?;
    let value = iter.next()?;
    Some(value)
}

struct QuotedIter<'a> {
    rest: &'a str,
}

impl<'a> QuotedIter<'a> {
    fn new(s: &'a str) -> Self {
        Self { rest: s }
    }
}

impl<'a> Iterator for QuotedIter<'a> {
    type Item = String;

    fn next(&mut self) -> Option<Self::Item> {
        let start = self.rest.find('"')?;
        let after = &self.rest[start + 1..];
        let mut out = String::new();
        let mut escaped = false;
        for (i, c) in after.char_indices() {
            if escaped {
                out.push(c);
                escaped = false;
                continue;
            }
            match c {
                '\\' => escaped = true,
                '"' => {
                    self.rest = &after[i + 1..];
                    return Some(out);
                }
                _ => out.push(c),
            }
        }
        self.rest = "";
        None
    }
}

fn detect_newline(content: &str) -> &'static str {
    if content.contains("\r\n") {
        "\r\n"
    } else if content.contains('\r') {
        "\r"
    } else {
        "\n"
    }
}

fn to_lines(content: &str) -> Vec<String> {
    content
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(str::to_string)
        .collect()
}

/// Line index of the `"<app_id>"` key that opens an app block inside `Apps`.
fn find_app_key_line(lines: &[String], app_id: &str) -> Option<usize> {
    let needle = format!("\"{app_id}\"");
    lines.iter().position(|l| l.trim() == needle)
}

/// Given the line that opens a `{` block (or the key line right before it),
/// return the line index of the matching closing `}`.
fn matching_close(lines: &[String], from: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut opened = false;
    for (i, line) in lines.iter().enumerate().skip(from) {
        for c in line.chars() {
            match c {
                '{' => {
                    depth += 1;
                    opened = true;
                }
                '}' => {
                    depth -= 1;
                    if opened && depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// Whether a Steam `localconfig.vdf` has an app block for `app_id`
/// (i.e. the game has been launched at least once through Steam).
pub fn has_app(content: &str, app_id: &str) -> bool {
    let lines = to_lines(content);
    find_app_key_line(&lines, app_id).is_some()
}

/// Read `LaunchOptions` for `app_id` from a Steam `localconfig.vdf`.
pub fn get_launch_options(content: &str, app_id: &str) -> Option<String> {
    let lines = to_lines(content);
    let key_line = find_app_key_line(&lines, app_id)?;
    let close = matching_close(&lines, key_line)?;
    for line in &lines[key_line..=close] {
        let trimmed = line.trim();
        if trimmed.starts_with("\"LaunchOptions\"") {
            return second_quoted(trimmed);
        }
    }
    None
}

/// Set `LaunchOptions` for `app_id`, preserving the file's newline style.
/// Returns `None` when the app block cannot be located.
pub fn set_launch_options(content: &str, app_id: &str, value: &str) -> Option<String> {
    let newline = detect_newline(content);
    let mut lines = to_lines(content);
    let key_line = find_app_key_line(&lines, app_id)?;
    let close = matching_close(&lines, key_line)?;

    // Existing LaunchOptions line inside the app block?
    let mut found = None;
    for (offset, line) in lines[key_line..=close].iter().enumerate() {
        if line.trim().starts_with("\"LaunchOptions\"") {
            found = Some(key_line + offset);
            break;
        }
    }

    let formatted = format!("\t\t\t\t\t\t\"LaunchOptions\"\t\t\"{}\"", escape(value));

    match found {
        Some(idx) => lines[idx] = formatted,
        None => {
            // Insert right after the opening `{` of the app block.
            let insert_at = if lines[key_line].contains('{') {
                key_line + 1
            } else {
                key_line + 2
            };
            if insert_at > lines.len() {
                return None;
            }
            lines.insert(insert_at, formatted);
        }
    }

    Some(lines.join(newline))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCALCONFIG: &str = r#""UserLocalConfigStore"
{
	"Software"
	{
		"Valve"
		{
			"Steam"
			{
				"Apps"
				{
					"108600"
					{
						"LaunchOptions"		"-old --"
						"LastPlayed"		"1700000000"
					}
				}
			}
		}
	}
}
"#;

    #[test]
    fn parses_library_paths_and_unescapes() {
        let content = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
	}
	"1"
	{
		"path"		"F:\\SteamLibrary"
	}
}"#;
        let paths = parse_library_paths(content);
        assert_eq!(
            paths,
            vec![r"C:\Program Files (x86)\Steam", r"F:\SteamLibrary"]
        );
    }

    #[test]
    fn reads_launch_options_for_app() {
        assert_eq!(
            get_launch_options(LOCALCONFIG, "108600").as_deref(),
            Some("-old --")
        );
        assert_eq!(get_launch_options(LOCALCONFIG, "999"), None);
    }

    #[test]
    fn replaces_existing_launch_options() {
        let updated =
            set_launch_options(LOCALCONFIG, "108600", "-agentlib:zbNative --").unwrap();
        assert_eq!(
            get_launch_options(&updated, "108600").as_deref(),
            Some("-agentlib:zbNative --")
        );
        // Untouched siblings survive.
        assert!(updated.contains("\"LastPlayed\""));
    }

    #[test]
    fn inserts_missing_launch_options() {
        let without = LOCALCONFIG.replace("\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-old --\"\n", "");
        let updated = set_launch_options(&without, "108600", "x").unwrap();
        assert_eq!(get_launch_options(&updated, "108600").as_deref(), Some("x"));
    }

    #[test]
    fn escape_unescape_roundtrip() {
        let raw = r#"C:\a "quoted" path"#;
        assert_eq!(unescape(&escape(raw)), raw);
    }
}

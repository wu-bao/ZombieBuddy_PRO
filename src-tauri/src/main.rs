// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
// term under section 7(b) (preserve the author attributions) — see LICENSE and
// LICENSE-ADDITIONAL-TERMS.md at the root of this repository.

// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    zombiebuddy_pro_lib::run()
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 K. Krampis

// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    ai_search_lib::run()
}

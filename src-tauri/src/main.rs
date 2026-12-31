// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Some(code) = terra_lib::cli() {
        std::process::exit(code);
    }
    terra_lib::run()
}

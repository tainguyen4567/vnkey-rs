#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod convert;
mod engine;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod win;

fn main() {
    let cfg = config::Config::load_or_create();
    #[cfg(windows)]
    win::run(cfg);
    #[cfg(not(windows))]
    {
        let _ = cfg;
        eprintln!("vnkey-rs hiện chỉ hỗ trợ Windows.");
    }
}

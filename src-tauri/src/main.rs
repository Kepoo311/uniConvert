// Sembunyikan jendela konsol pada build rilis Windows.
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

fn main() {
    uniconvert::run()
}

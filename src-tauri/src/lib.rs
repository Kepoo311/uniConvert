//! UniConvert — aplikasi Tauri: merangkai registry converter dan command UI.
//!
//! Tahap 1: `adapter-image` (JPG → PNG). Tahap 2: `adapter-pdf` (merge PDF).

#![forbid(unsafe_code)]

mod commands;
mod error;
mod events;
mod state;

use std::sync::Arc;
use uniconvert_core::Registry;

pub use commands::TargetsResult;
pub use error::CommandError;
pub use events::{
    JobFailedEvent, JobFinishedEvent, JobProgressEvent, EVENT_JOB_FAILED, EVENT_JOB_FINISHED,
    EVENT_JOB_PROGRESS,
};
pub use state::AppState;

/// Registry converter native untuk tahap ini.
///
/// Adapter baru (data, teks, arsip, FFmpeg) didaftarkan pada tahapnya
/// masing-masing sesuai PRD bagian 12.
pub fn build_registry() -> Registry {
    let mut registry = Registry::new();
    registry.register(adapter_image::ImageAdapter::shared());
    registry.register(Arc::new(adapter_pdf::PdfAdapter::new()));
    registry
}

/// Menjalankan aplikasi.
pub fn run() {
    let state = AppState {
        registry: Arc::new(build_registry()),
    };

    let aplikasi = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::list_targets,
            commands::convert_file,
            commands::list_merge_inputs,
            commands::merge_pdfs
        ])
        .build(tauri::generate_context!());

    match aplikasi {
        Ok(app) => app.run(|_app, _event| {}),
        Err(error) => eprintln!("UniConvert gagal dijalankan: {error}"),
    }
}

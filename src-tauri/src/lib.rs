//! UniConvert — aplikasi Tauri: merangkai registry converter dan command UI.
//!
//! Tahap 1: `adapter-image` (JPG → PNG). Tahap 2: `adapter-pdf` (merge PDF).

#![forbid(unsafe_code)]

mod commands;
mod error;
mod events;
mod queue;
mod state;

use std::sync::Arc;
use tauri::Manager;
use uniconvert_core::Registry;

pub use commands::TargetsResult;
pub use error::CommandError;
pub use events::{
    JobFailedEvent, JobFinishedEvent, JobProgressEvent, EVENT_JOB_FAILED, EVENT_JOB_FINISHED,
    EVENT_JOB_PROGRESS, EVENT_QUEUE_FINISHED, EVENT_QUEUE_ITEM,
};
pub use queue::QueueDefaults;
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
    let state = AppState::new(Arc::new(build_registry()));

    let aplikasi = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::list_targets,
            commands::convert_file,
            commands::list_merge_inputs,
            commands::merge_pdfs,
            queue::queue_defaults,
            queue::start_queue,
            queue::pause_queue,
            queue::resume_queue,
            queue::cancel_queue
        ])
        .build(tauri::generate_context!());

    match aplikasi {
        Ok(app) => {
            siapkan_lingkungan(&app);
            app.run(|_app, _event| {});
        }
        Err(error) => eprintln!("UniConvert gagal dijalankan: {error}"),
    }
}

/// Menyiapkan log berkas dan pool CPU setelah jendela berhasil dibuat.
///
/// Kegagalan di sini tidak boleh menjatuhkan aplikasi (PRD 6.7): cukup
/// dilaporkan ke stderr, dan aplikasi tetap jalan tanpa log berkas.
fn siapkan_lingkungan(app: &tauri::App) {
    let folder = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("uniconvert"));

    match uniconvert_core::init_log(&folder) {
        Ok(jalur) => tracing::info!(
            versi = uniconvert_core::VERSION,
            log = %jalur.display(),
            "UniConvert siap"
        ),
        Err(error) => eprintln!(
            "log berkas tidak bisa dibuat di {}: {error}",
            folder.display()
        ),
    }

    let threads = uniconvert_core::default_threads();
    if let Err(error) = uniconvert_core::init_pool(threads) {
        eprintln!("pool CPU tidak bisa disiapkan: {error}");
    } else {
        tracing::info!(
            core_fisik = uniconvert_core::physical_cores(),
            thread_cpu = uniconvert_core::thread_count(),
            "pool CPU siap"
        );
    }
}

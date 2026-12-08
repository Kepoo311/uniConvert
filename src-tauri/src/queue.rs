//! Command antrean batch (PRD FR-04, FR-05, 6.5).
//!
//! `start_queue` kembali segera; seluruh kabar per berkas dan ringkasan akhir
//! dikirim sebagai event (`queue-item`, `queue-finished`) sehingga UI tidak
//! perlu polling (PRD 8.3).

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use uniconvert_core::{run_queue, QueueControl, QueueEvent, QueueRequest};

use crate::error::CommandError;
use crate::events::{EVENT_QUEUE_FINISHED, EVENT_QUEUE_ITEM};
use crate::state::AppState;

/// Nilai bawaan dan batas antrean yang dipakai UI.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct QueueDefaults {
    /// Jumlah pekerja bawaan (core fisik - 1).
    pub parallelism: usize,
    /// Batas jumlah berkas per antrean.
    pub max_items: usize,
    /// Jumlah core fisik yang terdeteksi.
    pub physical_cores: usize,
    /// Pola nama bawaan.
    pub name_pattern: String,
}

/// Nilai bawaan antrean (dipanggil UI saat panel dibuka).
#[tauri::command]
pub fn queue_defaults() -> QueueDefaults {
    QueueDefaults {
        parallelism: uniconvert_core::default_threads(),
        max_items: uniconvert_core::MAX_ITEMS,
        physical_cores: uniconvert_core::physical_cores(),
        name_pattern: uniconvert_core::POLA_BAWAAN.to_string(),
    }
}

/// Memulai antrean baru.
#[tauri::command]
pub fn start_queue(app: AppHandle, request: QueueRequest) -> Result<(), CommandError> {
    request.validate().map_err(CommandError::from)?;

    let state = app.state::<AppState>();
    if state.antrean_aktif().is_some() {
        return Err(CommandError {
            code: "queue_busy".to_string(),
            message: "Masih ada antrean yang berjalan. Batalkan dulu sebelum memulai yang baru."
                .to_string(),
        });
    }

    let control = QueueControl::new();
    state.set_antrean(Some(control.clone()));

    let registry = state.registry.clone();
    let app_kerja = app.clone();

    tauri::async_runtime::spawn(async move {
        let (pengirim, mut penerima) = tokio::sync::mpsc::unbounded_channel::<QueueEvent>();

        let app_event = app_kerja.clone();
        let pemompa = tauri::async_runtime::spawn(async move {
            while let Some(event) = penerima.recv().await {
                match event {
                    QueueEvent::Item(item) => {
                        if let Err(error) = app_event.emit(EVENT_QUEUE_ITEM, item) {
                            tracing::warn!(%error, "gagal mengirim event queue-item");
                        }
                    }
                    QueueEvent::Finished(summary) => {
                        if let Err(error) = app_event.emit(EVENT_QUEUE_FINISHED, summary) {
                            tracing::warn!(%error, "gagal mengirim event queue-finished");
                        }
                    }
                }
            }
        });

        let ringkasan = run_queue(registry, request, control, pengirim).await;
        if let Err(error) = pemompa.await {
            tracing::warn!(%error, "pemompa event antrean berhenti tidak normal");
        }
        tracing::info!(
            antrean = %ringkasan.id,
            selesai = ringkasan.done,
            gagal = ringkasan.failed,
            "antrean selesai"
        );
        app_kerja.state::<AppState>().set_antrean(None);
    });

    Ok(())
}

/// Menahan pekerjaan baru; job yang sedang berjalan diselesaikan.
#[tauri::command]
pub fn pause_queue(app: AppHandle) -> bool {
    match app.state::<AppState>().antrean_aktif() {
        Some(control) => {
            control.pause();
            true
        }
        None => false,
    }
}

/// Melanjutkan antrean setelah jeda.
#[tauri::command]
pub fn resume_queue(app: AppHandle) -> bool {
    match app.state::<AppState>().antrean_aktif() {
        Some(control) => {
            control.resume();
            true
        }
        None => false,
    }
}

/// Membatalkan antrean: job berjalan dihentikan, sisanya ditandai batal.
#[tauri::command]
pub fn cancel_queue(app: AppHandle) -> bool {
    match app.state::<AppState>().antrean_aktif() {
        Some(control) => {
            control.cancel();
            true
        }
        None => false,
    }
}

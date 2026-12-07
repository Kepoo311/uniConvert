//! Command Tauri yang dipanggil UI (PRD 6.5).
//!
//! Saat ini tersedia: `list_targets` (format tujuan yang valid untuk sebuah
//! berkas), `convert_file` (konversi satu berkas), `list_merge_inputs`
//! (format yang bisa digabung), dan `merge_pdfs` (banyak berkas → satu PDF).
//! Antrean batch lewat `start_queue` menyusul pada Tahap 3.

use serde::Serialize;
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;
use uniconvert_core::{
    detect_format, new_token, run_convert, run_merge, ConvertJob, ConvertOutput, DetectedFormat,
    Format, ProgressSender,
};

use crate::error::CommandError;
use crate::events::{
    JobFailedEvent, JobFinishedEvent, JobProgressEvent, EVENT_JOB_FAILED, EVENT_JOB_FINISHED,
    EVENT_JOB_PROGRESS,
};
use crate::state::AppState;

/// Hasil `list_targets`: format masukan yang terdeteksi dan tujuan yang valid.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TargetsResult {
    /// Format berkas masukan beserta asal deteksinya.
    pub detected: DetectedFormat,
    /// Format tujuan yang didukung untuk masukan tersebut.
    pub targets: Vec<Format>,
}

/// Jenis pekerjaan yang dijalankan lewat jalur event yang sama.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operasi {
    Konversi,
    Gabung,
}

/// Menentukan format berkas dan target konversi yang valid (FR-02, FR-03).
#[tauri::command]
pub fn list_targets(app: AppHandle, path: String) -> Result<TargetsResult, CommandError> {
    let registry = app.state::<AppState>().registry.clone();
    let detected = detect_format(Path::new(&path)).map_err(CommandError::from)?;
    let targets = registry.targets_for(detected.format);

    Ok(TargetsResult { detected, targets })
}

/// Format masukan yang bisa digabung menjadi satu PDF (FR-07).
#[tauri::command]
pub fn list_merge_inputs(app: AppHandle) -> Vec<Format> {
    app.state::<AppState>().registry.merge_inputs()
}

/// Menjalankan satu pekerjaan konversi sampai hasil tertulis.
///
/// Progres dan hasil dikirim sebagai event (`job-progress`, `job-finished`,
/// `job-failed`) sehingga UI tidak perlu polling.
#[tauri::command]
pub async fn convert_file(app: AppHandle, job: ConvertJob) -> Result<ConvertOutput, CommandError> {
    jalankan(app, job, Operasi::Konversi).await
}

/// Menggabungkan banyak berkas menjadi satu PDF (FR-07).
#[tauri::command]
pub async fn merge_pdfs(app: AppHandle, job: ConvertJob) -> Result<ConvertOutput, CommandError> {
    jalankan(app, job, Operasi::Gabung).await
}

/// Jalur bersama: menjalankan job, memompa progres ke event, lalu melaporkan hasil.
async fn jalankan(
    app: AppHandle,
    job: ConvertJob,
    operasi: Operasi,
) -> Result<ConvertOutput, CommandError> {
    let registry = app.state::<AppState>().registry.clone();
    let job_id = job.id.clone();

    // Saluran progres → event Tauri.
    let (sender, mut receiver) = mpsc::unbounded_channel::<uniconvert_core::Progress>();
    let app_progres = app.clone();
    let pemompa = tokio::spawn(async move {
        while let Some(progress) = receiver.recv().await {
            let event = JobProgressEvent {
                job_id: progress.job_id,
                percent: progress.percent,
                message: progress.message,
            };
            if let Err(error) = app_progres.emit(EVENT_JOB_PROGRESS, &event) {
                tracing::warn!(%error, "gagal mengirim event job-progress");
            }
        }
    });

    let pengirim = ProgressSender::new(sender);
    let hasil = match operasi {
        Operasi::Konversi => run_convert(&registry, &job, pengirim, new_token()).await,
        Operasi::Gabung => run_merge(&registry, &job, pengirim, new_token()).await,
    };

    // Tunggu pompa selesai agar tidak ada progres yang hilang.
    if let Err(error) = pemompa.await {
        tracing::warn!(%error, "pemompa progres berhenti tidak normal");
    }

    match hasil {
        Ok(output) => {
            let event = JobFinishedEvent {
                job_id,
                output: output.clone(),
            };
            if let Err(error) = app.emit(EVENT_JOB_FINISHED, &event) {
                tracing::warn!(%error, "gagal mengirim event job-finished");
            }
            Ok(output)
        }
        Err(error) => {
            let kegagalan = CommandError::from(error);
            let event = JobFailedEvent {
                job_id,
                code: kegagalan.code.clone(),
                message: kegagalan.message.clone(),
            };
            if let Err(error) = app.emit(EVENT_JOB_FAILED, &event) {
                tracing::warn!(%error, "gagal mengirim event job-failed");
            }
            Err(kegagalan)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TargetsResult;
    use crate::{build_registry, CommandError};
    use uniconvert_core::{DetectedFormat, DetectionSource, Format};

    #[test]
    fn registry_tahap_2_tetap_menyediakan_jpg_ke_png() {
        let registry = build_registry();
        assert_eq!(registry.targets_for(Format::Jpg), vec![Format::Png]);
        assert!(registry.targets_for(Format::Pdf).is_empty());
    }

    #[test]
    fn registry_tahap_2_menyediakan_merge_pdf() {
        let registry = build_registry();
        assert!(
            registry.find_merge().is_some(),
            "adapter PDF harus terdaftar"
        );
        let masukan = registry.merge_inputs();
        assert!(masukan.contains(&Format::Pdf));
        assert!(masukan.contains(&Format::Jpg));
    }

    #[test]
    fn hasil_list_targets_bisa_diserialisasi() {
        let hasil = TargetsResult {
            detected: DetectedFormat {
                format: Format::Jpg,
                source: DetectionSource::Extension,
            },
            targets: vec![Format::Png],
        };
        let json = serde_json::to_string(&hasil).expect("serialisasi hasil");
        assert!(json.contains("\"targets\":[\"png\"]"));
    }

    #[test]
    fn command_error_dari_inti_tetap_bertipe_stabil() {
        let error = CommandError::from(uniconvert_core::ConvertError::Cancelled);
        assert_eq!(error.code, "cancelled");
    }
}

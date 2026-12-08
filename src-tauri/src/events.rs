//! Event yang dikirim ke UI (PRD 6.5).
//!
//! Nama event mengikuti kontrak PRD. Tipe payload digenerate ke TypeScript
//! lewat ts-rs sehingga UI tidak menyalin struktur secara manual.

use serde::{Deserialize, Serialize};
use uniconvert_core::ConvertOutput;

/// Nama event progres satu pekerjaan.
pub const EVENT_JOB_PROGRESS: &str = "job-progress";
/// Nama event pekerjaan selesai.
pub const EVENT_JOB_FINISHED: &str = "job-finished";
/// Nama event pekerjaan gagal.
pub const EVENT_JOB_FAILED: &str = "job-failed";
/// Nama event status satu item antrean (Tahap 3).
pub const EVENT_QUEUE_ITEM: &str = "queue-item";
/// Nama event antrean selesai seluruhnya.
pub const EVENT_QUEUE_FINISHED: &str = "queue-finished";
/// Nama event tersedianya pembaruan (PRD 6.5, bagian 7).
pub const EVENT_UPDATE_AVAILABLE: &str = "update-available";
/// Nama event progres unduh paket pembaruan.
pub const EVENT_UPDATE_PROGRESS: &str = "update-progress";

/// Progres satu pekerjaan.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct JobProgressEvent {
    /// Job yang dilaporkan.
    pub job_id: String,
    /// Persentase 0.0–100.0.
    pub percent: f32,
    /// Keterangan singkat.
    pub message: String,
}

/// Pekerjaan selesai.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct JobFinishedEvent {
    /// Job yang selesai.
    pub job_id: String,
    /// Ringkasan hasil.
    pub output: ConvertOutput,
}

/// Pekerjaan gagal.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct JobFailedEvent {
    /// Job yang gagal.
    pub job_id: String,
    /// Kode kesalahan stabil.
    pub code: String,
    /// Pesan siap tampil.
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::{EVENT_JOB_FAILED, EVENT_JOB_FINISHED, EVENT_JOB_PROGRESS};

    #[test]
    fn nama_event_sesuai_kontrak_prd() {
        assert_eq!(EVENT_JOB_PROGRESS, "job-progress");
        assert_eq!(EVENT_JOB_FINISHED, "job-finished");
        assert_eq!(EVENT_JOB_FAILED, "job-failed");
    }

    #[test]
    fn nama_event_antrean_tetap_stabil() {
        assert_eq!(super::EVENT_QUEUE_ITEM, "queue-item");
        assert_eq!(super::EVENT_QUEUE_FINISHED, "queue-finished");
    }

    #[test]
    fn nama_event_pembaruan_sesuai_prd() {
        assert_eq!(super::EVENT_UPDATE_AVAILABLE, "update-available");
        assert_eq!(super::EVENT_UPDATE_PROGRESS, "update-progress");
    }
}

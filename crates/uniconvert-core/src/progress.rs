//! Pelaporan progres berbasis event (tanpa polling, PRD 8.3).

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::UnboundedSender;

/// Satu kabar progres untuk sebuah job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Progress {
    /// Job yang dilaporkan.
    pub job_id: String,
    /// Persentase 0.0–100.0.
    pub percent: f32,
    /// Keterangan singkat yang bisa langsung ditampilkan.
    pub message: String,
}

impl Progress {
    /// Membuat kabar progres dengan persentase yang dijepit ke 0–100.
    pub fn new(job_id: impl Into<String>, percent: f32, message: impl Into<String>) -> Self {
        Self {
            job_id: job_id.into(),
            percent: percent.clamp(0.0, 100.0),
            message: message.into(),
        }
    }
}

/// Pengirim progres yang murah dikloning.
///
/// Jika penerima sudah tidak ada (UI ditutup), pengiriman diabaikan tanpa
/// error: konversi tetap berjalan sampai selesai.
#[derive(Debug, Clone, Default)]
pub struct ProgressSender(Option<UnboundedSender<Progress>>);

impl ProgressSender {
    /// Pengirim yang benar-benar meneruskan progres ke saluran.
    pub fn new(sender: UnboundedSender<Progress>) -> Self {
        Self(Some(sender))
    }

    /// Pengirim tanpa tujuan, dipakai pada tes dan pemanggilan internal.
    pub fn silent() -> Self {
        Self(None)
    }

    /// Mengirim kabar progres; kegagalan pengiriman diabaikan.
    pub fn send(&self, progress: Progress) {
        if let Some(sender) = &self.0 {
            let _ = sender.send(progress);
        }
    }

    /// `true` bila progres benar-benar diteruskan ke suatu penerima.
    pub fn is_silent(&self) -> bool {
        self.0.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::{Progress, ProgressSender};
    use tokio::sync::mpsc;

    #[test]
    fn persentase_dijepit_ke_rentang_sah() {
        assert_eq!(Progress::new("j", -5.0, "x").percent, 0.0);
        assert_eq!(Progress::new("j", 250.0, "x").percent, 100.0);
        assert_eq!(Progress::new("j", 42.5, "x").percent, 42.5);
    }

    #[tokio::test]
    async fn pengirim_meneruskan_progres_ke_penerima() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let progress_sender = ProgressSender::new(sender);
        progress_sender.send(Progress::new("job-1", 50.0, "setengah jalan"));

        let diterima = receiver.recv().await.expect("progres diterima");
        assert_eq!(diterima.job_id, "job-1");
        assert_eq!(diterima.message, "setengah jalan");
    }

    #[tokio::test]
    async fn pengirim_sunyi_tidak_panic_dan_dikenali() {
        let silent = ProgressSender::silent();
        assert!(silent.is_silent());
        silent.send(Progress::new("job-1", 10.0, "abaikan"));
    }

    #[tokio::test]
    async fn penerima_yang_ditutup_tidak_menghasilkan_error() {
        let (sender, receiver) = mpsc::unbounded_channel();
        drop(receiver);
        let progress_sender = ProgressSender::new(sender);
        progress_sender.send(Progress::new("job-1", 10.0, "hilang"));
    }
}

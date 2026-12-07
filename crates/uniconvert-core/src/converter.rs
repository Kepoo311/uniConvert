//! Kontrak converter (PRD 6.4).

use crate::{
    CancellationToken, Capability, Component, ConvertError, ConvertJob, ConvertOutput, Format,
    ProgressSender,
};
use async_trait::async_trait;

/// Satu mesin konversi.
///
/// Implementasi wajib: tidak mengubah berkas masukan, menulis hasil lewat
/// `crate::atomic_write`, dan sesekali memeriksa `cancel`.
#[async_trait]
pub trait Converter: Send + Sync {
    /// Pasangan format yang didukung untuk konversi satu-ke-satu.
    fn capabilities(&self) -> Vec<Capability>;

    /// Komponen eksternal yang dibutuhkan, `None` bila sepenuhnya native.
    fn requires(&self) -> Option<Component>;

    /// `true` bila converter bisa menangani operasi `JobOp::Merge`
    /// (banyak berkas menjadi satu PDF, PRD FR-07).
    fn supports_merge(&self) -> bool {
        false
    }

    /// Format masukan yang boleh digabung menjadi satu PDF oleh converter ini.
    fn merge_inputs(&self) -> Vec<Format> {
        Vec::new()
    }

    /// Menjalankan satu pekerjaan (konversi tunggal atau penggabungan).
    async fn convert(
        &self,
        job: &ConvertJob,
        progress: ProgressSender,
        cancel: CancellationToken,
    ) -> Result<ConvertOutput, ConvertError>;
}

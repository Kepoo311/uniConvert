//! Kontrak converter (PRD 6.4).

use crate::{
    CancellationToken, Capability, Component, ConvertError, ConvertJob, ConvertOutput,
    ProgressSender,
};
use async_trait::async_trait;

/// Satu mesin konversi.
///
/// Implementasi wajib: tidak mengubah berkas masukan, menulis hasil lewat
/// `crate::atomic_write`, dan sesekali memeriksa `cancel`.
#[async_trait]
pub trait Converter: Send + Sync {
    /// Pasangan format yang didukung converter ini.
    fn capabilities(&self) -> Vec<Capability>;

    /// Komponen eksternal yang dibutuhkan, `None` bila sepenuhnya native.
    fn requires(&self) -> Option<Component>;

    /// Menjalankan satu konversi.
    async fn convert(
        &self,
        job: &ConvertJob,
        progress: ProgressSender,
        cancel: CancellationToken,
    ) -> Result<ConvertOutput, ConvertError>;
}

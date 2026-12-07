//! Bentuk kesalahan yang dikirim ke UI lewat IPC.

use serde::Serialize;
use uniconvert_core::ConvertError;

/// Kesalahan yang bisa ditampilkan UI tanpa parsing pesan.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct CommandError {
    /// Kode stabil untuk pengelompokan (mis. `input_not_found`).
    pub code: String,
    /// Pesan siap tampil dalam bahasa Indonesia.
    pub message: String,
}

impl From<ConvertError> for CommandError {
    fn from(error: ConvertError) -> Self {
        Self {
            code: error.code().to_string(),
            message: error.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CommandError;
    use uniconvert_core::{ConvertError, Format};

    #[test]
    fn error_inti_dipetakan_ke_kode_dan_pesan() {
        let inti = ConvertError::UnsupportedConversion {
            from: Format::Jpg,
            to: Format::Pdf,
        };
        let error = CommandError::from(inti);
        assert_eq!(error.code, "unsupported_conversion");
        assert!(error.message.contains("belum didukung"));
    }
}

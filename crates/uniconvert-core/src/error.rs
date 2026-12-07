//! Kesalahan inti UniConvert.
//!
//! Semua pesan ditulis dalam bahasa Indonesia dan layak ditampilkan ke
//! pengguna (PRD FR-09: pesan mudah dibaca). Varian membawa data yang
//! dibutuhkan UI untuk menyarankan perbaikan.

use crate::Format;

/// Hasil standar crate ini.
pub type Result<T> = std::result::Result<T, ConvertError>;

/// Kegagalan satu operasi konversi.
#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    /// Berkas masukan tidak ada atau bukan berkas biasa.
    #[error("Berkas masukan tidak ditemukan: {path}")]
    InputNotFound { path: String },

    /// Format tidak bisa ditentukan dari isi maupun ekstensi.
    #[error("Format berkas tidak dikenali: {path}")]
    UnknownFormat { path: String },

    /// Registry tidak punya converter untuk pasangan format ini.
    #[error("Konversi {from} ke {to} belum didukung")]
    UnsupportedConversion { from: Format, to: Format },

    /// Jumlah berkas masukan tidak sesuai untuk operasi yang diminta.
    #[error("Operasi ini membutuhkan tepat 1 berkas masukan, diterima {count}")]
    InvalidInputCount { count: usize },

    /// Folder tujuan tidak ada atau bukan folder.
    #[error("Folder tujuan tidak tersedia: {path}")]
    OutputDirUnavailable { path: String },

    /// Operasi akan menimpa berkas masukan (dilarang, PRD bagian 10).
    #[error("Hasil konversi akan menimpa berkas masukan: {path}")]
    OutputOverwritesInput { path: String },

    /// Melewati batas aman ukuran/dimensi (PRD bagian 10).
    #[error("Berkas melewati batas aman: {reason}")]
    LimitExceeded { reason: String },

    /// Isi berkas tidak bisa dibaca oleh dekoder.
    #[error("Berkas tidak bisa dibaca: {reason}")]
    DecodeFailed { reason: String },

    /// Hasil tidak bisa ditulis dalam format tujuan.
    #[error("Hasil tidak bisa ditulis sebagai {format}: {reason}")]
    EncodeFailed { format: Format, reason: String },

    /// PDF terkunci kata sandi; pembukaan bersandi belum didukung.
    #[error("PDF terenkripsi atau bersandi tidak bisa dibuka: {path}")]
    PdfEncrypted { path: String },

    /// Struktur PDF rusak atau terpotong.
    #[error("PDF rusak atau terpotong: {path} ({reason})")]
    PdfCorrupt { path: String, reason: String },

    /// Berkas masukan yang sama dimasukkan lebih dari sekali.
    #[error("Berkas masukan yang sama dimasukkan lebih dari sekali: {path}")]
    DuplicateInput { path: String },

    /// Teks rentang halaman tidak bisa dibaca.
    #[error("Rentang halaman tidak valid (\"{range}\"): {reason}")]
    InvalidPageRange { range: String, reason: String },

    /// Rentang halaman melewati jumlah halaman berkas.
    #[error("Rentang halaman \"{range}\" melewati jumlah halaman {path} ({total_pages} halaman)")]
    PageRangeOutOfBounds {
        path: String,
        range: String,
        total_pages: u32,
    },

    /// Berkas tidak punya halaman yang bisa diolah.
    #[error("Berkas tidak punya halaman: {path}")]
    EmptyDocument { path: String },

    /// Format masukan tidak bisa digabung menjadi PDF.
    #[error("Format {format} tidak bisa digabung menjadi PDF: {path}")]
    UnsupportedMergeInput { path: String, format: Format },

    /// Pekerjaan dihentikan oleh pengguna.
    #[error("Operasi dibatalkan")]
    Cancelled,

    /// Kesalahan I/O lain (disk penuh, izin ditolak, berkas terkunci, ...).
    #[error("Kesalahan I/O: {0}")]
    Io(#[from] std::io::Error),

    /// Kesalahan yang tidak terduga; disertakan agar tidak pernah panic.
    #[error("Kesalahan internal: {reason}")]
    Internal { reason: String },
}

impl ConvertError {
    /// Kode stabil untuk dikelompokkan di UI (tanpa parsing pesan).
    pub fn code(&self) -> &'static str {
        match self {
            ConvertError::InputNotFound { .. } => "input_not_found",
            ConvertError::UnknownFormat { .. } => "unknown_format",
            ConvertError::UnsupportedConversion { .. } => "unsupported_conversion",
            ConvertError::InvalidInputCount { .. } => "invalid_input_count",
            ConvertError::OutputDirUnavailable { .. } => "output_dir_unavailable",
            ConvertError::OutputOverwritesInput { .. } => "output_overwrites_input",
            ConvertError::LimitExceeded { .. } => "limit_exceeded",
            ConvertError::DecodeFailed { .. } => "decode_failed",
            ConvertError::EncodeFailed { .. } => "encode_failed",
            ConvertError::PdfEncrypted { .. } => "pdf_encrypted",
            ConvertError::PdfCorrupt { .. } => "pdf_corrupt",
            ConvertError::DuplicateInput { .. } => "duplicate_input",
            ConvertError::InvalidPageRange { .. } => "invalid_page_range",
            ConvertError::PageRangeOutOfBounds { .. } => "page_range_out_of_bounds",
            ConvertError::EmptyDocument { .. } => "empty_document",
            ConvertError::UnsupportedMergeInput { .. } => "unsupported_merge_input",
            ConvertError::Cancelled => "cancelled",
            ConvertError::Io(_) => "io_error",
            ConvertError::Internal { .. } => "internal_error",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ConvertError;
    use crate::Format;

    #[test]
    fn pesan_unsupported_menyebut_format_sumber_dan_tujuan() {
        let error = ConvertError::UnsupportedConversion {
            from: Format::Jpg,
            to: Format::Pdf,
        };
        assert_eq!(error.to_string(), "Konversi JPG ke PDF belum didukung");
        assert_eq!(error.code(), "unsupported_conversion");
    }

    #[test]
    fn pesan_input_tidak_ditemukan_memuat_path() {
        let error = ConvertError::InputNotFound {
            path: "C:\\data\\hilang.jpg".to_string(),
        };
        assert!(error.to_string().contains("hilang.jpg"));
        assert_eq!(error.code(), "input_not_found");
    }

    #[test]
    fn error_io_dikonversi_otomatis() {
        let io_error = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "akses ditolak");
        let error: ConvertError = io_error.into();
        assert_eq!(error.code(), "io_error");
        assert!(error.to_string().contains("akses ditolak"));
    }
}

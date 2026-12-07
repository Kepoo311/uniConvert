//! Komponen eksternal yang mungkin dibutuhkan sebuah converter (PRD 4.2).
//!
//! Pada Tahap 1 semua converter masih native sehingga nilainya `None`;
//! tipe ini sudah disiapkan agar kontrak `Converter` tidak berubah nanti.

use serde::{Deserialize, Serialize};

/// Alat eksternal yang tidak dibundel bersama installer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum Component {
    /// FFmpeg (audio/video).
    Ffmpeg,
    /// LibreOffice (Office → PDF, P2).
    #[serde(rename = "libreoffice")]
    LibreOffice,
    /// Tesseract (OCR, P2).
    Tesseract,
}

impl Component {
    /// Nama yang ditampilkan di Pusat Komponen.
    pub fn label(self) -> &'static str {
        match self {
            Component::Ffmpeg => "FFmpeg",
            Component::LibreOffice => "LibreOffice",
            Component::Tesseract => "Tesseract",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Component;

    #[test]
    fn nama_serialisasi_stabil() {
        assert_eq!(
            serde_json::to_string(&Component::Ffmpeg).expect("serialisasi"),
            "\"ffmpeg\""
        );
        assert_eq!(
            serde_json::to_string(&Component::LibreOffice).expect("serialisasi"),
            "\"libreoffice\""
        );
        assert_eq!(
            serde_json::to_string(&Component::Tesseract).expect("serialisasi"),
            "\"tesseract\""
        );
    }

    #[test]
    fn label_untuk_ui() {
        assert_eq!(Component::Ffmpeg.label(), "FFmpeg");
    }
}

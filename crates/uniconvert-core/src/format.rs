//! Model format berkas yang dikenal UniConvert (PRD bagian 3).

use serde::{Deserialize, Serialize};
use std::fmt;

/// Format berkas yang dikenal aplikasi.
///
/// Nama varian dipakai apa adanya di TypeScript (`"jpg"`, `"png"`, ...).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ts_rs::TS,
)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    // Gambar
    Jpg,
    Png,
    Webp,
    Gif,
    Bmp,
    Tiff,
    Svg,
    Ico,
    // Dokumen
    Pdf,
    // Data
    Csv,
    Tsv,
    Json,
    Xml,
    Xlsx,
    // Teks/markup
    Txt,
    Md,
    Html,
    // Audio
    Mp3,
    Wav,
    Flac,
    Aac,
    Ogg,
    M4a,
    Opus,
    // Video
    Mp4,
    Mkv,
    Mov,
    Avi,
    Webm,
}

impl Format {
    /// Ekstensi kanonik tanpa titik.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Jpg => "jpg",
            Format::Png => "png",
            Format::Webp => "webp",
            Format::Gif => "gif",
            Format::Bmp => "bmp",
            Format::Tiff => "tiff",
            Format::Svg => "svg",
            Format::Ico => "ico",
            Format::Pdf => "pdf",
            Format::Csv => "csv",
            Format::Tsv => "tsv",
            Format::Json => "json",
            Format::Xml => "xml",
            Format::Xlsx => "xlsx",
            Format::Txt => "txt",
            Format::Md => "md",
            Format::Html => "html",
            Format::Mp3 => "mp3",
            Format::Wav => "wav",
            Format::Flac => "flac",
            Format::Aac => "aac",
            Format::Ogg => "ogg",
            Format::M4a => "m4a",
            Format::Opus => "opus",
            Format::Mp4 => "mp4",
            Format::Mkv => "mkv",
            Format::Mov => "mov",
            Format::Avi => "avi",
            Format::Webm => "webm",
        }
    }

    /// Label pendek untuk ditampilkan di UI.
    pub fn label(self) -> &'static str {
        match self {
            Format::Jpg => "JPG",
            Format::Png => "PNG",
            Format::Webp => "WEBP",
            Format::Gif => "GIF",
            Format::Bmp => "BMP",
            Format::Tiff => "TIFF",
            Format::Svg => "SVG",
            Format::Ico => "ICO",
            Format::Pdf => "PDF",
            Format::Csv => "CSV",
            Format::Tsv => "TSV",
            Format::Json => "JSON",
            Format::Xml => "XML",
            Format::Xlsx => "XLSX",
            Format::Txt => "TXT",
            Format::Md => "MD",
            Format::Html => "HTML",
            Format::Mp3 => "MP3",
            Format::Wav => "WAV",
            Format::Flac => "FLAC",
            Format::Aac => "AAC",
            Format::Ogg => "OGG",
            Format::M4a => "M4A",
            Format::Opus => "OPUS",
            Format::Mp4 => "MP4",
            Format::Mkv => "MKV",
            Format::Mov => "MOV",
            Format::Avi => "AVI",
            Format::Webm => "WEBM",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.label())
    }
}

impl Format {
    /// Cadangan deteksi berdasarkan ekstensi nama berkas (PRD FR-02).
    ///
    /// Nama alternatif yang lazim (jpeg, tif, htm, markdown) ikut dikenali.
    pub fn from_extension(extension: &str) -> Option<Self> {
        let normalized = extension
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        let format = match normalized.as_str() {
            "jpg" | "jpeg" | "jpe" | "jfif" => Format::Jpg,
            "png" => Format::Png,
            "webp" => Format::Webp,
            "gif" => Format::Gif,
            "bmp" => Format::Bmp,
            "tif" | "tiff" => Format::Tiff,
            "svg" => Format::Svg,
            "ico" => Format::Ico,
            "pdf" => Format::Pdf,
            "csv" => Format::Csv,
            "tsv" | "tab" => Format::Tsv,
            "json" => Format::Json,
            "xml" => Format::Xml,
            "xlsx" => Format::Xlsx,
            "txt" => Format::Txt,
            "md" | "markdown" => Format::Md,
            "html" | "htm" => Format::Html,
            "mp3" => Format::Mp3,
            "wav" => Format::Wav,
            "flac" => Format::Flac,
            "aac" => Format::Aac,
            "ogg" | "oga" => Format::Ogg,
            "m4a" => Format::M4a,
            "opus" => Format::Opus,
            "mp4" | "m4v" => Format::Mp4,
            "mkv" => Format::Mkv,
            "mov" => Format::Mov,
            "avi" => Format::Avi,
            "webm" => Format::Webm,
            _ => return None,
        };
        Some(format)
    }

    /// Deteksi berdasarkan MIME hasil inspeksi isi berkas (crate `infer`).
    ///
    /// `text/plain` sengaja tidak dipetakan: isi teks tidak membedakan
    /// TXT/CSV/MD/HTML, sehingga untuk berkas teks ekstensi lebih tepat
    /// (dipakai sebagai cadangan di `detect_format`).
    pub fn from_mime(mime: &str) -> Option<Self> {
        let format = match mime.trim().to_ascii_lowercase().as_str() {
            "image/jpeg" => Format::Jpg,
            "image/png" => Format::Png,
            "image/webp" => Format::Webp,
            "image/gif" => Format::Gif,
            "image/bmp" | "image/x-ms-bmp" => Format::Bmp,
            "image/tiff" => Format::Tiff,
            "image/svg+xml" => Format::Svg,
            "image/x-icon" | "image/vnd.microsoft.icon" => Format::Ico,
            "application/pdf" => Format::Pdf,
            "text/csv" => Format::Csv,
            "text/tab-separated-values" => Format::Tsv,
            "application/json" => Format::Json,
            "text/xml" | "application/xml" => Format::Xml,
            "text/markdown" => Format::Md,
            "text/html" => Format::Html,
            "audio/mpeg" => Format::Mp3,
            "audio/wav" | "audio/x-wav" | "audio/wave" => Format::Wav,
            "audio/flac" | "audio/x-flac" => Format::Flac,
            "audio/aac" => Format::Aac,
            "audio/ogg" | "application/ogg" => Format::Ogg,
            "audio/mp4" | "audio/x-m4a" | "audio/m4a" => Format::M4a,
            "audio/opus" => Format::Opus,
            "video/mp4" => Format::Mp4,
            "video/x-matroska" => Format::Mkv,
            "video/quicktime" => Format::Mov,
            "video/x-msvideo" => Format::Avi,
            "video/webm" => Format::Webm,
            _ => return None,
        };
        Some(format)
    }
}

#[cfg(test)]
mod tests {
    use super::Format;

    const ALL_FORMATS: [Format; 29] = [
        Format::Jpg,
        Format::Png,
        Format::Webp,
        Format::Gif,
        Format::Bmp,
        Format::Tiff,
        Format::Svg,
        Format::Ico,
        Format::Pdf,
        Format::Csv,
        Format::Tsv,
        Format::Json,
        Format::Xml,
        Format::Xlsx,
        Format::Txt,
        Format::Md,
        Format::Html,
        Format::Mp3,
        Format::Wav,
        Format::Flac,
        Format::Aac,
        Format::Ogg,
        Format::M4a,
        Format::Opus,
        Format::Mp4,
        Format::Mkv,
        Format::Mov,
        Format::Avi,
        Format::Webm,
    ];

    #[test]
    fn ekstensi_kanonik_bolak_balik_stabil() {
        for format in ALL_FORMATS {
            let extension = format.extension();
            assert_eq!(
                Format::from_extension(extension),
                Some(format),
                "ekstensi {extension} harus kembali ke {format:?}"
            );
        }
    }

    #[test]
    fn ekstensi_tidak_peka_huruf_besar_kecil_dan_titik() {
        assert_eq!(Format::from_extension("JPG"), Some(Format::Jpg));
        assert_eq!(Format::from_extension(".PnG"), Some(Format::Png));
        assert_eq!(Format::from_extension("  tif "), Some(Format::Tiff));
    }

    #[test]
    fn ekstensi_alternatif_yang_lazim_dikenali() {
        assert_eq!(Format::from_extension("jpeg"), Some(Format::Jpg));
        assert_eq!(Format::from_extension("htm"), Some(Format::Html));
        assert_eq!(Format::from_extension("markdown"), Some(Format::Md));
        assert_eq!(Format::from_extension("tab"), Some(Format::Tsv));
    }

    #[test]
    fn ekstensi_tidak_dikenal_menghasilkan_none() {
        assert_eq!(Format::from_extension("docx-unknown"), None);
        assert_eq!(Format::from_extension(""), None);
    }

    #[test]
    fn mime_dikenali_dan_text_plain_sengaja_tidak_dipetakan() {
        assert_eq!(Format::from_mime("image/jpeg"), Some(Format::Jpg));
        assert_eq!(Format::from_mime("IMAGE/PNG"), Some(Format::Png));
        assert_eq!(Format::from_mime("application/pdf"), Some(Format::Pdf));
        assert_eq!(Format::from_mime("text/plain"), None);
        assert_eq!(Format::from_mime("application/octet-stream"), None);
    }

    #[test]
    fn label_dipakai_sebagai_display() {
        assert_eq!(Format::Jpg.to_string(), "JPG");
        assert_eq!(Format::M4a.to_string(), "M4A");
    }
}

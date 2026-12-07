//! Deteksi format berkas: isi berkas lebih dulu, ekstensi sebagai cadangan
//! (PRD FR-02).

use crate::{ConvertError, Format, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Dari mana format ditentukan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum DetectionSource {
    /// Dari isi berkas (magic number) memakai crate `infer`.
    Content,
    /// Dari ekstensi nama berkas karena isi tidak dikenali.
    Extension,
}

/// Hasil deteksi beserta asalnya, agar UI bisa jujur soal tingkat keyakinan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct DetectedFormat {
    /// Format yang terdeteksi.
    pub format: Format,
    /// Sumber keputusan deteksi.
    pub source: DetectionSource,
}

/// Menentukan format sebuah berkas.
///
/// Urutan: MIME dari isi berkas (`infer`) → ekstensi. `infer` tidak diandalkan
/// untuk berkas teks karena isi teks tidak membedakan TXT/CSV/MD/HTML.
pub fn detect_format(path: &Path) -> Result<DetectedFormat> {
    let display = path.display().to_string();

    match infer::get_from_path(path) {
        Ok(Some(kind)) => {
            if let Some(format) = Format::from_mime(kind.mime_type()) {
                return Ok(DetectedFormat {
                    format,
                    source: DetectionSource::Content,
                });
            }
        }
        Ok(None) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(ConvertError::InputNotFound { path: display });
        }
        Err(error) => return Err(ConvertError::Io(error)),
    }

    let dari_ekstensi = path
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(Format::from_extension);

    match dari_ekstensi {
        Some(format) => Ok(DetectedFormat {
            format,
            source: DetectionSource::Extension,
        }),
        None => Err(ConvertError::UnknownFormat { path: display }),
    }
}

#[cfg(test)]
mod tests {
    use super::{detect_format, DetectionSource};
    use crate::testkit::TempDir;
    use crate::{ConvertError, Format};
    use std::io::Write;

    const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    const JPEG_MAGIC: [u8; 4] = [0xFF, 0xD8, 0xFF, 0xE0];

    fn tulis(path: &std::path::Path, bytes: &[u8]) {
        let mut file = std::fs::File::create(path).expect("buat berkas uji");
        file.write_all(bytes).expect("tulis berkas uji");
    }

    #[test]
    fn isi_berkas_didahulukan_daripada_ekstensi() {
        let temp = TempDir::new("detect-content");
        let path = temp.join("nama-menyesatkan.jpg");
        let mut bytes = PNG_MAGIC.to_vec();
        bytes.extend_from_slice(&[0u8; 32]);
        tulis(&path, &bytes);

        let detected = detect_format(&path).expect("deteksi berhasil");
        assert_eq!(detected.format, Format::Png);
        assert_eq!(detected.source, DetectionSource::Content);
    }

    #[test]
    fn ekstensi_dipakai_saat_isi_tidak_dikenal() {
        let temp = TempDir::new("detect-extension");
        let path = temp.join("catatan.csv");
        tulis(&path, b"a,b,c\n1,2,3\n");

        let detected = detect_format(&path).expect("deteksi berhasil");
        assert_eq!(detected.format, Format::Csv);
        assert_eq!(detected.source, DetectionSource::Extension);
    }

    #[test]
    fn jpeg_dikenali_dari_isi() {
        let temp = TempDir::new("detect-jpeg");
        let path = temp.join("tanpa-ekstensi");
        let mut bytes = JPEG_MAGIC.to_vec();
        bytes.extend_from_slice(&[0u8; 64]);
        tulis(&path, &bytes);

        let detected = detect_format(&path).expect("deteksi berhasil");
        assert_eq!(detected.format, Format::Jpg);
        assert_eq!(detected.source, DetectionSource::Content);
    }

    #[test]
    fn berkas_tidak_ada_menghasilkan_input_not_found() {
        let temp = TempDir::new("detect-missing");
        let path = temp.join("tidak-ada.jpg");

        let error = detect_format(&path).expect_err("harus gagal");
        assert!(matches!(error, ConvertError::InputNotFound { .. }));
    }

    #[test]
    fn format_tidak_dikenal_menghasilkan_unknown_format() {
        let temp = TempDir::new("detect-unknown");
        let path = temp.join("berkas.xtidakdikenal");
        tulis(&path, b"\x00\x01\x02\x03");

        let error = detect_format(&path).expect_err("harus gagal");
        assert!(matches!(error, ConvertError::UnknownFormat { .. }));
        assert_eq!(error.code(), "unknown_format");
    }
}

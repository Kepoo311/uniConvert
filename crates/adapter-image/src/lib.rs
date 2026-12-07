//! Adapter gambar native memakai crate `image` (PRD 4.1: native-first).
//!
//! Tahap 1 hanya membuka satu jalur end-to-end: **JPG → PNG**. Jalur gambar
//! lain (WEBP, GIF, BMP, TIFF, SVG, ICO, dan gambar → PDF) ditambahkan pada
//! Tahap 5 sesuai PRD bagian 3.

#![forbid(unsafe_code)]

use async_trait::async_trait;
use image::{DynamicImage, ImageFormat, ImageReader};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use uniconvert_core::{
    atomic_write, detect_format, ensure_not_overwriting_input, output_path, CancellationToken,
    Capability, Component, ConvertError, ConvertJob, ConvertOutput, Converter, Format, Progress,
    ProgressSender, Result,
};

/// Batas dimensi gambar agar berkas ekstrem tidak menghabiskan memori
/// (PRD bagian 10: cegah dimensi ekstrem).
pub const MAX_DIMENSION: u32 = 32_768;

/// Batas total alokasi dekoder (512 MB), sama dengan bawaan crate `image`.
pub const MAX_ALLOC_BYTES: u64 = 512 * 1024 * 1024;

/// Converter gambar native.
#[derive(Debug, Default)]
pub struct ImageAdapter;

impl ImageAdapter {
    /// Membuat adapter dalam `Arc` siap didaftarkan ke registry.
    pub fn shared() -> Arc<Self> {
        Arc::new(Self)
    }
}

#[async_trait]
impl Converter for ImageAdapter {
    fn capabilities(&self) -> Vec<Capability> {
        vec![Capability::new(Format::Jpg, Format::Png)]
    }

    fn requires(&self) -> Option<Component> {
        None
    }

    async fn convert(
        &self,
        job: &ConvertJob,
        progress: ProgressSender,
        cancel: CancellationToken,
    ) -> Result<ConvertOutput> {
        let started = Instant::now();

        if cancel.is_cancelled() {
            return Err(ConvertError::Cancelled);
        }

        let masukan = job
            .inputs
            .first()
            .ok_or(ConvertError::InvalidInputCount { count: 0 })?;
        let input_path = PathBuf::from(masukan);
        let target = job
            .convert_target()
            .ok_or(ConvertError::UnsupportedConversion {
                from: Format::Jpg,
                to: Format::Png,
            })?;

        let terdeteksi = detect_format(&input_path)?;
        if !self
            .capabilities()
            .iter()
            .any(|capability| capability.from == terdeteksi.format && capability.to == target)
        {
            return Err(ConvertError::UnsupportedConversion {
                from: terdeteksi.format,
                to: target,
            });
        }

        let output = output_path(&input_path, target, Path::new(&job.output_dir))?;
        ensure_not_overwriting_input(&input_path, &output)?;

        progress.send(Progress::new(&job.id, 10.0, "Membaca gambar"));

        let jalur_baca = input_path.clone();
        let gambar = tokio::task::spawn_blocking(move || decode_image(&jalur_baca))
            .await
            .map_err(|error| ConvertError::Internal {
                reason: format!("tugas pembacaan gambar gagal: {error}"),
            })??;

        if cancel.is_cancelled() {
            return Err(ConvertError::Cancelled);
        }

        progress.send(Progress::new(&job.id, 70.0, "Menulis hasil"));

        let jalur_tulis = output.clone();
        let bytes_written = tokio::task::spawn_blocking(move || {
            atomic_write(&jalur_tulis, |writer| {
                gambar.write_to(writer, ImageFormat::Png).map_err(|error| {
                    ConvertError::EncodeFailed {
                        format: Format::Png,
                        reason: error.to_string(),
                    }
                })
            })
        })
        .await
        .map_err(|error| ConvertError::Internal {
            reason: format!("tugas penulisan hasil gagal: {error}"),
        })??;

        if cancel.is_cancelled() {
            return Err(ConvertError::Cancelled);
        }

        let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        tracing::debug!(
            job_id = %job.id,
            input = %input_path.display(),
            output = %output.display(),
            bytes_written,
            durasi_ms = duration_ms,
            "jpg → png selesai"
        );

        Ok(ConvertOutput {
            output_path: output.display().to_string(),
            bytes_written,
            duration_ms,
        })
    }
}

/// Membaca gambar dengan batas aman dimensi dan alokasi.
fn decode_image(path: &Path) -> Result<DynamicImage> {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_ALLOC_BYTES);

    let reader = ImageReader::open(path).map_err(|error| ConvertError::DecodeFailed {
        reason: error.to_string(),
    })?;
    let mut reader = reader
        .with_guessed_format()
        .map_err(|error| ConvertError::DecodeFailed {
            reason: error.to_string(),
        })?;
    reader.limits(limits);
    reader.decode().map_err(|error| ConvertError::DecodeFailed {
        reason: error.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::{decode_image, ImageAdapter, MAX_DIMENSION};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use uniconvert_core::{Capability, Component, Converter, Format};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDirUji {
        path: PathBuf,
    }

    impl TempDirUji {
        fn new(label: &str) -> Self {
            let unik = format!(
                "uniconvert-adapter-{}-{}-{}",
                label,
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(unik);
            std::fs::create_dir_all(&path).expect("buat direktori uji");
            Self { path }
        }

        fn join(&self, name: &str) -> PathBuf {
            self.path.join(name)
        }
    }

    impl Drop for TempDirUji {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn capability_hanya_jpg_ke_png_pada_tahap_1() {
        let adapter = ImageAdapter;
        assert_eq!(
            adapter.capabilities(),
            vec![Capability::new(Format::Jpg, Format::Png)]
        );
    }

    #[test]
    fn adapter_native_tidak_membutuhkan_komponen_eksternal() {
        let adapter = ImageAdapter::shared();
        assert_eq!(adapter.requires(), None);
        assert_ne!(adapter.requires(), Some(Component::Ffmpeg));
    }

    #[test]
    fn berkas_bukan_gambar_menghasilkan_decode_failed() {
        let temp = TempDirUji::new("bukan-gambar");
        let path = temp.join("palsu.jpg");
        std::fs::write(&path, b"ini bukan gambar sama sekali").expect("tulis berkas uji");

        let error = decode_image(&path).expect_err("harus gagal");
        assert_eq!(error.code(), "decode_failed");
    }

    #[test]
    fn berkas_tidak_ada_menghasilkan_decode_failed() {
        let temp = TempDirUji::new("hilang");
        let path = temp.join("tidak-ada.jpg");

        let error = decode_image(&path).expect_err("harus gagal");
        assert_eq!(error.code(), "decode_failed");
    }

    #[test]
    fn batas_dimensi_dan_alokasi_ditetapkan() {
        assert_eq!(MAX_DIMENSION, 32_768);
        assert_eq!(super::MAX_ALLOC_BYTES, 512 * 1024 * 1024);
    }
}

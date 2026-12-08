//! Pipeline pekerjaan: validasi → deteksi → registry → converter.
//!
//! Dua jalur masuk: `run_convert` (satu berkas → satu format) dan
//! `run_merge` (banyak berkas → satu PDF, PRD FR-07).

use crate::{
    detect_format, CancellationToken, ConvertError, ConvertJob, ConvertOutput, Progress,
    ProgressSender, Registry, Result,
};
use std::path::{Path, PathBuf};

/// Menjalankan satu pekerjaan konversi satu-berkas sampai hasil tertulis.
///
/// Lapisan ini tidak menyentuh isi berkas; semua pekerjaan berat ada di
/// converter. Tujuannya agar UI hanya perlu satu jalur masuk.
pub async fn run_convert(
    registry: &Registry,
    job: &ConvertJob,
    progress: ProgressSender,
    cancel: CancellationToken,
) -> Result<ConvertOutput> {
    let input = match job.inputs.as_slice() {
        [single] => single,
        _ => {
            return Err(ConvertError::InvalidInputCount {
                count: job.inputs.len(),
            })
        }
    };

    let input_path = Path::new(input);
    if !input_path.is_file() {
        return Err(ConvertError::InputNotFound {
            path: input.clone(),
        });
    }

    let output_dir = Path::new(&job.output_dir);
    if !output_dir.is_dir() {
        return Err(ConvertError::OutputDirUnavailable {
            path: job.output_dir.clone(),
        });
    }

    if cancel.is_cancelled() {
        return Err(ConvertError::Cancelled);
    }

    let target = job.convert_target().ok_or_else(|| ConvertError::Internal {
        reason: "run_convert dipanggil untuk operasi yang bukan konversi".to_string(),
    })?;

    let detected = detect_format(input_path)?;
    let converter =
        registry
            .find(detected.format, target)
            .ok_or(ConvertError::UnsupportedConversion {
                from: detected.format,
                to: target,
            })?;

    tracing::debug!(
        job_id = %job.id,
        dari = %detected.format,
        ke = %target,
        sumber_deteksi = ?detected.source,
        "konversi dimulai"
    );
    progress.send(Progress::new(
        &job.id,
        0.0,
        format!("{} → {}", detected.format, target),
    ));

    let output = converter
        .convert(job, progress.clone(), cancel.clone())
        .await?;

    if cancel.is_cancelled() {
        return Err(ConvertError::Cancelled);
    }

    progress.send(Progress::new(&job.id, 100.0, "Selesai"));
    tracing::info!(
        job_id = %job.id,
        hasil = %output.output_path,
        bytes = output.bytes_written,
        durasi_ms = output.duration_ms,
        "konversi selesai"
    );
    Ok(output)
}

/// Menjalankan penggabungan banyak berkas menjadi satu PDF (PRD FR-07).
pub async fn run_merge(
    registry: &Registry,
    job: &ConvertJob,
    progress: ProgressSender,
    cancel: CancellationToken,
) -> Result<ConvertOutput> {
    if job.inputs.len() < 2 {
        return Err(ConvertError::InvalidInputCount {
            count: job.inputs.len(),
        });
    }

    let output_dir = Path::new(&job.output_dir);
    if !output_dir.is_dir() {
        return Err(ConvertError::OutputDirUnavailable {
            path: job.output_dir.clone(),
        });
    }

    if cancel.is_cancelled() {
        return Err(ConvertError::Cancelled);
    }

    // Semua masukan harus ada dan tidak boleh duplikat.
    let mut sudah_ada: Vec<PathBuf> = Vec::with_capacity(job.inputs.len());
    for masukan in &job.inputs {
        let path = Path::new(masukan);
        if !path.is_file() {
            return Err(ConvertError::InputNotFound {
                path: masukan.clone(),
            });
        }
        let identitas = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if sudah_ada.iter().any(|sebelumnya| sebelumnya == &identitas) {
            return Err(ConvertError::DuplicateInput {
                path: masukan.clone(),
            });
        }
        sudah_ada.push(identitas);
    }

    let converter = registry
        .find_merge()
        .ok_or(ConvertError::UnsupportedConversion {
            from: crate::Format::Pdf,
            to: crate::Format::Pdf,
        })?;

    let izin = converter.merge_inputs();
    for masukan in &job.inputs {
        let terdeteksi = detect_format(Path::new(masukan))?;
        if !izin.contains(&terdeteksi.format) {
            return Err(ConvertError::UnsupportedMergeInput {
                path: masukan.clone(),
                format: terdeteksi.format,
            });
        }
    }

    tracing::debug!(
        job_id = %job.id,
        jumlah_berkas = job.inputs.len(),
        "penggabungan dimulai"
    );
    progress.send(Progress::new(
        &job.id,
        0.0,
        format!("Menggabungkan {} berkas", job.inputs.len()),
    ));

    let output = converter
        .convert(job, progress.clone(), cancel.clone())
        .await?;

    if cancel.is_cancelled() {
        return Err(ConvertError::Cancelled);
    }

    progress.send(Progress::new(&job.id, 100.0, "Selesai"));
    tracing::info!(
        job_id = %job.id,
        hasil = %output.output_path,
        bytes = output.bytes_written,
        durasi_ms = output.duration_ms,
        "penggabungan selesai"
    );
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::{run_convert, run_merge};
    use crate::testkit::{StubConverter, TempDir};
    use crate::{
        new_token, Capability, ConvertError, ConvertJob, Format, JobOp, ProgressSender, Registry,
    };
    use std::path::Path;
    use std::sync::Arc;
    use tokio::sync::mpsc;

    const JPEG_MAGIC: [u8; 4] = [0xFF, 0xD8, 0xFF, 0xE0];

    fn registry_jpg_png() -> Registry {
        let mut registry = Registry::new();
        registry.register(Arc::new(StubConverter::new(vec![Capability::new(
            Format::Jpg,
            Format::Png,
        )])));
        registry
    }

    fn registry_merge(inputs: Vec<Format>) -> Registry {
        let mut registry = Registry::new();
        registry.register(Arc::new(StubConverter::new(Vec::new()).with_merge(inputs)));
        registry
    }

    fn job(masukan: &str, tujuan: &str) -> ConvertJob {
        ConvertJob {
            id: "job-1".to_string(),
            inputs: vec![masukan.to_string()],
            page_ranges: Vec::new(),
            op: JobOp::Convert {
                target: Format::Png,
                output_name: None,
            },
            output_dir: tujuan.to_string(),
        }
    }

    fn job_merge(masukan: Vec<&str>, tujuan: &str, nama: Option<&str>) -> ConvertJob {
        ConvertJob {
            id: "job-merge".to_string(),
            inputs: masukan.iter().map(|item| (*item).to_string()).collect(),
            page_ranges: Vec::new(),
            op: JobOp::Merge {
                output_name: nama.map(str::to_string),
            },
            output_dir: tujuan.to_string(),
        }
    }

    fn siapkan_jpeg(temp: &TempDir) -> String {
        let path = temp.join("foto.jpg");
        let mut bytes = JPEG_MAGIC.to_vec();
        bytes.extend_from_slice(&[0u8; 32]);
        std::fs::write(&path, bytes).expect("tulis berkas uji");
        path.display().to_string()
    }

    fn siapkan_pdf(temp: &TempDir, nama: &str) -> String {
        let path = temp.join(nama);
        std::fs::write(&path, b"%PDF-1.7\n%placeholder\n").expect("tulis berkas uji");
        path.display().to_string()
    }

    #[tokio::test]
    async fn konversi_berhasil_dan_menghasilkan_berkas() {
        let temp = TempDir::new("pipeline-ok");
        let masukan = siapkan_jpeg(&temp);
        let tujuan = temp.join("hasil");
        std::fs::create_dir_all(&tujuan).expect("buat folder tujuan");

        let (sender, mut receiver) = mpsc::unbounded_channel();
        let output = run_convert(
            &registry_jpg_png(),
            &job(&masukan, &tujuan.display().to_string()),
            ProgressSender::new(sender),
            new_token(),
        )
        .await
        .expect("konversi berhasil");

        assert!(Path::new(&output.output_path).is_file());
        assert!(output.bytes_written > 0);

        let pertama = receiver.recv().await.expect("progres awal");
        assert_eq!(pertama.percent, 0.0);

        let mut persen = Vec::new();
        while let Some(progres) = receiver.recv().await {
            persen.push(progres.percent);
        }
        assert!(
            persen.contains(&50.0),
            "progres dari converter harus diteruskan: {persen:?}"
        );
        assert_eq!(persen.last(), Some(&100.0));
    }

    #[tokio::test]
    async fn jumlah_masukan_salah_ditolak() {
        let temp = TempDir::new("pipeline-jumlah");
        let masukan = siapkan_jpeg(&temp);
        let mut banyak = job(&masukan, &temp.path().display().to_string());
        banyak.inputs.push(masukan.clone());

        let error = run_convert(
            &registry_jpg_png(),
            &banyak,
            ProgressSender::silent(),
            new_token(),
        )
        .await
        .expect_err("harus gagal");

        assert!(matches!(
            error,
            ConvertError::InvalidInputCount { count: 2 }
        ));
    }

    #[tokio::test]
    async fn masukan_tidak_ada_ditolak() {
        let temp = TempDir::new("pipeline-hilang");
        let hilang = temp.join("tidak-ada.jpg").display().to_string();

        let error = run_convert(
            &registry_jpg_png(),
            &job(&hilang, &temp.path().display().to_string()),
            ProgressSender::silent(),
            new_token(),
        )
        .await
        .expect_err("harus gagal");

        assert!(matches!(error, ConvertError::InputNotFound { .. }));
    }

    #[tokio::test]
    async fn folder_tujuan_tidak_ada_ditolak() {
        let temp = TempDir::new("pipeline-folder");
        let masukan = siapkan_jpeg(&temp);
        let tujuan = temp.join("belum-ada").display().to_string();

        let error = run_convert(
            &registry_jpg_png(),
            &job(&masukan, &tujuan),
            ProgressSender::silent(),
            new_token(),
        )
        .await
        .expect_err("harus gagal");

        assert!(matches!(error, ConvertError::OutputDirUnavailable { .. }));
    }

    #[tokio::test]
    async fn pasangan_format_tidak_didukung_ditolak() {
        let temp = TempDir::new("pipeline-tidak-didukung");
        let masukan = siapkan_jpeg(&temp);
        let mut permintaan = job(&masukan, &temp.path().display().to_string());
        permintaan.op = JobOp::Convert {
            target: Format::Pdf,
            output_name: None,
        };

        let error = run_convert(
            &registry_jpg_png(),
            &permintaan,
            ProgressSender::silent(),
            new_token(),
        )
        .await
        .expect_err("harus gagal");

        assert!(matches!(
            error,
            ConvertError::UnsupportedConversion {
                from: Format::Jpg,
                to: Format::Pdf
            }
        ));
    }

    #[tokio::test]
    async fn pembatalan_sebelum_mulai_dihormati() {
        let temp = TempDir::new("pipeline-batal");
        let masukan = siapkan_jpeg(&temp);
        let cancel = new_token();
        cancel.cancel();

        let error = run_convert(
            &registry_jpg_png(),
            &job(&masukan, &temp.path().display().to_string()),
            ProgressSender::silent(),
            cancel,
        )
        .await
        .expect_err("harus dibatalkan");

        assert!(matches!(error, ConvertError::Cancelled));
        assert_eq!(error.code(), "cancelled");
    }

    #[tokio::test]
    async fn merge_berhasil_dan_memakai_nama_hasil() {
        let temp = TempDir::new("merge-ok");
        let a = siapkan_pdf(&temp, "a.pdf");
        let b = siapkan_pdf(&temp, "b.pdf");
        let tujuan = temp.join("hasil");
        std::fs::create_dir_all(&tujuan).expect("buat folder tujuan");

        let output = run_merge(
            &registry_merge(vec![Format::Pdf]),
            &job_merge(
                vec![&a, &b],
                &tujuan.display().to_string(),
                Some("gabung.pdf"),
            ),
            ProgressSender::silent(),
            new_token(),
        )
        .await
        .expect("merge berhasil");

        let nama = Path::new(&output.output_path)
            .file_name()
            .and_then(|nama| nama.to_str());
        assert_eq!(nama, Some("gabung.pdf"));
        assert!(Path::new(&output.output_path).is_file());
    }

    #[tokio::test]
    async fn merge_memakai_nama_bawaan_gabungan_pdf() {
        let temp = TempDir::new("merge-bawaan");
        let a = siapkan_pdf(&temp, "a.pdf");
        let b = siapkan_pdf(&temp, "b.pdf");

        let output = run_merge(
            &registry_merge(vec![Format::Pdf]),
            &job_merge(vec![&a, &b], &temp.path().display().to_string(), None),
            ProgressSender::silent(),
            new_token(),
        )
        .await
        .expect("merge berhasil");

        let nama = Path::new(&output.output_path)
            .file_name()
            .and_then(|nama| nama.to_str());
        assert_eq!(nama, Some("gabungan.pdf"));
    }

    #[tokio::test]
    async fn merge_kurang_dari_dua_berkas_ditolak() {
        let temp = TempDir::new("merge-satu-berkas");
        let a = siapkan_pdf(&temp, "a.pdf");

        let error = run_merge(
            &registry_merge(vec![Format::Pdf]),
            &job_merge(vec![&a], &temp.path().display().to_string(), None),
            ProgressSender::silent(),
            new_token(),
        )
        .await
        .expect_err("harus gagal");

        assert!(matches!(
            error,
            ConvertError::InvalidInputCount { count: 1 }
        ));
    }

    #[tokio::test]
    async fn merge_berkas_yang_sama_dua_kali_ditolak() {
        let temp = TempDir::new("merge-duplikat");
        let a = siapkan_pdf(&temp, "a.pdf");

        let error = run_merge(
            &registry_merge(vec![Format::Pdf]),
            &job_merge(vec![&a, &a], &temp.path().display().to_string(), None),
            ProgressSender::silent(),
            new_token(),
        )
        .await
        .expect_err("harus gagal");

        assert!(matches!(error, ConvertError::DuplicateInput { .. }));
        assert_eq!(error.code(), "duplicate_input");
    }

    #[tokio::test]
    async fn merge_format_yang_tidak_diizinkan_ditolak() {
        let temp = TempDir::new("merge-format");
        let a = siapkan_pdf(&temp, "a.pdf");
        let gambar = siapkan_jpeg(&temp);

        let error = run_merge(
            &registry_merge(vec![Format::Pdf]),
            &job_merge(vec![&a, &gambar], &temp.path().display().to_string(), None),
            ProgressSender::silent(),
            new_token(),
        )
        .await
        .expect_err("harus gagal");

        assert!(matches!(
            error,
            ConvertError::UnsupportedMergeInput {
                format: Format::Jpg,
                ..
            }
        ));
    }

    #[tokio::test]
    async fn merge_tanpa_converter_merge_ditolak() {
        let temp = TempDir::new("merge-tanpa-converter");
        let a = siapkan_pdf(&temp, "a.pdf");
        let b = siapkan_pdf(&temp, "b.pdf");

        let error = run_merge(
            &registry_jpg_png(),
            &job_merge(vec![&a, &b], &temp.path().display().to_string(), None),
            ProgressSender::silent(),
            new_token(),
        )
        .await
        .expect_err("harus gagal");

        assert!(matches!(error, ConvertError::UnsupportedConversion { .. }));
    }

    #[tokio::test]
    async fn merge_menghormati_pembatalan() {
        let temp = TempDir::new("merge-batal");
        let a = siapkan_pdf(&temp, "a.pdf");
        let b = siapkan_pdf(&temp, "b.pdf");
        let cancel = new_token();
        cancel.cancel();

        let error = run_merge(
            &registry_merge(vec![Format::Pdf]),
            &job_merge(vec![&a, &b], &temp.path().display().to_string(), None),
            ProgressSender::silent(),
            cancel,
        )
        .await
        .expect_err("harus dibatalkan");

        assert!(matches!(error, ConvertError::Cancelled));
    }
}

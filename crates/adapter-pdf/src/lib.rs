//! Adapter PDF UniConvert.
//!
//! Tanggung jawab tahap ini (PRD FR-07): menggabungkan banyak berkas PDF dan
//! gambar menjadi satu PDF, dengan urutan bebas dan rentang halaman per
//! berkas. Konversi PDF satu-ke-satu (P1) belum termasuk di sini.

#![forbid(unsafe_code)]

mod merge;
mod pages;

pub use merge::{
    gabungkan, HasilGabung, Sumber, MAX_BERKAS_BYTES, MAX_TOTAL_HALAMAN, PERINGATAN_BERKAS_BYTES,
};
pub use pages::parse_page_ranges;

use async_trait::async_trait;
use std::path::{Path, PathBuf};
use std::time::Instant;
use uniconvert_core::{
    atomic_write, ensure_not_overwriting_input, merge_output_path, CancellationToken, Capability,
    Component, ConvertError, ConvertJob, ConvertOutput, Converter, Format, JobOp, Progress,
    ProgressSender,
};

/// Format masukan yang bisa digabung menjadi satu PDF.
const FORMAT_MERGE: [Format; 7] = [
    Format::Pdf,
    Format::Jpg,
    Format::Png,
    Format::Webp,
    Format::Gif,
    Format::Bmp,
    Format::Tiff,
];

/// Converter PDF: operasi merge memakai `lopdf` sepenuhnya native.
#[derive(Debug, Default, Clone, Copy)]
pub struct PdfAdapter;

impl PdfAdapter {
    /// Membuat adapter PDF.
    pub fn new() -> Self {
        Self
    }

    async fn gabung(
        &self,
        job: &ConvertJob,
        progress: ProgressSender,
        cancel: CancellationToken,
    ) -> Result<ConvertOutput, ConvertError> {
        let started = Instant::now();

        let output_dir = Path::new(&job.output_dir);
        if !output_dir.is_dir() {
            return Err(ConvertError::OutputDirUnavailable {
                path: job.output_dir.clone(),
            });
        }

        let output = merge_output_path(output_dir, job.merge_output_name());
        for masukan in &job.inputs {
            ensure_not_overwriting_input(Path::new(masukan), &output)?;
        }

        let sumber: Vec<Sumber> = job
            .inputs
            .iter()
            .enumerate()
            .map(|(indeks, path)| Sumber {
                path: PathBuf::from(path),
                rentang: job.page_range_for(indeks).to_string(),
            })
            .collect();

        let pelapor = progress.clone();
        let job_id = job.id.clone();
        let token = cancel.clone();
        let output_untuk_tugas = output.clone();

        let bytes_written = tokio::task::spawn_blocking(move || -> Result<u64, ConvertError> {
            let lapor = |persen: f32, pesan: &str| {
                pelapor.send(Progress::new(job_id.clone(), persen, pesan));
            };

            let mut gabungan = merge::gabungkan(&sumber, &lapor, &token)?;
            lapor(96.0, "Menulis berkas hasil");

            atomic_write(&output_untuk_tugas, |writer| {
                let mut buffered = std::io::BufWriter::new(writer);
                gabungan.dokumen.save_to(&mut buffered).map_err(|error| {
                    ConvertError::EncodeFailed {
                        format: Format::Pdf,
                        reason: error.to_string(),
                    }
                })?;
                use std::io::Write;
                buffered.flush()?;
                Ok(())
            })
        })
        .await
        .map_err(|error| ConvertError::Internal {
            reason: format!("tugas penggabungan berhenti: {error}"),
        })??;

        Ok(ConvertOutput {
            output_path: output.display().to_string(),
            bytes_written,
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        })
    }
}

#[async_trait]
impl Converter for PdfAdapter {
    fn capabilities(&self) -> Vec<Capability> {
        // Konversi satu-berkas PDF belum didukung; hanya operasi merge.
        Vec::new()
    }

    fn requires(&self) -> Option<Component> {
        None
    }

    fn supports_merge(&self) -> bool {
        true
    }

    fn merge_inputs(&self) -> Vec<Format> {
        FORMAT_MERGE.to_vec()
    }

    async fn convert(
        &self,
        job: &ConvertJob,
        progress: ProgressSender,
        cancel: CancellationToken,
    ) -> Result<ConvertOutput, ConvertError> {
        match job.op {
            JobOp::Merge { .. } => self.gabung(job, progress, cancel).await,
            JobOp::Convert { target } => Err(ConvertError::UnsupportedConversion {
                from: Format::Pdf,
                to: target,
            }),
        }
    }
}

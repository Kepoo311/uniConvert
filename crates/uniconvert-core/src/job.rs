//! Deskripsi pekerjaan konversi (PRD 6.4).

use crate::Format;
use serde::{Deserialize, Serialize};

/// Operasi yang diminta. Merge PDF (banyak-ke-satu) menyusul di Tahap 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum JobOp {
    /// Konversi satu atau banyak berkas ke satu format tujuan.
    Convert {
        /// Format tujuan.
        target: Format,
    },
}

/// Satu pekerjaan konversi.
///
/// Jalur berkas dikirim sebagai teks agar bisa lewat IPC Tauri tanpa
/// perbedaan platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ConvertJob {
    /// Identitas pekerjaan; dipakai pada event progres dan log.
    pub id: String,
    /// Berkas masukan. `Convert` pada Tahap 1 mengharapkan tepat 1 berkas.
    pub inputs: Vec<String>,
    /// Operasi yang diminta.
    pub op: JobOp,
    /// Folder tempat hasil ditulis.
    pub output_dir: String,
}

impl ConvertJob {
    /// Format tujuan dari operasi.
    pub fn target(&self) -> Format {
        match self.op {
            JobOp::Convert { target } => target,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ConvertJob, JobOp};
    use crate::Format;

    fn contoh_job() -> ConvertJob {
        ConvertJob {
            id: "job-1".to_string(),
            inputs: vec!["C:\\data\\foto.jpg".to_string()],
            op: JobOp::Convert {
                target: Format::Png,
            },
            output_dir: "C:\\data\\hasil".to_string(),
        }
    }

    #[test]
    fn target_diambil_dari_operasi() {
        assert_eq!(contoh_job().target(), Format::Png);
    }

    #[test]
    fn job_bolak_balik_lewat_json() {
        let job = contoh_job();
        let json = serde_json::to_string(&job).expect("serialisasi job");
        let kembali: ConvertJob = serde_json::from_str(&json).expect("deserialisasi job");
        assert_eq!(kembali, job);
    }

    #[test]
    fn operasi_berserialisasi_sebagai_kunci_snake_case() {
        let json = serde_json::to_string(&JobOp::Convert {
            target: Format::Png,
        })
        .expect("serialisasi op");
        assert_eq!(json, r#"{"convert":{"target":"png"}}"#);
    }
}

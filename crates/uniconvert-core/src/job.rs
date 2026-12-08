//! Deskripsi pekerjaan konversi (PRD 6.4).

use crate::Format;
use serde::{Deserialize, Serialize};

/// Operasi yang diminta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum JobOp {
    /// Konversi satu berkas ke satu format tujuan.
    Convert {
        /// Format tujuan.
        target: Format,
        /// Nama berkas hasil yang sudah ditentukan antrean (FR-05).
        ///
        /// `None` berarti nama masukan + ekstensi tujuan. Antrean mengisinya
        /// setelah menerapkan pola nama dan kebijakan "berkas sudah ada".
        #[serde(default)]
        output_name: Option<String>,
    },
    /// Gabungkan banyak berkas menjadi satu PDF (PRD FR-07).
    Merge {
        /// Nama berkas hasil. `None` berarti `gabungan.pdf`.
        output_name: Option<String>,
    },
}

/// Satu pekerjaan konversi atau penggabungan.
///
/// Jalur berkas dikirim sebagai teks agar bisa lewat IPC Tauri tanpa
/// perbedaan platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ConvertJob {
    /// Identitas pekerjaan; dipakai pada event progres dan log.
    pub id: String,
    /// Berkas masukan, dalam urutan yang diinginkan pengguna.
    pub inputs: Vec<String>,
    /// Rentang halaman per berkas, selaras indeks dengan `inputs`
    /// (mis. `"1-3,5"`). Kosong atau `""` berarti semua halaman.
    #[serde(default)]
    pub page_ranges: Vec<String>,
    /// Operasi yang diminta.
    pub op: JobOp,
    /// Folder tempat hasil ditulis.
    pub output_dir: String,
}

impl ConvertJob {
    /// Format tujuan bila operasi ini konversi biasa.
    pub fn convert_target(&self) -> Option<Format> {
        match self.op {
            JobOp::Convert { target, .. } => Some(target),
            JobOp::Merge { .. } => None,
        }
    }

    /// Nama hasil yang sudah ditetapkan antrean, bila ada.
    pub fn convert_output_name(&self) -> Option<&str> {
        match &self.op {
            JobOp::Convert { output_name, .. } => output_name
                .as_deref()
                .map(str::trim)
                .filter(|nama| !nama.is_empty()),
            JobOp::Merge { .. } => None,
        }
    }

    /// Rentang halaman untuk berkas ke-`index`; string kosong berarti semua.
    pub fn page_range_for(&self, index: usize) -> &str {
        self.page_ranges
            .get(index)
            .map(String::as_str)
            .unwrap_or("")
    }

    /// Nama berkas hasil penggabungan (`gabungan.pdf` bila tidak diisi).
    pub fn merge_output_name(&self) -> &str {
        match &self.op {
            JobOp::Merge { output_name } => output_name
                .as_deref()
                .filter(|nama| !nama.trim().is_empty())
                .unwrap_or("gabungan.pdf"),
            JobOp::Convert { .. } => "gabungan.pdf",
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
            page_ranges: Vec::new(),
            op: JobOp::Convert {
                target: Format::Png,
                output_name: None,
            },
            output_dir: "C:\\data\\hasil".to_string(),
        }
    }

    fn contoh_merge() -> ConvertJob {
        ConvertJob {
            id: "job-2".to_string(),
            inputs: vec!["C:\\data\\a.pdf".to_string(), "C:\\data\\b.pdf".to_string()],
            page_ranges: vec!["1-2".to_string(), String::new()],
            op: JobOp::Merge {
                output_name: Some("hasil.pdf".to_string()),
            },
            output_dir: "C:\\data\\hasil".to_string(),
        }
    }

    #[test]
    fn target_diambil_dari_operasi_konversi() {
        assert_eq!(contoh_job().convert_target(), Some(Format::Png));
        assert_eq!(contoh_merge().convert_target(), None);
    }

    #[test]
    fn rentang_halaman_dibaca_per_indeks() {
        let job = contoh_merge();
        assert_eq!(job.page_range_for(0), "1-2");
        assert_eq!(job.page_range_for(1), "");
        assert_eq!(job.page_range_for(9), "");
    }

    #[test]
    fn nama_hasil_merge_memakai_nilai_bawaan_bila_kosong() {
        let mut job = contoh_merge();
        assert_eq!(job.merge_output_name(), "hasil.pdf");
        job.op = JobOp::Merge { output_name: None };
        assert_eq!(job.merge_output_name(), "gabungan.pdf");
        job.op = JobOp::Merge {
            output_name: Some("   ".to_string()),
        };
        assert_eq!(job.merge_output_name(), "gabungan.pdf");
    }

    #[test]
    fn job_bolak_balik_lewat_json() {
        for job in [contoh_job(), contoh_merge()] {
            let json = serde_json::to_string(&job).expect("serialisasi job");
            let kembali: ConvertJob = serde_json::from_str(&json).expect("deserialisasi job");
            assert_eq!(kembali, job);
        }
    }

    #[test]
    fn operasi_berserialisasi_sebagai_kunci_snake_case() {
        let konversi = serde_json::to_string(&JobOp::Convert {
            target: Format::Png,
            output_name: None,
        })
        .expect("serialisasi op");
        assert_eq!(
            konversi,
            r#"{"convert":{"target":"png","output_name":null}}"#
        );

        let merge = serde_json::to_string(&JobOp::Merge {
            output_name: Some("a.pdf".to_string()),
        })
        .expect("serialisasi op");
        assert_eq!(merge, r#"{"merge":{"output_name":"a.pdf"}}"#);
    }

    #[test]
    fn nama_hasil_konversi_dibaca_dari_operasi() {
        let mut job = contoh_job();
        assert_eq!(job.convert_output_name(), None);

        job.op = JobOp::Convert {
            target: Format::Png,
            output_name: Some("  foto-baru.png  ".to_string()),
        };
        assert_eq!(job.convert_output_name(), Some("foto-baru.png"));

        job.op = JobOp::Convert {
            target: Format::Png,
            output_name: Some("   ".to_string()),
        };
        assert_eq!(job.convert_output_name(), None, "nama kosong diabaikan");
    }

    #[test]
    fn output_name_boleh_tidak_ada_pada_json_lama() {
        let json = r#"{"id":"x","inputs":["a.jpg"],"op":{"convert":{"target":"png"}},"output_dir":"C:\\"}"#;
        let job: ConvertJob = serde_json::from_str(json).expect("deserialisasi job lama");
        assert_eq!(job.convert_output_name(), None);
        assert_eq!(job.convert_target(), Some(Format::Png));
    }

    #[test]
    fn page_ranges_boleh_tidak_ada_pada_json_lama() {
        let json = r#"{"id":"x","inputs":["a.pdf"],"op":{"merge":{"output_name":null}},"output_dir":"C:\\"}"#;
        let job: ConvertJob = serde_json::from_str(json).expect("deserialisasi job lama");
        assert!(job.page_ranges.is_empty());
        assert_eq!(job.page_range_for(0), "");
    }
}

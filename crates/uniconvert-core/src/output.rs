//! Hasil satu pekerjaan konversi.

use serde::{Deserialize, Serialize};

/// Ringkasan hasil konversi yang dikirim ke UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ConvertOutput {
    /// Jalur berkas hasil (sudah selesai dipindahkan secara atomik).
    pub output_path: String,
    /// Ukuran berkas hasil dalam byte.
    pub bytes_written: u64,
    /// Lama proses dalam milidetik (untuk log dan BASELINE).
    pub duration_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::ConvertOutput;

    #[test]
    fn hasil_bolak_balik_lewat_json() {
        let output = ConvertOutput {
            output_path: "C:\\data\\hasil\\foto.png".to_string(),
            bytes_written: 4096,
            duration_ms: 12,
        };
        let json = serde_json::to_string(&output).expect("serialisasi");
        let kembali: ConvertOutput = serde_json::from_str(&json).expect("deserialisasi");
        assert_eq!(kembali, output);
    }
}

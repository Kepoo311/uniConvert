//! Penulisan hasil yang aman: berkas sementara lalu pindah atomik
//! (PRD 6.7 dan bagian 10).
//!
//! Jaminan: bila penulisan gagal atau dibatalkan, berkas sementara dihapus
//! dan berkas tujuan tidak pernah dalam keadaan setengah tertulis.

use crate::{ConvertError, Result};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Penjaga berkas sementara: menghapus berkas temp bila tidak di-commit.
struct TempGuard {
    path: PathBuf,
    committed: bool,
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if !self.committed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Menulis berkas hasil secara atomik.
///
/// `write` menerima penulis buffer berkas sementara dan harus mengembalikan
/// `Ok(())` bila seluruh isi sudah ditulis. Setelah sukses, berkas sementara
/// dipindahkan ke `final_path` dengan satu operasi rename.
///
/// Mengembalikan ukuran berkas hasil dalam byte.
pub fn atomic_write<F>(final_path: &Path, write: F) -> Result<u64>
where
    F: FnOnce(&mut BufWriter<File>) -> Result<()>,
{
    let induk = final_path
        .parent()
        .filter(|induk| induk.is_dir())
        .ok_or_else(|| ConvertError::OutputDirUnavailable {
            path: final_path.display().to_string(),
        })?;

    let nama_berkas = final_path
        .file_name()
        .and_then(|nama| nama.to_str())
        .ok_or_else(|| ConvertError::Internal {
            reason: format!("nama berkas tujuan tidak valid: {}", final_path.display()),
        })?;

    let temp_path = induk.join(format!(
        ".uniconvert-{}-{}-{nama_berkas}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    let mut guard = TempGuard {
        path: temp_path.clone(),
        committed: false,
    };

    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)?;
    let mut writer = BufWriter::new(file);

    write(&mut writer)?;

    writer.flush()?;
    let file = writer
        .into_inner()
        .map_err(|error| ConvertError::Internal {
            reason: format!("gagal menutup berkas sementara: {error}"),
        })?;
    // Pastikan isi benar-benar sampai ke disk sebelum rename.
    file.sync_all()?;
    drop(file);

    fs::rename(&temp_path, final_path)?;
    guard.committed = true;

    let bytes_written = fs::metadata(final_path)?.len();
    Ok(bytes_written)
}

#[cfg(test)]
mod tests {
    use super::atomic_write;
    use crate::testkit::TempDir;
    use crate::ConvertError;
    use std::io::Write;

    #[test]
    fn menulis_hasil_dan_menghapus_berkas_sementara() {
        let temp = TempDir::new("atomic-ok");
        let tujuan = temp.join("hasil.bin");

        let ukuran = atomic_write(&tujuan, |writer| {
            writer.write_all(b"halo dunia")?;
            Ok(())
        })
        .expect("penulisan berhasil");

        assert_eq!(ukuran, 10);
        assert_eq!(std::fs::read(&tujuan).expect("baca hasil"), b"halo dunia");
        assert_eq!(jumlah_berkas_sementara(&temp), 0);
    }

    #[test]
    fn kegagalan_di_tengah_jalur_tidak_meninggalkan_berkas() {
        let temp = TempDir::new("atomic-gagal");
        let tujuan = temp.join("hasil.bin");

        let hasil = atomic_write(&tujuan, |writer| {
            writer.write_all(b"setengah")?;
            Err(ConvertError::Cancelled)
        });

        assert!(matches!(hasil, Err(ConvertError::Cancelled)));
        assert!(!tujuan.exists(), "berkas tujuan tidak boleh ada");
        assert_eq!(jumlah_berkas_sementara(&temp), 0);
    }

    #[test]
    fn menimpa_berkas_tujuan_yang_sudah_ada_berjalan_atomik() {
        let temp = TempDir::new("atomic-timpa");
        let tujuan = temp.join("hasil.bin");
        std::fs::write(&tujuan, b"isi lama yang lebih panjang").expect("tulis awal");

        atomic_write(&tujuan, |writer| {
            writer.write_all(b"baru")?;
            Ok(())
        })
        .expect("penulisan berhasil");

        assert_eq!(std::fs::read(&tujuan).expect("baca hasil"), b"baru");
        assert_eq!(jumlah_berkas_sementara(&temp), 0);
    }

    #[test]
    fn folder_tujuan_tidak_ada_ditolak_dengan_pesan_jelas() {
        let temp = TempDir::new("atomic-folder");
        let tujuan = temp.join("folder-tidak-ada").join("hasil.bin");

        let error = atomic_write(&tujuan, |_| Ok(())).expect_err("harus gagal");
        assert!(matches!(error, ConvertError::OutputDirUnavailable { .. }));
        assert_eq!(error.code(), "output_dir_unavailable");
    }

    fn jumlah_berkas_sementara(temp: &crate::testkit::TempDir) -> usize {
        std::fs::read_dir(temp.path())
            .expect("baca direktori uji")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp"))
            .count()
    }
}

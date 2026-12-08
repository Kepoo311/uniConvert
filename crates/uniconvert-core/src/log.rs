//! Log berkas dengan rotasi sederhana (PRD FR-09: "ada log").
//!
//! Berkas `uniconvert.log` diputar berdasarkan ukuran: setelah
//! [`MAX_BYTES`] berkas lama menjadi `uniconvert.log.1`, `.1` menjadi `.2`, dan
//! seterusnya sampai [`MAX_FILES`] berkas. Tidak ada dependensi tambahan:
//! penulis berkas biasa dengan `Mutex`, karena volume log aplikasi ini kecil
//! (satu baris per job, bukan per frame).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Ukuran maksimum satu berkas log sebelum diputar (2 MiB).
pub const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// Jumlah berkas log yang disimpan (termasuk yang aktif).
pub const MAX_FILES: usize = 3;

/// Nama berkas log di folder data aplikasi.
pub const LOG_FILE_NAME: &str = "uniconvert.log";

/// Penulis berkas yang memutar berkasnya sendiri saat melewati batas ukuran.
pub struct RotatingFile {
    path: PathBuf,
    file: File,
    written: u64,
    max_bytes: u64,
    max_files: usize,
}

impl RotatingFile {
    /// Membuka (atau membuat) berkas log dan menyiapkan rotasi.
    pub fn open(path: impl Into<PathBuf>, max_bytes: u64, max_files: usize) -> io::Result<Self> {
        let path = path.into();
        if let Some(induk) = path.parent() {
            if !induk.as_os_str().is_empty() {
                fs::create_dir_all(induk)?;
            }
        }
        let file = buka_append(&path)?;
        let written = file.metadata().map(|meta| meta.len()).unwrap_or(0);
        Ok(Self {
            path,
            file,
            written,
            max_bytes: max_bytes.max(1024),
            max_files: max_files.max(1),
        })
    }

    /// Jalur berkas log yang sedang ditulis.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Ukuran berkas aktif (byte).
    pub fn written(&self) -> u64 {
        self.written
    }

    /// Memutar berkas: `log` → `log.1` → `log.2` → dipakai ulang.
    fn rotate(&mut self) -> io::Result<()> {
        if self.max_files == 1 {
            let _ = fs::remove_file(&self.path);
        } else {
            for urutan in (1..self.max_files).rev() {
                let dari = berkas_ke(&self.path, urutan);
                if dari.exists() {
                    let ke = berkas_ke(&self.path, urutan + 1);
                    // Bila berkas tertua sudah ada, timpa; kegagalan diabaikan
                    // karena rotasi tidak boleh menjatuhkan aplikasi.
                    let _ = fs::rename(&dari, &ke);
                }
            }
            let _ = fs::remove_file(berkas_ke(&self.path, self.max_files));
            let _ = fs::rename(&self.path, berkas_ke(&self.path, 1));
        }

        self.file = buka_append(&self.path)?;
        self.written = 0;
        Ok(())
    }
}

/// Jalur berkas hasil rotasi ke-`urutan` (`uniconvert.log.1`, ...).
fn berkas_ke(path: &Path, urutan: usize) -> PathBuf {
    let nama = path
        .file_name()
        .and_then(|nama| nama.to_str())
        .unwrap_or(LOG_FILE_NAME);
    path.with_file_name(format!("{nama}.{urutan}"))
}

fn buka_append(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

impl Write for RotatingFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.written + buf.len() as u64 > self.max_bytes {
            self.rotate()?;
        }
        self.file.write_all(buf)?;
        self.written += buf.len() as u64;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Penulis log yang bisa dipakai bersama antartugas (dipakai `tracing`).
#[derive(Clone)]
pub struct SharedRotatingFile {
    dalam: Arc<Mutex<RotatingFile>>,
}

impl SharedRotatingFile {
    /// Membuat penulis log untuk berkas tertentu.
    pub fn new(path: impl Into<PathBuf>, max_bytes: u64, max_files: usize) -> io::Result<Self> {
        Ok(Self {
            dalam: Arc::new(Mutex::new(RotatingFile::open(path, max_bytes, max_files)?)),
        })
    }
}

/// Pegangan tulis singkat saat `tracing` menulis satu baris log.
pub struct WriterGuard<'a> {
    dalam: std::sync::MutexGuard<'a, RotatingFile>,
}

impl Write for WriterGuard<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.dalam.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.dalam.flush()
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for SharedRotatingFile {
    type Writer = WriterGuard<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        WriterGuard {
            dalam: self.dalam.lock().unwrap_or_else(|racun| racun.into_inner()),
        }
    }
}

/// Memasang logger berkas di folder data aplikasi.
///
/// Mengembalikan jalur berkas log yang dipakai. Bila logger sudah terpasang
/// (mis. dipanggil dua kali di tes), pemanggilan ini tidak gagal.
pub fn init_log(dir: &Path) -> io::Result<PathBuf> {
    let jalur = dir.join(LOG_FILE_NAME);
    let penulis = SharedRotatingFile::new(&jalur, MAX_BYTES, MAX_FILES)?;

    let tahap = if cfg!(debug_assertions) {
        tracing::Level::DEBUG
    } else {
        tracing::Level::INFO
    };

    let hasil = tracing_subscriber::fmt()
        .with_writer(penulis)
        .with_ansi(false)
        .with_target(true)
        .with_max_level(tahap)
        .try_init();

    if hasil.is_err() {
        // Subscriber global sudah ada; log tetap ditulis pemasang pertama.
        eprintln!("logger UniConvert sudah terpasang; inisialisasi kedua diabaikan");
    }

    Ok(jalur)
}

#[cfg(test)]
mod tests {
    use super::{berkas_ke, init_log, RotatingFile, SharedRotatingFile, LOG_FILE_NAME};
    use crate::testkit::TempDir;
    use std::io::Write;
    use std::path::Path;
    use tracing_subscriber::fmt::MakeWriter;

    #[test]
    fn menulis_log_ke_berkas() {
        let temp = TempDir::new("log-tulis");
        let jalur = temp.join(LOG_FILE_NAME);
        let mut berkas = RotatingFile::open(&jalur, 1024, 3).expect("buka log");
        berkas.write_all(b"halo log\n").expect("tulis log");
        berkas.flush().expect("flush");

        let isi = std::fs::read_to_string(&jalur).expect("baca log");
        assert!(isi.contains("halo log"));
    }

    #[test]
    fn berkas_diputar_saat_melewati_batas() {
        let temp = TempDir::new("log-rotasi");
        let jalur = temp.join(LOG_FILE_NAME);
        let mut berkas = RotatingFile::open(&jalur, 1024, 3).expect("buka log");

        for urutan in 0..40 {
            writeln!(berkas, "baris {urutan} dengan sedikit isi tambahan").expect("tulis log");
        }
        berkas.flush().expect("flush");

        let aktif = std::fs::metadata(&jalur).expect("log aktif");
        assert!(
            aktif.len() <= 1024 + 128,
            "berkas aktif harus mendekati batas: {} byte",
            aktif.len()
        );
        assert!(
            berkas_ke(Path::new(&jalur), 1).exists(),
            "berkas lama harus diputar ke .1"
        );
        assert!(
            !berkas_ke(Path::new(&jalur), 4).exists(),
            "jumlah berkas log dibatasi"
        );
    }

    #[test]
    fn jumlah_berkas_log_dibatasi() {
        let temp = TempDir::new("log-batas");
        let jalur = temp.join(LOG_FILE_NAME);
        let mut berkas = RotatingFile::open(&jalur, 1024, 2).expect("buka log");
        for urutan in 0..80 {
            writeln!(berkas, "isi {urutan}").expect("tulis log");
        }
        berkas.flush().expect("flush");

        let jumlah = std::fs::read_dir(temp.path())
            .expect("baca folder")
            .filter_map(|entri| entri.ok())
            .count();
        assert!(
            jumlah <= 2,
            "paling banyak 2 berkas log, ditemukan {jumlah}"
        );
    }

    #[test]
    fn penulis_bisa_dipakai_bersama() {
        let temp = TempDir::new("log-bersama");
        let penulis =
            SharedRotatingFile::new(temp.join(LOG_FILE_NAME), 4096, 2).expect("penulis log");
        let salinan = penulis.clone();

        let pegangan = std::thread::spawn(move || {
            let mut tulis = salinan.make_writer();
            tulis.write_all(b"dari thread lain\n").expect("tulis");
        });
        {
            let mut tulis = penulis.make_writer();
            tulis.write_all(b"dari thread utama\n").expect("tulis");
        }
        pegangan.join().expect("thread selesai");

        let isi = std::fs::read_to_string(temp.join(LOG_FILE_NAME)).expect("baca log");
        assert!(isi.contains("thread utama"));
        assert!(isi.contains("thread lain"));
    }

    #[test]
    fn init_log_mengembalikan_jalur_dan_membuat_folder() {
        let temp = TempDir::new("log-init");
        let folder = temp.join("data-aplikasi");
        let jalur = init_log(&folder).expect("init log");
        assert_eq!(jalur, folder.join(LOG_FILE_NAME));
        assert!(folder.is_dir());
    }
}

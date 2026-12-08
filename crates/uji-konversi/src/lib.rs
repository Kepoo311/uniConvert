//! Converter palsu untuk menguji antrean (dev-only, tidak pernah ikut dirilis).
//!
//! Dengan perkakas ini tes bisa memaksa satu berkas gagal, panic, lambat, atau
//! mengaku kehabisan disk — semuanya tanpa bergantung pada adapter nyata, jadi
//! tes antrean tetap cepat dan deterministik.
//!
//! Crate ini juga menyediakan pengukur **memori puncak** proses (PRD 8.4),
//! satu-satunya bagian yang memakai FFI; hanya dipakai tes dan tidak masuk
//! biner aplikasi.

#![deny(unsafe_code)]

use async_trait::async_trait;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use uniconvert_core::{
    atomic_write, Capability, ConvertError, ConvertJob, ConvertOutput, Converter, Format,
    ProgressSender, Result,
};

/// Perilaku converter palsu untuk satu pola jalur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Perilaku {
    /// Menulis hasil seperti biasa.
    Normal,
    /// Selalu gagal dengan `decode_failed`.
    Gagal,
    /// Panic di dalam tugas (menguji isolasi kegagalan, PRD 6.7).
    Panic,
    /// Menunggu `milidetik` sebelum menulis (untuk tes jeda/batal).
    Lambat(u64),
    /// Melaporkan disk penuh (kode OS 112 di Windows).
    DiskPenuh,
    /// Menulis sebagian lalu gagal: berkas sementara harus ikut dibersihkan.
    TulisLaluGagal,
}

/// Converter palsu dengan aturan per jalur.
pub struct FakeConverter {
    capabilities: Vec<Capability>,
    aturan: Vec<(String, Perilaku)>,
    bawaan: Perilaku,
    aktif: Arc<AtomicUsize>,
    puncak: Arc<AtomicUsize>,
    diproses: Arc<AtomicUsize>,
}

impl FakeConverter {
    /// Converter palsu dengan pasangan format tertentu.
    pub fn baru(capabilities: Vec<Capability>) -> Self {
        Self {
            capabilities,
            aturan: Vec::new(),
            bawaan: Perilaku::Normal,
            aktif: Arc::new(AtomicUsize::new(0)),
            puncak: Arc::new(AtomicUsize::new(0)),
            diproses: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Menambah aturan: jalur yang memuat `pola` memakai `perilaku` tertentu.
    pub fn dengan_aturan(mut self, pola: &str, perilaku: Perilaku) -> Self {
        self.aturan.push((pola.to_string(), perilaku));
        self
    }

    /// Perilaku bawaan untuk jalur yang tidak cocok aturan mana pun.
    pub fn dengan_bawaan(mut self, perilaku: Perilaku) -> Self {
        self.bawaan = perilaku;
        self
    }

    /// Jumlah pekerjaan yang pernah berjalan bersamaan paling banyak.
    pub fn puncak_bersamaan(&self) -> usize {
        self.puncak.load(Ordering::SeqCst)
    }

    /// Jumlah pekerjaan yang sudah diterima.
    pub fn jumlah_diproses(&self) -> usize {
        self.diproses.load(Ordering::SeqCst)
    }

    fn perilaku_untuk(&self, input: &str) -> Perilaku {
        self.aturan
            .iter()
            .find(|(pola, _)| input.contains(pola.as_str()))
            .map(|(_, perilaku)| *perilaku)
            .unwrap_or(self.bawaan)
    }
}

/// Format target bawaan untuk tes (JPG → PNG).
pub fn kapabilitas_jpg_png() -> Vec<Capability> {
    vec![Capability::new(Format::Jpg, Format::Png)]
}

#[async_trait]
impl Converter for FakeConverter {
    fn capabilities(&self) -> Vec<Capability> {
        self.capabilities.clone()
    }

    fn requires(&self) -> Option<uniconvert_core::Component> {
        None
    }

    async fn convert(
        &self,
        job: &ConvertJob,
        progress: ProgressSender,
        cancel: uniconvert_core::CancellationToken,
    ) -> Result<ConvertOutput> {
        let mulai = Instant::now();
        let masukan = job
            .inputs
            .first()
            .ok_or(ConvertError::InvalidInputCount { count: 0 })?
            .clone();
        let target = job
            .convert_target()
            .ok_or(ConvertError::UnsupportedConversion {
                from: Format::Jpg,
                to: Format::Png,
            })?;
        let output = uniconvert_core::convert_output_path(job, Path::new(&masukan), target)?;

        let sekarang = self.aktif.fetch_add(1, Ordering::SeqCst) + 1;
        self.puncak.fetch_max(sekarang, Ordering::SeqCst);
        self.diproses.fetch_add(1, Ordering::SeqCst);

        let perilaku = self.perilaku_untuk(&masukan);
        progress.send(uniconvert_core::Progress::new(&job.id, 5.0, "mulai"));

        let hasil = match perilaku {
            Perilaku::Normal => atomic_write(&output, |writer| {
                writer.write_all(b"hasil-uji")?;
                Ok(())
            }),
            Perilaku::Gagal => Err(ConvertError::DecodeFailed {
                reason: "berkas uji sengaja dirusak".to_string(),
            }),
            Perilaku::Panic => panic!("panic uji pada {masukan}"),
            Perilaku::Lambat(milidetik) => {
                tokio::time::sleep(std::time::Duration::from_millis(milidetik)).await;
                if cancel.is_cancelled() {
                    Err(ConvertError::Cancelled)
                } else {
                    atomic_write(&output, |writer| {
                        writer.write_all(b"hasil-lambat")?;
                        Ok(())
                    })
                }
            }
            Perilaku::DiskPenuh => Err(ConvertError::Io(std::io::Error::from_raw_os_error(
                KODE_DISK_PENUH,
            ))),
            Perilaku::TulisLaluGagal => atomic_write(&output, |writer| {
                writer.write_all(b"setengah")?;
                Err(ConvertError::EncodeFailed {
                    format: target,
                    reason: "gagal di tengah penulisan".to_string(),
                })
            }),
        };

        self.aktif.fetch_sub(1, Ordering::SeqCst);

        let bytes_written = hasil?;
        progress.send(uniconvert_core::Progress::new(&job.id, 100.0, "selesai"));
        Ok(ConvertOutput {
            output_path: output.display().to_string(),
            bytes_written,
            duration_ms: u64::try_from(mulai.elapsed().as_millis()).unwrap_or(u64::MAX),
        })
    }
}

/// Kode galat Windows untuk disk penuh (`ERROR_DISK_FULL`).
#[cfg(windows)]
const KODE_DISK_PENUH: i32 = 112;
/// Kode galat POSIX `ENOSPC` (hanya untuk kelengkapan lintas platform).
#[cfg(not(windows))]
const KODE_DISK_PENUH: i32 = 28;

/// Memori puncak (peak working set) proses ini dalam byte.
///
/// Dipakai tes memori antrean (PRD 8.4). Mengembalikan `None` bila sistem
/// tidak memberi informasi tersebut.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn memori_puncak_bytes() -> Option<u64> {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut penghitung: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    let ukuran = u32::try_from(std::mem::size_of::<PROCESS_MEMORY_COUNTERS>()).ok()?;

    // SAFETY: `GetCurrentProcess` hanya mengembalikan pseudo-handle proses ini
    // (tidak perlu ditutup). `penghitung` dialokasikan di stack dengan ukuran
    // benar dan `ukuran` menyatakan ukuran itu; fungsi Win32 hanya menulis ke
    // struct tersebut, tidak ada pointer yang disimpan.
    let berhasil = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut penghitung, ukuran) };

    if berhasil == 0 {
        return None;
    }
    Some(penghitung.PeakWorkingSetSize as u64)
}

/// Padanan non-Windows: metrik ini tidak tersedia.
#[cfg(not(windows))]
pub fn memori_puncak_bytes() -> Option<u64> {
    None
}

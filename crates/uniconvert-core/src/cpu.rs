//! Pool CPU murni (PRD 6.7: "`rayon` untuk pekerjaan CPU murni") dan
//! prioritas thread di bawah normal (PRD 8.3).
//!
//! Semua pekerjaan berat yang tidak menunggu I/O (dekode/encode gambar,
//! penyusunan struktur berkas) dijalankan di pool ini, bukan di runtime async.
//! Dengan begitu jumlah thread CPU dibatasi satu angka yang bisa diatur dan
//! antrean tidak bisa "meledak" jadi ratusan thread.

use crate::{ConvertError, Result};
use rayon::ThreadPool;
use std::sync::{Arc, OnceLock};
use tokio::sync::oneshot;

/// Batas atas jumlah thread agar nilai dari UI tidak masuk akal.
pub const MAX_THREADS: usize = 64;

static POOL: OnceLock<Arc<ThreadPool>> = OnceLock::new();

/// Jumlah thread CPU bawaan: core fisik - 1, minimal 1 (PRD 8.3).
///
/// Memakai core **fisik** (`num_cpus::get_physical`) karena SMT tidak menambah
/// kapasitas nyata untuk pekerjaan CPU murni; menyisakan satu core membuat
/// antarmuka Windows tetap responsif saat batch besar.
pub fn default_threads() -> usize {
    num_cpus::get_physical().saturating_sub(1).max(1)
}

/// Jumlah core fisik yang terdeteksi (dipakai UI dan log).
pub fn physical_cores() -> usize {
    num_cpus::get_physical().max(1)
}

/// Menyiapkan pool CPU dengan jumlah thread tertentu.
///
/// Aman dipanggil berulang: pool hanya dibuat sekali, pemanggilan berikutnya
/// mengabaikan nilai baru. Jumlah thread dijepit ke `1..=MAX_THREADS`.
pub fn init_pool(threads: usize) -> Result<()> {
    if POOL.get().is_some() {
        return Ok(());
    }

    let jumlah = threads.clamp(1, MAX_THREADS);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(jumlah)
        .thread_name(|indeks| format!("uniconvert-cpu-{indeks}"))
        // Prioritas di bawah normal agar komputer tetap responsif (PRD 8.3).
        .start_handler(|_| {
            if !thread_priority::below_normal_this_thread() {
                tracing::warn!("prioritas thread CPU tidak bisa diturunkan");
            }
        })
        .build()
        .map_err(|error| ConvertError::Internal {
            reason: format!("pool CPU tidak bisa dibuat: {error}"),
        })?;

    // Bila thread lain menang balapan, pool yang sudah ada yang dipakai.
    if POOL.set(Arc::new(pool)).is_err() {
        tracing::debug!("pool CPU sudah dibuat oleh pemanggil lain");
    }
    Ok(())
}

/// Pool CPU yang aktif; dibuat dengan jumlah thread bawaan bila belum ada.
fn pool() -> Result<Arc<ThreadPool>> {
    if let Some(pool) = POOL.get() {
        return Ok(Arc::clone(pool));
    }
    init_pool(default_threads())?;
    POOL.get()
        .map(Arc::clone)
        .ok_or_else(|| ConvertError::Internal {
            reason: "pool CPU tidak tersedia".to_string(),
        })
}

/// Menjalankan pekerjaan CPU murni di pool rayon dan menunggu hasilnya.
///
/// Menggantikan `tokio::task::spawn_blocking` untuk pekerjaan CPU: thread yang
/// dipakai terbatas dan berprioritas rendah.
///
/// Panic di dalam `kerja` **ditangkap di sini**. Ini wajib: rayon menghentikan
/// seluruh proses bila panic lolos ke worker-nya ("Rayon: detected unexpected
/// panic; aborting"), sedangkan PRD 6.7 mengharuskan satu job gagal tidak
/// menjatuhkan aplikasi. Pemanggil menerima error dan job lain tetap berjalan.
pub async fn run_cpu<F, T>(kerja: F) -> Result<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let pool = pool()?;
    let (pengirim, penerima) = oneshot::channel();
    pool.spawn(move || {
        let hasil = std::panic::catch_unwind(std::panic::AssertUnwindSafe(kerja));
        match hasil {
            // Penerima boleh sudah hilang (job dibatalkan); abaikan.
            Ok(nilai) => {
                let _ = pengirim.send(nilai);
            }
            Err(_) => {
                tracing::error!("pekerjaan CPU panic; hasil dibuang, proses tetap hidup");
            }
        }
    });

    penerima.await.map_err(|_| ConvertError::Internal {
        reason: "pekerjaan CPU berhenti sebelum selesai (panic di worker)".to_string(),
    })
}

/// Jumlah thread pada pool aktif (0 bila pool belum dibuat).
pub fn thread_count() -> usize {
    POOL.get().map_or(0, |pool| pool.current_num_threads())
}

#[cfg(test)]
mod tests {
    use super::{default_threads, init_pool, physical_cores, run_cpu, thread_count, MAX_THREADS};

    #[tokio::test]
    async fn pekerjaan_cpu_mengembalikan_hasil() {
        init_pool(2).expect("pool dibuat");
        let hasil = run_cpu(|| (1..=10).sum::<u32>()).await.expect("hasil CPU");
        assert_eq!(hasil, 55);
    }

    #[tokio::test]
    async fn panic_di_worker_menjadi_error_bukan_menjatuhkan_proses() {
        init_pool(2).expect("pool dibuat");
        let hasil = run_cpu(|| -> u32 { panic!("gagal uji") }).await;
        assert!(hasil.is_err(), "panic harus berubah jadi error");
    }

    #[test]
    fn jumlah_bawaan_adalah_core_fisik_kurangi_satu() {
        let diharapkan = physical_cores().saturating_sub(1).max(1);
        assert_eq!(default_threads(), diharapkan);
        assert!(default_threads() >= 1);
    }

    #[test]
    fn jumlah_thread_dijepit_ke_batas_atas() {
        init_pool(0).expect("pool dibuat");
        let aktif = thread_count();
        assert!(aktif >= 1, "minimal satu thread");
        assert!(aktif <= MAX_THREADS);
    }
}

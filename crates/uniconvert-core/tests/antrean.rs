//! Tes antrean batch (PRD FR-04, FR-05, FR-09, 6.7, 8.3, bagian 11).
//!
//! Semua tes memakai `uji-konversi` (converter palsu) agar bisa memaksa
//! kegagalan, panic, dan kelambatan tanpa bergantung pada adapter nyata.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use uji_konversi::{kapabilitas_jpg_png, FakeConverter, Perilaku};
use uniconvert_core::{
    run_queue, FileExistsPolicy, JobState, QueueControl, QueueEvent, QueueItemRequest,
    QueueItemUpdate, QueueOutputSettings, QueueRequest, QueueSettings, QueueSummary, Registry,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Direktori kerja sementara yang membersihkan diri.
struct Uji {
    akar: PathBuf,
}

impl Uji {
    fn baru(label: &str) -> Self {
        let akar = std::env::temp_dir().join(format!(
            "uniconvert-antrean-{}-{}-{}",
            label,
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&akar).expect("buat folder uji");
        Self { akar }
    }

    fn jalur(&self) -> &Path {
        &self.akar
    }

    fn masukan(&self, nama: &str) -> String {
        let path = self.akar.join(nama);
        if let Some(induk) = path.parent() {
            std::fs::create_dir_all(induk).expect("buat folder masukan");
        }
        std::fs::write(&path, b"\xFF\xD8\xFF\xE0isi-uji").expect("tulis masukan");
        path.display().to_string()
    }

    fn folder_hasil(&self) -> PathBuf {
        let folder = self.akar.join("hasil");
        std::fs::create_dir_all(&folder).expect("buat folder hasil");
        folder
    }

    /// Berkas sementara UniConvert yang tertinggal (harus selalu kosong).
    fn sisa_sementara(&self) -> Vec<String> {
        let mut sisa = Vec::new();
        let mut tumpukan = vec![self.akar.clone()];
        while let Some(folder) = tumpukan.pop() {
            let Ok(entri) = std::fs::read_dir(&folder) else {
                continue;
            };
            for entri in entri.flatten() {
                let path = entri.path();
                if path.is_dir() {
                    tumpukan.push(path);
                } else if entri
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".uniconvert-")
                {
                    sisa.push(path.display().to_string());
                }
            }
        }
        sisa
    }
}

// Di Windows `set_readonly(false)` benar-benar membuka kunci berkas; di Unix
// tidak berpengaruh, dan tanpa ini folder uji tidak bisa dihapus.
#[allow(clippy::permissions_set_readonly_false)]
impl Drop for Uji {
    fn drop(&mut self) {
        // Berkas uji "terkunci" dibuat hanya-baca; buka kuncinya agar bisa dihapus.
        if let Ok(entri) = std::fs::read_dir(&self.akar) {
            for entri in entri.flatten() {
                if let Ok(meta) = entri.metadata() {
                    if meta.is_file() {
                        let mut izin = meta.permissions();
                        izin.set_readonly(false);
                        let _ = std::fs::set_permissions(entri.path(), izin);
                    }
                }
            }
        }
        if let Ok(entri) = std::fs::read_dir(self.akar.join("hasil")) {
            for entri in entri.flatten() {
                if let Ok(meta) = entri.metadata() {
                    if meta.is_file() {
                        let mut izin = meta.permissions();
                        izin.set_readonly(false);
                        let _ = std::fs::set_permissions(entri.path(), izin);
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&self.akar);
    }
}

fn registry(converter: Arc<FakeConverter>) -> Arc<Registry> {
    let mut registry = Registry::new();
    registry.register(converter);
    Arc::new(registry)
}

fn items(masukan: &[String]) -> Vec<QueueItemRequest> {
    masukan
        .iter()
        .map(|input| QueueItemRequest {
            input: input.clone(),
            target: uniconvert_core::Format::Png,
        })
        .collect()
}

fn permintaan(
    masukan: &[String],
    folder: &Path,
    on_exists: FileExistsPolicy,
    parallelism: usize,
) -> QueueRequest {
    QueueRequest {
        id: "antrean-uji".to_string(),
        items: items(masukan),
        settings: QueueSettings {
            parallelism,
            output: QueueOutputSettings {
                dir: folder.display().to_string(),
                name_pattern: uniconvert_core::POLA_BAWAAN.to_string(),
                on_exists,
            },
        },
    }
}

/// Menjalankan antrean dan mengumpulkan seluruh event.
async fn jalankan(
    registry: Arc<Registry>,
    request: QueueRequest,
    control: QueueControl,
) -> (QueueSummary, Vec<QueueItemUpdate>) {
    let (pengirim, mut penerima) = tokio::sync::mpsc::unbounded_channel();
    let ringkasan = run_queue(registry, request, control, pengirim).await;

    let mut update = Vec::new();
    while let Ok(event) = penerima.try_recv() {
        if let QueueEvent::Item(item) = event {
            update.push(item);
        }
    }
    (ringkasan, update)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn batch_campuran_berhasil_tanpa_berkas_sementara() {
    let uji = Uji::baru("campuran");
    let folder = uji.folder_hasil();
    let masukan: Vec<String> = (0..6)
        .map(|i| uji.masukan(&format!("foto-{i}.jpg")))
        .chain((0..6).map(|i| uji.masukan(&format!("dokumen-{i}.jpg"))))
        .collect();

    let converter = Arc::new(FakeConverter::baru(kapabilitas_jpg_png()));
    let (ringkasan, update) = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Rename, 3),
        QueueControl::new(),
    )
    .await;

    assert_eq!(ringkasan.total, 12);
    assert_eq!(ringkasan.done, 12, "semua berkas harus berhasil");
    assert_eq!(ringkasan.failed, 0);
    assert!(ringkasan.all_succeeded());

    for i in 0..6 {
        assert!(folder.join(format!("foto-{i}.png")).is_file());
        assert!(folder.join(format!("dokumen-{i}.png")).is_file());
    }

    assert!(
        uji.sisa_sementara().is_empty(),
        "tidak boleh ada berkas sementara: {:?}",
        uji.sisa_sementara()
    );
    assert_eq!(
        update.iter().filter(|u| u.state == JobState::Done).count(),
        12
    );
    assert!(
        update.iter().any(|u| u.percent > 0.0 && u.percent < 100.0),
        "harus ada progres antara, bukan hanya 0 dan 100"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn paralelisme_dibatasi_sesuai_pengaturan() {
    let uji = Uji::baru("paralel");
    let folder = uji.folder_hasil();
    let masukan: Vec<String> = (0..8)
        .map(|i| uji.masukan(&format!("lambat-{i}.jpg")))
        .collect();

    let converter =
        Arc::new(FakeConverter::baru(kapabilitas_jpg_png()).dengan_bawaan(Perilaku::Lambat(30)));
    let ringkasan = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Rename, 2),
        QueueControl::new(),
    )
    .await
    .0;

    assert_eq!(ringkasan.done, 8);
    assert!(
        converter.puncak_bersamaan() <= 2,
        "paling banyak 2 job bersamaan, terukur {}",
        converter.puncak_bersamaan()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pembatalan_di_tengah_antrean_menghentikan_sisanya() {
    let uji = Uji::baru("batal");
    let folder = uji.folder_hasil();
    let masukan: Vec<String> = (0..10)
        .map(|i| uji.masukan(&format!("lambat-{i}.jpg")))
        .collect();

    let converter =
        Arc::new(FakeConverter::baru(kapabilitas_jpg_png()).dengan_bawaan(Perilaku::Lambat(80)));
    let control = QueueControl::new();

    let (pengirim, _penerima) = tokio::sync::mpsc::unbounded_channel();
    let tugas = tokio::spawn(run_queue(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Rename, 1),
        control.clone(),
        pengirim,
    ));

    // Biarkan satu-dua berkas berjalan, lalu batalkan.
    tokio::time::sleep(Duration::from_millis(120)).await;
    control.cancel();

    let ringkasan = tugas.await.expect("antrean selesai");
    assert!(ringkasan.cancelled > 0, "harus ada item yang dibatalkan");
    assert_eq!(
        ringkasan.done + ringkasan.cancelled + ringkasan.failed,
        ringkasan.total,
        "setiap item harus punya status akhir"
    );
    assert!(
        ringkasan.done < ringkasan.total,
        "pembatalan harus benar-benar menghentikan pekerjaan"
    );
    assert!(
        uji.sisa_sementara().is_empty(),
        "pembatalan tidak boleh meninggalkan berkas sementara"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn jeda_menahan_berkas_berikutnya_lalu_lanjut() {
    let uji = Uji::baru("jeda");
    let folder = uji.folder_hasil();
    let masukan: Vec<String> = (0..6)
        .map(|i| uji.masukan(&format!("lambat-{i}.jpg")))
        .collect();

    let converter =
        Arc::new(FakeConverter::baru(kapabilitas_jpg_png()).dengan_bawaan(Perilaku::Lambat(60)));
    let control = QueueControl::new();
    control.pause();

    let (pengirim, _penerima) = tokio::sync::mpsc::unbounded_channel();
    let tugas = tokio::spawn(run_queue(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Rename, 1),
        control.clone(),
        pengirim,
    ));

    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(
        converter.jumlah_diproses(),
        0,
        "saat jeda tidak boleh ada pekerjaan baru"
    );

    control.resume();
    let ringkasan = tugas.await.expect("antrean selesai");
    assert_eq!(ringkasan.done, 6, "setelah lanjut semua harus selesai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn kegagalan_atau_panic_satu_berkas_tidak_menghentikan_antrean() {
    let uji = Uji::baru("isolasi");
    let folder = uji.folder_hasil();
    let masukan: Vec<String> = (0..3)
        .map(|i| uji.masukan(&format!("baik-{i}.jpg")))
        .chain(std::iter::once(uji.masukan("rusak-satu.jpg")))
        .chain(std::iter::once(uji.masukan("panik-satu.jpg")))
        .chain((0..3).map(|i| uji.masukan(&format!("baik-lagi-{i}.jpg"))))
        .collect();

    let converter = Arc::new(
        FakeConverter::baru(kapabilitas_jpg_png())
            .dengan_aturan("rusak-", Perilaku::Gagal)
            .dengan_aturan("panik-", Perilaku::Panic),
    );

    let (ringkasan, update) = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Rename, 2),
        QueueControl::new(),
    )
    .await;

    assert_eq!(ringkasan.total, 8);
    assert_eq!(ringkasan.done, 6, "berkas sehat tetap diproses");
    assert_eq!(ringkasan.failed, 2);

    let rusak = update
        .iter()
        .rev()
        .find(|u| u.input.contains("rusak-") && u.state.is_final())
        .expect("ada kabar akhir untuk berkas rusak");
    assert_eq!(rusak.state, JobState::Failed);
    assert_eq!(rusak.code.as_deref(), Some("decode_failed"));

    let panik = update
        .iter()
        .rev()
        .find(|u| u.input.contains("panik-") && u.state.is_final())
        .expect("ada kabar akhir untuk berkas panic");
    assert_eq!(panik.state, JobState::Failed);
    assert_eq!(panik.code.as_deref(), Some("internal_error"));
    assert!(
        panik.message.contains("kesalahan internal"),
        "pesan panic harus ramah pengguna: {}",
        panik.message
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn folder_tujuan_tidak_bisa_ditulis_dilaporkan_per_berkas() {
    let uji = Uji::baru("folder-salah");
    let masukan: Vec<String> = (0..3)
        .map(|i| uji.masukan(&format!("foto-{i}.jpg")))
        .collect();

    // Folder tujuan menunjuk ke sebuah berkas, bukan folder.
    let bukan_folder = uji.masukan("bukan-folder.txt");
    let converter = Arc::new(FakeConverter::baru(kapabilitas_jpg_png()));
    let (ringkasan, update) = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(
            &masukan,
            Path::new(&bukan_folder),
            FileExistsPolicy::Rename,
            2,
        ),
        QueueControl::new(),
    )
    .await;

    assert_eq!(ringkasan.failed, 3);
    assert_eq!(ringkasan.done, 0);
    assert!(
        update
            .iter()
            .all(|u| u.code.as_deref() == Some("output_dir_unavailable")),
        "semua item harus melaporkan folder tujuan tidak tersedia"
    );
    assert_eq!(
        converter.jumlah_diproses(),
        0,
        "tidak ada konversi dijalankan"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn disk_penuh_menjadi_error_io_dan_tanpa_berkas_setengah() {
    let uji = Uji::baru("disk-penuh");
    let folder = uji.folder_hasil();
    let masukan: Vec<String> = (0..3)
        .map(|i| uji.masukan(&format!("penuh-{i}.jpg")))
        .collect();

    let converter =
        Arc::new(FakeConverter::baru(kapabilitas_jpg_png()).dengan_bawaan(Perilaku::DiskPenuh));
    let (ringkasan, update) = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Rename, 2),
        QueueControl::new(),
    )
    .await;

    assert_eq!(ringkasan.failed, 3);
    let akhir: Vec<&QueueItemUpdate> = update.iter().filter(|u| u.state.is_final()).collect();
    assert_eq!(akhir.len(), 3, "setiap item harus punya satu kabar akhir");
    assert!(
        akhir.iter().all(|u| u.code.as_deref() == Some("io_error")),
        "kode kesalahan harus io_error: {:?}",
        akhir.iter().map(|u| u.code.clone()).collect::<Vec<_>>()
    );
    assert_eq!(
        std::fs::read_dir(&folder)
            .expect("baca folder hasil")
            .count(),
        0,
        "tidak boleh ada berkas hasil setengah jadi"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tulisan_gagal_di_tengah_tidak_meninggalkan_berkas() {
    let uji = Uji::baru("tulis-gagal");
    let folder = uji.folder_hasil();
    let masukan: Vec<String> = (0..2)
        .map(|i| uji.masukan(&format!("setengah-{i}.jpg")))
        .collect();

    let converter = Arc::new(
        FakeConverter::baru(kapabilitas_jpg_png()).dengan_bawaan(Perilaku::TulisLaluGagal),
    );
    let ringkasan = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Rename, 2),
        QueueControl::new(),
    )
    .await
    .0;

    assert_eq!(ringkasan.failed, 2);
    assert_eq!(std::fs::read_dir(&folder).expect("baca folder").count(), 0);
    assert!(uji.sisa_sementara().is_empty());
}

#[allow(clippy::permissions_set_readonly_false)] // mengunci berkas hanya berlaku di Windows
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn berkas_tujuan_terkunci_gagal_tanpa_menjatuhkan_antrean() {
    let uji = Uji::baru("terkunci");
    let folder = uji.folder_hasil();
    let masukan: Vec<String> = (0..3)
        .map(|i| uji.masukan(&format!("kunci-{i}.jpg")))
        .collect();

    // Berkas hasil pertama dibuat hanya-baca sehingga tidak bisa ditimpa.
    let terkunci = folder.join("kunci-0.png");
    std::fs::write(&terkunci, b"lama").expect("tulis berkas terkunci");
    let mut izin = std::fs::metadata(&terkunci)
        .expect("metadata terkunci")
        .permissions();
    izin.set_readonly(true);
    std::fs::set_permissions(&terkunci, izin).expect("kunci berkas");

    let converter = Arc::new(FakeConverter::baru(kapabilitas_jpg_png()));
    let (ringkasan, update) = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Overwrite, 1),
        QueueControl::new(),
    )
    .await;

    assert_eq!(ringkasan.failed, 1, "hanya berkas terkunci yang gagal");
    assert_eq!(ringkasan.done, 2, "berkas lain tetap selesai");
    let gagal = update
        .iter()
        .find(|u| u.state == JobState::Failed)
        .expect("ada kabar gagal");
    assert_eq!(gagal.code.as_deref(), Some("io_error"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn kebijakan_lewati_dan_ganti_nama_dihormati() {
    let uji = Uji::baru("kebijakan");
    let folder = uji.folder_hasil();
    let masukan = vec![uji.masukan("foto.jpg")];

    let lama = folder.join("foto.png");
    std::fs::write(&lama, b"isi-lama").expect("tulis berkas lama");

    let converter = Arc::new(FakeConverter::baru(kapabilitas_jpg_png()));

    // 1. Lewati: berkas lama tidak disentuh dan item berstatus skipped.
    let (lewati, update) = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Skip, 1),
        QueueControl::new(),
    )
    .await;
    assert_eq!(lewati.skipped, 1);
    assert_eq!(lewati.done, 0);
    assert_eq!(
        std::fs::read(&lama).expect("baca berkas lama"),
        b"isi-lama",
        "kebijakan lewati tidak boleh menimpa"
    );
    assert_eq!(update[0].state, JobState::Skipped);

    // 2. Ganti nama: hasil baru memakai nama berurutan.
    let (ganti, _) = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Rename, 1),
        QueueControl::new(),
    )
    .await;
    assert_eq!(ganti.done, 1);
    assert!(folder.join("foto (2).png").is_file());

    // 3. Timpa: berkas lama diganti isi baru.
    let (timpa, _) = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Overwrite, 1),
        QueueControl::new(),
    )
    .await;
    assert_eq!(timpa.done, 1);
    assert_eq!(
        std::fs::read(&lama).expect("baca berkas hasil"),
        b"hasil-uji"
    );
}

#[test]
fn permintaan_kosong_dan_terlalu_banyak_ditolak() {
    let kosong = QueueRequest {
        id: "kosong".to_string(),
        items: Vec::new(),
        settings: QueueSettings::default(),
    };
    assert!(kosong.validate().is_err());

    let kebanyakan = QueueRequest {
        id: "banyak".to_string(),
        items: (0..=uniconvert_core::MAX_ITEMS)
            .map(|i| QueueItemRequest {
                input: format!("foto-{i}.jpg"),
                target: uniconvert_core::Format::Png,
            })
            .collect(),
        settings: QueueSettings::default(),
    };
    let error = kebanyakan.validate().expect_err("harus ditolak");
    assert_eq!(error.code(), "limit_exceeded");
}

#[test]
fn jumlah_pekerja_default_dan_batas_atas() {
    let bawaan = QueueSettings::default();
    assert_eq!(bawaan.parallelism, 0);
    assert_eq!(
        bawaan.worker_count(),
        uniconvert_core::default_threads(),
        "0 berarti otomatis: core fisik - 1"
    );

    let kebanyakan = QueueSettings {
        parallelism: 10_000,
        ..QueueSettings::default()
    };
    assert_eq!(kebanyakan.worker_count(), uniconvert_core::MAX_PARALLEL);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nama_unicode_dan_path_panjang_didukung() {
    let uji = Uji::baru("unicode");
    let folder = uji.folder_hasil();

    // Nama Unicode (Jepang, Sirilik, aksen, emoji) dan folder bertingkat
    // sehingga jalur total melewati batas 260 karakter Windows.
    let mut dalam = uji.jalur().to_path_buf();
    for tingkat in 0..4 {
        dalam = dalam.join(format!("{}-{tingkat}", "folder-panjang".repeat(3)));
    }
    std::fs::create_dir_all(&dalam).expect("buat folder bertingkat");

    let nama_unicode = [
        "カフェ·写真.jpg",
        "скан-документ.jpg",
        "naïve café.jpg",
        "emoji😀foto.jpg",
    ];
    let mut masukan: Vec<String> = Vec::new();
    for nama in nama_unicode {
        let path = uji.jalur().join(nama);
        std::fs::write(&path, b"\xFF\xD8\xFF\xE0isi").expect("tulis berkas unicode");
        masukan.push(path.display().to_string());
    }

    let panjang = dalam.join(format!("{}.jpg", "nama-panjang".repeat(10)));
    assert!(
        panjang.display().to_string().len() > 260,
        "berkas uji harus melewati batas 260 karakter: {}",
        panjang.display().to_string().len()
    );
    std::fs::write(&panjang, b"\xFF\xD8\xFF\xE0isi").expect("tulis berkas path panjang");
    masukan.push(panjang.display().to_string());

    let converter = Arc::new(FakeConverter::baru(kapabilitas_jpg_png()));
    let (ringkasan, _) = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Rename, 2),
        QueueControl::new(),
    )
    .await;

    assert_eq!(ringkasan.done, 5, "semua nama harus bisa dikonversi");
    for nama in nama_unicode {
        let hasil = folder.join(nama.replace(".jpg", ".png"));
        assert!(hasil.is_file(), "hasil hilang untuk {nama}");
    }
    assert!(
        folder
            .join(format!("{}.png", "nama-panjang".repeat(10)))
            .is_file(),
        "hasil untuk jalur panjang harus tertulis"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn memori_puncak_antrean_seribu_berkas_tetap_terkendali() {
    let uji = Uji::baru("seribu");
    let folder = uji.folder_hasil();
    let masukan: Vec<String> = (0..1000)
        .map(|i| uji.masukan(&format!("kecil-{i:04}.jpg")))
        .collect();

    let converter = Arc::new(FakeConverter::baru(kapabilitas_jpg_png()));
    let sebelum = uji_konversi::memori_puncak_bytes().unwrap_or(0);

    let ringkasan = jalankan(
        registry(Arc::clone(&converter)),
        permintaan(&masukan, &folder, FileExistsPolicy::Rename, 0),
        QueueControl::new(),
    )
    .await
    .0;

    let sesudah = uji_konversi::memori_puncak_bytes().unwrap_or(0);
    let puncak_mb = sesudah as f64 / (1024.0 * 1024.0);

    assert_eq!(ringkasan.done, 1000);
    assert_eq!(ringkasan.failed, 0);
    assert!(
        uji.sisa_sementara().is_empty(),
        "tidak boleh ada berkas sementara tersisa"
    );
    println!(
        "antrean 1000 berkas: puncak memori {puncak_mb:.1} MB (sebelum {:.1} MB), durasi {} ms",
        sebelum as f64 / (1024.0 * 1024.0),
        ringkasan.duration_ms
    );
    assert!(
        sesudah < 300 * 1024 * 1024,
        "puncak memori harus di bawah 300 MB, terukur {puncak_mb:.1} MB"
    );
}

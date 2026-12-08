//! Tes ujung-ke-ujung antrean dengan adapter **nyata** (PRD Tahap 3: batch
//! campuran gambar dan PDF harus berjalan stabil).
//!
//! Skenario: tiga JPG dikonversi ke PNG (berhasil) dan dua PDF diminta menjadi
//! PNG (belum didukung). Antrean harus selesai, kegagalan PDF tidak
//! menghentikan gambar, dan tidak ada berkas sementara yang tertinggal.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use uniconvert_core::{
    run_queue, FileExistsPolicy, JobState, QueueControl, QueueEvent, QueueItemRequest,
    QueueOutputSettings, QueueRequest, QueueSettings, QueueSummary,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn folder_uji(label: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "uniconvert-campuran-{}-{}-{}",
        label,
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&folder).expect("buat folder uji");
    folder
}

fn salin(contoh: &Path, tujuan: &Path) {
    std::fs::copy(contoh, tujuan).expect("salin berkas contoh");
}

fn contoh(nama: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("tests")
        .join("samples")
        .join(nama)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn batch_campuran_gambar_dan_pdf_berjalan_stabil() {
    let akar = folder_uji("campuran");
    let hasil = akar.join("hasil");
    std::fs::create_dir_all(&hasil).expect("buat folder hasil");

    let jpeg = contoh("images/gradient-64x64.jpg");
    let pdf = contoh("pdf/normal-3-halaman.pdf");

    let mut masukan: Vec<String> = Vec::new();
    for urutan in 0..3 {
        let tujuan = akar.join(format!("gambar-{urutan}.jpg"));
        salin(&jpeg, &tujuan);
        masukan.push(tujuan.display().to_string());
    }
    for urutan in 0..2 {
        let tujuan = akar.join(format!("dokumen-{urutan}.pdf"));
        salin(&pdf, &tujuan);
        masukan.push(tujuan.display().to_string());
    }

    let request = QueueRequest {
        id: "campuran".to_string(),
        items: masukan
            .iter()
            .map(|input| QueueItemRequest {
                input: input.clone(),
                target: uniconvert_core::Format::Png,
            })
            .collect(),
        settings: QueueSettings {
            parallelism: 2,
            output: QueueOutputSettings {
                dir: hasil.display().to_string(),
                name_pattern: uniconvert_core::POLA_BAWAAN.to_string(),
                on_exists: FileExistsPolicy::Rename,
            },
        },
    };

    let (pengirim, mut penerima) = tokio::sync::mpsc::unbounded_channel();
    let ringkasan: QueueSummary = run_queue(
        Arc::new(uniconvert::build_registry()),
        request,
        QueueControl::new(),
        pengirim,
    )
    .await;

    let mut status = Vec::new();
    while let Ok(event) = penerima.try_recv() {
        if let QueueEvent::Item(item) = event {
            status.push(item);
        }
    }

    assert_eq!(ringkasan.total, 5, "antrean selesai seluruhnya");
    assert_eq!(ringkasan.done, 3, "tiga JPG harus berhasil");
    assert_eq!(ringkasan.failed, 2, "dua PDF melaporkan belum didukung");

    for urutan in 0..3 {
        assert!(
            hasil.join(format!("gambar-{urutan}.png")).is_file(),
            "hasil gambar-{urutan}.png harus ada"
        );
    }

    let gagal: Vec<&uniconvert_core::QueueItemUpdate> = status
        .iter()
        .filter(|item| item.state == JobState::Failed)
        .collect();
    assert_eq!(gagal.len(), 2);
    for item in gagal {
        assert_eq!(
            item.code.as_deref(),
            Some("unsupported_conversion"),
            "pesan harus jelas: {}",
            item.message
        );
        assert!(item.message.contains("belum didukung"));
    }

    // Tidak ada berkas sementara yatim (PRD 8.1).
    let sisa: Vec<String> = std::fs::read_dir(&hasil)
        .expect("baca folder hasil")
        .filter_map(|entri| entri.ok())
        .map(|entri| entri.file_name().to_string_lossy().to_string())
        .filter(|nama| nama.starts_with(".uniconvert-"))
        .collect();
    assert!(sisa.is_empty(), "berkas sementara tertinggal: {sisa:?}");

    let _ = std::fs::remove_dir_all(&akar);
}

//! Pengukuran jalur penuh merge (lewat adapter + tulis berkas) untuk angka
//! waktu dan memori puncak. Tidak ikut gerbang CI karena bergantung perangkat.
//!
//! `cargo test -p adapter-pdf --release --test ukur_merge -- --ignored --nocapture`

use adapter_pdf::PdfAdapter;
use std::sync::Arc;
use std::time::Instant;
use uji_pdf::{pdf, Halaman, TempDir};
use uniconvert_core::{new_token, run_merge, ConvertJob, JobOp, ProgressSender, Registry};

const JUMLAH_BERKAS: usize = 10;
const HALAMAN_PER_BERKAS: usize = 10;
const ULANGAN: usize = 20;

#[tokio::test]
#[ignore = "pengukuran manual: waktu & memori bergantung perangkat"]
async fn ukur_merge_10_pdf_100_halaman() {
    let temp = TempDir::baru("ukur-merge");
    let masuk = temp.join("masuk");
    std::fs::create_dir_all(&masuk).expect("membuat folder masukan");
    let keluar = temp.join("keluar");
    std::fs::create_dir_all(&keluar).expect("membuat folder hasil");

    let mut inputs = Vec::new();
    for indeks in 0..JUMLAH_BERKAS {
        let isi = pdf(&[Halaman::a4(); HALAMAN_PER_BERKAS]);
        let path = uji_pdf::tulis(&masuk, &format!("berkas-{indeks}.pdf"), &isi);
        inputs.push(path.display().to_string());
    }

    let mut registry = Registry::new();
    registry.register(Arc::new(PdfAdapter::new()));

    let mut total_ms = 0u128;
    let mut ukuran_hasil = 0u64;

    for ulangan in 0..ULANGAN {
        let job = ConvertJob {
            id: format!("ukur-{ulangan}"),
            inputs: inputs.clone(),
            page_ranges: Vec::new(),
            op: JobOp::Merge {
                output_name: Some(format!("hasil-{ulangan}.pdf")),
            },
            output_dir: keluar.display().to_string(),
        };

        let mulai = Instant::now();
        let hasil = run_merge(&registry, &job, ProgressSender::silent(), new_token())
            .await
            .expect("penggabungan berhasil");
        let durasi = mulai.elapsed().as_millis();
        total_ms += durasi;
        ukuran_hasil = hasil.bytes_written;

        if ulangan == 0 {
            println!(
                "merge {} berkas x {} halaman: {} ms, hasil {} byte",
                JUMLAH_BERKAS, HALAMAN_PER_BERKAS, durasi, hasil.bytes_written
            );
        }
    }

    let rata = total_ms / ULANGAN.max(1) as u128;
    println!(
        "rata-rata {} ulangan: {} ms per merge (hasil {} byte)",
        ULANGAN, rata, ukuran_hasil
    );
    assert!(
        rata < 3_000,
        "target PRD Milestone 1 (<3000 ms) tidak tercapai: {rata} ms"
    );
}

/// Beban lebih besar (10 PDF x 50 halaman) agar pengukuran memori puncak
/// eksternal punya jendela waktu yang cukup panjang.
#[tokio::test]
#[ignore = "pengukuran manual: waktu & memori bergantung perangkat"]
async fn ukur_merge_besar() {
    let temp = TempDir::baru("ukur-merge-besar");
    let masuk = temp.join("masuk");
    std::fs::create_dir_all(&masuk).expect("membuat folder masukan");
    let keluar = temp.join("keluar");
    std::fs::create_dir_all(&keluar).expect("membuat folder hasil");

    let halaman_per_berkas = 50usize;
    let ulangan = 30usize;
    let mut inputs = Vec::new();
    for indeks in 0..JUMLAH_BERKAS {
        let halaman = vec![Halaman::a4(); halaman_per_berkas];
        let isi = pdf(&halaman);
        let path = uji_pdf::tulis(&masuk, &format!("besar-{indeks}.pdf"), &isi);
        inputs.push(path.display().to_string());
    }

    let mut registry = Registry::new();
    registry.register(Arc::new(PdfAdapter::new()));

    let mut total_ms = 0u128;
    let mut ukuran_hasil = 0u64;
    for putaran in 0..ulangan {
        let job = ConvertJob {
            id: format!("ukur-besar-{putaran}"),
            inputs: inputs.clone(),
            page_ranges: Vec::new(),
            op: JobOp::Merge {
                output_name: Some(format!("besar-{putaran}.pdf")),
            },
            output_dir: keluar.display().to_string(),
        };
        let mulai = Instant::now();
        let hasil = run_merge(&registry, &job, ProgressSender::silent(), new_token())
            .await
            .expect("penggabungan berhasil");
        total_ms += mulai.elapsed().as_millis();
        ukuran_hasil = hasil.bytes_written;
    }

    let rata = total_ms / ulangan as u128;
    println!(
        "beban besar ({JUMLAH_BERKAS} x {halaman_per_berkas} halaman): {rata} ms rata-rata dari {ulangan} ulangan, hasil {ukuran_hasil} byte"
    );
    assert!(rata < 3_000, "target PRD tidak tercapai: {rata} ms");
}

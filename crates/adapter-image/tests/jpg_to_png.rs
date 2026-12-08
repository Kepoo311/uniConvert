//! Tes integrasi jalur JPG → PNG memakai berkas nyata di `tests/samples/images/`.
//!
//! Sengaja memakai korpus berkas (bukan data di dalam kode) agar tes mendekati
//! pemakaian nyata dan siap ditambah sampel setiap kali ada bug (PRD 9.3).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use adapter_image::ImageAdapter;
use uniconvert_core::{
    new_token, run_convert, Capability, ConvertError, ConvertJob, Converter, Format, JobOp,
    ProgressSender, Registry,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "uniconvert-it-{}-{}-{}",
            label,
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("buat direktori sementara");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn korpus(nama: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/samples/images")
        .join(nama)
}

fn registry_adapter_gambar() -> Registry {
    let mut registry = Registry::new();
    let adapter = ImageAdapter::shared();
    assert_eq!(
        adapter.capabilities(),
        vec![Capability::new(Format::Jpg, Format::Png)],
        "capability Tahap 1 hanya JPG → PNG"
    );
    registry.register(adapter);
    registry
}

fn job(masukan: &Path, tujuan: &Path) -> ConvertJob {
    ConvertJob {
        id: "tes-integrasi".to_string(),
        inputs: vec![masukan.display().to_string()],
        page_ranges: Vec::new(),
        op: JobOp::Convert {
            target: Format::Png,
            output_name: None,
        },
        output_dir: tujuan.display().to_string(),
    }
}

#[tokio::test]
async fn jpg_ke_png_menghasilkan_png_sah_dan_berkas_asli_tidak_berubah() {
    let masukan = korpus("gradient-64x64.jpg");
    assert!(masukan.is_file(), "sampel korpus harus ada: {masukan:?}");
    let sebelum = std::fs::read(&masukan).expect("baca berkas masukan");

    let temp = TempDir::new("konversi");
    let output = run_convert(
        &registry_adapter_gambar(),
        &job(&masukan, temp.path()),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect("konversi JPG → PNG berhasil");

    let jalur_hasil = PathBuf::from(&output.output_path);
    assert_eq!(
        jalur_hasil.file_name().and_then(|n| n.to_str()),
        Some("gradient-64x64.png")
    );

    let isi_hasil = std::fs::read(&jalur_hasil).expect("baca hasil");
    assert_eq!(
        &isi_hasil[..8],
        b"\x89PNG\r\n\x1a\n",
        "harus berkas PNG sah"
    );
    assert_eq!(
        u64::try_from(isi_hasil.len()).expect("panjang muat u64"),
        output.bytes_written
    );

    // Dimensi harus tetap sama seperti masukan (dekode ulang, oracle independen).
    let gambar = image::ImageReader::open(&jalur_hasil)
        .expect("buka hasil")
        .with_guessed_format()
        .expect("kenali format hasil")
        .decode()
        .expect("dekode hasil");
    assert_eq!((gambar.width(), gambar.height()), (64, 64));

    // Berkas masukan tidak boleh tersentuh (PRD bagian 10).
    let sesudah = std::fs::read(&masukan).expect("baca berkas masukan lagi");
    assert_eq!(sebelum, sesudah, "berkas asli tidak boleh berubah");
}

#[tokio::test]
async fn berkas_rusak_menghasilkan_error_jelas_dan_tidak_menulis_hasil() {
    let masukan = korpus("rusak-bukan-jpeg.jpg");
    assert!(masukan.is_file(), "sampel korpus harus ada: {masukan:?}");

    let temp = TempDir::new("rusak");
    let hasil = run_convert(
        &registry_adapter_gambar(),
        &job(&masukan, temp.path()),
        ProgressSender::silent(),
        new_token(),
    )
    .await;

    match hasil {
        Err(ConvertError::DecodeFailed { .. }) => {}
        lain => panic!("harus DecodeFailed, dapat: {lain:?}"),
    }

    let sisa: Vec<_> = std::fs::read_dir(temp.path())
        .expect("baca direktori sementara")
        .filter_map(|entry| entry.ok())
        .collect();
    assert!(
        sisa.is_empty(),
        "tidak boleh ada berkas sisa setelah kegagalan: {sisa:?}"
    );
}

#[tokio::test]
async fn png_masukan_ditolak_karena_belum_ada_capability_nya() {
    let masukan = korpus("gradient-64x64.png");
    assert!(masukan.is_file(), "sampel korpus harus ada: {masukan:?}");

    let temp = TempDir::new("png-masukan");
    let hasil = run_convert(
        &registry_adapter_gambar(),
        &job(&masukan, temp.path()),
        ProgressSender::silent(),
        new_token(),
    )
    .await;

    assert!(
        matches!(
            hasil,
            Err(ConvertError::UnsupportedConversion {
                from: Format::Png,
                to: Format::Png
            })
        ),
        "PNG → PNG belum didukung pada Tahap 1: {hasil:?}"
    );
}

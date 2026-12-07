//! Uji integrasi merge PDF lewat pipeline core, memakai berkas sampel asli
//! di `tests/samples/pdf/` dan oracle independen qpdf bila tersedia.

use adapter_pdf::PdfAdapter;
use lopdf::Document;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use uniconvert_core::{
    new_token, run_merge, ConvertError, ConvertJob, JobOp, ProgressSender, Registry,
};

fn sampel(nama: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/samples/pdf")
        .join(nama)
}

fn sampel_gambar(nama: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/samples/images")
        .join(nama)
}

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.register(Arc::new(PdfAdapter::new()));
    registry
}

fn job(inputs: &[&Path], tujuan: &Path, nama: Option<&str>, rentang: Vec<&str>) -> ConvertJob {
    ConvertJob {
        id: "uji-merge".to_string(),
        inputs: inputs
            .iter()
            .map(|path| path.display().to_string())
            .collect(),
        page_ranges: rentang.iter().map(|item| (*item).to_string()).collect(),
        op: JobOp::Merge {
            output_name: nama.map(str::to_string),
        },
        output_dir: tujuan.display().to_string(),
    }
}

/// Letak qpdf: PATH lebih dulu, lalu lokasi pemasangan resmi Windows.
fn cari_qpdf() -> Option<PathBuf> {
    if Command::new("qpdf").arg("--version").output().is_ok() {
        return Some(PathBuf::from("qpdf"));
    }
    let kandidat = PathBuf::from(r"C:\Program Files\qpdf\bin\qpdf.exe");
    kandidat.is_file().then_some(kandidat)
}

/// Menjalankan oracle eksternal `qpdf --check`.
///
/// Mengembalikan `None` bila qpdf tidak terpasang (tes tidak boleh gagal
/// hanya karena alat bantu ini tidak ada).
fn qpdf_check(path: &Path) -> Option<Result<(), String>> {
    let qpdf = cari_qpdf()?;
    let keluaran = Command::new(qpdf).arg("--check").arg(path).output();
    match keluaran {
        Ok(hasil) => {
            let teks = format!(
                "{}{}",
                String::from_utf8_lossy(&hasil.stdout),
                String::from_utf8_lossy(&hasil.stderr)
            );
            if hasil.status.success() {
                println!("qpdf --check lolos untuk {}", path.display());
                println!("{teks}");
                Some(Ok(()))
            } else {
                Some(Err(teks))
            }
        }
        Err(error) => Some(Err(format!("qpdf gagal dijalankan: {error}"))),
    }
}

/// Validasi cadangan tanpa qpdf: muat ulang hasil dan periksa strukturnya.
fn validasi_internal(path: &Path, halaman_diharapkan: u32) -> Result<(), String> {
    let dokumen = Document::load(path).map_err(|error| format!("gagal memuat: {error}"))?;

    let katalog_id = dokumen
        .trailer
        .get(b"Root")
        .and_then(lopdf::Object::as_reference)
        .map_err(|error| format!("trailer tanpa /Root: {error}"))?;
    let katalog = dokumen
        .get_dictionary(katalog_id)
        .map_err(|error| format!("katalog rusak: {error}"))?;
    let pohon_id = katalog
        .get(b"Pages")
        .and_then(lopdf::Object::as_reference)
        .map_err(|error| format!("katalog tanpa /Pages: {error}"))?;
    let pohon = dokumen
        .get_dictionary(pohon_id)
        .map_err(|error| format!("pohon halaman rusak: {error}"))?;
    let jumlah = pohon
        .get(b"Count")
        .and_then(lopdf::Object::as_i64)
        .map_err(|error| format!("pohon tanpa /Count: {error}"))?;

    if jumlah != i64::from(halaman_diharapkan) {
        return Err(format!(
            "/Count {jumlah} tidak sama dengan {halaman_diharapkan}"
        ));
    }
    let halaman = dokumen.get_pages();
    if halaman.len() != usize::try_from(halaman_diharapkan).unwrap_or(usize::MAX) {
        return Err(format!("jumlah halaman {} tak sesuai", halaman.len()));
    }

    for nomor in 1..=halaman_diharapkan {
        let isi = dokumen
            .extract_text(&[nomor])
            .map_err(|error| format!("halaman {nomor} tidak bisa dibaca: {error}"))?;
        if isi.trim().is_empty() {
            return Err(format!("halaman {nomor} tanpa isi"));
        }
    }
    Ok(())
}

#[tokio::test]
async fn merge_dua_sampel_menghasilkan_pdf_sah() {
    let temp = uji_pdf::TempDir::baru("integrasi-dasar");
    let a = sampel("normal-3-halaman.pdf");
    let b = sampel("nama berkas ünïcode dan spasi.pdf");

    let hasil = run_merge(
        &registry(),
        &job(&[&a, &b], temp.path(), Some("gabungan-uji.pdf"), vec![]),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect("penggabungan lewat pipeline berhasil");

    let output = PathBuf::from(&hasil.output_path);
    assert!(output.is_file(), "berkas hasil harus ada");
    assert_eq!(
        output.file_name().and_then(|nama| nama.to_str()),
        Some("gabungan-uji.pdf")
    );

    match qpdf_check(&output) {
        Some(Ok(())) => println!("oracle qpdf --check: lolos"),
        Some(Err(pesan)) => panic!("qpdf menolak hasil: {pesan}"),
        None => {
            println!("oracle qpdf tidak tersedia, memakai validasi internal");
            validasi_internal(&output, 6).expect("validasi internal");
        }
    }
    validasi_internal(&output, 6).expect("struktur hasil");
}

fn kotak_halaman(dokumen: &Document, nomor: u32) -> (f32, f32) {
    let id = *dokumen.get_pages().get(&nomor).expect("halaman ada");
    let halaman = dokumen.get_dictionary(id).expect("dict halaman");
    let kotak = halaman
        .get(b"MediaBox")
        .and_then(lopdf::Object::as_array)
        .expect("MediaBox");
    let angka = |indeks: usize| -> f32 {
        match &kotak[indeks] {
            lopdf::Object::Integer(nilai) => *nilai as f32,
            lopdf::Object::Real(nilai) => *nilai as f32,
            lain => panic!("nilai MediaBox tak terduga: {lain:?}"),
        }
    };
    (angka(2), angka(3))
}

fn rotasi_halaman(dokumen: &Document, nomor: u32) -> i64 {
    let id = *dokumen.get_pages().get(&nomor).expect("halaman ada");
    dokumen
        .get_dictionary(id)
        .expect("dict halaman")
        .get(b"Rotate")
        .and_then(lopdf::Object::as_i64)
        .unwrap_or(0)
}

#[tokio::test]
async fn urutan_ukuran_dan_rotasi_terjaga() {
    let temp = uji_pdf::TempDir::baru("integrasi-urutan");
    let a = sampel("normal-3-halaman.pdf");
    let b = sampel("ukuran-berbeda.pdf");
    let c = sampel("rotasi-90-270.pdf");

    let hasil = run_merge(
        &registry(),
        &job(&[&a, &b, &c], temp.path(), None, vec![]),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect("penggabungan berhasil");

    assert_eq!(
        PathBuf::from(&hasil.output_path)
            .file_name()
            .and_then(|nama| nama.to_str()),
        Some("gabungan.pdf"),
        "nama bawaan dipakai bila tidak diisi"
    );

    let dokumen = Document::load(&hasil.output_path).expect("memuat hasil");
    assert_eq!(dokumen.get_pages().len(), 8);

    for nomor in 1..=4 {
        assert_eq!(
            kotak_halaman(&dokumen, nomor),
            (595.0, 842.0),
            "A4 dari berkas pertama"
        );
    }
    assert_eq!(kotak_halaman(&dokumen, 5), (612.0, 792.0));
    assert_eq!(kotak_halaman(&dokumen, 6), (200.0, 300.0));
    assert_eq!(rotasi_halaman(&dokumen, 7), 90);
    assert_eq!(rotasi_halaman(&dokumen, 8), 270);

    if let Some(Err(pesan)) = qpdf_check(Path::new(&hasil.output_path)) {
        panic!("qpdf menolak hasil: {pesan}");
    }
}

#[tokio::test]
async fn berkas_masukan_tidak_berubah() {
    let temp = uji_pdf::TempDir::baru("integrasi-utuh");
    let a = sampel("normal-3-halaman.pdf");
    let b = sampel("banyak-halaman-10.pdf");
    let sebelum_a = std::fs::read(&a).expect("baca berkas masukan");
    let sebelum_b = std::fs::read(&b).expect("baca berkas masukan");

    run_merge(
        &registry(),
        &job(&[&a, &b], temp.path(), None, vec!["", "2-4"]),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect("penggabungan berhasil");

    assert_eq!(std::fs::read(&a).expect("baca ulang"), sebelum_a);
    assert_eq!(std::fs::read(&b).expect("baca ulang"), sebelum_b);
}

#[tokio::test]
async fn rentang_halaman_dipakai_per_berkas() {
    let temp = uji_pdf::TempDir::baru("integrasi-rentang");
    let a = sampel("banyak-halaman-10.pdf");
    let b = sampel("normal-3-halaman.pdf");

    let hasil = run_merge(
        &registry(),
        &job(
            &[&a, &b],
            temp.path(),
            Some("pilihan.pdf"),
            vec!["1-2,9", "2"],
        ),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect("penggabungan berhasil");

    let dokumen = Document::load(&hasil.output_path).expect("memuat hasil");
    assert_eq!(dokumen.get_pages().len(), 4);
    let teks = dokumen.extract_text(&[3]).expect("teks halaman 3");
    assert!(teks.contains("Halaman 9"), "teks halaman 3: {teks}");
    let teks = dokumen.extract_text(&[4]).expect("teks halaman 4");
    assert!(teks.contains("Halaman 2"), "teks halaman 4: {teks}");
}

#[tokio::test]
async fn pdf_terenkripsi_ditolak_dengan_pesan_jelas() {
    let temp = uji_pdf::TempDir::baru("integrasi-enkripsi");
    let terkunci = sampel("terenkripsi.pdf");
    let biasa = sampel("normal-3-halaman.pdf");

    let error = run_merge(
        &registry(),
        &job(&[&terkunci, &biasa], temp.path(), None, vec![]),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect_err("harus gagal");

    assert_eq!(error.code(), "pdf_encrypted");
    assert!(error.to_string().contains("terenkripsi"), "pesan: {error}");
}

#[tokio::test]
async fn pdf_rusak_ditolak() {
    let temp = uji_pdf::TempDir::baru("integrasi-rusak");
    let rusak = sampel("rusak-bukan-pdf.pdf");
    let biasa = sampel("normal-3-halaman.pdf");

    let error = run_merge(
        &registry(),
        &job(&[&rusak, &biasa], temp.path(), None, vec![]),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect_err("harus gagal");

    assert_eq!(error.code(), "pdf_corrupt");
}

#[tokio::test]
async fn pdf_terpotong_ditolak_atau_dipulihkan() {
    let temp = uji_pdf::TempDir::baru("integrasi-terpotong");
    let terpotong = sampel("rusak-terpotong.pdf");
    let biasa = sampel("normal-3-halaman.pdf");

    let hasil = run_merge(
        &registry(),
        &job(&[&terpotong, &biasa], temp.path(), None, vec![]),
        ProgressSender::silent(),
        new_token(),
    )
    .await;

    match hasil {
        Ok(keluaran) => {
            let dokumen = Document::load(&keluaran.output_path).expect("memuat hasil");
            assert!(dokumen.get_pages().len() > 3);
        }
        Err(error) => assert_eq!(error.code(), "pdf_corrupt"),
    }
}

#[tokio::test]
async fn berkas_yang_sama_dua_kali_ditolak() {
    let temp = uji_pdf::TempDir::baru("integrasi-duplikat");
    let a = sampel("normal-3-halaman.pdf");

    let error = run_merge(
        &registry(),
        &job(&[&a, &a], temp.path(), None, vec![]),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect_err("harus gagal");

    assert_eq!(error.code(), "duplicate_input");
}

#[tokio::test]
async fn pdf_tanpa_halaman_ditolak() {
    let temp = uji_pdf::TempDir::baru("integrasi-tanpa-halaman");
    let kosong = sampel("tanpa-halaman.pdf");
    let biasa = sampel("normal-3-halaman.pdf");

    let error = run_merge(
        &registry(),
        &job(&[&kosong, &biasa], temp.path(), None, vec![]),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect_err("harus gagal");

    assert_eq!(error.code(), "empty_document");
}

#[tokio::test]
async fn hasil_tidak_boleh_menimpa_masukan() {
    let temp = uji_pdf::TempDir::baru("integrasi-timpa");
    let a = sampel("normal-3-halaman.pdf");
    let b = sampel("banyak-halaman-10.pdf");
    let direktori = a.parent().expect("folder sampel").to_path_buf();

    let error = run_merge(
        &registry(),
        &job(&[&a, &b], &direktori, Some("normal-3-halaman.pdf"), vec![]),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect_err("harus gagal");

    assert_eq!(error.code(), "output_overwrites_input");
    drop(temp);
}

#[tokio::test]
async fn gambar_digabung_menjadi_halaman_terakhir() {
    let temp = uji_pdf::TempDir::baru("integrasi-gambar");
    let dokumen_masuk = sampel("normal-3-halaman.pdf");
    let gambar = sampel_gambar("gradient-64x64.jpg");

    let hasil = run_merge(
        &registry(),
        &job(
            &[&dokumen_masuk, &gambar],
            temp.path(),
            Some("dengan-gambar.pdf"),
            vec![],
        ),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect("penggabungan berhasil");

    let dokumen = Document::load(&hasil.output_path).expect("memuat hasil");
    assert_eq!(dokumen.get_pages().len(), 4);
    assert_eq!(kotak_halaman(&dokumen, 4), (64.0, 64.0));

    if let Some(Err(pesan)) = qpdf_check(Path::new(&hasil.output_path)) {
        panic!("qpdf menolak hasil bergambar: {pesan}");
    }
}

#[tokio::test]
async fn format_yang_tidak_bisa_digabung_ditolak() {
    let temp = uji_pdf::TempDir::baru("integrasi-format");
    let a = sampel("normal-3-halaman.pdf");
    let teks = temp.join("catatan.txt");
    std::fs::write(&teks, b"halo").expect("menulis berkas teks");

    let error = run_merge(
        &registry(),
        &job(&[&a, &teks], temp.path(), None, vec![]),
        ProgressSender::silent(),
        new_token(),
    )
    .await
    .expect_err("harus gagal");

    assert!(
        matches!(error.code(), "unsupported_merge_input"),
        "kode: {}",
        error.code()
    );
    let _: ConvertError = error;
}

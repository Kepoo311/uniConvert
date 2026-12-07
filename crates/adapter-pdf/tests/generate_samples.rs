//! Generator berkas sampel PDF di `tests/samples/pdf`.
//!
//! Dijalankan manual, tidak termasuk gerbang CI:
//! `cargo test -p adapter-pdf --test generate_samples -- --ignored --nocapture`
//!
//! Sampel `terenkripsi.pdf` TIDAK dibuat di sini karena memerlukan alat
//! eksternal (qpdf). Perintahnya ada di `docs/STATUS.md`.

use std::path::PathBuf;
use uji_pdf::{pdf, pdf_banyak, pdf_tanpa_halaman, pdf_warisan, tulis, Halaman};

fn direktori_sampel() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/samples/pdf")
}

#[test]
#[ignore = "hanya untuk membuat ulang berkas sampel"]
fn buat_ulang_sampel() {
    let dir = direktori_sampel();
    std::fs::create_dir_all(&dir).expect("membuat folder sampel");
    let catat = |nama: &str, bytes: &[u8]| {
        let path = tulis(&dir, nama, bytes);
        println!("{} ({} byte)", path.display(), bytes.len());
    };

    catat("normal-3-halaman.pdf", &pdf(&[Halaman::a4(); 3]));
    catat("banyak-halaman-10.pdf", &pdf_banyak(10));
    catat(
        "ukuran-berbeda.pdf",
        &pdf(&[
            Halaman::a4(),
            Halaman::letter(),
            Halaman::baru(200.0, 300.0),
        ]),
    );
    catat(
        "rotasi-90-270.pdf",
        &pdf(&[
            Halaman::a4().dengan_rotasi(90),
            Halaman::a4().dengan_rotasi(270),
        ]),
    );
    catat(
        "warisan-atribut.pdf",
        &pdf_warisan(&[Halaman::a4().dengan_rotasi(180); 2]),
    );
    catat("tanpa-halaman.pdf", &pdf_tanpa_halaman());
    catat(
        "nama berkas ünïcode dan spasi.pdf",
        &pdf(&[Halaman::a4(); 3]),
    );

    let utuh = pdf(&[Halaman::a4(); 4]);
    let potong = &utuh[..utuh.len() / 2];
    catat("rusak-terpotong.pdf", potong);
    catat("rusak-bukan-pdf.pdf", b"%PDF-1.7\nini bukan pdf\n");
}

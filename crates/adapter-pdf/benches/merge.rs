//! Benchmark merge PDF (criterion).
//!
//! Target PRD Milestone 1: menggabungkan 10 PDF (total 100 halaman) di bawah
//! 3 detik. Jalankan dengan:
//! `cargo bench -p adapter-pdf --bench merge`
//!
//! Ukuran memori puncak diukur terpisah oleh `tests/ukur_merge.rs` agar angka
//! waktu di sini tidak tercemar.

use adapter_pdf::{gabungkan, Sumber};
use criterion::{criterion_group, criterion_main, Criterion};
use std::fs::File;
use std::hint::black_box;
use std::io::BufWriter;
use std::path::Path;
use uji_pdf::{pdf, Halaman, TempDir};
use uniconvert_core::new_token;

const JUMLAH_BERKAS: usize = 10;
const HALAMAN_PER_BERKAS: usize = 10;

fn siapkan(dir: &Path) -> Vec<Sumber> {
    (0..JUMLAH_BERKAS)
        .map(|indeks| {
            let isi = pdf(&[Halaman::a4(); HALAMAN_PER_BERKAS]);
            let path = uji_pdf::tulis(dir, &format!("berkas-{indeks}.pdf"), &isi);
            Sumber {
                path,
                rentang: String::new(),
            }
        })
        .collect()
}

fn bench_merge(c: &mut Criterion) {
    let temp = TempDir::baru("bench-merge");
    let sumber = siapkan(temp.path());
    let output = temp.join("hasil.pdf");

    let mut grup = c.benchmark_group("merge_pdf");
    grup.sample_size(20);
    grup.bench_function("10_pdf_100_halaman", |b| {
        b.iter(|| {
            let mut hasil =
                gabungkan(&sumber, &|_, _| {}, &new_token()).expect("penggabungan berhasil");
            let berkas = File::create(&output).expect("membuat berkas hasil");
            let mut buffered = BufWriter::new(berkas);
            hasil
                .dokumen
                .save_to(&mut buffered)
                .expect("menyimpan hasil");
            black_box(hasil.jumlah_halaman);
        })
    });
    grup.finish();
}

criterion_group!(grup_bench, bench_merge);
criterion_main!(grup_bench);

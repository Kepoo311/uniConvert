//! Tes properti penggabungan PDF (proptest): jumlah halaman hasil harus sama
//! dengan jumlah halaman terpilih, dan urutan berkas maupun urutan halaman
//! harus terjaga.
//!
//! Identitas berkas dikenali dari lebar `MediaBox` unik per berkas, sedangkan
//! nomor halaman dikenali dari teks "Halaman N" yang ditulis `uji-pdf`.

use adapter_pdf::{gabungkan, Sumber};
use lopdf::Document;
use proptest::prelude::*;
use std::path::Path;
use uji_pdf::{pdf, Halaman, TempDir};
use uniconvert_core::new_token;

#[derive(Debug, Clone)]
struct BerkasUji {
    halaman: u32,
    terpilih: Vec<u32>,
}

fn strategi_berkas() -> impl Strategy<Value = BerkasUji> {
    (1u32..=5).prop_flat_map(|halaman| {
        proptest::collection::vec(any::<bool>(), halaman as usize).prop_map(move |pilih| {
            let terpilih = pilih
                .iter()
                .enumerate()
                .filter(|(_, dipilih)| **dipilih)
                .map(|(indeks, _)| u32::try_from(indeks).unwrap_or(0) + 1)
                .collect::<Vec<u32>>();
            BerkasUji { halaman, terpilih }
        })
    })
}

fn rentang_teks(halaman: &[u32]) -> String {
    halaman
        .iter()
        .map(u32::to_string)
        .collect::<Vec<String>>()
        .join(",")
}

fn lebar_berkas(indeks: usize) -> f32 {
    300.0 + indeks as f32
}

fn lebar_halaman(dokumen: &Document, nomor: u32) -> f32 {
    let id = *dokumen.get_pages().get(&nomor).expect("halaman ada");
    let halaman = dokumen.get_dictionary(id).expect("dict halaman");
    let kotak = halaman
        .get(b"MediaBox")
        .and_then(lopdf::Object::as_array)
        .expect("MediaBox");
    match &kotak[2] {
        lopdf::Object::Integer(nilai) => *nilai as f32,
        lopdf::Object::Real(nilai) => *nilai as f32,
        lain => panic!("nilai MediaBox tak terduga: {lain:?}"),
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    #[test]
    fn jumlah_dan_urutan_halaman_hasil_terjaga(berkas in proptest::collection::vec(strategi_berkas(), 2..=4)) {
        let temp = TempDir::baru("properti-merge");
        let mut sumber: Vec<Sumber> = Vec::new();
        let mut harapan: Vec<(usize, u32)> = Vec::new();
        let mut total = 0u32;

        for (indeks, item) in berkas.iter().enumerate() {
            let halaman = vec![Halaman::baru(lebar_berkas(indeks), 500.0); item.halaman as usize];
            let path = uji_pdf::tulis(
                temp.path(),
                &format!("berkas-{indeks}.pdf"),
                &pdf(&halaman),
            );
            let terpilih = if item.terpilih.is_empty() {
                (1..=item.halaman).collect::<Vec<u32>>()
            } else {
                item.terpilih.clone()
            };
            for nomor in &terpilih {
                harapan.push((indeks, *nomor));
            }
            total += terpilih.len() as u32;

            sumber.push(Sumber {
                path,
                rentang: rentang_teks(&terpilih),
            });
        }

        let gabungan = gabungkan(&sumber, &|_, _| {}, &new_token()).expect("penggabungan berhasil");
        prop_assert_eq!(gabungan.jumlah_halaman, total);
        prop_assert_eq!(gabungan.dokumen.get_pages().len(), total as usize);

        for (posisi, (indeks, nomor)) in harapan.iter().enumerate() {
            let hasil = u32::try_from(posisi).unwrap_or(0) + 1;
            let lebar = lebar_halaman(&gabungan.dokumen, hasil);
            prop_assert!(
                (lebar - lebar_berkas(*indeks)).abs() < f32::EPSILON,
                "halaman {} harus dari berkas {}: lebar {}",
                hasil,
                indeks,
                lebar
            );

            let teks = gabungan.dokumen.extract_text(&[hasil]).expect("teks halaman");
            let penanda = format!("Halaman {nomor}");
            prop_assert!(
                teks.contains(&penanda),
                "halaman {} harus berisi {} tetapi berisi {:?}",
                hasil,
                penanda,
                teks
            );
        }

        // Berkas masukan tidak boleh berubah.
        for (indeks, item) in berkas.iter().enumerate() {
            let path = Path::new(temp.path()).join(format!("berkas-{indeks}.pdf"));
            let muat = Document::load(&path).expect("berkas masukan masih terbaca");
            prop_assert_eq!(muat.get_pages().len(), item.halaman as usize);
        }
    }
}

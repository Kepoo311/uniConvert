//! Pengurai teks rentang halaman, mis. `"1-3,5"` (PRD FR-07).

use uniconvert_core::ConvertError;

/// Mengurai teks rentang halaman menjadi nomor halaman 1-based yang urut,
/// unik, dan sudah divalidasi terhadap jumlah halaman berkas.
///
/// - `""`, `"semua"`, atau `"all"` berarti semua halaman.
/// - Bagian dipisahkan koma atau titik koma: `"1-3,5,8-"`.
/// - `"a-b"` = a sampai b, `"a-"` = a sampai halaman terakhir,
///   `"-b"` = halaman 1 sampai b.
pub fn parse_page_ranges(
    spec: &str,
    total_pages: u32,
    path: &str,
) -> Result<Vec<u32>, ConvertError> {
    if total_pages == 0 {
        return Err(ConvertError::EmptyDocument {
            path: path.to_string(),
        });
    }

    let teks = spec.trim();
    if teks.is_empty() || teks.eq_ignore_ascii_case("semua") || teks.eq_ignore_ascii_case("all") {
        return Ok((1..=total_pages).collect());
    }

    let mut terpilih: Vec<u32> = Vec::new();
    for bagian in teks.split([',', ';']) {
        let bagian = bagian.trim();
        if bagian.is_empty() {
            return Err(ConvertError::InvalidPageRange {
                range: spec.to_string(),
                reason: "ada bagian kosong di antara pemisah".to_string(),
            });
        }

        let (awal, akhir) = match bagian.split_once('-') {
            Some((kiri, kanan)) => {
                let awal = if kiri.trim().is_empty() {
                    1
                } else {
                    parse_nomor(kiri, spec)?
                };
                let akhir = if kanan.trim().is_empty() {
                    total_pages
                } else {
                    parse_nomor(kanan, spec)?
                };
                (awal, akhir)
            }
            None => {
                let nomor = parse_nomor(bagian, spec)?;
                (nomor, nomor)
            }
        };

        if awal > akhir {
            return Err(ConvertError::InvalidPageRange {
                range: spec.to_string(),
                reason: format!("rentang {awal}-{akhir} terbalik"),
            });
        }
        if awal < 1 {
            return Err(ConvertError::InvalidPageRange {
                range: spec.to_string(),
                reason: "nomor halaman dimulai dari 1".to_string(),
            });
        }
        if akhir > total_pages {
            return Err(ConvertError::PageRangeOutOfBounds {
                path: path.to_string(),
                range: spec.to_string(),
                total_pages,
            });
        }

        terpilih.extend(awal..=akhir);
    }

    terpilih.sort_unstable();
    terpilih.dedup();
    Ok(terpilih)
}

fn parse_nomor(teks: &str, spec: &str) -> Result<u32, ConvertError> {
    let bersih = teks.trim();
    if bersih.is_empty() || !bersih.chars().all(|karakter| karakter.is_ascii_digit()) {
        return Err(ConvertError::InvalidPageRange {
            range: spec.to_string(),
            reason: format!("\"{bersih}\" bukan nomor halaman"),
        });
    }
    bersih
        .parse::<u32>()
        .map_err(|error| ConvertError::InvalidPageRange {
            range: spec.to_string(),
            reason: format!("nomor halaman terlalu besar: {error}"),
        })
}

#[cfg(test)]
mod tests {
    use super::parse_page_ranges;

    const PATH: &str = "contoh.pdf";

    #[test]
    fn kosong_berarti_semua_halaman() {
        let semua = parse_page_ranges("", 4, PATH).expect("rentang sah");
        assert_eq!(semua, vec![1, 2, 3, 4]);
        assert_eq!(
            parse_page_ranges("  ", 3, PATH).expect("spasi"),
            vec![1, 2, 3]
        );
        assert_eq!(
            parse_page_ranges("semua", 2, PATH).expect("semua"),
            vec![1, 2]
        );
        assert_eq!(parse_page_ranges("ALL", 2, PATH).expect("all"), vec![1, 2]);
    }

    #[test]
    fn halaman_tunggal_dan_daftar() {
        assert_eq!(parse_page_ranges("2", 5, PATH).expect("satu"), vec![2]);
        assert_eq!(
            parse_page_ranges("1,3,5", 5, PATH).expect("daftar"),
            vec![1, 3, 5]
        );
    }

    #[test]
    fn rentang_terbuka_didukung() {
        assert_eq!(
            parse_page_ranges("2-", 4, PATH).expect("awal"),
            vec![2, 3, 4]
        );
        assert_eq!(parse_page_ranges("-2", 4, PATH).expect("akhir"), vec![1, 2]);
        assert!(
            parse_page_ranges("3-1", 4, PATH).is_err(),
            "rentang terbalik ditolak"
        );
    }

    #[test]
    fn rentang_campuran_diurutkan_dan_diduplikasi() {
        assert_eq!(
            parse_page_ranges("5,1-3,2", 5, PATH).expect("campuran"),
            vec![1, 2, 3, 5]
        );
        assert_eq!(
            parse_page_ranges("1-2;4", 5, PATH).expect("pemisah titik koma"),
            vec![1, 2, 4]
        );
    }

    #[test]
    fn teks_tidak_valid_ditolak_dengan_pesan_jelas() {
        let error = parse_page_ranges("abc", 5, PATH).expect_err("harus gagal");
        assert_eq!(error.code(), "invalid_page_range");

        assert_eq!(
            parse_page_ranges("0", 5, PATH)
                .expect_err("nol ditolak")
                .code(),
            "invalid_page_range"
        );
        assert_eq!(
            parse_page_ranges("1,,3", 5, PATH)
                .expect_err("bagian kosong ditolak")
                .code(),
            "invalid_page_range"
        );
    }

    #[test]
    fn melewati_jumlah_halaman_ditolak() {
        let error = parse_page_ranges("1-9", 5, PATH).expect_err("harus gagal");
        assert_eq!(error.code(), "page_range_out_of_bounds");
        assert!(error.to_string().contains("5 halaman"));
    }

    #[test]
    fn berkas_tanpa_halaman_ditolak() {
        let error = parse_page_ranges("", 0, PATH).expect_err("harus gagal");
        assert_eq!(error.code(), "empty_document");
    }
}

//! Mesin penggabungan PDF (sinkron; dipanggil dari `spawn_blocking`).
//!
//! Strategi: setiap dokumen sumber diimpor utuh ke dokumen hasil dengan ID
//! objek yang dibuat unik, lalu halaman terpilih dirujuk dari satu pohon
//! `/Pages` baru. Atribut yang diwarisi dari pohon lama (`MediaBox`,
//! `CropBox`, `Resources`, `Rotate`) disalin ke halaman agar ukuran dan
//! rotasi tetap sama. Objek tak terpakai dibuang dengan `prune_objects`.

use crate::pages::parse_page_ranges;
use image::ImageDecoder;
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use std::path::{Path, PathBuf};
use uniconvert_core::{detect_format, CancellationToken, ConvertError, Format};

/// Batas ukuran satu berkas masukan (PRD 8.3).
pub const MAX_BERKAS_BYTES: u64 = 512 * 1024 * 1024;

/// Batas jumlah halaman hasil penggabungan (disetujui pemilik proyek).
pub const MAX_TOTAL_HALAMAN: u32 = 2_000;

/// Berkas lebih besar dari ini memunculkan peringatan progres.
pub const PERINGATAN_BERKAS_BYTES: u64 = 100 * 1024 * 1024;

/// Batas dimensi gambar yang dijadikan halaman PDF.
const MAX_DIMENSI_GAMBAR: u32 = 32_768;

/// Batas penelusuran rantai `/Parent` saat menyalin atribut warisan.
const KEDALAMAN_WARISAN: u8 = 32;

/// Atribut halaman yang boleh diwarisi dari pohon halaman (ISO 32000-1 7.7.3.4).
const ATRIBUT_WARISAN: [&[u8]; 4] = [b"MediaBox", b"CropBox", b"Resources", b"Rotate"];

/// Satu berkas masukan beserta rentang halaman yang diminta.
#[derive(Debug, Clone)]
pub struct Sumber {
    /// Lokasi berkas PDF atau gambar.
    pub path: PathBuf,
    /// Rentang halaman ("1-3,5"); kosong berarti semua halaman.
    pub rentang: String,
}

/// Hasil penggabungan di memori, siap disimpan.
#[derive(Debug)]
pub struct HasilGabung {
    /// Dokumen PDF hasil penggabungan.
    pub dokumen: Document,
    /// Jumlah halaman hasil.
    pub jumlah_halaman: u32,
    /// Jumlah berkas masukan yang dipakai.
    pub jumlah_berkas: usize,
}

/// Menggabungkan seluruh `sumber` menjadi satu dokumen PDF.
pub fn gabungkan(
    sumber: &[Sumber],
    lapor: &dyn Fn(f32, &str),
    batal: &CancellationToken,
) -> Result<HasilGabung, ConvertError> {
    if sumber.len() < 2 {
        return Err(ConvertError::InvalidInputCount {
            count: sumber.len(),
        });
    }

    for item in sumber {
        periksa_ukuran(&item.path)?;
        if batal.is_cancelled() {
            return Err(ConvertError::Cancelled);
        }
    }

    let mut keluar = Document::with_version("1.7");
    let halaman_id = keluar
        .try_new_object_id()
        .map_err(|error| ConvertError::Internal {
            reason: format!("gagal menyiapkan dokumen hasil: {error}"),
        })?;

    let mut next_id = halaman_id.0.saturating_add(1);
    let mut kids: Vec<Object> = Vec::with_capacity(sumber.len());
    let mut total_halaman: u32 = 0;
    let jumlah_berkas = sumber.len();

    for (indeks, item) in sumber.iter().enumerate() {
        if batal.is_cancelled() {
            return Err(ConvertError::Cancelled);
        }

        let ukuran = periksa_ukuran(&item.path)?;
        let persen = (indeks as f32 / jumlah_berkas as f32) * 90.0;
        if ukuran >= PERINGATAN_BERKAS_BYTES {
            lapor(
                persen,
                &format!(
                    "Berkas besar ({} MB): {}",
                    ukuran / (1024 * 1024),
                    nama_berkas(&item.path)
                ),
            );
        } else {
            lapor(persen, &format!("Membaca {}", nama_berkas(&item.path)));
        }

        let terdeteksi = detect_format(&item.path)?;
        match terdeteksi.format {
            Format::Pdf => {
                next_id = impor_pdf(
                    &mut keluar,
                    &mut kids,
                    item,
                    halaman_id,
                    next_id,
                    &mut total_halaman,
                )?;
            }
            Format::Jpg | Format::Png | Format::Webp | Format::Gif | Format::Bmp | Format::Tiff => {
                let halaman = tambah_halaman_gambar(&mut keluar, halaman_id, &item.path)?;
                kids.push(Object::Reference(halaman));
                total_halaman = total_halaman.saturating_add(1);
            }
            lain => {
                return Err(ConvertError::UnsupportedMergeInput {
                    path: item.path.display().to_string(),
                    format: lain,
                })
            }
        }

        if total_halaman > MAX_TOTAL_HALAMAN {
            return Err(ConvertError::LimitExceeded {
                reason: format!("hasil melewati batas {MAX_TOTAL_HALAMAN} halaman"),
            });
        }
    }

    if kids.is_empty() || total_halaman == 0 {
        return Err(ConvertError::EmptyDocument {
            path: sumber
                .first()
                .map(|item| item.path.display().to_string())
                .unwrap_or_default(),
        });
    }

    // Pastikan ID baru tidak bertabrakan dengan objek hasil impor.
    keluar.max_id = keluar.max_id.max(next_id.saturating_sub(1));

    let pohon = dictionary! {
        "Type" => "Pages",
        "Count" => i64::from(total_halaman),
        "Kids" => kids,
    };
    keluar.set_object(halaman_id, Object::Dictionary(pohon));

    let katalog = keluar
        .try_add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => halaman_id,
        })
        .map_err(|error| ConvertError::Internal {
            reason: format!("gagal membuat katalog PDF: {error}"),
        })?;
    keluar.trailer.set("Root", katalog);

    // Buang objek yatim dari dokumen sumber (katalog/pohon lama).
    keluar.prune_objects();
    lapor(95.0, "Merapikan hasil");

    Ok(HasilGabung {
        dokumen: keluar,
        jumlah_halaman: total_halaman,
        jumlah_berkas,
    })
}

/// Menolak berkas yang melewati batas ukuran (PRD 8.3).
fn periksa_ukuran(path: &Path) -> Result<u64, ConvertError> {
    let ukuran = std::fs::metadata(path)?.len();
    if ukuran > MAX_BERKAS_BYTES {
        return Err(ConvertError::LimitExceeded {
            reason: format!(
                "{} berukuran {} MB, melewati batas {} MB",
                path.display(),
                ukuran / (1024 * 1024),
                MAX_BERKAS_BYTES / (1024 * 1024)
            ),
        });
    }
    if ukuran == 0 {
        return Err(ConvertError::EmptyDocument {
            path: path.display().to_string(),
        });
    }
    Ok(ukuran)
}

fn nama_berkas(path: &Path) -> String {
    path.file_name()
        .map(|nama| nama.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Mengimpor satu PDF: renumber ID agar unik, salin objek, rujuk halaman terpilih.
fn impor_pdf(
    keluar: &mut Document,
    kids: &mut Vec<Object>,
    item: &Sumber,
    induk_halaman: ObjectId,
    next_id: u32,
    total_halaman: &mut u32,
) -> Result<u32, ConvertError> {
    let path_teks = item.path.display().to_string();
    let mut doc = Document::load(&item.path).map_err(|error| ConvertError::PdfCorrupt {
        path: path_teks.clone(),
        reason: error.to_string(),
    })?;

    if doc.is_encrypted() {
        return Err(ConvertError::PdfEncrypted { path: path_teks });
    }

    let jumlah = u32::try_from(doc.get_pages().len()).unwrap_or(u32::MAX);
    if jumlah == 0 {
        return Err(ConvertError::EmptyDocument { path: path_teks });
    }

    let dipilih = parse_page_ranges(&item.rentang, jumlah, &path_teks)?;
    if dipilih.is_empty() {
        return Err(ConvertError::EmptyDocument { path: path_teks });
    }

    doc.renumber_objects_with(next_id);
    let next = doc.max_id.saturating_add(1);
    let peta = doc.get_pages();

    for nomor in &dipilih {
        let id = *peta
            .get(nomor)
            .ok_or_else(|| ConvertError::PageRangeOutOfBounds {
                path: path_teks.clone(),
                range: item.rentang.clone(),
                total_pages: jumlah,
            })?;
        siapkan_halaman(&mut doc, id, induk_halaman)?;
        kids.push(Object::Reference(id));
    }

    let tambahan = u32::try_from(dipilih.len()).unwrap_or(u32::MAX);
    *total_halaman = total_halaman.saturating_add(tambahan);

    keluar.objects.extend(std::mem::take(&mut doc.objects));
    keluar.max_id = keluar.max_id.max(next.saturating_sub(1));
    Ok(next)
}

/// Menyalin atribut warisan ke halaman dan mengganti `/Parent` ke pohon baru.
fn siapkan_halaman(
    doc: &mut Document,
    page_id: ObjectId,
    induk: ObjectId,
) -> Result<(), ConvertError> {
    let warisan = kumpulkan_warisan(doc, page_id)?;
    let halaman = doc
        .get_dictionary_mut(page_id)
        .map_err(|error| ConvertError::PdfCorrupt {
            path: String::new(),
            reason: format!("halaman tidak bisa dibaca: {error}"),
        })?;

    for (kunci, nilai) in warisan {
        if halaman.get(kunci).is_err() {
            halaman.set(kunci, nilai);
        }
    }
    halaman.set("Parent", Object::Reference(induk));
    Ok(())
}

/// Mengumpulkan nilai `MediaBox`/`CropBox`/`Resources`/`Rotate` yang diwarisi.
fn kumpulkan_warisan(
    doc: &Document,
    page_id: ObjectId,
) -> Result<Vec<(&'static [u8], Object)>, ConvertError> {
    let mut hasil: Vec<(&'static [u8], Object)> = Vec::new();
    let mut node = doc
        .get_dictionary(page_id)
        .map_err(|error| ConvertError::PdfCorrupt {
            path: String::new(),
            reason: format!("halaman tidak bisa dibaca: {error}"),
        })?
        .clone();

    for _ in 0..KEDALAMAN_WARISAN {
        for kunci in ATRIBUT_WARISAN {
            if hasil.iter().any(|(sudah, _)| *sudah == kunci) {
                continue;
            }
            if let Ok(nilai) = node.get(kunci) {
                hasil.push((kunci, nilai.clone()));
            }
        }

        let induk = node.get(b"Parent").and_then(Object::as_reference).ok();
        match induk {
            Some(induk_id) => match doc.get_dictionary(induk_id) {
                Ok(dict) => node = dict.clone(),
                Err(_) => break,
            },
            None => break,
        }
    }

    Ok(hasil)
}

/// Menambahkan satu halaman berisi gambar (JPEG disalin apa adanya).
fn tambah_halaman_gambar(
    keluar: &mut Document,
    induk: ObjectId,
    path: &Path,
) -> Result<ObjectId, ConvertError> {
    let path_teks = path.display().to_string();
    let bytes = std::fs::read(path)?;
    let terdeteksi = detect_format(path)?;

    let (lebar, tinggi, xobject) = if terdeteksi.format == Format::Jpg {
        let (lebar, tinggi, abu) = info_jpeg(&bytes, &path_teks)?;
        periksa_dimensi(lebar, tinggi)?;
        let stream = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => i64::from(lebar),
                "Height" => i64::from(tinggi),
                "ColorSpace" => if abu { "DeviceGray" } else { "DeviceRGB" },
                "BitsPerComponent" => 8_i64,
                "Filter" => "DCTDecode",
            },
            bytes,
        );
        (lebar, tinggi, stream)
    } else {
        let gambar =
            image::load_from_memory(&bytes).map_err(|error| ConvertError::DecodeFailed {
                reason: format!("{path_teks}: {error}"),
            })?;
        let rgb = gambar.to_rgb8();
        let (lebar, tinggi) = (rgb.width(), rgb.height());
        periksa_dimensi(lebar, tinggi)?;

        let mut stream = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => i64::from(lebar),
                "Height" => i64::from(tinggi),
                "ColorSpace" => "DeviceRGB",
                "BitsPerComponent" => 8_i64,
            },
            rgb.into_raw(),
        );
        stream
            .compress()
            .map_err(|error| ConvertError::EncodeFailed {
                format: Format::Pdf,
                reason: format!("{path_teks}: {error}"),
            })?;
        (lebar, tinggi, stream)
    };

    let gambar_id = keluar
        .try_add_object(xobject)
        .map_err(|error| ConvertError::Internal {
            reason: format!("gagal menambah gambar: {error}"),
        })?;
    let isi = format!("q {lebar} 0 0 {tinggi} 0 0 cm /Im0 Do Q").into_bytes();
    let isi_id = keluar
        .try_add_object(Stream::new(dictionary! {}, isi))
        .map_err(|error| ConvertError::Internal {
            reason: format!("gagal menambah isi halaman: {error}"),
        })?;

    let halaman = dictionary! {
        "Type" => "Page",
        "Parent" => induk,
        "MediaBox" => vec![
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(i64::from(lebar)),
            Object::Integer(i64::from(tinggi)),
        ],
        "Resources" => dictionary! {
            "XObject" => dictionary! { "Im0" => gambar_id },
        },
        "Contents" => isi_id,
    };

    keluar
        .try_add_object(halaman)
        .map_err(|error| ConvertError::Internal {
            reason: format!("gagal menambah halaman gambar: {error}"),
        })
}

fn periksa_dimensi(lebar: u32, tinggi: u32) -> Result<(), ConvertError> {
    if lebar == 0 || tinggi == 0 {
        return Err(ConvertError::DecodeFailed {
            reason: "gambar tanpa ukuran".to_string(),
        });
    }
    if lebar > MAX_DIMENSI_GAMBAR || tinggi > MAX_DIMENSI_GAMBAR {
        return Err(ConvertError::LimitExceeded {
            reason: format!("dimensi gambar {lebar}x{tinggi} melewati batas"),
        });
    }
    Ok(())
}

/// Membaca ukuran dan jumlah kanal sebuah JPEG tanpa mendekode seluruh piksel.
fn info_jpeg(bytes: &[u8], path: &str) -> Result<(u32, u32, bool), ConvertError> {
    let decoder =
        image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(bytes)).map_err(|error| {
            ConvertError::DecodeFailed {
                reason: format!("{path}: {error}"),
            }
        })?;
    let (lebar, tinggi) = decoder.dimensions();
    let abu = decoder.color_type() == image::ColorType::L8;
    Ok((lebar, tinggi, abu))
}

#[cfg(test)]
mod tests {
    use super::{gabungkan, Sumber, MAX_TOTAL_HALAMAN};
    use lopdf::Document;
    use std::path::{Path, PathBuf};
    use uji_pdf::{pdf, pdf_banyak, pdf_tanpa_halaman, pdf_warisan, tulis, Halaman, TempDir};
    use uniconvert_core::{new_token, ConvertError};

    fn sumber(path: &Path, rentang: &str) -> Sumber {
        Sumber {
            path: path.to_path_buf(),
            rentang: rentang.to_string(),
        }
    }

    fn lapor_sunyi() -> impl Fn(f32, &str) {
        |_, _| {}
    }

    fn ukuran_halaman(doc: &Document, nomor: u32) -> (f32, f32) {
        let id = *doc.get_pages().get(&nomor).expect("halaman ada");
        let halaman = doc.get_dictionary(id).expect("dict halaman");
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

    fn rotasi_halaman(doc: &Document, nomor: u32) -> i64 {
        let id = *doc.get_pages().get(&nomor).expect("halaman ada");
        let halaman = doc.get_dictionary(id).expect("dict halaman");
        halaman
            .get(b"Rotate")
            .and_then(lopdf::Object::as_i64)
            .unwrap_or(0)
    }

    #[test]
    fn dua_pdf_digabung_menjaga_urutan_dan_jumlah() {
        let temp = TempDir::baru("gabung-urutan");
        let a = tulis(temp.path(), "a.pdf", &pdf(&[Halaman::a4(); 3]));
        let b = tulis(temp.path(), "b.pdf", &pdf(&[Halaman::letter(); 2]));

        let hasil = gabungkan(
            &[sumber(&a, ""), sumber(&b, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect("penggabungan berhasil");

        assert_eq!(hasil.jumlah_halaman, 5);
        assert_eq!(hasil.jumlah_berkas, 2);
        assert_eq!(hasil.dokumen.get_pages().len(), 5);
        for nomor in 1..=3 {
            assert_eq!(ukuran_halaman(&hasil.dokumen, nomor), (595.0, 842.0));
        }
        for nomor in 4..=5 {
            assert_eq!(ukuran_halaman(&hasil.dokumen, nomor), (612.0, 792.0));
        }
    }

    #[test]
    fn ukuran_halaman_berbeda_dipertahankan() {
        let temp = TempDir::baru("gabung-ukuran");
        let a = tulis(
            temp.path(),
            "a.pdf",
            &pdf(&[Halaman::a4(), Halaman::baru(200.0, 300.0)]),
        );
        let b = tulis(temp.path(), "b.pdf", &pdf(&[Halaman::letter()]));

        let hasil = gabungkan(
            &[sumber(&a, ""), sumber(&b, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect("penggabungan berhasil");

        assert_eq!(ukuran_halaman(&hasil.dokumen, 1), (595.0, 842.0));
        assert_eq!(ukuran_halaman(&hasil.dokumen, 2), (200.0, 300.0));
        assert_eq!(ukuran_halaman(&hasil.dokumen, 3), (612.0, 792.0));
    }

    #[test]
    fn rotasi_halaman_dipertahankan() {
        let temp = TempDir::baru("gabung-rotasi");
        let a = tulis(
            temp.path(),
            "rotasi.pdf",
            &pdf(&[
                Halaman::a4().dengan_rotasi(90),
                Halaman::a4().dengan_rotasi(270),
            ]),
        );
        let b = tulis(temp.path(), "b.pdf", &pdf(&[Halaman::a4()]));

        let hasil = gabungkan(
            &[sumber(&a, ""), sumber(&b, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect("penggabungan berhasil");

        assert_eq!(rotasi_halaman(&hasil.dokumen, 1), 90);
        assert_eq!(rotasi_halaman(&hasil.dokumen, 2), 270);
        assert_eq!(rotasi_halaman(&hasil.dokumen, 3), 0);
    }

    #[test]
    fn atribut_warisan_disalin_ke_halaman_hasil() {
        let temp = TempDir::baru("gabung-warisan");
        let a = tulis(
            temp.path(),
            "warisan.pdf",
            &pdf_warisan(&[
                Halaman::a4().dengan_rotasi(180),
                Halaman::a4().dengan_rotasi(180),
            ]),
        );
        let b = tulis(temp.path(), "b.pdf", &pdf(&[Halaman::a4()]));

        let hasil = gabungkan(
            &[sumber(&a, ""), sumber(&b, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect("penggabungan berhasil");

        let id = *hasil.dokumen.get_pages().get(&1).expect("halaman 1");
        let halaman = hasil.dokumen.get_dictionary(id).expect("dict halaman");
        assert!(
            halaman.get(b"MediaBox").is_ok(),
            "MediaBox warisan harus disalin ke halaman"
        );
        assert!(
            halaman.get(b"Resources").is_ok(),
            "Resources warisan harus disalin"
        );
        assert_eq!(ukuran_halaman(&hasil.dokumen, 1), (595.0, 842.0));
        assert_eq!(rotasi_halaman(&hasil.dokumen, 1), 180);
    }

    #[test]
    fn rentang_halaman_memilih_sebagian() {
        let temp = TempDir::baru("gabung-rentang");
        let a = tulis(temp.path(), "a.pdf", &pdf(&[Halaman::a4(); 3]));
        let b = tulis(temp.path(), "b.pdf", &pdf(&[Halaman::letter(); 4]));

        let hasil = gabungkan(
            &[sumber(&a, "2-3"), sumber(&b, "4,1")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect("penggabungan berhasil");

        assert_eq!(hasil.jumlah_halaman, 4);
        let teks = hasil.dokumen.extract_text(&[1]).expect("teks halaman 1");
        assert!(teks.contains("Halaman 2"), "halaman pertama: {teks}");
        let teks = hasil.dokumen.extract_text(&[4]).expect("teks halaman 4");
        assert!(teks.contains("Halaman 4"), "halaman terakhir: {teks}");
    }

    #[test]
    fn rentang_di_luar_batas_ditolak() {
        let temp = TempDir::baru("gabung-batas");
        let a = tulis(temp.path(), "a.pdf", &pdf(&[Halaman::a4(); 2]));
        let b = tulis(temp.path(), "b.pdf", &pdf(&[Halaman::a4(); 2]));

        let error = gabungkan(
            &[sumber(&a, "1-9"), sumber(&b, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect_err("harus gagal");

        assert_eq!(error.code(), "page_range_out_of_bounds");
    }

    #[test]
    fn pembatalan_dihormati() {
        let temp = TempDir::baru("gabung-batal");
        let a = tulis(temp.path(), "a.pdf", &pdf(&[Halaman::a4()]));
        let b = tulis(temp.path(), "b.pdf", &pdf(&[Halaman::a4()]));
        let token = new_token();
        token.cancel();

        let error = gabungkan(&[sumber(&a, ""), sumber(&b, "")], &lapor_sunyi(), &token)
            .expect_err("harus dibatalkan");

        assert!(matches!(error, ConvertError::Cancelled));
    }

    #[test]
    fn satu_berkas_saja_ditolak() {
        let temp = TempDir::baru("gabung-tunggal");
        let a = tulis(temp.path(), "a.pdf", &pdf(&[Halaman::a4()]));

        let error =
            gabungkan(&[sumber(&a, "")], &lapor_sunyi(), &new_token()).expect_err("harus gagal");
        assert!(matches!(
            error,
            ConvertError::InvalidInputCount { count: 1 }
        ));
    }

    #[test]
    fn pdf_rusak_ditolak() {
        let temp = TempDir::baru("gabung-rusak");
        let rusak = tulis(temp.path(), "rusak.pdf", b"%PDF-1.7\nini bukan pdf\n");
        let baik = tulis(temp.path(), "baik.pdf", &pdf(&[Halaman::a4()]));

        let error = gabungkan(
            &[sumber(&rusak, ""), sumber(&baik, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect_err("harus gagal");

        assert_eq!(error.code(), "pdf_corrupt");
    }

    #[test]
    fn pdf_terpotong_ditolak_atau_dipulihkan() {
        let temp = TempDir::baru("gabung-terpotong");
        let utuh = pdf(&[Halaman::a4(); 3]);
        let potong = &utuh[..utuh.len() / 3];
        let terpotong = tulis(temp.path(), "terpotong.pdf", potong);
        let baik = tulis(temp.path(), "baik.pdf", &pdf(&[Halaman::a4()]));

        let hasil = gabungkan(
            &[sumber(&terpotong, ""), sumber(&baik, "")],
            &lapor_sunyi(),
            &new_token(),
        );

        match hasil {
            Ok(gabungan) => assert_eq!(gabungan.jumlah_halaman, 4),
            Err(error) => assert_eq!(error.code(), "pdf_corrupt"),
        }
    }

    #[test]
    fn pdf_tanpa_halaman_ditolak() {
        let temp = TempDir::baru("gabung-kosong");
        let kosong = tulis(temp.path(), "kosong.pdf", &pdf_tanpa_halaman());
        let baik = tulis(temp.path(), "baik.pdf", &pdf(&[Halaman::a4()]));

        let error = gabungkan(
            &[sumber(&kosong, ""), sumber(&baik, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect_err("harus gagal");

        assert_eq!(error.code(), "empty_document");
    }

    #[test]
    fn berkas_nol_byte_ditolak() {
        let temp = TempDir::baru("gabung-nol");
        let kosong = tulis(temp.path(), "nol.pdf", b"");
        let baik = tulis(temp.path(), "baik.pdf", &pdf(&[Halaman::a4()]));

        let error = gabungkan(
            &[sumber(&kosong, ""), sumber(&baik, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect_err("harus gagal");

        assert_eq!(error.code(), "empty_document");
    }

    #[test]
    fn melewati_batas_halaman_ditolak() {
        let temp = TempDir::baru("gabung-limit");
        let setengah = usize::try_from(MAX_TOTAL_HALAMAN).unwrap_or(2_000) / 2 + 10;
        let a = tulis(temp.path(), "a.pdf", &pdf_banyak(setengah));
        let b = tulis(temp.path(), "b.pdf", &pdf_banyak(setengah));

        let error = gabungkan(
            &[sumber(&a, ""), sumber(&b, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect_err("harus gagal");

        assert_eq!(error.code(), "limit_exceeded");
    }

    #[test]
    fn gambar_menjadi_halaman_pdf() {
        let temp = TempDir::baru("gabung-gambar");
        let a = tulis(temp.path(), "a.pdf", &pdf(&[Halaman::a4()]));

        let gambar = image::RgbImage::from_fn(40, 30, |x, y| {
            image::Rgb([
                u8::try_from(x).unwrap_or(0) * 6,
                u8::try_from(y).unwrap_or(0) * 8,
                128,
            ])
        });
        let nama_gambar = temp.join("gambar.png");
        gambar.save(&nama_gambar).expect("menulis gambar uji");

        let hasil = gabungkan(
            &[sumber(&a, ""), sumber(&nama_gambar, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect("penggabungan berhasil");

        assert_eq!(hasil.jumlah_halaman, 2);
        assert_eq!(ukuran_halaman(&hasil.dokumen, 2), (40.0, 30.0));
    }

    #[test]
    fn hasil_bisa_disimpan_dan_dibaca_ulang() {
        let temp = TempDir::baru("gabung-simpan");
        let a = tulis(temp.path(), "a.pdf", &pdf(&[Halaman::a4(); 2]));
        let b = tulis(temp.path(), "b.pdf", &pdf(&[Halaman::letter()]));

        let hasil = gabungkan(
            &[sumber(&a, ""), sumber(&b, "")],
            &lapor_sunyi(),
            &new_token(),
        )
        .expect("penggabungan berhasil");

        let mut dokumen = hasil.dokumen;
        let keluar: PathBuf = temp.join("hasil.pdf");
        dokumen.save(&keluar).expect("menyimpan hasil");

        let dibaca = Document::load(&keluar).expect("membaca ulang hasil");
        assert_eq!(dibaca.get_pages().len(), 3);
        let teks = dibaca.extract_text(&[3]).expect("teks halaman 3");
        assert!(teks.contains("Halaman 1"), "teks: {teks}");
    }
}

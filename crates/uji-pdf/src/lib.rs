//! Pembangun PDF kecil untuk pengujian dan benchmark UniConvert.
//!
//! Crate ini bukan bagian aplikasi: hanya dipakai `dev-dependencies`.
//! Setiap halaman berisi teks "Halaman N" agar urutan hasil gabungan bisa
//! diperiksa lewat ekstraksi teks, bukan hanya jumlah halaman.

#![forbid(unsafe_code)]

use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Ukuran halaman dalam poin PDF.
#[derive(Debug, Clone, Copy)]
pub struct Halaman {
    /// Lebar halaman (poin).
    pub lebar: f32,
    /// Tinggi halaman (poin).
    pub tinggi: f32,
    /// Rotasi tampilan (`/Rotate`) dalam derajat.
    pub rotasi: i64,
}

impl Halaman {
    /// Halaman A4 tegak (595 x 842 pt).
    pub fn a4() -> Self {
        Self::baru(595.0, 842.0)
    }

    /// Halaman Letter (612 x 792 pt).
    pub fn letter() -> Self {
        Self::baru(612.0, 792.0)
    }

    /// Halaman berukuran bebas, tanpa rotasi.
    pub fn baru(lebar: f32, tinggi: f32) -> Self {
        Self {
            lebar,
            tinggi,
            rotasi: 0,
        }
    }

    /// Menetapkan rotasi tampilan.
    pub fn dengan_rotasi(mut self, rotasi: i64) -> Self {
        self.rotasi = rotasi;
        self
    }
}

/// Membuat PDF dengan atribut halaman ditulis langsung di tiap halaman.
pub fn pdf(halaman: &[Halaman]) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pohon_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });

    let mut kids: Vec<Object> = Vec::with_capacity(halaman.len());
    for (indeks, hal) in halaman.iter().enumerate() {
        let isi_id = doc.add_object(Stream::new(dictionary! {}, isi_halaman(indeks)));
        let halaman_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pohon_id,
            "MediaBox" => kotak(hal.lebar, hal.tinggi),
            "Rotate" => hal.rotasi,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font_id } },
            "Contents" => isi_id,
        });
        kids.push(Object::Reference(halaman_id));
    }

    selesaikan(doc, pohon_id, kids, None)
}

/// Membuat PDF yang menaruh `MediaBox`, `Rotate`, dan `Resources` di node
/// `/Pages` (atribut warisan), bukan di tiap halaman.
pub fn pdf_warisan(halaman: &[Halaman]) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pohon_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let acuan = halaman.first().copied().unwrap_or_else(Halaman::a4);

    let mut kids: Vec<Object> = Vec::with_capacity(halaman.len());
    for indeks in 0..halaman.len() {
        let isi_id = doc.add_object(Stream::new(dictionary! {}, isi_halaman(indeks)));
        let halaman_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pohon_id,
            "Contents" => isi_id,
        });
        kids.push(Object::Reference(halaman_id));
    }

    let warisan = dictionary! {
        "MediaBox" => kotak(acuan.lebar, acuan.tinggi),
        "Rotate" => acuan.rotasi,
        "Resources" => dictionary! { "Font" => dictionary! { "F1" => font_id } },
    };

    selesaikan(doc, pohon_id, kids, Some(warisan))
}

/// PDF berisi `jumlah` halaman A4 dengan teks "Halaman 1".."Halaman n".
pub fn pdf_banyak(jumlah: usize) -> Vec<u8> {
    let halaman = vec![Halaman::a4(); jumlah];
    pdf(&halaman)
}

/// PDF tanpa halaman sama sekali (untuk menguji kasus tepi).
pub fn pdf_tanpa_halaman() -> Vec<u8> {
    pdf(&[])
}

fn kotak(lebar: f32, tinggi: f32) -> Vec<Object> {
    vec![
        Object::Integer(0),
        Object::Integer(0),
        Object::Real(f64::from(lebar)),
        Object::Real(f64::from(tinggi)),
    ]
}

fn isi_halaman(indeks: usize) -> Vec<u8> {
    format!("BT /F1 12 Tf 40 700 Td (Halaman {}) Tj ET", indeks + 1).into_bytes()
}

fn selesaikan(
    mut doc: Document,
    pohon_id: ObjectId,
    kids: Vec<Object>,
    warisan: Option<lopdf::Dictionary>,
) -> Vec<u8> {
    let jumlah = i64::try_from(kids.len()).unwrap_or(i64::MAX);
    let mut pohon = dictionary! {
        "Type" => "Pages",
        "Count" => jumlah,
        "Kids" => kids,
    };
    if let Some(tambahan) = warisan {
        for (kunci, nilai) in tambahan.iter() {
            pohon.set(kunci.clone(), nilai.clone());
        }
    }
    doc.objects.insert(pohon_id, Object::Dictionary(pohon));

    let katalog = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pohon_id,
    });
    doc.trailer.set("Root", katalog);

    let mut keluar = Vec::new();
    doc.save_to(&mut keluar).expect("menulis PDF uji");
    keluar
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Direktori sementara unik di dalam tempdir sistem, dibersihkan saat dijatuhkan.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Membuat direktori sementara baru dengan awalan `label`.
    pub fn baru(label: &str) -> Self {
        let unik = format!(
            "uniconvert-uji-{}-{}-{}",
            label,
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(unik);
        std::fs::create_dir_all(&path).expect("membuat direktori uji");
        Self { path }
    }

    /// Lokasi direktori.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Jalur di dalam direktori.
    pub fn join(&self, nama: &str) -> PathBuf {
        self.path.join(nama)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Menulis `bytes` ke `dir/nama` dan mengembalikan jalurnya.
pub fn tulis(dir: &Path, nama: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(nama);
    if let Some(induk) = path.parent() {
        std::fs::create_dir_all(induk).expect("membuat folder berkas uji");
    }
    std::fs::write(&path, bytes).expect("menulis berkas uji");
    path
}

#[cfg(test)]
mod tests {
    use super::{pdf, pdf_banyak, pdf_tanpa_halaman, pdf_warisan, Halaman};
    use lopdf::{Document, Object};

    fn muat(bytes: Vec<u8>) -> Document {
        Document::load_mem(&bytes).expect("PDF uji harus bisa dibaca kembali")
    }

    #[test]
    fn pdf_tiga_halaman_terbaca_dengan_jumlah_benar() {
        let doc = muat(pdf(&[Halaman::a4(), Halaman::a4(), Halaman::a4()]));
        assert_eq!(doc.get_pages().len(), 3);
    }

    #[test]
    fn ukuran_dan_rotasi_tersimpan_per_halaman() {
        let doc = muat(pdf(&[
            Halaman::a4(),
            Halaman::letter().dengan_rotasi(90),
            Halaman::baru(200.0, 300.0),
        ]));
        let halaman = doc.get_pages();
        let kedua = doc
            .get_dictionary(*halaman.get(&2).expect("halaman 2"))
            .expect("dict halaman");
        let rotate = kedua
            .get(b"Rotate")
            .and_then(Object::as_i64)
            .expect("rotate");
        assert_eq!(rotate, 90);
    }

    #[test]
    fn pdf_warisan_menaruh_atribut_di_pohon() {
        let doc = muat(pdf_warisan(&[Halaman::a4().dengan_rotasi(180)]));
        let id = *doc.get_pages().get(&1).expect("halaman 1");
        let halaman = doc.get_dictionary(id).expect("dict halaman");
        assert!(halaman.get(b"MediaBox").is_err(), "MediaBox diwarisi");
        let pohon = halaman
            .get(b"Parent")
            .and_then(Object::as_reference)
            .expect("parent");
        let induk = doc.get_dictionary(pohon).expect("dict pohon");
        assert!(induk.get(b"MediaBox").is_ok());
    }

    #[test]
    fn pdf_tanpa_halaman_tetap_valid() {
        let doc = muat(pdf_tanpa_halaman());
        assert_eq!(doc.get_pages().len(), 0);
    }

    #[test]
    fn pdf_banyak_menghasilkan_jumlah_halaman_sesuai_permintaan() {
        let doc = muat(pdf_banyak(10));
        assert_eq!(doc.get_pages().len(), 10);
    }
}

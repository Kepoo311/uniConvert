//! Penamaan dan lokasi berkas hasil konversi.

use crate::{ConvertError, ConvertJob, Format, Result};
use std::path::{Path, PathBuf};

/// Nama berkas hasil: `<nama dasar masukan>.<ekstensi tujuan>`.
pub fn output_file_name(input: &Path, target: Format) -> Result<String> {
    let stem = input
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .ok_or_else(|| ConvertError::Internal {
            reason: format!("nama berkas masukan tidak valid: {}", input.display()),
        })?;
    Ok(format!("{stem}.{}", target.extension()))
}

/// Jalur lengkap berkas hasil di dalam folder tujuan.
pub fn output_path(input: &Path, target: Format, output_dir: &Path) -> Result<PathBuf> {
    Ok(output_dir.join(output_file_name(input, target)?))
}

/// Menolak operasi yang akan menimpa berkas masukan (PRD bagian 10).
pub fn ensure_not_overwriting_input(input: &Path, output: &Path) -> Result<()> {
    if identitas(input) == identitas(output) {
        return Err(ConvertError::OutputOverwritesInput {
            path: input.display().to_string(),
        });
    }
    Ok(())
}

/// Jalur absolut terbaik yang tersedia; dipakai hanya untuk membandingkan.
fn identitas(path: &Path) -> PathBuf {
    let induk = path.parent().unwrap_or_else(|| Path::new("."));
    let nama = path.file_name().map(PathBuf::from);
    match (induk.canonicalize(), nama) {
        (Ok(induk), Some(nama)) => induk.join(nama),
        _ => path.to_path_buf(),
    }
}

/// Membersihkan nama berkas PDF yang diminta pengguna.
///
/// Membuang komponen folder, mengganti karakter terlarang Windows, memastikan
/// ekstensi `.pdf`, dan memakai `gabungan.pdf` bila hasilnya kosong.
pub fn pdf_output_name(diminta: &str) -> String {
    bersihkan_nama(diminta, "pdf", "gabungan.pdf")
}

/// Token pola nama: nama dasar berkas masukan.
pub const TOKEN_NAMA: &str = "{nama}";
/// Token pola nama: nomor urut berkas di dalam antrean (mulai 1).
pub const TOKEN_NOMOR: &str = "{nomor}";
/// Token pola nama: ekstensi format tujuan (mis. `png`).
pub const TOKEN_FORMAT: &str = "{format}";

/// Pola nama bawaan: nama masukan apa adanya.
pub const POLA_BAWAAN: &str = TOKEN_NAMA;

/// Membersihkan nama berkas apa pun agar sah di Windows.
///
/// - Membuang komponen folder (`..\` tidak bisa dipakai untuk keluar folder).
/// - Mengganti `<` `>` `:` `"` `|` `?` `*` dan karakter kendali menjadi `-`.
/// - Memangkas spasi dan titik di ujung.
/// - Menambahkan `ekstensi` bila belum ada (tidak peka huruf besar/kecil).
/// - Memakai `bawaan` bila hasil pembersihan kosong.
/// - Memberi awalan `_` pada nama perangkat Windows (`CON`, `NUL`, `COM1`, ...).
pub fn bersihkan_nama(diminta: &str, ekstensi: &str, bawaan: &str) -> String {
    let tanpa_folder = diminta.rsplit(['\\', '/']).next().unwrap_or(diminta).trim();

    let dibersihkan: String = tanpa_folder
        .chars()
        .map(|karakter| {
            if matches!(karakter, '<' | '>' | ':' | '"' | '|' | '?' | '*') || karakter.is_control()
            {
                '-'
            } else {
                karakter
            }
        })
        .collect();

    let tanpa_spasi = dibersihkan.trim().trim_matches('.');
    if tanpa_spasi.is_empty() {
        return bawaan.to_string();
    }

    let akhiran = format!(".{}", ekstensi.trim_start_matches('.'));
    let lengkap = if tanpa_spasi.to_ascii_lowercase().ends_with(&akhiran) {
        tanpa_spasi.to_string()
    } else {
        format!("{tanpa_spasi}{akhiran}")
    };

    hindari_nama_perangkat(&lengkap)
}

/// Nama perangkat Windows tidak boleh dipakai sebagai nama berkas.
fn hindari_nama_perangkat(nama: &str) -> String {
    const TERLARANG: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];

    let dasar = nama.split('.').next().unwrap_or(nama).trim();
    if TERLARANG
        .iter()
        .any(|terlarang| terlarang.eq_ignore_ascii_case(dasar))
    {
        return format!("_{nama}");
    }
    nama.to_string()
}

/// Menerapkan pola nama keluaran (FR-05) pada satu berkas.
///
/// Token yang dikenal: `{nama}`, `{nomor}`, `{format}`. Pola kosong berarti
/// [`POLA_BAWAAN`]. Hasilnya selalu nama berkas yang sah di Windows.
pub fn terapkan_pola(pola: &str, input: &Path, nomor: usize, target: Format) -> Result<String> {
    let bawaan = output_file_name(input, target)?;
    let stem = input
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();

    let pola_terpakai = pola.trim();
    let pola_terpakai = if pola_terpakai.is_empty() {
        POLA_BAWAAN
    } else {
        pola_terpakai
    };

    let hasil = pola_terpakai
        .replace(TOKEN_NAMA, stem)
        .replace(TOKEN_NOMOR, &nomor.to_string())
        .replace(TOKEN_FORMAT, target.extension());

    Ok(bersihkan_nama(&hasil, target.extension(), &bawaan))
}

/// Mencari nama yang belum dipakai: `foto.png` → `foto (2).png` → `foto (3).png`.
///
/// Mengembalikan `None` bila semua nama sampai `maks` sudah terpakai.
pub fn nama_bebas(dir: &Path, nama: &str, maks: usize) -> Option<String> {
    if !dir.join(nama).exists() {
        return Some(nama.to_string());
    }

    let (dasar, ekstensi) = match nama.rsplit_once('.') {
        Some((dasar, ekstensi)) if !dasar.is_empty() && !ekstensi.is_empty() => (dasar, ekstensi),
        _ => (nama, ""),
    };

    for urutan in 2..=maks.max(2) {
        let kandidat = if ekstensi.is_empty() {
            format!("{dasar} ({urutan})")
        } else {
            format!("{dasar} ({urutan}).{ekstensi}")
        };
        if !dir.join(&kandidat).exists() {
            return Some(kandidat);
        }
    }
    None
}

/// Jalur lengkap hasil konversi, menghormati nama yang sudah ditetapkan antrean.
pub fn convert_output_path(job: &ConvertJob, input: &Path, target: Format) -> Result<PathBuf> {
    let bawaan = output_file_name(input, target)?;
    let nama = match job.convert_output_name() {
        Some(diminta) => bersihkan_nama(diminta, target.extension(), &bawaan),
        None => bawaan,
    };
    Ok(Path::new(&job.output_dir).join(nama))
}

/// Jalur lengkap berkas PDF hasil penggabungan.
pub fn merge_output_path(output_dir: &Path, diminta: &str) -> PathBuf {
    output_dir.join(pdf_output_name(diminta))
}

#[cfg(test)]
mod tests {
    use super::{
        bersihkan_nama, convert_output_path, ensure_not_overwriting_input, merge_output_path,
        nama_bebas, output_file_name, output_path, pdf_output_name, terapkan_pola,
    };
    use crate::testkit::TempDir;
    use crate::{ConvertError, ConvertJob, Format, JobOp};
    use std::path::Path;

    #[test]
    fn ekstensi_tujuan_mengganti_ekstensi_lama() {
        let nama =
            output_file_name(Path::new("C:\\data\\foto.jpg"), Format::Png).expect("nama hasil");
        assert_eq!(nama, "foto.png");
    }

    #[test]
    fn titik_ganda_pada_nama_dipertahankan() {
        let nama =
            output_file_name(Path::new("foto.liburan.2024.jpeg"), Format::Png).expect("nama hasil");
        assert_eq!(nama, "foto.liburan.2024.png");
    }

    #[test]
    fn berkas_tanpa_ekstensi_tetap_mendapat_ekstensi_tujuan() {
        let nama = output_file_name(Path::new("tanpa-ekstensi"), Format::Png).expect("nama hasil");
        assert_eq!(nama, "tanpa-ekstensi.png");
    }

    #[test]
    fn nama_kosong_ditolak_tanpa_panic() {
        let error = output_file_name(Path::new(""), Format::Png).expect_err("harus gagal");
        assert!(matches!(error, ConvertError::Internal { .. }));
    }

    #[test]
    fn jalur_hasil_berada_di_folder_tujuan() {
        let jalur = output_path(
            Path::new("C:\\data\\foto.jpg"),
            Format::Png,
            Path::new("C:\\data\\hasil"),
        )
        .expect("jalur hasil");
        assert_eq!(jalur, Path::new("C:\\data\\hasil\\foto.png"));
    }

    #[test]
    fn menimpa_berkas_masukan_ditolak() {
        let temp = TempDir::new("naming-overwrite");
        let masukan = temp.join("foto.png");
        std::fs::write(&masukan, b"isi").expect("tulis berkas uji");

        let error = ensure_not_overwriting_input(&masukan, &masukan).expect_err("harus ditolak");
        assert!(matches!(error, ConvertError::OutputOverwritesInput { .. }));
    }

    #[test]
    fn tujuan_berbeda_diizinkan() {
        let temp = TempDir::new("naming-aman");
        let masukan = temp.join("foto.jpg");
        let hasil = temp.join("foto.png");
        std::fs::write(&masukan, b"isi").expect("tulis berkas uji");

        ensure_not_overwriting_input(&masukan, &hasil).expect("harus diizinkan");
    }

    #[test]
    fn nama_pdf_dibersihkan_dan_berekstensi_pdf() {
        assert_eq!(pdf_output_name("hasil"), "hasil.pdf");
        assert_eq!(pdf_output_name("hasil.PDF"), "hasil.PDF");
        assert_eq!(pdf_output_name("  laporan  "), "laporan.pdf");
    }

    #[test]
    fn komponen_folder_dan_karakter_terlarang_dibuang() {
        assert_eq!(
            pdf_output_name("C:\\data\\rahasia\\gabung.pdf"),
            "gabung.pdf"
        );
        assert_eq!(pdf_output_name("../../evil"), "evil.pdf");
        assert_eq!(pdf_output_name("a:b*c?d.pdf"), "a-b-c-d.pdf");
    }

    #[test]
    fn nama_kosong_memakai_bawaan() {
        assert_eq!(pdf_output_name(""), "gabungan.pdf");
        assert_eq!(pdf_output_name("   "), "gabungan.pdf");
        assert_eq!(pdf_output_name("..."), "gabungan.pdf");
    }

    #[test]
    fn jalur_hasil_merge_berada_di_folder_tujuan() {
        let jalur = merge_output_path(Path::new("C:\\data\\hasil"), "gabung.pdf");
        assert_eq!(jalur, Path::new("C:\\data\\hasil\\gabung.pdf"));
    }

    #[test]
    fn pola_bawaan_memakai_nama_masukan() {
        let nama = terapkan_pola("", Path::new("C:\\data\\foto.jpg"), 1, Format::Png)
            .expect("pola bawaan");
        assert_eq!(nama, "foto.png");
    }

    #[test]
    fn pola_dengan_nomor_dan_akhiran_tujuan() {
        let nama = terapkan_pola("{nomor}-{nama}", Path::new("foto.jpg"), 3, Format::Png)
            .expect("pola nomor");
        assert_eq!(nama, "3-foto.png");

        let lengkap = terapkan_pola("{nama}.{format}", Path::new("laporan.docx"), 1, Format::Pdf)
            .expect("pola format");
        assert_eq!(lengkap, "laporan.pdf", "ekstensi tidak boleh dobel");
    }

    #[test]
    fn pola_dengan_karakter_terlarang_dibersihkan() {
        let nama = terapkan_pola("{nama}:versi*2", Path::new("foto.jpg"), 1, Format::Png)
            .expect("pola kotor");
        assert_eq!(nama, "foto-versi-2.png");
    }

    #[test]
    fn nama_perangkat_windows_diberi_awalan() {
        assert_eq!(bersihkan_nama("CON", "png", "cadangan.png"), "_CON.png");
        assert_eq!(bersihkan_nama("nul", "pdf", "cadangan.pdf"), "_nul.pdf");
        assert_eq!(
            bersihkan_nama("konsol", "png", "cadangan.png"),
            "konsol.png"
        );
    }

    #[test]
    fn nama_bebas_menambahkan_nomor_urutan() {
        let temp = TempDir::new("naming-bebas");
        std::fs::write(temp.join("foto.png"), b"lama").expect("tulis berkas uji");

        assert_eq!(
            nama_bebas(temp.path(), "foto.png", 10).as_deref(),
            Some("foto (2).png")
        );
        std::fs::write(temp.join("foto (2).png"), b"lama").expect("tulis berkas uji");
        assert_eq!(
            nama_bebas(temp.path(), "foto.png", 10).as_deref(),
            Some("foto (3).png")
        );
    }

    #[test]
    fn nama_bebas_berhenti_saat_batas_tercapai() {
        let temp = TempDir::new("naming-bebas-batas");
        std::fs::write(temp.join("foto.png"), b"lama").expect("tulis berkas uji");
        std::fs::write(temp.join("foto (2).png"), b"lama").expect("tulis berkas uji");

        assert_eq!(nama_bebas(temp.path(), "foto.png", 2), None);
    }

    #[test]
    fn jalur_hasil_konversi_memakai_nama_dari_job() {
        let temp = TempDir::new("naming-job");
        let mut job = ConvertJob {
            id: "job-1".to_string(),
            inputs: vec!["foto.jpg".to_string()],
            page_ranges: Vec::new(),
            op: JobOp::Convert {
                target: Format::Png,
                output_name: None,
            },
            output_dir: temp.path().display().to_string(),
        };

        let bawaan = convert_output_path(&job, Path::new("C:\\data\\foto.jpg"), Format::Png)
            .expect("jalur bawaan");
        assert_eq!(
            bawaan.file_name().and_then(|n| n.to_str()),
            Some("foto.png")
        );

        job.op = JobOp::Convert {
            target: Format::Png,
            output_name: Some("khusus".to_string()),
        };
        let khusus = convert_output_path(&job, Path::new("C:\\data\\foto.jpg"), Format::Png)
            .expect("jalur khusus");
        assert_eq!(
            khusus.file_name().and_then(|n| n.to_str()),
            Some("khusus.png"),
            "ekstensi tujuan ditambahkan otomatis"
        );
    }
}

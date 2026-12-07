//! Penamaan dan lokasi berkas hasil konversi.

use crate::{ConvertError, Format, Result};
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

#[cfg(test)]
mod tests {
    use super::{ensure_not_overwriting_input, output_file_name, output_path};
    use crate::testkit::TempDir;
    use crate::{ConvertError, Format};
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
}

//! Auto-update (PRD bagian 7).
//!
//! Aturan yang dipegang di sini:
//!
//! - Pemeriksaan berjalan di **latar belakang** setelah jendela tampil, tidak
//!   menghalangi startup, dan tidak pernah memasang apa pun sendiri.
//! - Pemasangan **hanya** setelah pengguna menekan tombol; opsi "nanti" berarti
//!   pembaruan dibiarkan menunggu sampai aplikasi ditutup.
//! - Paket unduhan diverifikasi tanda tangannya oleh plugin (minisign) sebelum
//!   dijalankan; tanda tangan salah berarti paket ditolak.

use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, Updater, UpdaterExt};

use crate::error::CommandError;
use crate::events::{EVENT_UPDATE_AVAILABLE, EVENT_UPDATE_PROGRESS};
use crate::state::AppState;

/// Penanda placeholder yang harus diganti pemilik proyek (lihat docs/RILIS.md).
const PENANDA_ENDPOINT: &str = "GANTI-OWNER";
/// Penanda placeholder kunci publik.
const PENANDA_KUNCI: &str = "GANTI_DENGAN_KUNCI_PUBLIK";

/// Informasi pembaruan yang dikirim ke UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct UpdateInfo {
    /// Versi yang sedang terpasang.
    pub current_version: String,
    /// Versi baru yang tersedia.
    pub version: String,
    /// Catatan perubahan dari server rilis.
    pub notes: Option<String>,
    /// Tanggal rilis menurut server.
    pub date: Option<String>,
    /// Alamat paket pembaruan.
    pub download_url: String,
}

impl UpdateInfo {
    fn dari(update: &Update) -> Self {
        Self {
            current_version: update.current_version.clone(),
            version: update.version.clone(),
            notes: update.body.clone(),
            date: update.date.map(|tanggal| tanggal.to_string()),
            download_url: update.download_url.to_string(),
        }
    }
}

/// Hasil pemeriksaan pembaruan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct UpdateStatus {
    /// Versi aplikasi yang sedang berjalan.
    pub current_version: String,
    /// Pembaruan yang tersedia, bila ada.
    pub available: Option<UpdateInfo>,
    /// `true` bila pemeriksaan berhasil dilakukan (walau tidak ada pembaruan).
    pub checked: bool,
    /// Keterangan bila pemeriksaan tidak bisa dilakukan.
    pub error: Option<String>,
}

/// Progres unduh paket pembaruan (event `update-progress`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct UpdateProgress {
    /// Byte yang sudah terunduh.
    pub downloaded: u64,
    /// Ukuran total bila server menyebutkannya.
    pub total: Option<u64>,
    /// Persentase 0–100; `None` bila ukuran total tidak diketahui.
    pub percent: Option<u32>,
}

impl UpdateProgress {
    fn baru(downloaded: u64, total: Option<u64>) -> Self {
        let percent = total
            .filter(|total| *total > 0)
            .map(|total| u32::try_from(downloaded.saturating_mul(100) / total).unwrap_or(100))
            .map(|persen| persen.min(100));
        Self {
            downloaded,
            total,
            percent,
        }
    }
}

/// Pesan bantuan saat konfigurasi pembaruan masih placeholder.
fn belum_dikonfigurasi() -> CommandError {
    CommandError {
        code: "update_not_configured".to_string(),
        message: "Pemeriksaan pembaruan belum dikonfigurasi: endpoint atau kunci publik \
                  masih placeholder. Lihat docs/RILIS.md bagian konfigurasi."
            .to_string(),
    }
}

/// Membangun `Updater` dari konfigurasi aplikasi.
///
/// `UNICONVERT_UPDATER_ENDPOINT` dan `UNICONVERT_UPDATER_PUBKEY` adalah kait
/// pengujian (lihat docs/RILIS.md): memakai endpoint lokal saat menguji alur
/// pembaruan. Keamanan tetap bergantung pada tanda tangan paket, bukan pada
/// endpoint, jadi penggantian endpoint tidak melemahkan verifikasi.
fn siapkan_updater(app: &AppHandle) -> Result<Updater, CommandError> {
    let galat_konfigurasi = |error: tauri_plugin_updater::Error| CommandError {
        code: "update_config".to_string(),
        message: format!(
            "Konfigurasi pembaruan tidak bisa dipakai: {error}. Periksa blok \
             plugins.updater pada src-tauri/tauri.conf.json (docs/RILIS.md)."
        ),
    };

    let mut builder = app.updater_builder();

    if let Ok(endpoint) = std::env::var("UNICONVERT_UPDATER_ENDPOINT") {
        let endpoint = endpoint.trim();
        if !endpoint.is_empty() {
            let url = tauri::Url::parse(endpoint).map_err(|error| CommandError {
                code: "update_endpoint_invalid".to_string(),
                message: format!(
                    "Endpoint pembaruan dari UNICONVERT_UPDATER_ENDPOINT tidak valid: {error}. \
                     Gunakan alamat http(s) lengkap ke latest.json."
                ),
            })?;
            tracing::warn!(%url, "endpoint pembaruan diganti lewat variabel lingkungan");
            builder = builder.endpoints(vec![url]).map_err(galat_konfigurasi)?;
        }
    }

    if let Ok(kunci) = std::env::var("UNICONVERT_UPDATER_PUBKEY") {
        let kunci = kunci.trim();
        if !kunci.is_empty() {
            tracing::warn!("kunci publik pembaruan diganti lewat variabel lingkungan");
            builder = builder.pubkey(kunci.to_string());
        }
    } else if konfigurasi_placeholder(app) {
        return Err(belum_dikonfigurasi());
    }

    builder.build().map_err(galat_konfigurasi)
}

/// `true` bila `plugins.updater` masih berisi nilai contoh.
fn konfigurasi_placeholder(app: &AppHandle) -> bool {
    let konfigurasi = app.config();
    let Some(updater) = konfigurasi.plugins.0.get("updater") else {
        return true;
    };

    let kunci = updater
        .get("pubkey")
        .and_then(|nilai| nilai.as_str())
        .unwrap_or_default();
    let endpoint_placeholder = updater
        .get("endpoints")
        .and_then(|nilai| nilai.as_array())
        .map(|daftar| {
            daftar
                .iter()
                .filter_map(|item| item.as_str())
                .any(|alamat| alamat.contains(PENANDA_ENDPOINT))
        })
        .unwrap_or(true);

    kunci.trim().is_empty() || kunci.contains(PENANDA_KUNCI) || endpoint_placeholder
}

/// Memeriksa pembaruan; **tidak** memasang apa pun (PRD bagian 7).
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<UpdateStatus, CommandError> {
    cek_pembaruan(&app).await
}

/// Mengecek endpoint dan menyimpan pembaruan yang ditemukan.
async fn cek_pembaruan(app: &AppHandle) -> Result<UpdateStatus, CommandError> {
    let updater = siapkan_updater(app)?;
    let versi_sekarang = app.package_info().version.to_string();

    let ditemukan = updater.check().await.map_err(|error| CommandError {
        code: "update_check_failed".to_string(),
        message: format!(
            "Gagal memeriksa pembaruan: {error}. Periksa koneksi internet dan alamat \
             latest.json pada repositori rilis (docs/RILIS.md)."
        ),
    })?;

    match ditemukan {
        Some(update) => {
            let info = UpdateInfo::dari(&update);
            tracing::info!(versi = %info.version, "pembaruan tersedia");
            app.state::<AppState>().set_pembaruan(Some(update));
            if let Err(error) = app.emit(EVENT_UPDATE_AVAILABLE, &info) {
                tracing::warn!(%error, "gagal mengirim event update-available");
            }
            Ok(UpdateStatus {
                current_version: versi_sekarang,
                available: Some(info),
                checked: true,
                error: None,
            })
        }
        None => {
            app.state::<AppState>().set_pembaruan(None);
            tracing::info!(versi = %versi_sekarang, "tidak ada pembaruan");
            Ok(UpdateStatus {
                current_version: versi_sekarang,
                available: None,
                checked: true,
                error: None,
            })
        }
    }
}

/// Status pembaruan untuk tampilan awal UI (tanpa akses jaringan).
#[tauri::command]
pub fn update_status(app: AppHandle) -> UpdateStatus {
    let info = app
        .state::<AppState>()
        .pembaruan()
        .map(|update| UpdateInfo::dari(&update));

    UpdateStatus {
        current_version: app.package_info().version.to_string(),
        available: info,
        checked: false,
        error: None,
    }
}

/// Memasang pembaruan yang sudah ditemukan — hanya setelah pengguna setuju.
///
/// Di Windows aplikasi keluar sendiri setelah pemasang dijalankan.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), CommandError> {
    let update = app
        .state::<AppState>()
        .pembaruan()
        .ok_or_else(|| CommandError {
            code: "no_update".to_string(),
            message: "Belum ada pembaruan yang ditemukan. Tekan \"Cek pembaruan\" lebih dulu."
                .to_string(),
        })?;

    let app_progres = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                let progres = UpdateProgress::baru(chunk as u64, total);
                if let Err(error) = app_progres.emit(EVENT_UPDATE_PROGRESS, &progres) {
                    tracing::warn!(%error, "gagal mengirim event update-progress");
                }
            },
            || {
                tracing::info!("unduhan pembaruan selesai; menjalankan pemasang");
            },
        )
        .await
        .map_err(|error| CommandError {
            code: "update_install_failed".to_string(),
            message: format!(
                "Pembaruan gagal dipasang: {error}. Bisa dicoba lagi, atau unduh installer \
                 manual dari halaman rilis."
            ),
        })?;

    Ok(())
}

/// Menunda pembaruan yang sudah ditemukan ("nanti").
#[tauri::command]
pub fn dismiss_update(app: AppHandle) -> bool {
    let state = app.state::<AppState>();
    let ada = state.ada_pembaruan();
    state.set_pembaruan(None);
    ada
}

/// Pemeriksaan latar belakang: dijalankan setelah jendela tampil, tidak
/// menghalangi startup (PRD 8.3).
pub fn periksa_di_latar(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        match cek_pembaruan(&app).await {
            Ok(status) if status.available.is_none() => {
                tracing::debug!(versi = %status.current_version, "tidak ada pembaruan");
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(
                kode = %error.code,
                pesan = %error.message,
                "pemeriksaan pembaruan dilewati"
            ),
        }
    });
}

/// Mode uji baris perintah untuk membuktikan alur pembaruan tanpa mengklik UI.
///
/// - `--cek-update`: periksa endpoint lalu cetak status sebagai JSON.
/// - `--unduh-update`: seperti di atas, lalu unduh paket dan **verifikasi tanda
///   tangannya** tanpa memasang apa pun.
///
/// Dipakai pada panduan pengujian di `docs/RILIS.md`. Mengembalikan kode keluar
/// bila mode uji dipakai (`0` berhasil, `2` gagal).
pub fn uji_lewat_cli(app: &tauri::App) -> Option<i32> {
    let argumen: Vec<String> = std::env::args().collect();
    let cek = argumen.iter().any(|arg| arg == "--cek-update");
    let unduh = argumen.iter().any(|arg| arg == "--unduh-update");
    if !cek && !unduh {
        return None;
    }

    // Biner Windows adalah subsystem GUI sehingga stdout tidak selalu terlihat;
    // `--laporan <berkas>` menulis hasil sebagai JSON ke berkas.
    let laporan: Option<String> = argumen
        .iter()
        .position(|arg| arg == "--laporan")
        .and_then(|posisi| argumen.get(posisi + 1))
        .cloned();

    let handle = app.handle().clone();
    let hasil: Result<(UpdateStatus, Option<usize>), CommandError> =
        tauri::async_runtime::block_on(async move {
            let status = cek_pembaruan(&handle).await?;
            if !unduh {
                return Ok((status, None));
            }

            let update = handle
                .state::<AppState>()
                .pembaruan()
                .ok_or_else(|| CommandError {
                    code: "no_update".to_string(),
                    message: "Tidak ada pembaruan yang bisa diunduh.".to_string(),
                })?;

            // `download` memverifikasi tanda tangan paket sebelum mengembalikan byte.
            let bytes = update
                .download(|_chunk, _total| {}, || {})
                .await
                .map_err(|error| CommandError {
                    code: "update_signature".to_string(),
                    message: format!("Paket pembaruan ditolak: {error}"),
                })?;

            Ok((status, Some(bytes.len())))
        });

    match hasil {
        Ok((status, ukuran)) => {
            let isi = serde_json::json!({
                "status": if status.available.is_some() { "tersedia" } else { "terbaru" },
                "versi_sekarang": status.current_version,
                "versi_baru": status.available.as_ref().map(|info| info.version.clone()),
                "catatan": status.available.as_ref().and_then(|info| info.notes.clone()),
                "paket_byte": ukuran,
            });
            tulis_laporan(&isi, laporan.as_deref());
            Some(0)
        }
        Err(error) => {
            let isi = serde_json::json!({
                "status": "gagal",
                "kode": error.code,
                "pesan": error.message,
            });
            tulis_laporan(&isi, laporan.as_deref());
            Some(2)
        }
    }
}

/// Mencetak hasil uji ke stdout (bila ada) dan, bila diminta, ke berkas JSON.
///
/// Biner Windows memakai subsystem GUI sehingga stdout bisa tidak tersedia;
/// karena itu penulisan memakai `writeln!` yang hasilnya boleh gagal, bukan
/// `println!` yang akan panic ("handle is invalid").
fn tulis_laporan(isi: &serde_json::Value, jalur: Option<&str>) {
    use std::io::Write;

    let teks = isi.to_string();
    let _ = writeln!(std::io::stdout(), "{teks}");

    let Some(jalur) = jalur else { return };
    if let Err(error) = std::fs::write(jalur, format!("{teks}\n")) {
        tracing::error!("laporan tidak bisa ditulis ke {jalur}: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::{belum_dikonfigurasi, UpdateProgress};

    #[test]
    fn persentase_progres_dihitung_dari_total() {
        assert_eq!(UpdateProgress::baru(0, Some(1000)).percent, Some(0));
        assert_eq!(UpdateProgress::baru(500, Some(1000)).percent, Some(50));
        assert_eq!(UpdateProgress::baru(1000, Some(1000)).percent, Some(100));
        assert_eq!(
            UpdateProgress::baru(2000, Some(1000)).percent,
            Some(100),
            "tidak boleh melewati 100"
        );
    }

    #[test]
    fn progres_tanpa_total_tidak_mengarang_persentase() {
        let progres = UpdateProgress::baru(1234, None);
        assert_eq!(progres.percent, None);
        assert_eq!(progres.downloaded, 1234);
    }

    #[test]
    fn total_nol_tidak_membagi_dengan_nol() {
        assert_eq!(UpdateProgress::baru(10, Some(0)).percent, None);
    }

    #[test]
    fn pesan_belum_dikonfigurasi_mengarahkan_ke_dokumen() {
        let error = belum_dikonfigurasi();
        assert_eq!(error.code, "update_not_configured");
        assert!(error.message.contains("docs/RILIS.md"));
    }
}

//! Antrean batch: worker pool terbatas, status per pekerjaan, progres, jeda,
//! pembatalan, dan isolasi kegagalan (PRD FR-04, FR-05, FR-09, 6.7, 8.3).
//!
//! Rancangan singkat:
//!
//! - Semua item direncanakan lebih dulu (folder tujuan, pola nama, kebijakan
//!   berkas yang sudah ada). Rencana yang mustahil (folder hilang, nama tidak
//!   bisa dipakai) langsung ditandai gagal tanpa menjalankan konversi.
//! - Jumlah pekerja = `parallelism`, dan saluran kerja bersifat *bounded*
//!   (kapasitas `parallelism * 2`) sehingga antrean tidak menumpuk tanpa batas.
//! - Setiap pekerjaan dijalankan lewat `tokio::spawn`, jadi panic di dalam
//!   satu job tertangkap sebagai `JoinError` dan job lain tetap berjalan.
//! - Pembatalan memakai satu `CancellationToken` yang dibagikan ke semua job;
//!   pembatalan menghentikan pekerjaan yang sedang berjalan dan menandai sisa
//!   antrean sebagai dibatalkan.
//! - Jeda hanya menahan pekerjaan **baru**; job yang sedang berjalan
//!   diselesaikan agar tidak ada hasil setengah jadi.

use crate::{
    ensure_not_overwriting_input, nama_bebas, new_token, run_convert, terapkan_pola,
    CancellationToken, ConvertError, ConvertJob, Format, JobOp, Progress, ProgressSender, Registry,
    Result,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::{mpsc, Notify};

/// Batas jumlah item dalam satu antrean (PRD 8.3: antrean bounded).
pub const MAX_ITEMS: usize = 5_000;

/// Batas atas jumlah pekerja paralel.
pub const MAX_PARALLEL: usize = 64;

/// Batas percobaan pencarian nama bebas saat kebijakan "ganti nama".
const MAKS_GANTI_NAMA: usize = 999;

/// Status satu pekerjaan di antrean.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    /// Menunggu giliran.
    Queued,
    /// Sedang dikerjakan.
    Running,
    /// Selesai dan hasil tertulis.
    Done,
    /// Gagal; lihat `code` dan `message`.
    Failed,
    /// Dilewati karena berkas tujuan sudah ada (kebijakan "lewati").
    Skipped,
    /// Dibatalkan pengguna.
    Cancelled,
}

impl JobState {
    /// `true` bila status ini tidak akan berubah lagi.
    pub fn is_final(self) -> bool {
        matches!(
            self,
            JobState::Done | JobState::Failed | JobState::Skipped | JobState::Cancelled
        )
    }
}

/// Tindakan ketika berkas tujuan sudah ada (FR-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum FileExistsPolicy {
    /// Timpa berkas lama (penulisan tetap atomik).
    Overwrite,
    /// Lewati berkas itu.
    Skip,
    /// Pakai nama baru: `foto (2).png`.
    Rename,
}

/// Pengaturan keluaran untuk seluruh antrean (FR-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct QueueOutputSettings {
    /// Folder tujuan; kosong berarti folder asal tiap berkas.
    pub dir: String,
    /// Pola nama: `{nama}`, `{nomor}`, `{format}`.
    pub name_pattern: String,
    /// Tindakan bila berkas tujuan sudah ada.
    pub on_exists: FileExistsPolicy,
}

impl Default for QueueOutputSettings {
    fn default() -> Self {
        Self {
            dir: String::new(),
            name_pattern: crate::naming::POLA_BAWAAN.to_string(),
            // Bawaan paling aman: jangan pernah menimpa tanpa diminta.
            on_exists: FileExistsPolicy::Rename,
        }
    }
}

/// Pengaturan antrean.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct QueueSettings {
    /// Jumlah pekerja paralel; `0` berarti otomatis (core fisik - 1).
    pub parallelism: usize,
    /// Pengaturan keluaran.
    pub output: QueueOutputSettings,
}

impl QueueSettings {
    /// Jumlah pekerja yang benar-benar dipakai (dijepit ke batas aman).
    pub fn worker_count(&self) -> usize {
        let diminta = if self.parallelism == 0 {
            crate::cpu::default_threads()
        } else {
            self.parallelism
        };
        diminta.clamp(1, MAX_PARALLEL)
    }
}

/// Satu berkas yang diminta dikonversi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct QueueItemRequest {
    /// Jalur berkas masukan.
    pub input: String,
    /// Format tujuan.
    pub target: Format,
}

/// Permintaan menjalankan satu antrean.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct QueueRequest {
    /// Identitas antrean; dipakai untuk menyusun id tiap job.
    pub id: String,
    /// Berkas yang akan dikonversi, sesuai urutan tampil di UI.
    pub items: Vec<QueueItemRequest>,
    /// Pengaturan antrean.
    pub settings: QueueSettings,
}

impl QueueRequest {
    /// Validasi bentuk permintaan sebelum antrean dijalankan.
    pub fn validate(&self) -> Result<()> {
        if self.items.is_empty() {
            return Err(ConvertError::InvalidInputCount { count: 0 });
        }
        if self.items.len() > MAX_ITEMS {
            return Err(ConvertError::LimitExceeded {
                reason: format!(
                    "antrean dibatasi {MAX_ITEMS} berkas sekali jalan, diterima {}",
                    self.items.len()
                ),
            });
        }
        Ok(())
    }
}

/// Kabar status satu item antrean (dikirim ke UI lewat event).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct QueueItemUpdate {
    /// Job yang dilaporkan (`<id antrean>:<indeks>`).
    pub job_id: String,
    /// Posisi item di antrean (0-based).
    pub index: usize,
    /// Berkas masukan.
    pub input: String,
    /// Format tujuan.
    pub target: Format,
    /// Status terbaru.
    pub state: JobState,
    /// Persentase 0.0–100.0.
    pub percent: f32,
    /// Keterangan singkat siap tampil.
    pub message: String,
    /// Jalur hasil bila sudah tertulis.
    pub output_path: Option<String>,
    /// Kode kesalahan stabil bila gagal.
    pub code: Option<String>,
}

impl QueueItemUpdate {
    fn baru(
        job_id: impl Into<String>,
        index: usize,
        input: impl Into<String>,
        target: Format,
        state: JobState,
        percent: f32,
        message: impl Into<String>,
    ) -> Self {
        Self {
            job_id: job_id.into(),
            index,
            input: input.into(),
            target,
            state,
            percent: percent.clamp(0.0, 100.0),
            message: message.into(),
            output_path: None,
            code: None,
        }
    }
}

/// Ringkasan akhir satu antrean.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct QueueSummary {
    /// Identitas antrean.
    pub id: String,
    /// Jumlah item.
    pub total: usize,
    /// Berhasil.
    pub done: usize,
    /// Gagal.
    pub failed: usize,
    /// Dilewati.
    pub skipped: usize,
    /// Dibatalkan.
    pub cancelled: usize,
    /// Durasi total dalam milidetik.
    pub duration_ms: u64,
}

impl QueueSummary {
    /// `true` bila seluruh item berhasil tanpa gagal, batal, atau dilewati.
    pub fn all_succeeded(&self) -> bool {
        self.done == self.total
    }
}

/// Peristiwa yang dipancarkan scheduler.
#[derive(Debug, Clone)]
pub enum QueueEvent {
    /// Status satu item berubah.
    Item(QueueItemUpdate),
    /// Antrean selesai seluruhnya.
    Finished(QueueSummary),
}

/// Kendali antrean yang bisa dipakai dari UI kapan saja.
#[derive(Clone)]
pub struct QueueControl {
    paused: Arc<AtomicBool>,
    cancel: CancellationToken,
    notify: Arc<Notify>,
}

impl QueueControl {
    /// Kendali baru: berjalan, belum dibatalkan.
    pub fn new() -> Self {
        Self {
            paused: Arc::new(AtomicBool::new(false)),
            cancel: new_token(),
            notify: Arc::new(Notify::new()),
        }
    }

    /// Menahan pekerjaan baru (job yang sedang berjalan diselesaikan).
    pub fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
    }

    /// Melanjutkan antrean setelah jeda.
    pub fn resume(&self) {
        if !self.paused.swap(false, Ordering::SeqCst) {
            return;
        }
        // Bangunkan semua pekerja yang sedang menunggu izin.
        self.notify.notify_waiters();
    }

    /// Membatalkan antrean: job berjalan dihentikan, sisanya ditandai batal.
    pub fn cancel(&self) {
        self.cancel.cancel();
        self.notify.notify_waiters();
    }

    /// `true` bila antrean dalam keadaan jeda.
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    /// `true` bila antrean sudah dibatalkan.
    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// Token pembatalan yang dibagikan ke setiap job.
    pub fn token(&self) -> CancellationToken {
        self.cancel.clone()
    }

    /// Menunggu sampai boleh mulai; `false` berarti antrean dibatalkan.
    async fn izin_jalan(&self) -> bool {
        loop {
            if self.is_cancelled() {
                return false;
            }
            if !self.is_paused() {
                return true;
            }
            let bangun = self.notify.notified();
            // Periksa ulang setelah berlangganan agar sinyal tidak terlewat.
            if self.is_cancelled() {
                return false;
            }
            if !self.is_paused() {
                return true;
            }
            bangun.await;
        }
    }
}

impl Default for QueueControl {
    fn default() -> Self {
        Self::new()
    }
}

/// Data tetap satu item, dipakai saat menyusun event.
struct Meta {
    job_id: String,
    input: String,
    target: Format,
}

/// Hasil perencanaan satu item.
enum Rencana {
    Jalan(Box<ConvertJob>),
    Dilewati(String),
    Gagal(ConvertError),
}

/// Id job untuk item ke-`index`: `<id antrean>:<index>`.
fn job_id_untuk(antrean: &str, index: usize) -> String {
    format!("{antrean}:{index}")
}

/// Mengambil indeks item dari id job (`antrean:12` → `12`).
fn indeks_dari(job_id: &str) -> Option<usize> {
    job_id
        .rsplit_once(':')
        .and_then(|(_, indeks)| indeks.parse().ok())
}

/// Folder tujuan suatu item: pilihan pengguna, atau folder asal berkas.
fn pilih_folder(input: &Path, settings: &QueueOutputSettings) -> Result<PathBuf> {
    let diminta = settings.dir.trim();
    let folder = if diminta.is_empty() {
        input
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    } else {
        PathBuf::from(diminta)
    };

    if !folder.is_dir() {
        return Err(ConvertError::OutputDirUnavailable {
            path: folder.display().to_string(),
        });
    }
    Ok(folder)
}

/// Menyusun rencana satu item tanpa menyentuh berkas apa pun.
fn rencanakan(
    antrean: &str,
    index: usize,
    item: &QueueItemRequest,
    settings: &QueueOutputSettings,
) -> Rencana {
    let input = Path::new(&item.input);
    if !input.is_file() {
        return Rencana::Gagal(ConvertError::InputNotFound {
            path: item.input.clone(),
        });
    }

    let folder = match pilih_folder(input, settings) {
        Ok(folder) => folder,
        Err(error) => return Rencana::Gagal(error),
    };

    let nama = match terapkan_pola(&settings.name_pattern, input, index + 1, item.target) {
        Ok(nama) => nama,
        Err(error) => return Rencana::Gagal(error),
    };

    let nama_final = match settings.on_exists {
        FileExistsPolicy::Overwrite => nama,
        FileExistsPolicy::Skip => {
            if folder.join(&nama).exists() {
                return Rencana::Dilewati(nama);
            }
            nama
        }
        FileExistsPolicy::Rename => match nama_bebas(&folder, &nama, MAKS_GANTI_NAMA) {
            Some(nama_bebas) => nama_bebas,
            None => {
                return Rencana::Gagal(ConvertError::LimitExceeded {
                    reason: format!(
                        "tidak ada nama berkas yang bebas untuk \"{nama}\" di folder {}",
                        folder.display()
                    ),
                })
            }
        },
    };

    let tujuan = folder.join(&nama_final);
    if let Err(error) = ensure_not_overwriting_input(input, &tujuan) {
        return Rencana::Gagal(error);
    }

    Rencana::Jalan(Box::new(ConvertJob {
        id: job_id_untuk(antrean, index),
        inputs: vec![item.input.clone()],
        page_ranges: Vec::new(),
        op: JobOp::Convert {
            target: item.target,
            output_name: Some(nama_final),
        },
        output_dir: folder.display().to_string(),
    }))
}

/// Pengirim status item: menjaga agar status akhir tidak tertimpa progres telat.
struct Pelapor {
    events: mpsc::UnboundedSender<QueueEvent>,
    meta: Arc<Vec<Meta>>,
    states: Arc<Mutex<Vec<JobState>>>,
}

impl Pelapor {
    fn kirim(&self, update: QueueItemUpdate) {
        // Penerima boleh sudah hilang (jendela ditutup): abaikan.
        let _ = self.events.send(QueueEvent::Item(update));
    }

    /// Mengunci daftar status; data tetap konsisten walau ada panic di tempat lain.
    fn kunci(&self) -> std::sync::MutexGuard<'_, Vec<JobState>> {
        self.states
            .lock()
            .unwrap_or_else(|racun| racun.into_inner())
    }

    fn mulai(&self, index: usize, message: &str) {
        {
            let mut states = self.kunci();
            if states.get(index).copied().is_none_or(JobState::is_final) {
                return;
            }
            states[index] = JobState::Running;
        }
        self.kirim(QueueItemUpdate::baru(
            self.meta[index].job_id.clone(),
            index,
            self.meta[index].input.clone(),
            self.meta[index].target,
            JobState::Running,
            0.0,
            message,
        ));
    }

    fn persen(&self, index: usize, persen: f32, message: String) {
        {
            let states = self.kunci();
            if states.get(index).copied().is_none_or(JobState::is_final) {
                return;
            }
        }
        self.kirim(QueueItemUpdate::baru(
            self.meta[index].job_id.clone(),
            index,
            self.meta[index].input.clone(),
            self.meta[index].target,
            JobState::Running,
            persen,
            message,
        ));
    }

    fn akhir(
        &self,
        index: usize,
        state: JobState,
        persen: f32,
        message: String,
        output_path: Option<String>,
        code: Option<String>,
    ) {
        {
            let mut states = self.kunci();
            if states.get(index).copied().is_none_or(JobState::is_final) {
                return;
            }
            states[index] = state;
        }
        let mut update = QueueItemUpdate::baru(
            self.meta[index].job_id.clone(),
            index,
            self.meta[index].input.clone(),
            self.meta[index].target,
            state,
            persen,
            message,
        );
        update.output_path = output_path;
        update.code = code;
        self.kirim(update);
    }
}

/// Menjalankan seluruh item antrean sampai selesai, batal, atau gagal.
///
/// Fungsi ini selalu mengembalikan ringkasan; kegagalan per item dilaporkan
/// lewat event dan tidak pernah menghentikan antrean (FR-09).
pub async fn run_queue(
    registry: Arc<Registry>,
    request: QueueRequest,
    control: QueueControl,
    events: mpsc::UnboundedSender<QueueEvent>,
) -> QueueSummary {
    let mulai = Instant::now();
    let jumlah = request.items.len();
    let pekerja = request.settings.worker_count();
    let antrean_id = request.id.clone();

    tracing::info!(
        antrean = %antrean_id,
        item = jumlah,
        pekerja,
        paralel_diminta = request.settings.parallelism,
        "antrean dimulai"
    );

    // 1. Rencanakan semua item sebelum ada pekerjaan yang berjalan.
    let mut meta: Vec<Meta> = Vec::with_capacity(jumlah);
    let mut states: Vec<JobState> = vec![JobState::Queued; jumlah];
    let mut jobs: Vec<Option<Box<ConvertJob>>> = Vec::with_capacity(jumlah);
    let mut kabar_awal: Vec<QueueItemUpdate> = Vec::new();

    for (index, item) in request.items.iter().enumerate() {
        let job_id = job_id_untuk(&antrean_id, index);
        meta.push(Meta {
            job_id: job_id.clone(),
            input: item.input.clone(),
            target: item.target,
        });

        match rencanakan(&antrean_id, index, item, &request.settings.output) {
            Rencana::Jalan(job) => jobs.push(Some(job)),
            Rencana::Dilewati(nama) => {
                states[index] = JobState::Skipped;
                jobs.push(None);
                kabar_awal.push(QueueItemUpdate::baru(
                    job_id,
                    index,
                    item.input.clone(),
                    item.target,
                    JobState::Skipped,
                    100.0,
                    format!("Dilewati: {nama} sudah ada"),
                ));
            }
            Rencana::Gagal(error) => {
                states[index] = JobState::Failed;
                jobs.push(None);
                let mut update = QueueItemUpdate::baru(
                    job_id,
                    index,
                    item.input.clone(),
                    item.target,
                    JobState::Failed,
                    0.0,
                    error.to_string(),
                );
                update.code = Some(error.code().to_string());
                kabar_awal.push(update);
            }
        }
    }

    let meta = Arc::new(meta);
    let states = Arc::new(Mutex::new(states));
    let jobs = Arc::new(jobs);

    let pelapor = Pelapor {
        events: events.clone(),
        meta: Arc::clone(&meta),
        states: Arc::clone(&states),
    };
    for update in kabar_awal {
        pelapor.kirim(update);
    }

    // 2. Progres dari converter diteruskan sebagai status item.
    let (progress_tx, mut progress_rx) = mpsc::unbounded_channel::<Progress>();
    let pelapor_pompa = Pelapor {
        events: events.clone(),
        meta: Arc::clone(&meta),
        states: Arc::clone(&states),
    };
    let pemompa = tokio::spawn(async move {
        while let Some(progress) = progress_rx.recv().await {
            if let Some(index) = indeks_dari(&progress.job_id) {
                pelapor_pompa.persen(index, progress.percent, progress.message);
            }
        }
    });

    // 3. Saluran kerja bounded: paling banyak `pekerja * 2` item menunggu.
    let (kerja_tx, kerja_rx) = mpsc::channel::<usize>(pekerja.saturating_mul(2));
    let kerja_rx = Arc::new(tokio::sync::Mutex::new(kerja_rx));

    let daftar_indeks: Vec<usize> = jobs
        .iter()
        .enumerate()
        .filter_map(|(index, job)| job.as_ref().map(|_| index))
        .collect();
    let pengumpan = tokio::spawn(async move {
        for index in daftar_indeks {
            if kerja_tx.send(index).await.is_err() {
                break;
            }
        }
    });

    // 4. Pekerja: satu task per slot paralel.
    let mut pekerja_handle = Vec::with_capacity(pekerja);
    for _ in 0..pekerja {
        let kerja_rx = Arc::clone(&kerja_rx);
        let jobs = Arc::clone(&jobs);
        let registry = Arc::clone(&registry);
        let control = control.clone();
        let progress_tx = progress_tx.clone();
        let id_pekerja = antrean_id.clone();
        let pelapor = Pelapor {
            events: events.clone(),
            meta: Arc::clone(&meta),
            states: Arc::clone(&states),
        };

        pekerja_handle.push(tokio::spawn(async move {
            let antrean_id = id_pekerja;
            loop {
                let berikut = {
                    let mut rx = kerja_rx.lock().await;
                    rx.recv().await
                };
                let Some(index) = berikut else { break };

                // Jeda dan pembatalan hanya berpengaruh sebelum job dimulai.
                if !control.izin_jalan().await {
                    pelapor.akhir(
                        index,
                        JobState::Cancelled,
                        0.0,
                        "Dibatalkan sebelum mulai".to_string(),
                        None,
                        None,
                    );
                    continue;
                }

                let Some(job) = jobs.get(index).and_then(|job| job.as_ref()) else {
                    continue;
                };

                pelapor.mulai(index, "Dikerjakan");
                let job = (**job).clone();
                let registry_job = Arc::clone(&registry);
                let progres = ProgressSender::new(progress_tx.clone());
                let token = control.token();

                // `spawn` + `JoinError` = panic tertangkap per job (PRD 6.7).
                let tugas =
                    tokio::spawn(async move { run_convert(&registry_job, &job, progres, token).await });

                match tugas.await {
                    Ok(Ok(output)) => pelapor.akhir(
                        index,
                        JobState::Done,
                        100.0,
                        "Selesai".to_string(),
                        Some(output.output_path.clone()),
                        None,
                    ),
                    Ok(Err(ConvertError::Cancelled)) => pelapor.akhir(
                        index,
                        JobState::Cancelled,
                        0.0,
                        "Dibatalkan".to_string(),
                        None,
                        None,
                    ),
                    Ok(Err(error)) => {
                        tracing::warn!(
                            antrean = %antrean_id,
                            indeks = index,
                            kode = error.code(),
                            pesan = %error,
                            "satu item antrean gagal"
                        );
                        pelapor.akhir(
                            index,
                            JobState::Failed,
                            0.0,
                            error.to_string(),
                            None,
                            Some(error.code().to_string()),
                        );
                    }
                    Err(join) => {
                        let pesan = if join.is_panic() {
                            "Pekerjaan berhenti karena kesalahan internal; berkas lain tetap diproses"
                        } else {
                            "Pekerjaan berhenti tidak normal"
                        };
                        tracing::error!(
                            antrean = %antrean_id,
                            indeks = index,
                            "tugas konversi berhenti: {pesan}"
                        );
                        pelapor.akhir(
                            index,
                            JobState::Failed,
                            0.0,
                            pesan.to_string(),
                            None,
                            Some("internal_error".to_string()),
                        );
                    }
                }
            }
        }));
    }

    // 5. Tunggu pekerja selesai, lalu pompa progres.
    if let Err(error) = pengumpan.await {
        tracing::warn!("pengumpan antrean berhenti tidak normal: {error}");
    }
    for handle in pekerja_handle {
        if let Err(error) = handle.await {
            tracing::error!("pekerja antrean berhenti tidak normal: {error}");
        }
    }
    drop(progress_tx);
    if let Err(error) = pemompa.await {
        tracing::warn!("pemompa progres antrean berhenti tidak normal: {error}");
    }

    // 6. Bersihkan berkas sementara yang mungkin tertinggal.
    let mut folder: Vec<PathBuf> = jobs
        .iter()
        .flatten()
        .map(|job| PathBuf::from(&job.output_dir))
        .collect();
    folder.sort();
    folder.dedup();
    for direktori in &folder {
        let dibersihkan = crate::hapus_sampah_sementara(direktori);
        if dibersihkan > 0 {
            tracing::warn!(
                folder = %direktori.display(),
                jumlah = dibersihkan,
                "berkas sementara yatim dibersihkan"
            );
        }
    }

    // 7. Ringkasan.
    let akhir: Vec<JobState> = {
        let states = states.lock().unwrap_or_else(|racun| racun.into_inner());
        states.clone()
    };

    let mut summary = QueueSummary {
        id: antrean_id.clone(),
        total: jumlah,
        done: 0,
        failed: 0,
        skipped: 0,
        cancelled: 0,
        duration_ms: 0,
    };
    for state in &akhir {
        match state {
            JobState::Done => summary.done += 1,
            JobState::Failed => summary.failed += 1,
            JobState::Skipped => summary.skipped += 1,
            JobState::Cancelled => summary.cancelled += 1,
            JobState::Queued | JobState::Running => {
                tracing::error!("item antrean tidak pernah mencapai status akhir");
                summary.failed += 1;
            }
        }
    }
    summary.duration_ms = u64::try_from(mulai.elapsed().as_millis()).unwrap_or(u64::MAX);

    tracing::info!(
        antrean = %antrean_id,
        selesai = summary.done,
        gagal = summary.failed,
        dilewati = summary.skipped,
        dibatalkan = summary.cancelled,
        durasi_ms = summary.duration_ms,
        "antrean berakhir"
    );

    let _ = events.send(QueueEvent::Finished(summary.clone()));
    summary
}

# PRD: UniConvert – Tools Konversi File Pribadi (Rust + Tauri)

*Versi 1.2 (Final) · Desember 2026 · Proyek pribadi, tidak untuk distribusi publik*

**Revisi 1.1:** menambah bagian 16 (Identitas Visual dan Logo) dan kriteria terkait.
**Revisi 1.2:** logo diperbarui ke `UniConvert.png` (1280×1280); temuan dan keputusan di bagian 16 disesuaikan.

**Status:** dokumen final sebagai acuan pengembangan. Perubahan selanjutnya dicatat sebagai revisi bernomor.

**Ringkasan keputusan utama:**
- **Stack:** Rust + Tauri v2 + React/TypeScript; target Windows 10/11 x64.
- **Prinsip dependensi:** native-first; Pandoc tidak dipakai; FFmpeg sebagai komponen yang diunduh; LibreOffice dan Tesseract opsional dan tidak di-bundle.
- **Ukuran:** installer inti < 15 MB.
- **Pembaruan:** auto-update lewat `tauri-plugin-updater` dan GitHub Releases.
- **Kualitas:** pengujian ketat dengan gerbang kualitas di CI.
- **UI:** tema gelap saja; pratinjau, estimasi ukuran, dan notifikasi Windows.
- **Identitas:** nama final **UniConvert** (subjudul "Offline File Converter"); logo sudah ada, perlu disiapkan aset turunannya (bagian 16).

---

## 1. Ringkasan

UniConvert adalah aplikasi desktop pribadi (target utama **Windows**) untuk mengonversi berbagai jenis file dari satu tempat: gambar, PDF (termasuk **merge**), data, audio, video, dan dokumen. Semua berjalan lokal. Inti ditulis dalam **Rust**, antarmuka memakai **Tauri v2** + React + TypeScript.

**Prinsip desain:**
1. **Kecil:** installer inti kecil; komponen besar bersifat opsional.
2. **Native-first:** pakai crate Rust bila hasilnya memadai.
3. **Minim bug:** pengujian ketat dan gerbang kualitas otomatis.
4. **Update otomatis:** perubahan cukup di-push, aplikasi memperbarui diri.

## 2. Tujuan dan Non-Tujuan

### Tujuan
1. Konversi file yang paling sering dipakai dari satu jendela.
2. Merge dan split PDF yang cepat.
3. Batch: banyak file sekaligus dengan antrean.
4. Arsitektur modular agar format baru mudah ditambah.
5. **Ringan:** installer inti < 15 MB, idle hemat sumber daya (lihat bagian 8).
6. Auto-update tanpa build manual.
7. Sarana belajar Rust pada proyek nyata.

### Non-Tujuan
- Tidak untuk dijual atau didistribusikan ke publik.
- Tidak perlu multi-bahasa, aksesibilitas penuh, atau telemetri.
- Tema hanya **gelap** (tidak ada mode terang atau pengalih tema).
- Tidak perlu macOS/Linux (boleh nanti jika kebetulan jalan).
- Bukan editor file.

## 3. Cakupan Format

**P0** = dikerjakan lebih dulu, **P1** = menyusul, **P2** = jika sempat.

| Kategori | Masukan | Keluaran | Prioritas | Mesin |
|---|---|---|---|---|
| **PDF tools** | PDF, gambar | **Merge**, split, putar, hapus halaman, kompres, sandi, PDF ↔ gambar | P0 | Native |
| **Gambar** | JPG, PNG, WEBP, GIF, BMP, TIFF, SVG | JPG, PNG, WEBP, GIF, BMP, TIFF, PDF, ICO | P0 | Native |
| **Data** | CSV, TSV, JSON, XML, XLSX | CSV, JSON, XML, XLSX | P0 | Native |
| **Teks/markup** | TXT, MD, HTML | TXT, MD, HTML | P0 | Native |
| **Audio** | MP3, WAV, FLAC, AAC, OGG, M4A, OPUS | MP3, WAV, FLAC, AAC, OGG, M4A, OPUS | P0 | FFmpeg (komponen) |
| **Video** | MP4, MKV, MOV, AVI, WEBM | MP4, MKV, WEBM, GIF, ekstrak audio | P0 | FFmpeg (komponen) |
| **Gambar HEIC/AVIF** | HEIC, AVIF | JPG, PNG | P1 | Native |
| **Arsip** | ZIP, 7Z, TAR.GZ, RAR (ekstrak) | ZIP, 7Z, TAR.GZ | P1 | Native |
| **DOCX → TXT/HTML** | DOCX | TXT, HTML (teks dan struktur dasar) | P1 | Native |
| **Office → PDF** | DOCX, PPTX, XLSX, ODT, ODP | PDF | P2 | LibreOffice (opsional) |
| **OCR** | PDF/gambar pindaian | TXT, PDF dapat dicari | P2 | Tesseract (opsional) |
| **E-book** | EPUB | TXT, HTML | P2 | Native |
| **RAW, Font, Subtitle** | – | – | P2 | – |

## 4. Strategi Dependensi (Native-First)

### 4.1 Apakah LibreOffice dan Pandoc wajib? **Tidak.**

| Alat | Status | Alasan |
|---|---|---|
| **Pandoc** | **Dihapus** | Fungsi yang dipakai (MD/HTML/TXT) bisa ditangani crate Rust (`comrak`, `htmd`). Ukurannya besar dan tidak sepadan. |
| **LibreOffice** | **Opsional (P2)** | Satu-satunya jalan realistis untuk DOCX/PPTX → PDF dengan layout akurat; belum ada padanan Rust yang memadai. Ukuran sangat besar, jadi **tidak di-bundle**. Dipakai hanya jika sudah terpasang di laptop; jika tidak ada, fitur itu dinonaktifkan dengan pesan jelas. |
| **FFmpeg** | **Komponen terpisah** | Belum ada pengganti Rust yang praktis untuk video dan encoding audio lengkap. Tidak masuk installer; diunduh sekali ke folder data aplikasi saat pertama dipakai (atau memakai FFmpeg yang sudah ada di PATH). |
| **Tesseract** | **Opsional (P2)** | Sama seperti LibreOffice; hanya jika terpasang. |

### 4.2 Pusat Komponen
Aplikasi memiliki halaman kecil **Komponen** yang menampilkan status tiap alat eksternal (ditemukan/tidak, versi, lokasi) dan tombol **Unduh** untuk FFmpeg. Saat startup, aplikasi memeriksa komponen yang dibutuhkan dan hanya menonaktifkan fitur yang terkait.

### 4.3 Konsekuensi
Dengan pendekatan ini, installer inti hanya berisi aplikasi Tauri + semua adapter native, sehingga tetap kecil. Fitur yang bergantung alat eksternal tetap tersedia setelah komponennya ada.

## 5. Persyaratan Fungsional

### Inti (P0)
- **FR-01 Tambah file:** drag-and-drop dan tombol pilih file/folder.
- **FR-02 Deteksi format:** berdasarkan isi file (crate `infer`), ekstensi sebagai cadangan.
- **FR-03 Daftar format tujuan:** hanya tampilkan tujuan valid untuk file terpilih.
- **FR-04 Antrean batch:** banyak file, status per file, progres, jeda, batal.
- **FR-05 Pengaturan keluaran:** folder tujuan, pola nama, kebijakan file ada (timpa/lewati/ganti nama).
- **FR-06 Preset kualitas:** Kecil, Seimbang, Terbaik; opsi lanjutan bertahap.
- **FR-07 Merge PDF:** gabungkan banyak PDF (dan gambar); urutan dapat diatur dengan drag-and-drop; pilih rentang halaman per file.
- **FR-08 Operasi PDF dasar:** split, putar, hapus halaman, proteksi/hapus sandi.
- **FR-09 Error yang jelas:** satu file gagal tidak menghentikan antrean; pesan mudah dibaca; ada log.
- **FR-10 Auto-update:** periksa pembaruan saat startup dan lewat tombol manual; tampilkan versi baru dan catatan perubahan; pasang setelah pengguna setuju.
- **FR-11 Pusat Komponen:** lihat status alat eksternal dan unduh FFmpeg.

### Tambahan
- **FR-12 Preset tersimpan (P1)**, **FR-13 Riwayat (P1)**.
- **FR-14 Graf konversi multi-langkah (P1):** lihat bagian 6.6.
- **FR-15 Klik kanan Windows (P2)**, **FR-16 CLI (P2)**.
- **FR-17 Tema gelap (P0):** satu tema gelap tetap, tanpa pengalih tema.
- **FR-18 Pratinjau (P1):** pratinjau gambar dan miniatur halaman PDF sebelum konversi; pada merge PDF, miniatur membantu mengatur urutan.
- **FR-19 Estimasi ukuran hasil (P1):** perkiraan ukuran file keluaran sebelum konversi, ditandai sebagai perkiraan (±). Paling akurat untuk gambar dan audio; untuk video berupa kisaran.
- **FR-20 Notifikasi Windows (P1):** notifikasi saat antrean selesai atau ada kegagalan, dengan tombol buka folder hasil.

## 6. Arsitektur

### 6.1 Stack

| Lapisan | Pilihan |
|---|---|
| Bahasa inti | Rust (stable) |
| Kerangka desktop | Tauri v2 |
| Frontend | React + TypeScript + Vite |
| Async dan paralel | `tokio`, `rayon` |
| Serialisasi | `serde`, `serde_json` |
| Error | `thiserror`, `anyhow` |
| Log | `tracing` |
| Penyimpanan | `rusqlite` (preset dan riwayat, P1) |
| Graf | `petgraph` (P1) |
| Deteksi tipe | `infer` |
| Update | `tauri-plugin-updater` |
| Notifikasi | `tauri-plugin-notification` |
| Unduh komponen | `reqwest` (fitur minimal, rustls) + verifikasi checksum SHA-256 |

### 6.2 Diagram

```
┌────────────────────────────────────────────┐
│  UI (React + TS di Tauri webview)          │
│  Drag-drop · Antrean · Komponen · Update   │
└──────────────────┬─────────────────────────┘
                   │ Tauri commands + events
┌──────────────────▼─────────────────────────┐
│  src-tauri (command handler, state)        │
└──────────────────┬─────────────────────────┘
                   │
┌──────────────────▼─────────────────────────┐
│  uniconvert-core                           │
│  Deteksi format · Registry · Scheduler     │
│  trait Converter · Pengelola komponen      │
└──────────────────┬─────────────────────────┘
   ┌────────┬──────┴────┬─────────┬──────────┐
 adapter  adapter    adapter   adapter    adapter-ext
 -pdf     -image     -data     -text      (FFmpeg, LibreOffice,
 lopdf    image      csv/json  comrak     Tesseract via Command)
 native   native     native    native     komponen opsional
```

### 6.3 Struktur proyek

```
uniconvert/
├─ Cargo.toml                 # [workspace]
├─ crates/
│  ├─ uniconvert-core/        # trait, registry, job, scheduler, komponen
│  ├─ adapter-pdf/            # lopdf
│  ├─ adapter-image/          # image, webp, resvg
│  ├─ adapter-data/           # csv, serde_json, quick-xml, calamine, rust_xlsxwriter
│  ├─ adapter-text/           # comrak, htmd, ekstraksi DOCX
│  ├─ adapter-ext/            # FFmpeg, LibreOffice, Tesseract via Command
│  └─ adapter-archive/        # zip, tar, flate2, sevenz-rust (P1)
├─ src-tauri/
├─ ui/
├─ tests/
│  ├─ samples/                # korpus file uji
│  └─ golden/                 # keluaran acuan
├─ fuzz/                      # target cargo-fuzz
└─ .github/workflows/         # CI + rilis
```

Boleh mulai dari satu crate besar dan memecahnya ke workspace saat modul mulai berat.

### 6.4 Kontrak inti

```rust
#[async_trait::async_trait]
pub trait Converter: Send + Sync {
    fn capabilities(&self) -> Vec<Capability>;   // pasangan (dari, ke)
    fn requires(&self) -> Option<Component>;     // mis. FFmpeg; None jika native

    async fn convert(
        &self,
        job: &ConvertJob,
        progress: ProgressSender,
        cancel: CancellationToken,
    ) -> Result<ConvertOutput, ConvertError>;
}
```

Merge PDF adalah operasi banyak-ke-satu: `ConvertJob { inputs: Vec<PathBuf>, op: Merge, .. }`.

### 6.5 Komunikasi UI ↔ Rust
- **Commands:** `add_files`, `list_targets`, `start_queue`, `cancel`, `merge_pdfs`, `split_pdf`, `check_components`, `download_component`, `check_update`, `generate_preview`, `estimate_output_size`.
- **Events:** `job-progress`, `job-finished`, `job-failed`, `update-available`.
- Tipe TypeScript dihasilkan dari struct Rust dengan `specta` atau `ts-rs`.

### 6.6 Graf konversi (P1)
Graf konversi memodelkan **format sebagai simpul** dan **converter sebagai sisi**. Jika tidak ada konversi langsung dari A ke C, aplikasi mencari jalur lewat format perantara (misalnya HEIC → PNG → PDF) memakai pencarian jalur terpendek. Pada versi awal cukup **tabel pemetaan langsung**; graf ditambahkan saat kebutuhan rantai konversi mulai muncul.

### 6.7 Penjadwal dan isolasi
- Worker pool `tokio` untuk I/O dan proses eksternal; `rayon` untuk pekerjaan CPU murni.
- Konversi file tidak tepercaya dijalankan dengan **batas kegagalan per job**: panic ditangkap per tugas (`catch_unwind`), atau dijalankan di proses anak untuk parser berisiko. Karena itu **`panic = "abort"` tidak dipakai**.
- Hasil ditulis ke file sementara, lalu dipindah secara atomik ke tujuan.

### 6.8 Pemetaan crate per fitur

| Fitur | Crate / alat |
|---|---|
| Gambar umum | `image`, `webp`, `resvg` |
| **Merge/split PDF** | **`lopdf`** |
| Render PDF ke gambar | `pdfium-render` (butuh `pdfium.dll`, ±beberapa MB) |
| Gambar ke PDF | `printpdf` atau `lopdf` |
| CSV/JSON/XML/XLSX | `csv`, `serde_json`, `quick-xml`, `calamine`, `rust_xlsxwriter` |
| MD ↔ HTML | `comrak`, `htmd` |
| DOCX → teks | `zip` + `quick-xml` (atau `docx-rs`) |
| Arsip | `zip`, `tar`, `flate2`, `sevenz-rust` |
| Audio/video | FFmpeg (komponen) |
| Office → PDF | LibreOffice (opsional) |

> Versi dan kematangan crate diverifikasi saat membangun; ganti bila bermasalah.

## 7. Auto-Update

**Mekanisme:** `tauri-plugin-updater` memeriksa berkas manifest (`latest.json`) di server rilis, mengunduh paket baru, memverifikasi tanda tangan, lalu memasang.

**Alur rilis:**
1. Naikkan versi di `tauri.conf.json` dan `Cargo.toml`.
2. Push tag, misalnya `v0.2.0`.
3. **GitHub Actions** (memakai `tauri-action`) membangun installer Windows, menandatangani paket update, dan menerbitkan Release beserta `latest.json`.
4. Aplikasi di laptop mendeteksi versi baru saat startup dan menawarkan pembaruan.

**Kunci tanda tangan updater:**
- Dibuat sekali dengan `tauri signer generate`. Ini kunci kriptografi gratis, **bukan** sertifikat code signing berbayar.
- Kunci privat disimpan di GitHub Secrets dan cadangan offline; **jangan masuk repo**. Kunci publik ditanam di konfigurasi aplikasi.
- Kehilangan kunci privat berarti pembaruan otomatis tidak bisa dilanjutkan; aplikasi harus dipasang ulang manual.

**Hosting manifest:** GitHub Releases. Catatan: endpoint updater harus dapat diakses tanpa autentikasi, sehingga repositori rilis perlu **publik**. Jika kode ingin tetap privat, pakai repositori terpisah khusus rilis (hanya berisi installer dan `latest.json`).

**Catatan Windows:** installer tanpa sertifikat code signing akan memicu peringatan SmartScreen saat pemasangan pertama. Untuk pemakaian pribadi ini dapat diterima; pembaruan berikutnya berjalan lewat updater dan terverifikasi tanda tangannya.

**Kebijakan:** tidak ada pemasangan otomatis tanpa persetujuan; tersedia opsi menunda dan tombol periksa manual.

## 8. Strategi Ringan (Ukuran dan Sumber Daya)

### 8.1 Anggaran sumber daya (target)

| Metrik | Target |
|---|---|
| Ukuran installer inti | < 15 MB (peringatan CI > 20 MB) |
| Ukuran biner aplikasi terpasang | < 25 MB |
| Waktu start dingin sampai jendela siap dipakai | < 1,5 detik |
| Memori idle, proses aplikasi sendiri | < 40 MB |
| Memori idle, total termasuk proses WebView2 | < 150 MB |
| CPU saat idle | ~0% (tanpa polling dan timer berkala) |
| Memori puncak saat konversi | Terkendali: tidak memuat seluruh file ke memori (lihat 8.3) |
| Pemakaian disk file sementara | Dibersihkan otomatis setelah tiap job |

> Catatan: WebView2 berjalan sebagai proses terpisah (`msedgewebview2.exe`) dan ikut menghitung memori total. Angka di atas harus **diukur** pada tahap 1 dan disesuaikan bila ternyata tidak realistis; yang penting selalu terukur dan tercatat.

### 8.2 Ukuran biner

| Langkah | Detail |
|---|---|
| Profil rilis | `opt-level = "z"` atau `"s"`, `lto = true`, `codegen-units = 1`, `strip = true` |
| Jaga `panic` | Tetap `unwind` agar panic dapat ditangkap per tugas; selisih ukuran kecil |
| Seleksi fitur crate | `default-features = false`, aktifkan hanya fitur yang dipakai |
| Hindari dependensi berat | Tidak membundel FFmpeg, LibreOffice, Pandoc, Tesseract |
| Pilih crate ringan | Utamakan crate kecil dan sedikit dependensi transitif; tinjau sebelum menambah crate baru |
| Pemantauan | `cargo bloat` dan `cargo-udeps` di CI; ukuran dicatat tiap rilis |
| Frontend | Build produksi Vite, *code splitting*, tanpa pustaka UI besar, ikon secukupnya (inline SVG) |
| Webview | Memakai WebView2 bawaan Windows (tidak dibundel) |

### 8.3 Efisiensi memori dan CPU saat berjalan

- **Pemrosesan streaming:** file dibaca dan ditulis berbagi-bagi (chunk), bukan dimuat utuh. Pengecualian terukur: operasi yang memang butuh struktur utuh (mis. merge PDF dengan `lopdf` memuat dokumen) diberi batas ukuran dan peringatan.
- **Konkurensi terbatas:** jumlah job paralel default = jumlah core fisik − 1; batas memori total untuk job paralel; antrean *bounded*, bukan menumpuk tanpa batas.
- **Prioritas rendah:** worker konversi berjalan dengan prioritas di bawah normal agar komputer tetap responsif saat batch besar.
- **Proses eksternal dilepas:** FFmpeg dan alat lain dihentikan segera setelah selesai atau dibatalkan; tidak ada proses yatim.
- **Pelepasan memori:** buffer besar dibebaskan setelah job selesai; tidak menyimpan hasil di memori.
- **Berbasis event, bukan polling:** UI menerima progres lewat event Tauri; tidak ada timer yang berjalan terus-menerus saat idle.
- **Pemuatan malas (lazy):** adapter, `pdfium`, dan komponen berat baru dimuat saat dibutuhkan, bukan saat startup.
- **Startup ringan:** pemeriksaan komponen dan pembaruan dijalankan di latar belakang setelah jendela tampil, tidak menghalangi start.
- **Thumbnail hemat:** pratinjau dibuat malas (hanya yang terlihat), berukuran kecil, dengan cache berbatas dan dibersihkan otomatis.
- **Daftar file virtual:** daftar antrean memakai *virtualized list* agar 5.000 file tidak membebani UI.
- **UI sederhana:** satu tema gelap, tanpa animasi berat, tanpa efek blur/bayangan mahal, tanpa pustaka UI besar.

### 8.4 Pengukuran dan penjagaan
- Benchmark `criterion` untuk kecepatan, plus tes yang mengukur **memori puncak** (peak working set) pada skenario merge 10 PDF, resize gambar 10 MP, dan antrean 1.000 file kecil.
- Skrip ukur startup dingin dan memori idle dijalankan di CI pada Windows runner.
- Regresi melewati batas di bawah ini menggagalkan build:

| Gerbang | Ambang |
|---|---|
| Ukuran installer | Peringatan > 20 MB; gagal > 25 MB |
| Startup dingin | Gagal bila > 2 detik |
| Memori idle (proses sendiri) | Gagal bila > 60 MB |
| Memori puncak skenario uji | Gagal bila naik > 20% dari acuan |
| Regresi kecepatan | Gagal bila > 15% |

## 9. Pengujian Ketat

Tujuan: **minim bug**. Setiap perubahan harus lolos gerbang berikut sebelum dirilis.

### 9.1 Lapisan pengujian

| Lapisan | Alat | Isi |
|---|---|---|
| **Unit test** | `cargo test` / `cargo nextest` | Logika inti, penamaan file, pemilihan jalur, parsing pengaturan |
| **Integration test** | `tests/` + korpus | Tiap adapter terhadap file nyata, end-to-end sampai file keluaran |
| **Golden test** | Berkas acuan di `tests/golden/` | Keluaran deterministik dibandingkan dengan acuan |
| **Round-trip test** | Otomatis | Konversi A→B→A menghasilkan konten setara (gambar: piksel/toleransi; data: identik) |
| **Property test** | `proptest` | Invarian, mis. halaman hasil merge = jumlah halaman semua masukan; urutan terjaga |
| **Validasi oracle independen** | `qpdf --check`, `ffprobe`, dekode ulang gambar | Keluaran divalidasi oleh alat lain, bukan oleh kode yang sama |
| **Fuzzing** | `cargo-fuzz` | Parser PDF, gambar, arsip, CSV/JSON/XML (dijalankan di CI Linux atau WSL) |
| **Mutation testing** | `cargo-mutants` | Memastikan tes benar-benar menangkap perubahan perilaku pada modul inti dan merge |
| **UI end-to-end** | Playwright (UI dengan IPC dimock) dan `tauri-driver` untuk alur utama | Drag-drop, antrean, batal, error |
| **Benchmark** | `criterion` | Mendeteksi regresi kinerja (merge 10 PDF, resize gambar 10 MP) |

### 9.2 Aturan kode
- `#![forbid(unsafe_code)]` pada semua crate kecuali yang benar-benar perlu (terisolasi dan ditinjau).
- Lint ketat: `clippy -D warnings` plus `clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic`, dan `clippy::indexing_slicing` pada kode non-test.
- `cargo fmt --check` wajib.
- Tidak ada `TODO`/`FIXME` tanpa tiket saat rilis.

### 9.3 Korpus uji (`tests/samples/`)
Per kategori: file normal, sangat besar, kosong, rusak/terpotong, ber-sandi, ekstensi salah, nama Unicode, spasi dan karakter khusus, path panjang. Khusus Windows: file sedang terkunci, file read-only, drive berbeda, dan antivirus yang memindai berkas sementara. **Setiap bug yang ditemukan wajib menambah satu sampel dan satu tes regresi.**

### 9.4 Gerbang kualitas di CI

| Gerbang | Ambang |
|---|---|
| Semua tes lulus | 100% |
| Cakupan kode (`cargo-llvm-cov`) | ≥ 85% untuk `core` dan semua adapter; tidak boleh turun dari rilis sebelumnya |
| Skor mutasi (`cargo-mutants`) pada `core`, `adapter-pdf` | ≥ 80% mutan tertangkap |
| `clippy` dan `fmt` | Tanpa peringatan |
| `cargo audit` dan `cargo deny` | Tanpa kerentanan dan lisensi bermasalah |
| Fuzzing | Smoke run (mis. 5–10 menit per target) tanpa crash; run panjang terjadwal mingguan |
| Benchmark | Regresi > 15% menggagalkan build |
| Ukuran, startup, memori (bagian 8.4) | Sesuai ambang bagian 8.4 |
| UI e2e | Alur utama lulus |

**Rilis hanya diterbitkan (tag diproses) jika semua gerbang hijau**, meskipun pengembangnya hanya satu orang.

### 9.5 Tes khusus fitur berisiko
- **Merge PDF:** PDF berenkripsi, PDF dengan bookmark/formulir, halaman berbeda ukuran/rotasi, file PDF 1.x hingga 2.0, ribuan halaman, file yang sama dimasukkan dua kali.
- **Batch:** pembatalan di tengah antrean, kegagalan acak satu file, disk penuh, folder tujuan tidak bisa ditulis.
- **Komponen:** FFmpeg tidak ada, versi tidak cocok, unduhan terputus, checksum salah.
- **Updater:** paket dengan tanda tangan salah harus ditolak; uji alur update dari versi lama ke baru di VM bersih.

## 10. Keamanan (Versi Ringan tapi Disiplin)

- File asli tidak pernah dimodifikasi; hasil selalu file baru.
- Tauri capabilities dibatasi hanya ke file/folder yang dipilih pengguna; CSP ketat pada webview.
- Unduhan komponen diverifikasi dengan **SHA-256** dan hanya dari sumber yang ditentukan.
- Pembaruan aplikasi diverifikasi tanda tangan updater.
- Batas ukuran dan kedalaman untuk arsip dan gambar (cegah *zip bomb* dan dimensi ekstrem).
- Kata sandi PDF hanya di memori.
- `cargo audit`/`cargo deny` rutin untuk rantai pasok.

## 11. Alat yang Perlu Terpasang di Laptop

**Wajib:** Rust (`rustup`), Node.js LTS, Git, Visual Studio Build Tools (workload C++), VS Code + `rust-analyzer`, WebView2 (umumnya sudah ada).

**Alat Rust tambahan:**
```bash
cargo install cargo-nextest cargo-llvm-cov cargo-mutants cargo-audit cargo-deny cargo-bloat cargo-udeps cargo-fuzz
```
(`cargo-fuzz` paling nyaman dijalankan di WSL2 atau CI Linux.)

**Saat dibutuhkan:** FFmpeg (atau diunduh lewat Pusat Komponen), LibreOffice dan Tesseract (hanya bila fitur P2 dipakai). **Pandoc tidak diperlukan.**

**Awal proyek:**
```bash
cargo install create-tauri-app --locked
npm create tauri-app@latest uniconvert     # React + TypeScript
cd uniconvert && npm install && npm run tauri dev
```

## 12. Rencana Kerja

| Tahap | Isi | Perkiraan |
|---|---|---|
| **1. Fondasi** | Setup Tauri + React (tema gelap), trait `Converter`, satu jalur gambar, **CI dengan gerbang dasar (fmt, clippy, test)** | 1 minggu |
| **2. Merge PDF** | Adapter `lopdf`, UI urutan file, tes properti, validasi `qpdf --check` | 1–2 minggu |
| **3. Antrean dan batch** | Scheduler, progres, batal, error, log | 1–2 minggu |
| **4. Auto-update dan rilis** | Kunci updater, GitHub Actions + `tauri-action`, uji update antarversi | 1 minggu |
| **5. Gambar, PDF, data, teks** | Semua P0 native, golden dan round-trip test | 2–3 minggu |
| **6. Pusat Komponen + audio/video** | Unduh FFmpeg dengan checksum, adapter FFmpeg, preset kualitas | 1–2 minggu |
| **7. Pengerasan** | Fuzzing, mutation testing, benchmark, penegakan ambang cakupan | 1–2 minggu |
| **8. P1** | HEIC/AVIF, arsip, DOCX → teks, preset, riwayat, graf konversi, pratinjau, estimasi ukuran, notifikasi | 2–3 minggu |
| **9. P2** | Office → PDF (LibreOffice), OCR, klik kanan, CLI | bebas |

**Milestone 1 (akhir tahap 2):** merge 10 PDF < 3 detik, hasil lolos `qpdf --check`, UI bisa mengatur urutan, CI hijau.
**Milestone 2 (akhir tahap 4):** versi 0.1.0 dirilis lewat tag dan berhasil memperbarui diri ke 0.1.1 di laptop.

## 13. Risiko

| Risiko | Mitigasi |
|---|---|
| `lopdf` tidak menangani semua PDF | Uji korpus PDF beragam; cadangan: `qpdf` sebagai komponen opsional atau `pdfium` |
| Kehilangan kunci privat updater | Cadangan offline kunci; dokumentasikan prosedur |
| Repositori rilis harus publik | Pisahkan repo rilis dari repo kode |
| Peringatan SmartScreen tanpa code signing | Diterima untuk pemakaian pribadi |
| Ukuran membengkak karena dependensi | `cargo bloat`, gerbang ukuran di CI |
| Ambang pengujian terlalu berat memperlambat | Mulai dengan ambang rendah, naikkan bertahap per tahap |
| Konversi Office tanpa LibreOffice tidak tersedia | Dinyatakan jelas di UI; fitur P2 opsional |
| Kurva belajar Rust | Mulai dari modul kecil; refaktor belakangan |
| Scope melebar | Patuhi P0/P1/P2; selesaikan satu kategori sebelum pindah |

## 14. Keputusan Final dan Hal yang Ditunda

### Keputusan
| Topik | Keputusan |
|---|---|
| Frontend | React + TypeScript (bukan full Rust) |
| Platform | Windows 10/11 x64 saja |
| Auto-update | Ya, lewat GitHub Releases; repositori rilis dipisah dan publik, kode tetap privat |
| CLI | P2, GUI lebih dulu |
| Pandoc | Tidak dipakai |
| FFmpeg | Komponen terpisah, diunduh lewat Pusat Komponen |
| Tema | Gelap saja |
| Urutan pengerjaan | Mengikuti prioritas P0 → P1 → P2 pada bagian 3 dan rencana kerja bagian 12 |

### Ditunda (diputuskan saat tahap P2)
- **OCR (Tesseract):** tetap P2 opsional; dicoret bila tidak terpakai.
- **Office → PDF (LibreOffice):** tetap P2 opsional; dicoret bila tidak terpakai.
- **Penyesuaian urutan format** berdasarkan kebiasaan pemakaian nyata setelah milestone 2.

## 15. Kriteria Selesai Versi Pertama (P0)

- Merge, split, putar, dan hapus halaman PDF berfungsi dan lolos validasi `qpdf --check`.
- Konversi gambar, data, dan teks P0 berfungsi native, termasuk gambar ↔ PDF.
- Audio dan video P0 berfungsi lewat FFmpeg (komponen) dengan Pusat Komponen.
- Antrean batch dengan progres, batal, dan log berjalan stabil.
- Auto-update teruji dari versi lama ke baru.
- Seluruh gerbang kualitas pada bagian 9.4 hijau.
- Installer inti < 15 MB.
- Ikon aplikasi terpasang dan terbaca jelas pada ukuran 16, 32, dan 48 px; logo di UI terbaca jelas pada tema gelap (bagian 16).

## 16. Identitas Visual dan Logo

### 16.1 Nama
Nama final: **UniConvert**, dengan subjudul **Offline File Converter**. Nama ini dipakai konsisten di judul jendela, `tauri.conf.json` (`productName`), nama folder, dan nama berkas installer.

### 16.2 Logo saat ini
Berkas sumber: `UniConvert.png`, **PNG 1280×1280 piksel dengan latar transparan** (±960 KB). Elemen: kerangka segitiga membulat dengan gradasi biru tua ke teal, dua panah membentuk simbol tak hingga (infinity) di tengah, ikon kecil berbagai tipe file (dokumen, video, gambar, monitor, monitor dicoret sebagai tanda offline), dan teks "UniConvert / OFFLINE FILE CONVERTER". Logo ini ditetapkan sebagai **logo final** untuk proyek.

**Warna terukur dari berkas (perkiraan):**

| Peran | Warna |
|---|---|
| Teks dan biru tua | `#05254e` (teks), `#0d3e77` (panah biru) |
| Teal | `#16a7ae` (tepi atas), `#118a93` (panah kanan) |

### 16.3 Temuan dan keputusan
1. **Bagian dalam logo transparan, bukan putih.** Teks "UniConvert" dan "Offline File Converter" berwarna navy gelap (`#05254e`), sehingga hampir tidak terlihat di atas latar tema gelap. **Keputusan:** di UI gelap, logo lengkap diletakkan pada panel terang kecil (sementara), dan varian dengan teks terang dibuat kemudian.
2. **Terlalu detail untuk ikon kecil.** Ikon file mini dan teks tidak terbaca pada 16–48 px. **Keputusan:** ikon aplikasi final memakai **simbol saja** (segitiga + panah infinity, tanpa teks dan tanpa ikon file kecil). Sebagai solusi sementara pada Tahap 1, ikon boleh dibuat dari logo lengkap yang diperkecil, lalu diganti saat simbol sederhana tersedia.
3. **Resolusi sudah cukup** untuk `tauri icon` (sumber ≥ 1024×1024). Tidak perlu diperbesar.
4. **Berkas 960 KB terlalu besar untuk dipakai langsung di UI** (bertentangan dengan target aplikasi ringan). **Keputusan:** UI tidak memuat berkas ini. Untuk header dipakai turunan kecil yang dioptimalkan (WebP/PNG, lebar sekitar 2× ukuran tampil, target ≤ 15 KB). SVG menyusul bila sempat dibuat.
5. **Hanya tersedia dalam bentuk raster (PNG).** SVG belum ada; trace otomatis dari gambar sedetail ini tidak disarankan. Simbol sederhana sebaiknya digambar ulang.

### 16.4 Aset yang diperlukan

| Berkas | Fungsi | Status |
|---|---|---|
| `assets/brand/UniConvert.png` | Logo sumber lengkap (1280×1280, transparan) | **Ada** |
| `assets/brand/logo-header.webp` (atau `.png`) | Turunan kecil untuk header UI, ≤ 15 KB | Dibuat dari sumber saat Tahap 1 |
| `assets/brand/app-icon-1024.png` | Sumber ikon aplikasi 1024×1024 | Sementara dari logo lengkap; final dari simbol saja |
| `assets/brand/logo-mark.svg` | Simbol saja (segitiga + infinity), tanpa teks dan ikon kecil | Belum ada (opsional, disarankan) |
| `assets/brand/logo-full-dark.svg` | Logo lengkap dengan teks terang untuk latar gelap | Belum ada (opsional) |
| `src-tauri/icons/*` | Seluruh ukuran ikon (termasuk `.ico`) | Dihasilkan oleh `tauri icon assets/brand/app-icon-1024.png` |

### 16.5 Penerapan di aplikasi
- Ikon aplikasi: taskbar, bilah judul jendela, installer, dan notifikasi Windows.
- Header UI: logo kecil (tinggi sekitar 24–32 px) memakai turunan yang dioptimalkan (bagian 16.3 butir 4) pada panel terang; halaman Tentang menampilkan logo lengkap, nama, dan versi.
- Tema gelap mengambil warna aksen dari logo.

**Token warna usulan (tema gelap; sesuaikan setelah dilihat di layar):**

| Token | Nilai | Catatan |
|---|---|---|
| `--bg` | `#0b1220` | Latar utama, gelap kebiruan |
| `--surface` | `#121a2b` | Panel dan kartu |
| `--border` | `#22304a` | Garis pemisah |
| `--text` | `#e6edf7` | Teks utama |
| `--text-muted` | `#93a4bf` | Teks sekunder |
| `--accent` | `#16a7ae` | Aksen utama (teal logo) |
| `--accent-strong` | `#118a93` | Hover / aktif |
| `--accent-blue` | `#1f6fb5` | Aksen sekunder (biru logo, perkiraan) |
| `--danger` | `#e5534b` | Error |
| `--success` | `#3fb96f` | Selesai |

Kontras teks terhadap latar harus diperiksa (minimal rasio 4,5:1 untuk teks biasa) agar tetap nyaman dibaca.

### 16.6 Catatan
Karena aplikasi hanya untuk pemakaian pribadi, tidak ada kebutuhan pendaftaran merek atau panduan merek formal. Cukup pastikan aset logo konsisten dan terbaca.

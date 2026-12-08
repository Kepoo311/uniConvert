# STATUS PROYEK — catatan konteks (handoff)

Dokumen ini merangkum keadaan proyek supaya sesi kerja baru (atau agen lain) bisa
melanjutkan tanpa kehilangan konteks. **Perbarui setiap akhir tahap.**

- Terakhir diperbarui: 2026-12-07 (akhir Tahap 1)
- Acuan kebutuhan: `docs/PRD.md` v1.2 (final)
- Hasil ukur: `docs/BASELINE.md`

## 1. Ringkasan status

| Tahap (PRD 12) | Status |
|---|---|
| 1. Fondasi | **SELESAI** — semua gerbang hijau, diuji manual oleh pemilik (pilih berkas & drag-and-drop berfungsi) |
| 2. Merge PDF (Milestone 1) | belum dimulai |
| 3. Antrean dan batch | belum |
| 4. Auto-update dan rilis | belum |
| 5. Format P0 native | sebagian (baru JPG→PNG) |
| 6. Pusat Komponen + audio/video | belum |
| 7. Pengerasan | belum |

- Remote: `origin` → `https://github.com/Kepoo311/uniConvert.git`, branch `main`, sudah di-push pemilik.
- Working tree bersih, 6 commit (lihat §14).

## 2. Lingkungan mesin

| Komponen | Nilai |
|---|---|
| OS | Windows 11 x64 |
| rustc / cargo | 1.100.1 stable `x86_64-pc-windows-msvc` (sudah di PATH) |
| Node / npm | v22.19.0 / 10.9.3 |
| git | 2.56.1 |
| VS Build Tools | Visual Studio Community 2022 + VC Tools x86/x64 |
| WebView2 | ada |
| `qpdf` | **12.4.3 TERPASANG** — `C:\Program Files\qpdf\bin\qpdf.exe` (installer resmi GitHub Release, SHA-256 terverifikasi `df2709f6…c831`); **belum ada di PATH** |
| Alat cargo tambahan | belum ada (`nextest`, `llvm-cov`, `mutants`, `audit`, `deny`, `bloat`, `udeps`, `fuzz` → Tahap 7) |

Catatan shell: PowerShell memakai `;` (bukan `&&`); perintah yang menulis ke
stderr membuat exit code 1 walau berhasil — periksa isi keluaran, bukan hanya
exit code.

## 3. Struktur dan tanggung jawab

```
Cargo.toml                    workspace + workspace.dependencies + profil rilis (PRD 8.2)
.cargo/config.toml            TS_RS_EXPORT_DIR = ui/src/bindings, TS_RS_LARGE_INT = number
package.json                  script npm (dev/build/lint/test/tauri/bindings) + root Vite
vite.config.ts                root: "ui", outDir "../dist", konfigurasi Vitest
eslint.config.js              flat config (typescript-eslint)
crates/uniconvert-core/       model + registry + pipeline (TANPA Tauri)
  src/format.rs               Format (29 varian), ekstensi kanonik, from_extension/from_mime
  src/detect.rs               detect_format: infer (isi) → ekstensi; DetectedFormat{format,source}
  src/capability.rs           Capability{from,to}
  src/converter.rs            trait Converter (PRD 6.4)
  src/registry.rs             Registry: tabel pemetaan langsung (BUKAN graf)
  src/pipeline.rs             run_convert: validasi → deteksi → registry → converter
  src/atomic.rs               atomic_write(final_path, |&mut BufWriter|) → byte, temp dibersihkan
  src/naming.rs               output_file_name/output_path/ensure_not_overwriting_input
  src/job.rs                  ConvertJob{id,inputs,op,output_dir} + JobOp::Convert{target}
  src/output.rs               ConvertOutput{output_path,bytes_written,duration_ms}
  src/progress.rs             Progress{job_id,percent,message} + ProgressSender
  src/cancel.rs               re-export tokio_util::sync::CancellationToken + new_token()
  src/error.rs                ConvertError (thiserror) + code() stabil untuk UI
  src/components.rs           Component{Ffmpeg,LibreOffice,Tesseract}
  src/testkit.rs              (#[cfg(test)]) TempDir + StubConverter
crates/adapter-image/         ImageAdapter: JPG → PNG (satu-satunya capability)
  tests/jpg_to_png.rs         tes integrasi memakai korpus nyata di tests/samples/images
src-tauri/src/lib.rs          build_registry() + run() (tauri::generate_handler!)
src-tauri/src/commands.rs     list_targets, convert_file (+ TargetsResult)
src-tauri/src/events.rs       payload event + konstanta nama event
src-tauri/src/error.rs        CommandError{code,message} (Serializable, stabil untuk UI)
src-tauri/src/state.rs        AppState{ registry: Arc<Registry> }
src-tauri/tauri.conf.json     productName UniConvert, tema Dark, CSP ketat, NSIS currentUser
src-tauri/capabilities/default.json  core:default + dialog:allow-open (jendela "main")
ui/src/api.ts                 pembungkus invoke/listen bertipe + helper nama/path + pesanError
ui/src/App.tsx                layar utama (drop zone, kartu berkas, progres, hasil, error)
ui/src/styles.css             token tema gelap PRD 16.5
ui/src/bindings/*.ts          HASIL GENERATE ts-rs — jangan diedit manual, ikut git
ui/public/logo-header.png     turunan logo 64x64 (6,6 KB) untuk header
assets/brand/                 UniConvert.png (sumber), app-icon-1024.png, logo-header.png
tests/samples/images/         korpus: gradient-64x64.jpg/.png, rusak-bukan-jpeg.jpg
scripts/measure.ps1           ukur biner/installer/start/memori
.github/workflows/ci.yml      gerbang: fmt, clippy, cargo test, drift binding, lint/test/build UI
```

## 4. Kontrak inti (jangan diubah tanpa alasan kuat)

```rust
// crates/uniconvert-core/src/converter.rs — sesuai PRD 6.4
#[async_trait::async_trait]
pub trait Converter: Send + Sync {
    fn capabilities(&self) -> Vec<Capability>;
    fn requires(&self) -> Option<Component>;      // None = native
    async fn convert(
        &self,
        job: &ConvertJob,
        progress: ProgressSender,
        cancel: CancellationToken,
    ) -> Result<ConvertOutput, ConvertError>;
}

// Model data (semua jalur berkas dikirim sebagai String lewat IPC)
pub struct ConvertJob { pub id: String, pub inputs: Vec<String>, pub op: JobOp, pub output_dir: String }
pub enum JobOp { Convert { target: Format } }              // Merge menyusul di Tahap 2
pub struct ConvertOutput { pub output_path: String, pub bytes_written: u64, pub duration_ms: u64 }
pub struct Progress { pub job_id: String, pub percent: f32, pub message: String }
pub struct Capability { pub from: Format, pub to: Format }

// Registry: tabel pemetaan langsung (PRD 6.6 — graf ditunda)
registry.register(Arc<dyn Converter>);
registry.find(from, to) -> Option<Arc<dyn Converter>>;
registry.targets_for(from) -> Vec<Format>;   // terurut + unik (FR-03)
registry.supports(from, to) -> bool;

// Entry point satu job
pub async fn run_convert(
    registry: &Registry, job: &ConvertJob,
    progress: ProgressSender, cancel: CancellationToken,
) -> Result<ConvertOutput, ConvertError>;

// Penulisan aman: temp + sync_all + rename; temp dihapus bila closure gagal
pub fn atomic_write<F: FnOnce(&mut BufWriter<File>) -> Result<()>>(final_path: &Path, write: F) -> Result<u64>;
```

`ConvertError::code()` mengembalikan kode stabil yang dipakai UI:
`input_not_found`, `unknown_format`, `unsupported_conversion`,
`invalid_input_count`, `output_dir_unavailable`, `output_overwrites_input`,
`limit_exceeded`, `decode_failed`, `encode_failed`, `cancelled`, `io_error`,
`internal_error`.

## 5. IPC: command dan event (PRD 6.5)

| Command | Argumen | Hasil |
|---|---|---|
| `list_targets` | `{ path: string }` | `TargetsResult { detected: DetectedFormat, targets: Format[] }` |
| `convert_file` | `{ job: ConvertJob }` | `ConvertOutput` |

- Nama command = nama fungsi Rust (snake_case, **bukan** camelCase).
- Error command berbentuk `CommandError { code, message }` (message bahasa Indonesia).
- **`start_queue` belum ada** — Tahap 1 memakai `convert_file` untuk satu job;
  `start_queue` dibuat bersama scheduler di Tahap 3.

| Event | Payload |
|---|---|
| `job-progress` | `{ job_id, percent, message }` |
| `job-finished` | `{ job_id, output: ConvertOutput }` |
| `job-failed` | `{ job_id, code, message }` |

Progres dikirim lewat saluran `tokio::mpsc` → event Tauri (tanpa polling).

## 6. Tipe TypeScript (PRD 6.5)

Dipakai **ts-rs 12.0.1** (`serde-compat` bawaan), bukan specta.

- Setiap tipe publik: `#[derive(..., ts_rs::TS)]` + `#[ts(export)]`.
- Folder tujuan ekspor diatur di `.cargo/config.toml`:
  `TS_RS_EXPORT_DIR = { value = "ui/src/bindings", relative = true }`,
  `TS_RS_LARGE_INT = "number"`.
- Regenerasi: `npm run bindings` (= `cargo test --workspace export_bindings`).
  Tes `export_bindings_*` dijalankan juga oleh `cargo test` biasa.
- Nama field di TS mengikuti serde (`output_dir`, `job_id`), enum mengikuti
  `rename_all` (`"jpg"`, `"content"`, `{"convert":{"target":"png"}}`).
- Berkas hasil generate **ikut di-commit**; CI gagal bila ada drift
  (`git diff --exit-code -- ui/src/bindings`).

## 7. Dependensi (versi nyata, sudah diverifikasi)

| Paket | Versi | Fitur / catatan |
|---|---|---|
| tauri | 2.13.0 | default + plugin dialog 2.9.0 |
| tauri-build | 2.8.0 | |
| tauri-plugin-dialog | 2.9.0 | izin `dialog:allow-open` |
| ts-rs | 12.0.1 | `no-serde-warnings`; `serde-compat` default |
| image | 0.25.10 | `default-features = false`, fitur `jpeg` + `png` |
| infer | 0.22.0 | `default-features = false`, `std` (wajib untuk `get_from_path`) |
| tokio | 1.54.1 | core: `rt`+`sync`; app: `macros`,`rt`,`sync`; dev: +`macros` |
| tokio-util | 0.7.20 | `rt` (CancellationToken) |
| async-trait | 0.1.92 | |
| thiserror | 2.0.21 | |
| serde / serde_json | 1.0.229 / 1.x | |
| tracing | 0.1.44 | |
| react / react-dom | 19.3.1 | |
| vite | 8.4.1 | rolldown; **jangan** set `minify: "esbuild"` |
| vitest | 5.1.2 | jsdom 31 (butuh Node ≥ 22.22; mesin ini 22.19 → peringatan saja) |
| typescript | 6.0.3 | 7.x belum didukung typescript-eslint |
| eslint / typescript-eslint | 10.16.0 / 8.74.0 | |
| @tauri-apps/api | 2.13.0 | + `@tauri-apps/plugin-dialog` 2.9.0 |

Profil rilis (root `Cargo.toml`): `opt-level="s"`, `lto=true`,
`codegen-units=1`, `strip=true`, `panic="unwind"` (sengaja, PRD 6.7/8.2).

## 8. Keputusan dan penyimpangan dari rencana awal

1. **`ts-rs` menggantikan `specta`/`tauri-specta`** — `tauri-specta` v2 masih
   `rc.29` (stabil terakhir 1.0.2 untuk Tauri v1) dan README-nya menyatakan
   `collect_commands!` butuh build Tauri yang **belum dirilis**; `specta`
   `rc.28` juga tidak punya feature `serde` sehingga `rename_all` tidak
   tercermin di TS. Konsekuensi: pemanggilan command dibungkus tangan di
   `ui/src/api.ts` (nama dan payload diverifikasi tes UI).
2. **Command `convert_file`** dipakai pada Tahap 1 alih-alih `start_queue`
   (daftar PRD 6.5). Akan diganti/dilengkapi bersama scheduler pada Tahap 3.
3. **Tema dan UI**: satu tema gelap, tanpa pustaka UI, tanpa animasi/blur.
   Logo pada panel terang (`#f4f7fb`) karena teks logo navy; gambar tidak
   diwarnai ulang.
4. **Turunan logo header 64 px (6,6 KB)** — 128 px (20,8 KB) dan 256 px
   (63,2 KB) melewati target ≤ 15 KB. Format PNG (bukan WebP) agar tidak
   menambah dependensi.
5. **Ikon aplikasi masih sementara** = logo lengkap diperkecil (PRD 16.3
   butir 2). Ikon final harus simbol saja; berkas `logo-mark.svg` belum ada.
   Folder ikon non-Windows (`android/`, `ios/`, `icon.icns`) dihapus.
6. **TypeScript 6.0.3** (bukan 7.0.2) karena `typescript-eslint` mensyaratkan
   `<6.1.0`. **Vite 8**: opsi `minify: "esbuild"` dibuang (minifier bawaan).
7. **NSIS bahasa Inggris** — pesan kustom Tauri belum ada terjemahan Indonesia,
   jadi installer tidak dibuat campuran.
8. **Target memori total < 150 MB (PRD 8.1) tidak realistis** dengan WebView2
   (terukur 322 MB hanya untuk 6 proses `msedgewebview2.exe`). Usulan revisi ada
   di `docs/BASELINE.md` §3; **menunggu keputusan pemilik**.
9. **`--accent-blue` (#1f6fb5) hanya 3,31:1** → dilarang untuk teks di atas
   `--surface`; hanya untuk elemen non-teks.

## 9. Baseline Tahap 1 (ringkas)

| Metrik | Target PRD | Hasil |
|---|---|---|
| Installer NSIS | < 15 MB | **1,89 MiB** |
| Biner rilis | < 25 MB | **6,98 MiB** |
| Start dingin | < 1,5 s | 150 / 62 / 48 ms |
| Memori idle aplikasi | < 40 MB | 26,4–31,6 MB |
| Memori idle + WebView2 | < 150 MB | 347–359 MB (tidak realistis) |
| Bundle UI | — | JS 244 kB (gzip 74,7 kB), CSS 2,97 kB |

## 10. Perintah kerja sehari-hari

```powershell
# pengembangan
npm run tauri dev

# pemeriksaan wajib (aturan #5)
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm test
npm run build

# regenerasi tipe TS dari struct Rust (kalau ada perubahan model)
npm run bindings

# rilis + ukur
npx tauri build
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\measure.ps1
```

Hasil Tahap 1: `cargo test` 77 tes lulus (core 59, adapter unit 5, adapter
integrasi 3, app 10), `vitest` 4 tes lulus, fmt/clippy/eslint/build bersih.

## 11. Aturan yang sudah ditegakkan di kode

- `#![forbid(unsafe_code)]` di semua crate; tanpa `unwrap`/`expect`/`panic!`
  pada kode non-tes (hanya di modul `#[cfg(test)]`).
- Berkas asli tidak pernah diubah: hasil selalu berkas baru; penulisan lewat
  `atomic_write` (temp → `sync_all` → rename) dan temp dibersihkan saat gagal.
- Menolak hasil yang akan menimpa berkas masukan (`ensure_not_overwriting_input`).
- Capabilities Tauri seminimal mungkin (`core:default`, `dialog:allow-open`) dan
  CSP ketat (`default-src 'self' ipc: http://ipc.localhost`).
- Progres lewat event, tanpa polling/timer.
- Batas aman dekode gambar: dimensi ≤ 32.768 px, alokasi ≤ 512 MB.

## 12. Jebakan yang sudah ditemukan (jangan terulang)

- `infer` butuh fitur **`std`** untuk `get_from_path`.
- `specta`/`tauri-specta` v2 masih RC dan butuh Tauri yang belum dirilis.
- ts-rs menaruh berkas di `TS_RS_EXPORT_DIR` (diatur di `.cargo/config.toml`,
  `relative = true`); nama tesnya `export_bindings_<tipe>`.
- Vite 8 (rolldown) menolak `minify: "esbuild"` tanpa paket `esbuild`.
- TS 6 membutuhkan `/// <reference types="vite/client" />` (berkas
  `ui/src/vite-env.d.ts`) agar impor `./styles.css` dikenali.
- `tauri icon` juga membuat ikon Android/iOS; hapus agar repo tetap ringan.
- `tauri.conf.json` dengan `languages: ["Indonesian", ...]` memunculkan peringatan
  terjemahan pesan kustom.
- Nama command Tauri = nama fungsi Rust apa adanya (snake_case).
- Di PowerShell, tulis cmdlet seperti `cargo`/`npm` langsung (tanpa `cmd /c`),
  dan jangan menyimpulkan kegagalan hanya dari exit code saat ada keluaran stderr.
- RTL tidak membersihkan DOM otomatis tanpa `globals`; bersihkan manual di
  `ui/src/setupTests.ts` (`afterEach(cleanup)`).
- Installer resmi qpdf **tidak** menambahkan folder `bin` ke PATH; panggil lewat
  path absolut atau cari di `%ProgramFiles%\qpdf\bin`.

## 13. Tahap 2 (berikutnya) — TODO dan pertanyaan terbuka

Sesuai PRD 5 (FR-07/FR-08 bagian merge) dan PRD 12 Tahap 2.

Belum dikerjakan sama sekali:

- [ ] Crate baru `crates/adapter-pdf` (crate `lopdf`), didaftarkan di `build_registry()`.
- [ ] `JobOp::Merge` (banyak-ke-satu) + `page_ranges` per berkas — **perubahan
      model**: `ConvertJob` perlu field rentang halaman (mis. `Vec<String>` "1-3,5").
      Ini mengubah binding TS → jalankan `npm run bindings`.
- [ ] Gabung gambar + PDF menjadi satu PDF (gambar jadi halaman).
- [ ] Kasus tepi: PDF terenkripsi, rusak/terpotong, kosong, file yang sama dua
      kali, ukuran sangat besar (batas + peringatan, PRD 8.3).
- [ ] UI: daftar berkas urut drag-and-drop + input rentang halaman + tombol Gabungkan.
- [ ] Tes: properti (`proptest`) jumlah halaman & urutan, oracle `qpdf --check`
      (opsional, fallback muat ulang + cek struktur), benchmark `criterion`
      merge 10 PDF < 3 detik, ukur memori puncak.
- [ ] Perbarui `docs/BASELINE.md`.

Pertanyaan yang perlu dijawab pemilik sebelum Tahap 2 mulai:

1. ~~**`qpdf` tidak terpasang.**~~ **SELESAI (2026-12-07):** qpdf 12.4.3
   terpasang di `C:\Program Files\qpdf\bin\qpdf.exe` (installer resmi, checksum
   diverifikasi). Installer **tidak** menambahkan PATH, jadi tes oracle harus
   mencari dengan urutan: (a) `qpdf` di PATH, (b) `%ProgramFiles%\qpdf\bin\qpdf.exe`,
   lalu dilewati dengan pesan jelas bila tetap tidak ada.
2. **Ambang memori total WebView2** di PRD 8.1: revisi ke < 450 MB, atau ukur
   hanya proses aplikasi? (Lihat `docs/BASELINE.md` §3.)
3. **Batas ukuran PDF** untuk merge (PRD 8.3 minta batas + peringatan):
   usulan saya 512 MB per berkas dan 2.000 halaman total — perlu persetujuan.

## 14. Riwayat commit dan kebijakan git

```
303536c docs: README, baseline Tahap 1, dan PRD v1.2 pada aturan agen
cd08f40 ci: gerbang kualitas dasar dan skrip pengukuran baseline
47d9fba feat(app): aplikasi Tauri v2 tema gelap dengan jalur JPG ke PNG dan ikon
ba71040 feat(adapter-image): jalur JPG ke PNG native dengan korpus uji
c094b4d feat(core): fondasi inti konversi (format, capability, registry, pipeline, atomic write)
21e9758 chore: inisialisasi repo dengan PRD v1.2, aturan agen, dan aset brand
```

- Remote sudah ada (`origin` = `https://github.com/Kepoo311/uniConvert.git`);
  pemilik yang melakukan push.
- Agen **tidak** melakukan `push`, `force push`, atau menulis ulang riwayat.
- Commit kecil, gaya conventional commits, per area perubahan.
- Rahasia (`.env`, `*.pem`, `*.key`, kunci updater) sudah di-`.gitignore`.

## 15. Cara memverifikasi end-to-end dari UI (dipakai pada Tahap 1)

Tes Rust & Vitest tidak membuktikan jembatan IPC nyata. Prosedur yang terbukti
berhasil (dipakai ulang tiap tahap):

1. `npx tauri build`, lalu jalankan `target\release\uniconvert.exe`.
2. Fokuskan jendela (P/Invoke `SetForegroundWindow`) dan **pastikan**
   `GetForegroundWindow()` == handle UniConvert sebelum mengirim ketikan apa pun.
3. `SendKeys('{TAB}{ENTER}')` untuk menekan tombol pertama, tunggu dialog
   “Pilih berkas untuk dikonversi”, ketik jalur berkas uji (salinan di
   `%TEMP%\uc-uji\`), `SendKeys('{ENTER}')`.
4. `SendKeys('{TAB}{TAB}{TAB}{ENTER}')` untuk menekan tombol “Konversi ke PNG”
   (urutan fokus DOM: Pilih berkas → select tujuan → Ubah → Konversi).
5. Tangkap jendela dengan `PrintWindow(hwnd, hdc, 2)` (bukan tangkapan layar
   penuh, agar tidak terganggu jendela lain), lalu periksa berkas hasil di folder
   tujuan.

Bukti Tahap 1: UI menampilkan “Hasil tersimpan: …\foto-uji.png (5 KB, 3 ms)” dan
berkas 64x64 PNG sah.

## 16. Format pelaporan tiap tahap (dari AGENTS.md)

Setelah tiap tahap: (1) apa yang selesai, (2) hasil terukur, (3) keputusan teknis
+ alasan, (4) masalah/risiko/sisa, (5) yang perlu dilakukan pemilik,
(6) saran langkah berikutnya — lalu **berhenti** dan tunggu instruksi.




---

# Tahap 2 — Merge PDF (selesai)

Bagian ini catatan tambahan setelah Tahap 1. Bagian 1–16 di atas tetap berlaku.

## T2.1 Yang ditambahkan

- Crate `crates/adapter-pdf` (`lopdf` 0.48.0, `default-features = false`):
  merge PDF dan gambar menjadi satu PDF, rentang halaman per berkas
  (`"1-3,5"`, `"2-"`, `"-4"`, `"1;3"`), atribut halaman (`MediaBox`,
  `CropBox`, `Resources`, `Rotate`) tetap terjaga termasuk yang diwarisi dari
  pohon `/Pages` lama.
- Crate `crates/uji-pdf` (dev-only, `publish = false`): pembangun PDF uji
  berisi teks "Halaman N" + direktori sementara.
- `uniconvert-core`: `JobOp::Merge { output_name }`, `ConvertJob.page_ranges`,
  `ConvertJob::convert_target()`/`page_range_for()`/`merge_output_name()`,
  `Converter::supports_merge()`/`merge_inputs()`, `Registry::find_merge()`/
  `merge_inputs()`/`converter_count()`, `run_merge()`, error baru
  (`pdf_encrypted`, `pdf_corrupt`, `duplicate_input`, `invalid_page_range`,
  `page_range_out_of_bounds`, `empty_document`, `unsupported_merge_input`),
  dan `naming::pdf_output_name()`/`merge_output_path()`.
- Tauri: command `list_merge_inputs` dan `merge_pdfs`; `convert_file` dan
  `merge_pdfs` berbagi satu jalur event (`job-progress`, `job-finished`,
  `job-failed`).
- UI: tab **Konversi** / **Gabung PDF**. Panel gabung punya daftar berkas
  urut ulang (drag antar baris + tombol ↑/↓ untuk aksesibilitas), input
  rentang halaman per berkas, nama hasil, folder hasil, progres, dan hasil.
- Korpus uji `tests/samples/pdf/`: normal 3 halaman, 10 halaman, ukuran
  berbeda (A4/Letter/kustom), rotasi 90 & 270, atribut warisan, tanpa halaman,
  nama ber-Unicode + spasi, rusak-terpotong, bukan-PDF, dan `terenkripsi.pdf`.

## T2.2 Keputusan teknis (dan alasannya)

1. **Algoritma merge**: setiap dokumen sumber diimpor utuh ke dokumen hasil
   dengan `renumber_objects_with(next_id)` sehingga ID objek unik antarberkas;
   halaman terpilih dirujuk dari satu pohon `/Pages` baru dan `/Parent`-nya
   diarahkan ke pohon baru. Atribut warisan disalin ke halaman sebelum
   `/Parent` diganti (kalau tidak, ukuran/rotasi hilang). Objek yatim
   (katalog & pohon lama) dibuang dengan `prune_objects()`.
2. **Halaman gambar**: JPEG disalin apa adanya dengan `/Filter /DCTDecode`
   (tanpa rekompresi, cepat dan tidak menurunkan mutu); format lain
   didekode lalu dikompres Flate. Ukuran halaman = ukuran piksel dalam poin.
3. **PDF terenkripsi ditolak** dengan pesan jelas (`pdf_encrypted`), bukan
   diminta sandi. Alasannya: PRD mengizinkan penolakan, dan menambah kolom
   sandi ke `ConvertJob` menambah permukaan API + risiko menyimpan sandi di
   state UI. Bila nanti diinginkan, `lopdf` sudah punya `load_with_password`.
4. **Berkas duplikat ditolak** (`duplicate_input`) — sesuai permintaan Tahap 2
   untuk menangani kasus ini dengan pesan jelas.
5. **Batas aman**: 512 MB per berkas, 2.000 halaman total, peringatan progres
   untuk berkas ≥ 100 MB. Angka ini disetujui pemilik proyek; ubah di
   `crates/adapter-pdf/src/merge.rs`.
6. **`lopdf` tanpa `default-features`** (tanpa `chrono`, tanpa `rayon`) agar
   biner tetap ringan; tidak ada pemakai fitur itu di jalur merge.
7. **Tidak memakai `printpdf`** (disebut PRD untuk gambar→PDF): seluruh
   penulisan halaman gambar cukup dengan `lopdf` + `image` yang sudah ada,
   sehingga satu dependensi berat tidak perlu ditambahkan.
8. **Progres & pembatalan**: merge berjalan di `spawn_blocking`, mengirim
   progres per berkas dan memeriksa `CancellationToken` di antara berkas.
9. **Oracle qpdf**: `tests/merge_pipeline.rs` menjalankan `qpdf --check` bila
   qpdf ada di PATH atau di `C:\Program Files\qpdf\bin\qpdf.exe`; jika tidak
   ada, validasi internal dipakai. Tes tidak pernah gagal hanya karena qpdf
   tidak terpasang.
10. **Ambang memori PRD 8.1 disesuaikan (keputusan pemilik proyek, disetujui
    pada Tahap 2)**: `/150 MB` total termasuk WebView2 tidak realistis (Tahap 1
    mengukur 347–359 MB total; WebView2 saja sudah ratusan MB dan bukan bagian
    yang bisa dikendalikan aplikasi). Ambang yang dipakai sekarang:
    **total < 450 MB** (headroom ±25% dari hasil ukur) **dan** memori proses
    aplikasi sendiri dilaporkan terpisah sebagai metrik utama (26,5 MB idle).
    Perubahan ini akan dicatat di revisi PRD berikutnya; berkas `docs/PRD.md`
    tidak diubah pada tahap ini.
11. **`crate-type = ["lib"]` di `src-tauri`** (dari `["lib","cdylib","staticlib"]`).
    `target/` sempat mencapai 14,62 GB; penyebab utamanya `staticlib` yang
    menulis `uniconvert.lib` 791–924 MB per build. Target PRD hanya Windows x64
    desktop, jadi rlib cukup dan `staticlib` (khusus iOS) tidak dibutuhkan.
    Konsekuensi: build untuk iOS/Android kelak harus mengembalikan `staticlib`.
    Bersamaan dengan itu `[profile.dev] debug = "line-tables-only"` dan
    `[profile.dev.package."*"] debug = false` agar cache build tidak membengkak
    (debuginfo penuh hanya dipakai saat menelusuri bug Rust).

## T2.3 Batasan yang masih ada

- Pratinjau miniatur halaman belum ada (P1 menurut PRD).
- PDF bersandi belum bisa dibuka (ditolak dengan pesan).
- Halaman hasil memakai `/Rotate` sumber; isi halaman tidak diputar ulang
  secara geometris (perilaku viewer PDF normal, tetapi bukan "flatten").
- Gambar non-JPEG disimpan sebagai RGB Flate (tanpa optimasi palet/alpha),
  jadi hasil bisa lebih besar daripada aslinya untuk PNG besar.
- Batas 2.000 halaman/512 MB masih angka tetap, belum bisa diatur pengguna.

## T2.4 Cara menjalankan hal-hal khusus Tahap 2

```powershell
cargo bench -p adapter-pdf --bench merge                                  # waktu merge
cargo test -p adapter-pdf --release --test ukur_merge -- --ignored --nocapture
cargo test -p adapter-pdf --test generate_samples -- --ignored --nocapture # buat ulang sampel
npm run bindings                                                         # regenerate tipe TS
```

`tests/samples/pdf/terenkripsi.pdf` adalah fixture tetap (AES-256, sandi
pengguna `rahasia`) yang dibuat sekali dengan qpdf; perintahnya ada di
`docs/BASELINE.md` bagian 10. qpdf bukan bagian aplikasi dan tidak dibundel.


## Tahap 3 - Antrean dan batch

Status: **selesai** untuk lingkup PRD FR-04, FR-05, FR-09, 6.7, dan 8.3.

### Yang dibangun

- **Scheduler** di `crates/uniconvert-core/src/queue.rs`: `run_queue` + `QueueControl`.
  Semua item direncanakan dulu (folder, pola nama, kebijakan berkas ada), lalu
  dijalankan oleh `parallelism` pekerja; saluran kerja *bounded*
  (`parallelism * 2`), batas 5.000 item sekali jalan.
- **Pool CPU** di `crates/uniconvert-core/src/cpu.rs` (`rayon`, bawaan core fisik
  - 1, maks 64) dengan prioritas thread *below normal* lewat crate kecil
  `crates/thread-priority` (satu-satunya FFI di proyek, ber-`unsafe` dengan
  alasan tertulis; crate lain tetap `#![forbid(unsafe_code)]`).
- **Status per job**: `queued`, `running`, `done`, `failed`, `skipped`,
  `cancelled`; progres persen; jeda/lanjut; batal.
- **Isolasi kegagalan**: job dijalankan lewat `tokio::spawn` sehingga panic
  tertangkap sebagai `JoinError`; panic di pekerjaan CPU ditangkap
  `catch_unwind` di `run_cpu`.
- **Pengaturan keluaran**: folder tujuan, pola nama (`{nama}`, `{nomor}`,
  `{format}`), kebijakan `timpa/lewati/ganti nama` (bawaan: ganti nama).
- **Penulisan atomik**: tetap lewat `atomic_write`; ditambah
  `hapus_sampah_sementara()` sebagai jaring pengaman berkas sementara yatim.
- **Log**: `tracing` ke `%APPDATA%\com.kepox.uniconvert\uniconvert.log`,
  rotasi 2 MiB x 3 berkas (`crates/uniconvert-core/src/log.rs`).
- **UI**: tab **Antrean** dengan daftar *virtualized* (`AntreanList`), progres
  per baris, tombol Mulai/Jeda/Lanjut/Batal, ringkasan akhir + saran perbaikan.
  Progres lewat event `queue-item` dan `queue-finished` (tanpa polling).
- **Command baru**: `queue_defaults`, `start_queue`, `pause_queue`,
  `resume_queue`, `cancel_queue`.

### Keputusan teknis

1. **Jeda hanya menahan pekerjaan baru.** Job yang sedang berjalan diselesaikan
   agar tidak ada hasil setengah jadi. Menghentikan job di tengah butuh
   dukungan pembatalan di setiap adapter (sudah ada) dan akan menghapus hasil
   yang hampir selesai.
2. **Pembatalan memakai satu `CancellationToken`** yang dibagikan ke semua job
   aktif (sudah ada sejak Tahap 1), plus penandaan sisa antrean sebagai
   `cancelled`. Jadi batal benar-benar menghentikan pekerjaan, bukan sekadar
   menyembunyikan progres.
3. **Rayon meng-abort proses bila panic lolos ke worker** (ditemukan saat tes).
   Karena itu `run_cpu` menangkap panic dengan `catch_unwind` dan mengubahnya
   menjadi error; jika tidak, satu berkas rusak bisa menjatuhkan aplikasi dan
   melanggar PRD 6.7.
4. **Bounded queue**: jumlah pekerja = jumlah slot paralel, dan saluran kerja
   dibatasi `2 x pekerja`. Tidak ada 5.000 task yang dibuat sekaligus.
5. **Nama hasil ditentukan antrean** (`JobOp::Convert { output_name }`), bukan
   adapter, supaya pola nama dan kebijakan "berkas sudah ada" berlaku seragam
   untuk semua adapter. Adapter hanya menulis ke jalur yang diberikan.
6. **Bawaan kebijakan "ganti nama"**, bukan timpa: lebih aman untuk pemakaian
   batch besar dan tetap bisa diubah pengguna.
7. **Event baru `queue-item`/`queue-finished`** ditambahkan karena
   `job-progress` tidak membawa status akhir per berkas. Event lama tetap
   dipakai untuk konversi tunggal, jadi tidak ada yang rusak.
8. **Test-only crate `uji-konversi`**: bisa memaksa gagal/panic/lambat/disk
   penuh tanpa bergantung pada adapter nyata. Crate ini juga memuat pengukur
   memori puncak (FFI, dev-only).

### Batas dan risiko

- Jeda/batal tidak menghentikan `run_cpu` yang sedang berjalan (pekerjaan CPU
  pendek); pembatalan diperiksa di titik-titik aman milik adapter.
- Antrean hanya untuk operasi konversi satu-berkas; merge tetap lewat tab
  Gabung PDF.
- Kebijakan "lewati" memeriksa keberadaan berkas saat perencanaan; berkas yang
  muncul kemudian (mis. dari antrean lain) tetap bisa tertimpa bila pengguna
  memilih "timpa".
- Nama berkas Unicode dan jalur > 260 karakter sudah diuji lolos di Windows 11.

### Cara mengukur ulang

```powershell
cargo test -p uniconvert-core --test antrean                       # 14 tes antrean
cargo test -p uniconvert-core --test antrean memori -- --nocapture  # memori 1.000 berkas
cargo test -p uniconvert --test antrean_campuran                    # batch gambar + PDF nyata
npm test                                                            # termasuk 5.000 baris virtual
```

## Tahap 4 - Auto-update dan rilis

Status: **selesai** - rilis `v0.1.0` sudah terbit di repo ini (tag, installer, `.sig`,
`latest.json`), dan `v0.1.1` dipakai untuk menguji pembaruan 0.1.0 -> 0.1.1.
Panduan lengkap: `docs/RILIS.md`.

### Yang sudah dikerjakan (kode)

- `tauri-plugin-updater` 2.14.1 terpasang; plugin didaftarkan di `run()`.
- Command baru: `update_status`, `check_update`, `install_update`, `dismiss_update`.
- Event baru: `update-available` (sesuai PRD 6.5) dan `update-progress`.
- Pemeriksaan latar belakang 3 detik setelah start (tanpa menghalangi startup,
tanpa polling), tombol **Cek pembaruan** untuk manual.
- UI `Pembaruan.tsx`: versi terpasang, catatan perubahan, tombol **Pasang
sekarang** dan **Nanti**, progress bar unduhan, pesan galat ramah.
- **Tidak ada pemasangan otomatis**: `install_update` hanya dipanggil dari
tombol; `dismiss_update` membuang tawaran.
- `src-tauri/tauri.conf.json`: `plugins.updater` dengan endpoint final
  `https://github.com/Kepoo311/uniConvert/releases/latest/download/latest.json`;
  kunci publik masih placeholder (`GANTI_DENGAN_KUNCI_PUBLIK`), `installMode passive`.
Selama placeholder, pemeriksaan berhenti dengan pesan jelas dan tidak pernah
memasang apa pun.
- `src-tauri/tauri.rilis.conf.json`: menyalakan `createUpdaterArtifacts` hanya
untuk CI/uji, supaya `npm run tauri build` lokal tidak menuntut kunci.
- `.github/workflows/rilis.yml`: dipicu tag `v*`; job `gerbang` menjalankan
seluruh gerbang kualitas, job `rilis` (butuh gerbang hijau) membangun via
`tauri-apps/tauri-action`, menyusun `latest.json`, lalu menerbitkan release ke
repositori ini sendiri dengan `GITHUB_TOKEN` bawaan (keputusan "jalur A").
- `scripts/latest-json.mjs` (menyusun manifest dari artefak + `.sig`) dan
`scripts/sajikan-lokal.mjs` (server uji lokal).
- Mode uji CLI: `--cek-update`, `--unduh-update`, `--laporan <berkas>` untuk
membuktikan alur tanpa mengklik UI.

### Keputusan teknis

1. **Updater dipakai lewat command Rust, bukan plugin JS.** Tidak ada dependensi
   npm baru dan tidak ada izin JS tambahan; UI memanggil command seperti fitur lain.
2. **Pemasangan selalu butuh persetujuan.** Pemeriksaan otomatis hanya
   *menemukan*; tidak ada jalur kode yang memasang tanpa `install_update`.
3. **`createUpdaterArtifacts` dipindah ke config terpisah** karena build lokal
   tanpa kunci akan gagal bila dinyalakan di config utama.
4. **Kait uji `UNICONVERT_UPDATER_ENDPOINT`/`_PUBKEY`** hanya mengganti tujuan
   dan kunci publik; batas keamanan tetap tanda tangan paket (minisign), jadi
   mengganti endpoint tidak melemahkan verifikasi.
5. **`latest.json` memuat dua kunci platform** (`windows-x86_64` dan
   `windows-x86_64-nsis`) agar cocok dengan instalasi NSIS.
6. **`println!`/`eprintln!` diganti penulisan yang boleh gagal.** Biner Windows
   bersubsystem GUI bisa tidak punya stdout/stderr; `println!` di situ panic dan
   menjatuhkan proses (ditemukan saat uji CLI).

### Batas dan risiko

- Rilis publik sudah berjalan dua kali: `v0.1.0` (2026-12-08, run 48022108517) dan
  `v0.1.1` (run 48024949759), keduanya lewat workflow bertanda tangan.
- Milestone 2 (PRD 12) tercapai: 0.1.0 terpasang dari rilis lalu memperbarui
  diri ke 0.1.1 lewat tombol Pasang sekarang (bukti di BASELINE 13.2).
- Rilis memakai repositori ini sendiri ("jalur A") karena repo sudah publik.
  Endpoint tertanam di biner: **repo tidak boleh diprivatkan atau di-rename**
  setelah rilis pertama, karena semua versi terpasang akan kehilangan jalur
  pembaruan dan butuh pemasangan manual sekali.
- Updater menerima versi yang lebih tinggi saja; rollback dilakukan dengan
  menerbitkan versi baru, bukan menurunkan nomor versi.
- Tanpa sertifikat code signing, SmartScreen tetap memperingatkan saat pemasangan
  pertama (sudah dicatat di PRD bagian 7).

### Cara memverifikasi ulang

```powershell
# 1. Gerbang kualitas
cargo fmt --all --check; cargo clippy --all-targets -- -D warnings; cargo test --workspace
npm run lint; npm test; npm run build

# 2. Uji alur update dengan kunci uji + server lokal (docs/RILIS.md bagian 7)
#    Hasil yang diharapkan: cek -> 0 "tersedia", unduh -> 0, paket dirusak -> 2 update_signature
```

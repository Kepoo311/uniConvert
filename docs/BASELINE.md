# BASELINE — UniConvert Tahap 1 (Fondasi)

Dokumen ini mencatat **hasil ukur nyata** setelah Tahap 1 selesai, dibandingkan
dengan target PRD bagian 8.1. Semua angka diukur di laptop pengembang, bukan
perkiraan.

## 1. Lingkungan pengukuran

| Komponen | Nilai |
|---|---|
| OS | Windows 11 x64 (sesi interaktif, WebView2 sudah terpasang) |
| Rust | 1.100.1 (stable-x86_64-pc-windows-msvc) |
| Node / npm | v22.19.0 / 10.9.3 |
| WebView2 | Runtime bawaan Windows (tidak dibundel) |
| Profil build | `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "unwind"` |
| Perintah | `npx tauri build` (NSIS, x64) |

## 2. Hasil terukur vs target PRD 8.1

| Metrik | Target PRD | Hasil terukur | Status |
|---|---|---|---|
| Ukuran installer inti | < 15 MB (peringatan > 20 MB) | **1,89 MiB** (1.987.114 byte) | Lulus (jauh di bawah) |
| Ukuran biner terpasang | < 25 MB | **6,98 MiB** (7.322.624 byte) | Lulus |
| Start dingin sampai jendela siap | < 1,5 detik (gagal > 2 detik) | **150 ms / 62 ms / 48 ms** (3 run) | Lulus |
| Memori idle, proses aplikasi sendiri | < 40 MB (gagal > 60 MB) | **26,4 – 31,6 MB** | Lulus |
| Memori idle, total termasuk WebView2 | < 150 MB | **347 – 359 MB** | **Tidak lulus** (lihat 3) |
| CPU saat idle | ~0% | ~0% (tidak ada timer/polling; progres lewat event) | Lulus |

Angka start dingin diambil dari proses start sampai `MainWindowHandle` tersedia,
diulang tiga kali. Run pertama (150 ms) lebih lambat karena memuat WebView2 dari
disk; run berikutnya 48–62 ms.

## 3. Memori WebView2 — target < 150 MB tidak realistis

Rincian satu run idle (aplikasi + seluruh proses anaknya):

| Proses | Working set |
|---|---|
| `uniconvert.exe` (aplikasi) | 26,5 MB |
| `msedgewebview2.exe` #1 (browser) | 118,2 MB |
| `msedgewebview2.exe` #2 (renderer) | 69,4 MB |
| `msedgewebview2.exe` #3 | 61,2 MB |
| `msedgewebview2.exe` #4 | 38,4 MB |
| `msedgewebview2.exe` #5 | 22,5 MB |
| `msedgewebview2.exe` #6 | 12,7 MB |
| **Total anak WebView2** | **322,4 MB** |

Kesimpulan: target **< 150 MB total** tidak bisa dicapai oleh aplikasi Tauri mana
pun dengan WebView2 modern — satu proses renderer saja sudah 70 MB. PRD 8.1
sendiri menyatakan angka tersebut harus diukur pada Tahap 1 dan disesuaikan bila
tidak realistis, jadi **usulan revisi**:

- Memori idle **proses aplikasi**: tetap < 40 MB (terbukti 26–32 MB).
- Memori idle **total dengan WebView2**: < 450 MB (headroom ~25% dari 359 MB),
  atau
- Ukur hanya proses `uniconvert.exe` sebagai metrik resmi, dan catat total
  WebView2 sebagai informasi.

Yang penting dan sudah terbukti: aplikasi **tidak** menahan berkas di memori saat
idle dan tidak ada timer yang berjalan terus-menerus.

## 4. Bundle frontend

| Berkas | Ukuran | gzip |
|---|---|---|
| `dist/assets/index-*.js` | 244,15 kB | 74,68 kB |
| `dist/assets/index-*.css` | 2,97 kB | 1,07 kB |
| `dist/index.html` | 0,43 kB | 0,29 kB |

Isi hampir seluruhnya React 19 + ReactDOM; tidak ada pustaka UI, ikon, atau
animasi pihak ketiga (PRD 8.2/8.3). Jika nanti ukuran ingin ditekan lagi, opsi
yang belum diambil: ganti React dengan Preact, atau render UI dengan Rust murni
(di luar lingkup PRD).

## 5. Aset merek dan ikon (PRD bagian 16)

| Berkas | Ukuran | Catatan |
|---|---|---|
| `assets/brand/UniConvert.png` | 964.524 B (941,9 KiB) | Logo final 1280x1280 transparan; **tidak** dimuat UI |
| `assets/brand/app-icon-1024.png` | 707.606 B (691 KiB) | Turunan 1024x1024 dari logo (desain tidak diubah) |
| `assets/brand/logo-header.png` | **6.724 B (6,6 KiB)** | Turunan 64x64 untuk header, dipakai pada tinggi 32 px |
| `ui/public/logo-header.png` | 6.724 B | Salinan yang disajikan Vite |
| `src-tauri/icons/*` | 616 KB total | Hasil `tauri icon assets/brand/app-icon-1024.png` |

Keputusan yang diambil:

1. Turunan header 128 px (20,8 KB) dan 256 px (63,2 KB) **ditolak** karena
   melewati target ≤ 15 KB; versi 64 px (6,6 KB) dipakai dan ditampilkan pada
   tinggi 32 px — sesuai PRD 16.3 butir 4 (sekitar 2x ukuran tampil).
2. Format akhir **PNG**, bukan WebP: target ukuran sudah tercapai tanpa encoder
   tambahan, sehingga tidak perlu menambah dependensi (PRD 8.2).
3. Logo diletakkan pada panel terang kecil (`#f4f7fb`) agar teks navy tetap
   terbaca; gambar **tidak** diwarnai ulang (PRD 16.3 butir 1).
4. Ikon masih memakai logo lengkap yang diperkecil (solusi sementara PRD 16.3
   butir 2). **Ikon final akan memakai simbol saja** (segitiga + panah infinity)
   saat berkas `logo-mark.svg`/PNG simbol tersedia.
5. Folder ikon `android/`, `ios/`, dan `icon.icns` hasil `tauri icon` dihapus
   karena target hanya Windows; ukuran folder ikon turun dari 2,87 MB ke 616 KB.
6. Dampak logo pada installer: dapat diabaikan (1,89 MiB total, jauh di bawah
   15 MB). Berkas sumber 964 KB **tidak** ikut dibundel.

## 6. Kontras tema gelap (PRD 16.5, minimal 4,5:1)

| Teks | Latar | Rasio | Status |
|---|---|---|---|
| `--text` #e6edf7 | `--bg` #0b1220 | 15,89 | Lulus |
| `--text` #e6edf7 | `--surface` #121a2b | 14,75 | Lulus |
| `--text-muted` #93a4bf | `--surface` #121a2b | 6,87 | Lulus |
| `--text-muted` #93a4bf | `--bg` #0b1220 | 7,40 | Lulus |
| `--accent` #16a7ae | `--bg` #0b1220 | 6,40 | Lulus |
| `--accent-strong` #118a93 | `--bg` #0b1220 | 4,53 | Lulus |
| Teks tombol utama #04121a | `--accent-strong` | 4,59 | Lulus |
| `--danger` #e5534b | `--surface` #121a2b | 4,69 | Lulus |
| `--success` #3fb96f | `--surface` #121a2b | 6,94 | Lulus |
| `--accent-blue` #1f6fb5 | `--surface` #121a2b | 3,31 | **Hanya untuk elemen non-teks** (ambang 3:1 terpenuhi); jangan dipakai untuk teks |

## 7. Keputusan teknis pada Tahap 1

1. **`ts-rs` 12.0.1, bukan `specta`/`tauri-specta`.** Rencana awal memakai
   `specta` + `tauri-specta` (usulan saya yang Anda setujui). Setelah diverifikasi
   saat membangun: `tauri-specta` stabil terakhir 1.0.2 (untuk Tauri v1),
   versi v2 masih `2.0.0-rc.29` dan README-nya menyatakan `collect_commands!`
   membutuhkan build Tauri yang **belum dirilis**; `specta 2.0.0-rc.28` juga
   tidak menyediakan feature `serde` sehingga `#[serde(rename_all)]` tidak
   tercermin di TypeScript. PRD 6.5 mengizinkan `ts-rs`, jadi dipakai `ts-rs`
   (stabil, `serde-compat` bawaan). Konsekuensi: tipe tetap digenerate otomatis,
   tetapi pembungkus pemanggilan command di `ui/src/api.ts` ditulis tangan
   (nama command diverifikasi oleh tes UI).
2. **TypeScript 6.0.3, bukan 7.0.2.** `typescript-eslint` 8.74 mensyaratkan
   TypeScript `>=4.8.4 <6.1.0`, jadi TS 7 belum didukung untuk lint.
3. **Vite 8 (rolldown)**: opsi `minify: "esbuild"` dihapus karena Vite 8
   memakai minifier bawaan; tidak perlu menambah paket `esbuild`.
4. **NSIS bahasa Inggris.** Peringatan build muncul karena pesan kustom Tauri
   belum diterjemahkan ke bahasa Indonesia; daripada menampilkan installer
   setengah Indonesia setengah Inggris, dipilih Inggris. Bisa diubah nanti lewat
   `customLanguageFiles`.
5. **`infer` butuh feature `std`** untuk `get_from_path`.
6. **Peringatan engine npm**: `jsdom 31` mensyaratkan Node `^22.22.2` sedangkan
   mesin ini v22.19.0; tes UI tetap berjalan. Disarankan memperbarui Node LTS
   saat ada kesempatan.

## 8. Cara mengukur ulang

```powershell
npx tauri build
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\measure.ps1
```

Skrip mencetak: ukuran biner, ukuran installer, waktu start (3 run), memori
idle proses aplikasi, memori proses WebView2, dan total. Hasil Tahap 1 di atas
dipakai sebagai acuan regresi pada tahap berikutnya.

## 9. Hasil Tahap 2 (Merge PDF)

Lingkungan ukur sama dengan Tahap 1 (laptop pengembangan, Windows 11 x64,
profil `release`). Perintah dan angka mentah ada di bagian 10.

### 9.1 Kecepatan merge (target PRD Milestone 1: 10 PDF / ±100 halaman < 3 detik)

| Ukuran kerja | Metode | Hasil | Ambang | Status |
| --- | --- | --- | --- | --- |
| 10 PDF × 10 halaman (100 halaman) | `cargo bench` (criterion, 20 sampel) | **11,3 – 11,7 ms** (rata-rata 11,5 ms) | < 3.000 ms | Lulus, sisa 260× |
| 10 PDF × 10 halaman lewat adapter + tulis berkas | `tests/ukur_merge.rs`, 20 ulangan | **8 ms** per merge | < 3.000 ms | Lulus |
| 10 PDF × 50 halaman (500 halaman) | `tests/ukur_merge.rs`, 30 ulangan | **15 ms** per merge | < 3.000 ms | Lulus |

Ukuran berkas hasil untuk 500 halaman: 122.750 byte (tanpa gambar).

### 9.2 Memori puncak proses saat merge

| Skenario | Metrik | Hasil |
| --- | --- | --- |
| Merge 10 PDF × 50 halaman, 30 kali (proses tes `release`) | `PeakWorkingSet64` (dipantau eksternal tiap 30 ms) | **8,1 MB** |
| Merge 10 PDF × 10 halaman, 20 kali | `PeakWorkingSet64` | 6,3 MB |

Catatan: angka ini memori **proses pengukuran**, bukan memori aplikasi Tauri
(WebView2 tidak ikut karena merge dipanggil dari tes Rust). Semua PDF uji
berisi teks saja, jadi angka ini batas bawah; berkas dengan gambar tertanam
akan lebih tinggi (gambar disimpan di memori dokumen lopdf).

### 9.3 Ukuran UI (hasil `npm run build`)

| Berkas | Tahap 1 | Tahap 2 | Selisih |
| --- | --- | --- | --- |
| JS | 244 kB (74,7 kB gzip) | **251,11 kB (76,31 kB gzip)** | +7,1 kB |
| CSS | 2,97 kB | **4,38 kB (1,38 kB gzip)** | +1,4 kB |

Kenaikan wajar: dua panel (konversi & gabung), tab, dan gaya daftar berkas.

### 9.4 Pengujian

| Lapisan | Jumlah | Catatan |
| --- | --- | --- |
| Rust aktif | **134 tes** | `cargo test --workspace` lulus semua |
| UI | **20 tes** | `npm run test` lulus semua |

Rincian Rust: `uniconvert-core` 75, `adapter-image` 8, `adapter-pdf` 35
(22 unit + 12 integrasi + 1 properti), `uji-pdf` 5, `uniconvert` (Tauri) 11.
Dua tes pengukuran (`ukur_merge`, `ukur_merge_besar`) dan generator sampel
sengaja `#[ignore]` karena bergantung perangkat/berkas keluaran.

### 9.5 Validasi oracle independen

`qpdf 12.4.3` (dipasang manual, **tidak dibundel**, hanya alat uji) menjalankan
`qpdf --check` pada hasil merge: **lulus** untuk hasil 6 halaman, 8 halaman
(campuran ukuran + rotasi), dan hasil yang menyertakan halaman gambar. Bila
qpdf tidak ada di PATH, tes otomatis memakai validasi internal (muat ulang,
periksa `/Root` → `/Pages` → `/Count`, lalu ekstrak teks tiap halaman) sehingga
tes tidak gagal hanya karena alat bantu tidak terpasang.

### 9.6 Ukuran aplikasi (release, `npm run tauri build`)

| Item | Tahap 1 | Tahap 2 | Selisih |
| --- | --- | --- | --- |
| Biner `uniconvert.exe` | 6,98 MiB | **8,42 MiB** | +1,44 MiB |
| Installer NSIS | 1,89 MiB | **2,32 MiB** (2.431.592 byte) | +0,43 MiB |

Kenaikan berasal dari `lopdf` + `image` codec tambahan (tiff/webp/gif/bmp) di
`adapter-pdf`. Masih jauh di bawah ukuran aplikasi Electron sejenis dan tidak
memerlukan komponen eksternal apa pun (qpdf hanya alat uji, tidak dibundel).

Memori idle proses aplikasi setelah build Tahap 2: **26,5 MB** (Tahap 1:
26,4–31,6 MB) — tidak berubah berarti karena merge hanya jalan saat dipakai
dan tidak ada thread/GPU tambahan yang aktif saat diam.

## 10. Cara mengukur ulang (Tahap 2)

```powershell
# waktu merge (criterion, profil release)
cargo bench -p adapter-pdf --bench merge

# jalur penuh + ukur memori puncak (pantau eksternal, contoh PowerShell)
cargo test -p adapter-pdf --release --test ukur_merge -- --ignored --nocapture
Get-Process -Name 'ukur_merge*' | Select-Object PeakWorkingSet64

# berkas sampel uji (hanya bila perlu dibuat ulang)
cargo test -p adapter-pdf --test generate_samples -- --ignored --nocapture
```

Berkas `tests/samples/pdf/terenkripsi.pdf` dibuat sekali dengan qpdf
(AES-256, sandi pengguna `rahasia`) dan disimpan sebagai fixture:

```powershell
& 'C:\Program Files\qpdf\bin\qpdf.exe' --encrypt 'rahasia' 'rahasia-owner' 256 -- `
    'tests\samples\pdf\normal-3-halaman.pdf' 'tests\samples\pdf\terenkripsi.pdf'
```

## 11. Ukuran cache build (`target/`)

`target/` **bukan** bagian aplikasi: isinya artefak kompilasi, di-`.gitignore`,
dan tidak pernah dikirim. Yang didistribusikan hanya installer 2,32 MiB.

| Kondisi | Ukuran `target/` | Berkas |
| --- | --- | --- |
| Sebelum optimasi | **14,62 GB** | 19.283 |
| Setelah `cargo clean` (target kosong) | **0** | 0 |

Penyebab ukuran besar (diukur, bukan dugaan):

1. `crate-type = ["lib", "cdylib", "staticlib"]` di `src-tauri/Cargo.toml`.
   `staticlib` (khusus iOS) membuat linker menulis `uniconvert.lib` sebesar
   **791–924 MB per build**; empat salinan tersisa = **3,6 GB**. Subfolder
   `target/debug/build/` sendirian mencapai **9,41 GB**.
2. `debug = 2` (bawaan profil dev) → debuginfo penuh untuk semua dependensi.

Perubahan yang diterapkan:

```toml
# src-tauri/Cargo.toml
crate-type = ["lib"]        # Windows x64 desktop: rlib cukup

# Cargo.toml (root)
[profile.dev]
debug = "line-tables-only"  # crate sendiri: backtrace tetap berguna

[profile.dev.package."*"]
debug = false               # dependensi tanpa debuginfo
```

Verifikasi setelah perubahan (semua dijalankan ulang, bukan asumsi):

| Pemeriksaan | Hasil |
| --- | --- |
| `cargo build -p uniconvert --bins` | Sukses; **tidak ada lagi** `uniconvert.lib`/`uniconvert.dll` baru |
| `cargo test --workspace` | **134 tes lulus**, 0 gagal |
| `npm run tauri build` | Sukses; installer **2.427.932 byte (2,32 MiB)**, exe **8,42 MB** |
| Jalankan `target\release\uniconvert.exe` | Berjalan normal, memori idle **26,7 MB** |

Perkiraan waktu bangun ulang setelah `cargo clean` di mesin ini: debug penuh
(dependensi + tes) ±6 menit, rilis + bundling ±5 menit. Cache akan tumbuh lagi
saat dikembangkan; itu normal. Untuk membatasi disk, jalankan `cargo clean`
atau hapus `target\debug` secara berkala.




## 12. Tahap 3 - antrean batch

Semua angka di bawah **diukur**, bukan diperkirakan.

| Metrik | Hasil | Cara ukur |
| --- | --- | --- |
| Tes Rust (workspace) | bertambah sesuai daftar di laporan tahap | `cargo test --workspace` |
| Tes antrean (integrasi core) | 14 tes | `cargo test -p uniconvert-core --test antrean` |
| Tes batch campuran adapter nyata | 3 JPG ? PNG selesai, 2 PDF gagal rapi | `cargo test -p uniconvert --test antrean_campuran` |
| Memori puncak antrean 1.000 berkas | **8,2 MB** (proses tes, sebelum 5,2 MB) | `cargo test -p uniconvert-core --test antrean memori -- --nocapture` |
| Durasi antrean 1.000 berkas kecil | **1,34 s** | tes yang sama |
| Jumlah baris DOM untuk 5.000 berkas | **< 60 baris** (13 terlihat + overscan) | `npm test` (`AntreanList.test.tsx`) |
| Bundle UI setelah panel antrean | 262,13 kB JS (gzip 79,16 kB), CSS 5,45 kB | `npm run build` |
| Berkas sementara yatim setelah antrean | **0** (semua skenario, termasuk batal/disk penuh) | tes antrean |

Batas yang dipakai:

| Batas | Nilai | Alasan |
| --- | --- | --- |
| Berkas per antrean | 5.000 | PRD 8.3 (UI harus sanggup 5.000) dan menjaga saluran kerja bounded |
| Pekerja paralel | 1�64, bawaan core fisik - 1 | PRD 8.3 |
| Rotasi log | 2 MiB � 3 berkas | Cukup untuk menelusuri masalah tanpa memakan disk |
| Percobaan nama bebas | 999 | Sebelum menyerah membuat `nama (2)`�`nama (1000)` |

`target/` tetap hanya cache: yang dikirim ke pengguna adalah installer.

## 13. Tahap 4 - auto-update dan rilis

Semua angka diukur pada mesin ini.

| Metrik | Hasil |
| --- | --- |
| Installer tanpa artefak updater (Tahap 3) | 2.522.781 byte (2,41 MiB) |
| Installer dengan `createUpdaterArtifacts` | **3.323.665 byte (3,17 MiB)** versi 0.1.0; **3.329.929 byte (3,18 MiB)** versi 0.1.1 |
| Berkas tanda tangan `.sig` | 440 byte per rilis |
| Biner aplikasi (`uniconvert.exe`) | 11.463.680 byte (10,93 MiB) - naik ~2,2 MiB karena klien HTTP/TLS updater |
| Beban installer terhadap target PRD 8.1 (< 15 MB) | aman, masih jauh di bawah batas |
| Waktu pemeriksaan pembaruan (server lokal) | < 100 ms untuk `latest.json` 1 KB |


### 13.1 Rilis publik pertama (`v0.1.0`)

Diterbitkan 2026-12-08 oleh workflow `Rilis` (run 48022108517), diunduh ulang lalu
diverifikasi terhadap aset di GitHub:

| Aset | Ukuran | SHA-256 (dari GitHub) |
| --- | --- | --- |
| `UniConvert_0.1.0_x64-setup.exe` | 3.335.848 byte (3,18 MiB) | `389889f603ef4bc3bdef2f9d3b82bda324abf0795d78dc75d9d0292f06d27961` |
| `UniConvert_0.1.0_x64-setup.exe.sig` | 440 byte | `235c2b333faaf8d1cd284ba85e7737b0d27360471909a573c2afcf28ad850bea` |
| `latest.json` | 1.368 byte | `9283b1ac5c499195ba09d7bd35c3384353dd4d5fc17c5b7e228d0243fe503d22` |

- SHA-256 unduhan lokal sama dengan digest yang dilaporkan GitHub; isi `.sig` yang
  diunduh sama dengan `signature` di `latest.json`.
- Biner 0.1.0 hasil build lokal (endpoint rilis asli, `pubkey` asli):
  `--cek-update` → `{"status":"terbaru","versi_sekarang":"0.1.0"}`, kode keluar 0.
- Waktu job: gerbang kualitas ±3 menit, build + tanda tangan + terbit ±8 menit
  (total ±11 menit per rilis).

### 13.2 Uji pembaruan 0.1.0 -> 0.1.1 dari rilis publik

Biner 0.1.0 hasil build lokal (endpoint `github.com/Kepoo311/uniConvert`, `pubkey`
asli) dijalankan menghadap rilis publik, bukan server uji:

| Skenario | Perintah | Hasil |
| --- | --- | --- |
| Deteksi versi baru | `--cek-update --laporan cek2.json` | exit 0, `{"status":"tersedia","versi_baru":"0.1.1","versi_sekarang":"0.1.0"}` |
| Unduh + verifikasi tanda tangan | `--unduh-update --laporan unduh2.json` | exit 0, `paket_byte = 3.322.904` (seluruh paket diverifikasi kunci publik asli) |
| Rilis `v0.1.1` | aset GitHub | installer 3.322.904 byte (3,17 MiB), `.sig` 440 byte, `latest.json` menunjuk 0.1.1 |

Klik **Pasang sekarang** sudah dijalankan pada instalasi bersih (`/S` dari installer
rilis 0.1.0 di `%LOCALAPPDATA%\UniConvert`), 2026-12-08:

| Skenario | Bukti | Hasil |
| --- | --- | --- |
| Pemasangan 0.1.0 dari rilis | `uniconvert.exe --cek-update` | exit 0, `versi_sekarang: 0.1.0`, `status: tersedia` (0.1.1) |
| Klik **Pasang sekarang** | berkas `uniconvert.exe` diganti (11.468.800 byte) | aplikasi menutup, pemasang *passive* berjalan |
| Setelah pembaruan | `--cek-update` | exit 0, `versi_sekarang: 0.1.1`, `status: terbaru` |




Uji alur pembaruan yang dijalankan (biner 0.1.0, kunci uji, server lokal `http://127.0.0.1:8787`):

| Skenario | Perintah | Hasil |
| --- | --- | --- |
| Deteksi versi baru | `uniconvert.exe --cek-update --laporan l1.json` | kode keluar 0, `{"status":"tersedia","versi_baru":"0.1.1"}` |
| Unduh + verifikasi tanda tangan | `--unduh-update` | kode keluar 0, `paket_byte = 3.329.929` (seluruh paket diverifikasi) |
| Tanda tangan diubah | `--unduh-update` | kode keluar 2, `kode = update_signature` |
| **Paket dimodifikasi** (satu byte di tengah installer) | `--unduh-update` | kode keluar 2, `Paket pembaruan ditolak: The signature verification failed` |
| Manifest dipulihkan | `--unduh-update` | kode keluar 0 lagi (bukan kegagalan permanen) |

Catatan pengukuran: biner Windows memakai subsystem GUI, jadi keluaran uji ditulis ke
berkas lewat `--laporan <berkas>`; kode keluar dibaca dengan `Start-Process -Wait -PassThru`.

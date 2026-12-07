# UniConvert — Offline File Converter

Aplikasi desktop pribadi (Windows 10/11 x64) untuk mengonversi berkas secara
lokal: gambar, PDF, data, teks, dan (menyusul) audio/video. Dibangun dengan
**Rust + Tauri v2** dan **React + TypeScript + Vite**. Tidak ada berkas yang
diunggah ke internet.

Dokumen acuan: [`docs/PRD.md`](docs/PRD.md) (v1.2). Hasil ukur terbaru:
[`docs/BASELINE.md`](docs/BASELINE.md). Catatan konteks/status per tahap:
[`docs/STATUS.md`](docs/STATUS.md).

## Status

Tahap 1 (Fondasi) selesai: jalur end-to-end **JPG → PNG** berfungsi dari UI,
tema gelap, ikon aplikasi, dan CI dasar.

Tahap 2 (Merge PDF) selesai: menggabungkan banyak PDF dan gambar menjadi satu
PDF lewat tab **Gabung PDF**, dengan urutan bebas (drag) dan rentang halaman
per berkas (`1-3,5`). Ukuran dan rotasi halaman dipertahankan; PDF terenkripsi,
berkas rusak, dan berkas duplikat ditolak dengan pesan jelas.

## Prasyarat

- Rust stable (MSVC) + Visual Studio Build Tools (workload C++)
- Node.js LTS + npm
- WebView2 (umumnya sudah ada di Windows 11)

## Menjalankan

```powershell
npm install
npm run tauri dev      # mode pengembangan
npm run tauri build    # installer NSIS di target\release\bundle\nsis
```

## Pemeriksaan kualitas

```powershell
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm test
npm run build
```

## Struktur

```
Cargo.toml            # workspace Rust
crates/
  uniconvert-core/    # Format, Capability, ConvertJob, trait Converter, registry, pipeline
  adapter-image/      # adapter gambar native (crate image)
  adapter-pdf/        # adapter PDF native (lopdf): merge, rentang halaman, gambar -> PDF
  uji-pdf/            # pembangun PDF untuk tes & benchmark (bukan bagian aplikasi)
src-tauri/            # aplikasi Tauri, command, event, capabilities
ui/                   # React + TypeScript (root Vite)
  src/bindings/       # tipe TS hasil generate ts-rs dari struct Rust
assets/brand/         # logo sumber + turunan (ikon, header)
tests/samples/        # korpus berkas uji
docs/                 # PRD, BASELINE
scripts/measure.ps1   # pengukuran ukuran/start/memori
```

## Aturan penting

- Berkas asli tidak pernah diubah; hasil ditulis ke berkas sementara lalu
  dipindahkan secara atomik.
- Tanpa `unwrap`/`expect`/`panic!` di kode non-tes; `#![forbid(unsafe_code)]`.
- Tema gelap saja, tanpa polling, tanpa pustaka UI berat.

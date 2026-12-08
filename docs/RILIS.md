# Rilis dan auto-update UniConvert

Dokumen ini memisahkan **apa yang dikerjakan repo** dan **apa yang harus
dilakukan pemilik proyek**, lalu menjelaskan prosedur rilis, pengujian, dan
pemulihan bila ada yang gagal. Dasar: PRD bagian 7.

## 1. Bagaimana mekanismenya bekerja

1. `src-tauri/tauri.conf.json` memuat `plugins.updater.endpoints` (alamat
   `latest.json`) dan `plugins.updater.pubkey` (kunci publik minisign).
2. Setelah jendela tampil, aplikasi memeriksa endpoint di latar belakang
   (menunggu 3 detik, tanpa menghalangi startup). Tombol **Cek pembaruan**
   menjalankan pemeriksaan yang sama secara manual.
3. Bila ada versi lebih baru, aplikasi menampilkan versi + catatan perubahan
   dengan pilihan **Pasang sekarang** dan **Nanti**. **Tidak ada pemasangan
   otomatis** — pemasangan hanya terjadi setelah tombol ditekan.
4. Saat dipasang, paket diunduh, tanda tangannya diverifikasi dengan kunci
   publik di aplikasi, lalu pemasang NSIS dijalankan (mode *passive*); aplikasi
   menutup diri dan versi baru aktif.
5. Rilis dibuat oleh workflow `.github/workflows/rilis.yml` saat tag `v*`
   di-push. Workflow hanya berjalan setelah seluruh gerbang kualitas hijau.

## 2. Yang harus Anda lakukan sekali (bagian pemilik proyek)

### 2.1 Membuat kunci tanda tangan

```powershell
cd C:\Users\kepox\Documents\uniConvert
npm run tauri signer generate -- -w "$env:USERPROFILE\uniconvert-updater.key"
```

Perintah ini menanyakan kata sandi (boleh dikosongkan) dan menulis:

- `uniconvert-updater.key` — **kunci privat** (rahasia).
- `uniconvert-updater.key.pub` — **kunci publik** (aman dibagikan).

> Simpan kunci privat **di luar folder repo** seperti contoh di atas. Jangan
> pernah menyalinnya ke dalam `Documents\uniConvert`, jangan menempelkannya di
> chat/commit, dan jangan meng-commit `*.key`.

### 2.2 Menyimpan kunci

1. **GitHub Secrets** pada repositori kode ini:
   - `TAURI_SIGNING_PRIVATE_KEY` — isi berkas kunci privat (seluruh teks
     base64-nya, bukan path).
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — kata sandi kunci (kosongkan bila
     tidak memakai sandi, tetapi sebaiknya pakai sandi).
2. **Cadangan offline**: dua salinan di media berbeda (mis. flashdisk + folder
   terenkripsi). Tanpa kunci ini Anda tidak bisa menerbitkan pembaruan lagi.

Bila memakai `gh` CLI (belum terpasang di laptop ini; pasang opsional dengan
`winget install --id GitHub.cli`, atau isi secret lewat **Settings → Secrets and
variables → Actions** di GitHub):

```powershell
gh secret set TAURI_SIGNING_PRIVATE_KEY --body (Get-Content "$env:USERPROFILE\uniconvert-updater.key" -Raw)
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD
```

### 2.3 Repositori rilis: dipakai repo ini sendiri ("jalur A")

Repo kode **`Kepoo311/uniConvert` sudah publik**, sedangkan syarat PRD untuk
memisahkan repo rilis hanya berlaku bila kode ingin tetap privat. Karena itu
aset rilis diterbitkan di repo yang sama:

```
https://github.com/Kepoo311/uniConvert/releases/latest/download/latest.json
```

Konsekuensinya: **tidak perlu** repo rilis baru, variabel `RILIS_REPO`, atau
token `RILIS_TOKEN`. Workflow memakai `GITHUB_TOKEN` bawaan
(`permissions: contents: write` pada job `rilis`).

**Batasannya:** alamat `latest.json` tertanam di dalam biner. Jika repo ini
diprivatkan, di-rename, atau dihapus, semua versi yang sudah terpasang akan
gagal memeriksa pembaruan dan setiap mesin butuh pemasangan manual sekali.
Karena itu: **jangan privatkan repo ini** setelah rilis pertama. Bila suatu saat
harus dipisah, buat repo rilis publik, ubah `endpoints` di `tauri.conf.json`,
terbitkan versi baru, lalu pasang manual di tiap mesin (versi lama tidak bisa
diarahkan ulang dari jauh).

Tidak ada langkah tambahan yang perlu Anda lakukan di sini selain memastikan
repo tetap publik.

### 2.4 Mengisi kunci publik di aplikasi

`endpoints` sudah menunjuk repo ini. Yang masih perlu diganti hanya `pubkey` di
`src-tauri/tauri.conf.json`:

```json
"plugins": {
  "updater": {
    "endpoints": [
      "https://github.com/Kepoo311/uniConvert/releases/latest/download/latest.json"
    ],
    "pubkey": "<isi berkas uniconvert-updater.key.pub>",
    "windows": { "installMode": "passive" }
  }
}
```

Selama `pubkey` masih berisi `GANTI_DENGAN_KUNCI_PUBLIK`, aplikasi menjawab
"Pemeriksaan pembaruan belum dikonfigurasi" dan tidak pernah mencoba memasang
apa pun.

## 3. Prosedur rilis (setiap versi baru)

```powershell
# 1. Naikkan versi di TIGA tempat (harus sama):
#    - Cargo.toml   -> [workspace.package] version
#    - src-tauri/tauri.conf.json -> "version"
#    - package.json -> "version"

# 2. Pastikan semua gerbang hijau di lokal
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
npm run lint; npm test; npm run build

# 3. Commit perubahan versi
git add -A; git commit -m "chore(release): 0.1.1"

# 4. Tag dan push (tag harus berbentuk vX.Y.Z)
git tag v0.1.1
git push origin main
git push origin v0.1.1
```

Setelah tag di-push, workflow **Rilis** berjalan:

1. Job `gerbang` menjalankan fmt, clippy, seluruh tes Rust/UI, dan build UI.
2. Job `rilis` (butuh gerbang hijau) membangun installer bertanda tangan via
   `tauri-apps/tauri-action`, menyusun `latest.json`, lalu menerbitkannya ke
   repo ini sebagai release `vX.Y.Z` yang ditandai **latest**.

Aset yang diunggah: `UniConvert_X.Y.Z_x64-setup.exe`, berkas `.sig`, dan
`latest.json`.

## 4. Verifikasi setelah rilis

```powershell
# Tanpa gh (gh belum terpasang): cek lewat API publik
Invoke-RestMethod https://api.github.com/repos/Kepoo311/uniConvert/releases/latest |
  Select-Object tag_name, published_at, @{n='aset';e={$_.assets.name -join ', '}}

# Manifest yang dibaca aplikasi
Invoke-RestMethod https://github.com/Kepoo311/uniConvert/releases/latest/download/latest.json

# Bila gh sudah dipasang
gh release view v0.1.1
```

Pastikan `version` benar dan `platforms.windows-x86_64` (atau
`windows-x86_64-nsis`) berisi `url` + `signature`.

Uji dari versi lama: jalankan aplikasi versi sebelumnya, tekan **Cek pembaruan**
→ tawaran muncul → **Pasang sekarang** → aplikasi menutup, pemasang berjalan,
versi baru terbuka.

## 5. Pemulihan bila rilis gagal

| Gejala | Tindakan |
| --- | --- |
| Job `gerbang` merah | Perbaiki kode, commit, buat tag **baru** (`v0.1.2`); jangan memakai ulang tag yang gagal. |
| Build gagal: `failed to decode secret key ... Invalid padding` | Isi secret `TAURI_SIGNING_PRIVATE_KEY` terpotong / bukan base64 utuh (sering karena `==` di akhir tidak tersalin). Set ulang dari berkas: `gh secret set TAURI_SIGNING_PRIVATE_KEY -R Kepoo311/uniConvert --body ([IO.File]::ReadAllText("$env:USERPROFILE\uniconvert-updater.key"))`. |
| Build gagal: `incorrect updater private key password: Wrong password for that key` | Kunci bersandi, secret sandi kosong/salah. Uji sandi tanpa build 10 menit: `node node_modules\@tauri-apps\cli\tauri.js signer sign -f "$env:USERPROFILE\uniconvert-updater.key" -p "<sandi>" "$env:TEMP\uji.txt"`; "Done" berarti benar. Lalu `gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. |

| Build gagal karena kunci | Periksa `TAURI_SIGNING_PRIVATE_KEY` (isi teks kunci, bukan path) dan sandi. Jalankan ulang workflow (*Re-run all jobs*) — aman, tidak perlu tag baru. |
| Release terbit tapi aset kurang | Hapus rilisnya (`gh release delete v0.1.1 --yes`, atau lewat halaman Releases di GitHub), lalu jalankan ulang workflow (*Re-run all jobs*). |
| Rilis tidak muncul sebagai *latest* | Rilis harus ditandai **Latest** (`gh release edit v0.1.1 --latest`); `.../releases/latest/download/...` hanya mengikuti rilis terbaru yang bukan draft/prerelease. |
| `latest.json` salah (versi/url) | Perbaiki workflow/script, jalankan ulang workflow; klien hanya membaca aset terbaru. |
| Versi baru bermasalah setelah dipasang | Terbitkan perbaikan dengan nomor **lebih tinggi**. Jangan menurunkan nomor versi: updater hanya menerima versi yang lebih besar. |
| Kunci privat hilang | Pembaruan otomatis untuk pemasangan lama tidak bisa dilanjutkan. Buat kunci baru, ganti `pubkey`, sebarkan installer manual sekali. |
| Tag salah commit | Jangan `push --force` tag. Terbitkan versi berikutnya. |

## 6. Peringatan kunci (jangan dilewati)

- Kunci privat **tidak boleh** masuk repo, log CI, atau tangkapan layar. Repo
  ini hanya berisi kunci **publik**.
- Hati-hati: `tauri signer sign --help` (dan `signer generate --help`) mencetak
  nilai `TAURI_SIGNING_PRIVATE_KEY` bila variabel itu ada di environment. Hapus
  variabel sesudah dipakai (`Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY`).
- Kata sandi kunci disimpan di GitHub Secrets; cadangkan juga secara offline.
- Siapa pun yang memiliki kunci privat dapat menerbitkan pembaruan yang
  diterima semua pengguna. Perlakukan seperti kata sandi utama.
- Bila kunci diduga bocor: buat kunci baru, ganti `pubkey`, terbitkan versi
  baru, dan sebarkan installer manual (pemasangan lama akan menolak paket yang
  ditandatangani kunci baru).


## 7. Menguji alur pembaruan di laptop (tanpa mengganggu rilis asli)

Pembaruan bisa diuji penuh secara lokal dengan **kunci uji sementara** dan
server lokal. Kait pengujian:

- `UNICONVERT_UPDATER_ENDPOINT` — mengganti alamat `latest.json`.
- `UNICONVERT_UPDATER_PUBKEY` — mengganti kunci publik.

Keduanya tidak melemahkan keamanan: paket tetap harus ditandatangani kunci
privat yang cocok. Hapus variabel ini bila tidak dipakai.

```powershell
# 0. Kunci uji (JANGAN pakai kunci produksi untuk uji lokal)
npx tauri signer generate -w "$env:TEMP\uc-uji-kunci.txt" -p "uji-lokal" --force

# 1. Build 0.1.0 yang ditandatangani, menunjuk server lokal
$env:TAURI_SIGNING_PRIVATE_KEY = "$env:TEMP\uc-uji-kunci.txt"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "uji-lokal"
npx tauri build --config "$env:TEMP\uc-uji.conf.json"

# 2. Simpan biner 0.1.0
Copy-Item target\release\uniconvert.exe "$env:TEMP\uc-010.exe"

# 3. Naikkan versi ke 0.1.1 (Cargo.toml, tauri.conf.json, package.json), build ulang
npx tauri build --config "$env:TEMP\uc-uji.conf.json"

# 4. Susun latest.json lalu sajikan lewat server lokal
node scripts/latest-json.mjs target\release\bundle\nsis 0.1.1 `
  "http://127.0.0.1:8787" "$env:TEMP\situs-uji\latest.json" "Uji lokal"
# salin installer 0.1.1 ke $env:TEMP\situs-uji, lalu:
node scripts/sajikan-lokal.mjs "$env:TEMP\situs-uji" 8787

# 5. Uji dengan biner 0.1.0 (tidak memasang apa pun)
& "$env:TEMP\uc-010.exe" --cek-update     # {"status":"tersedia","versi_baru":"0.1.1",...}
& "$env:TEMP\uc-010.exe" --unduh-update   # {"status":"tersedia","paket_byte":...}

# 6. Uji penolakan tanda tangan: ubah beberapa karakter "signature" di
#    latest.json, ulangi perintah di atas; harus {"status":"gagal",
#    "kode":"update_signature"} dengan kode keluar 2.
```

Contoh `$env:TEMP\uc-uji.conf.json`:

```json
{
  "bundle": { "createUpdaterArtifacts": true },
  "plugins": {
    "updater": {
      "endpoints": ["http://127.0.0.1:8787/latest.json"],
      "pubkey": "<isi berkas uc-uji-kunci.txt.pub>",
      "dangerousInsecureTransportProtocol": true,
      "windows": { "installMode": "passive" }
    }
  }
}
```

`dangerousInsecureTransportProtocol` hanya untuk uji `http://` lokal; jangan
dipakai pada build rilis.

## 8. Catatan teknis

- `createUpdaterArtifacts` sengaja **tidak** ada di `tauri.conf.json`, melainkan
  di `src-tauri/tauri.rilis.conf.json` yang hanya dipakai CI (dan bisa dipakai
  manual saat uji). Dengan begitu `npm run tauri build` di laptop tidak menuntut
  kunci tanda tangan.
- `latest.json` memuat dua kunci platform (`windows-x86_64` dan
  `windows-x86_64-nsis`) dengan isi sama agar cocok dengan instalasi NSIS.
- Instalasi memakai mode `currentUser` + pemasang `passive`, jadi pembaruan
  tidak meminta hak administrator.
- Mode uji `--cek-update` / `--unduh-update` ada di `src-tauri/src/updater.rs`;
  hanya mencetak JSON dan tidak memasang apa pun.


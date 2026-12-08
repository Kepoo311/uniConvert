// Membuat `latest.json` untuk tauri-plugin-updater dari hasil build.
//
// Dipakai workflow rilis (.github/workflows/rilis.yml) dan pengujian lokal
// (docs/RILIS.md). Tanpa dependensi tambahan; Node 22 sudah tersedia di CI.
//
// Pemakaian:
//   node scripts/latest-json.mjs <folder-artefak> <versi> <url-dasar> <keluaran> [catatan]
//
// Contoh:
//   node scripts/latest-json.mjs target/release/bundle/nsis 0.1.1 \
//     https://github.com/kepox/uniconvert-rilis/releases/download/v0.1.1 \
//     latest.json "Perbaikan antrean"

import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [, , folder, versi, urlDasar, keluaran, catatan] = process.argv;

if (!folder || !versi || !urlDasar || !keluaran) {
  console.error(
    "Pemakaian: node scripts/latest-json.mjs <folder-artefak> <versi> <url-dasar> <keluaran> [catatan]",
  );
  process.exit(1);
}

const berkas = readdirSync(folder);
// Bila folder berisi beberapa versi, pilih yang cocok dengan versi yang diminta.
const cocok = (nama) => nama.includes(`_${versi}_`);
const pilih = (daftar) => daftar.find(cocok) ?? daftar[0];

// Artefak updater Windows: installer NSIS + berkas tanda tangan `.sig`.
const sigInstaller = pilih(berkas.filter((nama) => nama.endsWith("setup.exe.sig")));
const installer = sigInstaller
  ? sigInstaller.slice(0, -".sig".length)
  : pilih(berkas.filter((nama) => nama.endsWith("setup.exe")));

// Sebagian versi Tauri CLI menghasilkan paket zip; dukung keduanya.
const sigZip = pilih(berkas.filter((nama) => nama.endsWith(".nsis.zip.sig")));
const zip = sigZip
  ? sigZip.slice(0, -".sig".length)
  : pilih(berkas.filter((nama) => nama.endsWith(".nsis.zip")));

const namaArtefak = installer ?? zip;
const namaSig = sigInstaller ?? sigZip;

if (!namaArtefak || !namaSig) {
  console.error(
    `Artefak updater tidak ditemukan di ${folder}. Pastikan build memakai ` +
      "bundle.createUpdaterArtifacts = true dan TAURI_SIGNING_PRIVATE_KEY tersedia.",
  );
  console.error(`Isi folder: ${berkas.join(", ") || "(kosong)"}`);
  process.exit(1);
}

const tandaTangan = readFileSync(join(folder, namaSig), "utf8").trim();
if (tandaTangan === "") {
  console.error(`Berkas tanda tangan ${namaSig} kosong; build tidak benar-benar ditandatangani.`);
  process.exit(1);
}

const url = `${urlDasar.replace(/\/$/, "")}/${encodeURIComponent(namaArtefak)}`;
const platform = { signature: tandaTangan, url };

const manifes = {
  version: versi,
  notes: catatan ?? "",
  pub_date: new Date().toISOString(),
  platforms: {
    // Kedua kunci dipakai agar cocok dengan build tanpa dan dengan akhiran
    // tipe bundel (plugin menyisipkan `-nsis` pada instalasi NSIS).
    "windows-x86_64": platform,
    "windows-x86_64-nsis": platform,
  },
};

writeFileSync(keluaran, `${JSON.stringify(manifes, null, 2)}\n`, "utf8");
console.log(`latest.json ditulis: ${keluaran} (versi ${versi}, artefak ${namaArtefak})`);

// Server berkas statis kecil untuk menguji alur pembaruan di laptop.
//
// Menyajikan isi sebuah folder pada http://127.0.0.1:<port> sehingga biner
// UniConvert dapat memeriksa `latest.json` dan mengunduh paket dari sana.
// Hanya untuk pengujian lokal (lihat docs/RILIS.md bagian 7).
//
// Pemakaian: node scripts/sajikan-lokal.mjs <folder> [port]

import { createReadStream, existsSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize } from "node:path";

const folder = process.argv[2];
const port = Number(process.argv[3] ?? 8787);

if (!folder || !existsSync(folder)) {
  console.error("Pemakaian: node scripts/sajikan-lokal.mjs <folder> [port]");
  process.exit(1);
}

const tipe = {
  ".json": "application/json; charset=utf-8",
  ".exe": "application/octet-stream",
  ".sig": "text/plain; charset=utf-8",
};

createServer((permintaan, jawaban) => {
  const nama = decodeURIComponent((permintaan.url ?? "/").split("?")[0] ?? "/").replace(/^\/+/, "");
  const jalur = join(folder, normalize(nama || "latest.json"));

  if (!jalur.startsWith(folder) || !existsSync(jalur) || !statSync(jalur).isFile()) {
    jawaban.writeHead(404, { "content-type": "text/plain; charset=utf-8" });
    jawaban.end(`Tidak ditemukan: ${nama}`);
    return;
  }

  const ukuran = statSync(jalur).size;
  jawaban.writeHead(200, {
    "content-type": tipe[extname(jalur)] ?? "application/octet-stream",
    "content-length": String(ukuran),
  });
  createReadStream(jalur).pipe(jawaban);
}).listen(port, "127.0.0.1", () => {
  console.log(`Menyajikan ${folder} di http://127.0.0.1:${port}/latest.json`);
});

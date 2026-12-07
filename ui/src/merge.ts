// Logika daftar berkas untuk fitur gabung PDF (FR-07).
//
// Dipisahkan dari komponen agar bisa diuji tanpa merender UI.

import type { ConvertJob } from "./bindings/ConvertJob";

/** Satu baris berkas pada daftar gabung. */
export interface BerkasGabung {
  /** Jalur lengkap berkas. */
  path: string;
  /** Rentang halaman ("1-3,5"); kosong berarti semua halaman. */
  rentang: string;
}

/** Nama berkas hasil bawaan bila pengguna tidak mengisi. */
export const NAMA_HASIL_BAWAAN = "gabungan.pdf";

/** Identitas berkas untuk mencegah duplikat (Windows tidak peka huruf besar). */
function kunci(path: string): string {
  return path.trim().toLowerCase();
}

/** Memindahkan satu baris dari indeks `dari` ke indeks `ke`. */
export function pindahkan<T>(daftar: readonly T[], dari: number, ke: number): T[] {
  if (dari === ke || dari < 0 || ke < 0 || dari >= daftar.length || ke >= daftar.length) {
    return [...daftar];
  }
  const salinan = [...daftar];
  const [item] = salinan.splice(dari, 1);
  if (item === undefined) {
    return [...daftar];
  }
  salinan.splice(ke, 0, item);
  return salinan;
}

/** Menambahkan jalur baru, melewati yang sudah ada. */
export function tambahBerkas(
  daftar: readonly BerkasGabung[],
  jalur: readonly string[],
): BerkasGabung[] {
  const hasil = [...daftar];
  const ada = new Set(hasil.map((berkas) => kunci(berkas.path)));
  for (const path of jalur) {
    const bersih = path.trim();
    if (bersih === "" || ada.has(kunci(bersih))) {
      continue;
    }
    ada.add(kunci(bersih));
    hasil.push({ path: bersih, rentang: "" });
  }
  return hasil;
}

/** Menghapus baris pada indeks tertentu. */
export function hapusBerkas(daftar: readonly BerkasGabung[], indeks: number): BerkasGabung[] {
  return daftar.filter((_, posisi) => posisi !== indeks);
}

/** Mengubah rentang halaman satu baris. */
export function ubahRentang(
  daftar: readonly BerkasGabung[],
  indeks: number,
  rentang: string,
): BerkasGabung[] {
  return daftar.map((berkas, posisi) =>
    posisi === indeks ? { ...berkas, rentang } : berkas,
  );
}

/**
 * Memeriksa sintaks rentang halaman di sisi UI.
 *
 * Validasi otoritatif tetap di Rust (jumlah halaman hanya diketahui di sana);
 * ini hanya untuk memberi tanda cepat pada kolom masukan.
 */
export function rentangValid(rentang: string): boolean {
  const teks = rentang.trim();
  if (teks === "") {
    return true;
  }
  const bagian = teks.split(/[,;]/);
  return bagian.every((potongan) => {
    const isi = potongan.trim();
    if (isi === "") {
      return false;
    }
    const cocok = /^(\d*)\s*-\s*(\d*)$/.exec(isi);
    if (cocok !== null) {
      const kiri = cocok[1] ?? "";
      const kanan = cocok[2] ?? "";
      if (kiri === "" && kanan === "") {
        return false;
      }
      const awal = kiri === "" ? 1 : Number(kiri);
      const akhir = kanan === "" ? Number.POSITIVE_INFINITY : Number(kanan);
      return awal >= 1 && awal <= akhir;
    }
    return /^\d+$/.test(isi) && Number(isi) >= 1;
  });
}

/** Membuat payload job penggabungan. */
export function buatJobGabung(
  id: string,
  daftar: readonly BerkasGabung[],
  outputDir: string,
  namaHasil: string,
): ConvertJob {
  const bersih = namaHasil.trim();
  return {
    id,
    inputs: daftar.map((berkas) => berkas.path),
    page_ranges: daftar.map((berkas) => berkas.rentang.trim()),
    op: { merge: { output_name: bersih === "" ? null : bersih } },
    output_dir: outputDir,
  };
}

/** Rincian singkat untuk ditampilkan: "3 berkas · semua halaman". */
export function ringkasDaftar(daftar: readonly BerkasGabung[]): string {
  const jumlah = daftar.length;
  const adaRentang = daftar.some((berkas) => berkas.rentang.trim() !== "");
  const satuan = jumlah === 1 ? "berkas" : "berkas";
  return `${jumlah} ${satuan} · ${adaRentang ? "rentang halaman dipilih" : "semua halaman"}`;
}

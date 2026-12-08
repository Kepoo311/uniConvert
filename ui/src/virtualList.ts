// Perhitungan daftar virtual (PRD 8.3: "daftar antrean memakai virtualized list
// agar 5.000 berkas tidak membebani UI").
//
// Fungsi di sini murni (tanpa React) supaya bisa diuji cepat dan dipakai ulang
// oleh komponen mana pun yang butuh daftar panjang.

/** Rentang baris yang perlu dirender; `akhir` eksklusif. */
export interface RentangBaris {
  mulai: number;
  akhir: number;
}

/** Tinggi total isi daftar (px) agar scrollbar sesuai jumlah baris. */
export function tinggiDaftar(total: number, tinggiBaris: number): number {
  const jumlah = Math.max(0, Math.floor(total));
  return jumlah * tinggiBaris;
}

/**
 * Menghitung baris yang terlihat di dalam viewport.
 *
 * `overscan` menambah beberapa baris di atas dan bawah agar scroll tidak
 * berkedip. Hasilnya selalu berada di dalam `0..=total`.
 */
export function hitungRentang(
  scrollTop: number,
  tinggiBaris: number,
  tinggiViewport: number,
  total: number,
  overscan = 4,
): RentangBaris {
  if (total <= 0 || tinggiBaris <= 0 || tinggiViewport <= 0) {
    return { mulai: 0, akhir: 0 };
  }

  const atas = Math.max(0, scrollTop);
  const barisPertama = Math.floor(atas / tinggiBaris);
  const barisTerlihat = Math.ceil(tinggiViewport / tinggiBaris) + 1;

  const mulai = Math.max(0, barisPertama - overscan);
  const akhir = Math.min(total, barisPertama + barisTerlihat + overscan);

  return { mulai, akhir };
}

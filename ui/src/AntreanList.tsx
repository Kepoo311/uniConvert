import { useState } from "react";

import type { Format } from "./bindings/Format";
import type { JobState } from "./bindings/JobState";
import { hitungRentang, tinggiDaftar } from "./virtualList";

/** Satu baris pada daftar antrean. */
export interface BarisAntrean {
  /** Kunci stabil untuk React. */
  kunci: string;
  /** Nama berkas yang ditampilkan. */
  nama: string;
  /** Jalur lengkap (tooltip). */
  jalur: string;
  /** Format tujuan yang dipilih pengguna. */
  target: Format | null;
  /** Format tujuan yang tersedia untuk berkas ini. */
  pilihan: Format[];
  /** Status terakhir dari backend. */
  status: JobState;
  /** Persentase 0–100. */
  persen: number;
  /** Keterangan singkat. */
  pesan: string;
}

/** Tinggi satu baris (px); harus sama dengan CSS `.antrean-baris`. */
export const TINGGI_BARIS = 44;

/** Tinggi area daftar yang terlihat (px). */
export const TINGGI_DAFTAR = 352;

/** Label bahasa Indonesia untuk setiap status. */
export function labelStatus(status: JobState): string {
  switch (status) {
    case "queued":
      return "Menunggu";
    case "running":
      return "Berjalan";
    case "done":
      return "Selesai";
    case "failed":
      return "Gagal";
    case "skipped":
      return "Dilewati";
    case "cancelled":
      return "Dibatalkan";
    default:
      return status;
  }
}

interface Props {
  baris: BarisAntrean[];
  /** `true` bila pengguna masih boleh mengubah target atau menghapus baris. */
  bisaDiubah?: boolean;
  /** Dipanggil saat pengguna mengganti format tujuan satu berkas. */
  onUbahTarget?: (kunci: string, target: Format) => void;
  /** Dipanggil saat pengguna menghapus satu berkas dari antrean. */
  onHapus?: (kunci: string) => void;
}

/**
 * Daftar antrean virtual: hanya baris yang terlihat yang dirender ke DOM.
 *
 * Dengan 5.000 berkas, jumlah elemen DOM tetap puluhan sehingga UI tetap
 * responsif (PRD 8.3).
 */
export default function AntreanList({
  baris,
  bisaDiubah = false,
  onUbahTarget,
  onHapus,
}: Props) {
  const [scrollTop, setScrollTop] = useState(0);
  const { mulai, akhir } = hitungRentang(
    scrollTop,
    TINGGI_BARIS,
    TINGGI_DAFTAR,
    baris.length,
  );
  const terlihat = baris.slice(mulai, akhir);

  return (
    <div
      className="antrean-daftar"
      role="list"
      aria-label="Daftar antrean"
      data-total={baris.length}
      style={{ height: TINGGI_DAFTAR }}
      onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
    >
      <div
        className="antrean-isi"
        style={{ height: tinggiDaftar(baris.length, TINGGI_BARIS) }}
      >
        {terlihat.map((item, urutan) => (
          <div
            key={item.kunci}
            data-baris=""
            role="listitem"
            className={`antrean-baris status-${item.status}`}
            style={{ top: (mulai + urutan) * TINGGI_BARIS, height: TINGGI_BARIS }}
            title={item.jalur}
          >
            <span className="antrean-nomor">{mulai + urutan + 1}</span>
            <span className="antrean-nama">{item.nama}</span>
            {bisaDiubah && onUbahTarget !== undefined ? (
              <select
                className="antrean-pilih"
                aria-label={`Format tujuan untuk ${item.nama}`}
                value={item.target ?? ""}
                onChange={(event) => onUbahTarget(item.kunci, event.target.value as Format)}
              >
                {item.pilihan.length === 0 ? <option value="">—</option> : null}
                {item.pilihan.map((format) => (
                  <option key={format} value={format}>
                    {format.toUpperCase()}
                  </option>
                ))}
              </select>
            ) : (
              <span className="antrean-target">
                {item.target === null ? "—" : item.target.toUpperCase()}
              </span>
            )}
            <span className="antrean-status">{labelStatus(item.status)}</span>
            <span
              className="antrean-progres"
              role="progressbar"
              aria-label={`Progres ${item.nama}`}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(item.persen)}
            >
              <span className="antrean-progres-isi" style={{ width: `${Math.round(item.persen)}%` }} />
            </span>
            <span className="antrean-persen">{Math.round(item.persen)}%</span>
            {bisaDiubah && onHapus !== undefined ? (
              <button
                type="button"
                className="antrean-hapus"
                aria-label={`Hapus ${item.nama}`}
                onClick={() => onHapus(item.kunci)}
              >
                ×
              </button>
            ) : null}
          </div>
        ))}
      </div>
    </div>
  );
}

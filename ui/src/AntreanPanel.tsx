import { useCallback, useEffect, useRef, useState } from "react";

import AntreanList, { type BarisAntrean } from "./AntreanList";
import type { FileExistsPolicy } from "./bindings/FileExistsPolicy";
import type { Format } from "./bindings/Format";
import type { JobState } from "./bindings/JobState";
import type { QueueSummary } from "./bindings/QueueSummary";
import {
  baseName,
  cancelQueue,
  listTargets,
  onDragDrop,
  onQueueFinished,
  onQueueItem,
  pauseQueue,
  pesanError,
  pickFiles,
  pickOutputDir,
  queueDefaults,
  resumeQueue,
  startQueue,
} from "./api";

/** Satu berkas di antrean (state UI). */
interface Item {
  kunci: string;
  jalur: string;
  target: Format | null;
  pilihan: Format[];
  status: JobState;
  persen: number;
  pesan: string;
  /** Kode kesalahan stabil dari backend (bila gagal). */
  kode: string | null;
}

const STATUS_AWAL: JobState = "queued";

/** Saran perbaikan untuk kode kesalahan yang dikenal (FR-09). */
export function saranPerbaikan(kode: string | null): string {
  switch (kode) {
    case "io_error":
      return "Periksa ruang disk dan izin folder tujuan, lalu coba lagi.";
    case "output_dir_unavailable":
      return "Pilih folder tujuan yang benar-benar ada dan bisa ditulis.";
    case "decode_failed":
      return "Berkas mungkin rusak; coba buka di aplikasi lain untuk memastikan.";
    case "pdf_encrypted":
      return "Hapus kata sandi PDF lebih dulu, lalu jalankan ulang.";
    case "unsupported_conversion":
      return "Pilih format tujuan lain yang tersedia untuk berkas ini.";
    case "input_not_found":
      return "Berkas sudah dipindah atau dihapus; tambahkan ulang berkasnya.";
    case "internal_error":
      return "Coba lagi; bila tetap gagal, kirim berkas log terakhir.";
    default:
      return "Periksa berkas dan folder tujuan, lalu coba lagi.";
  }
}

/** Identitas antrean; cukup unik untuk satu sesi. */
function buatIdAntrean(): string {
  const api = globalThis.crypto as Crypto | undefined;
  if (api !== undefined && typeof api.randomUUID === "function") {
    return api.randomUUID();
  }
  return `antrean-${Date.now().toString(36)}`;
}

/** Panel antrean batch (FR-04, FR-05). */
export default function AntreanPanel() {
  const [items, setItems] = useState<Item[]>([]);
  const [folder, setFolder] = useState("");
  const [pola, setPola] = useState("{nama}");
  const [kebijakan, setKebijakan] = useState<FileExistsPolicy>("rename");
  const [paralel, setParalel] = useState(0);
  const [cadanganParalel, setCadanganParalel] = useState(0);
  const [maksItem, setMaksItem] = useState(5000);
  const [berjalan, setBerjalan] = useState(false);
  const [jeda, setJeda] = useState(false);
  const [ringkasan, setRingkasan] = useState<QueueSummary | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dragAktif, setDragAktif] = useState(false);

  // Urutan kunci item yang dikirim ke backend, untuk memetakan event `index`.
  const kunciAktif = useRef<string[]>([]);
  const nomor = useRef(0);

  useEffect(() => {
    queueDefaults()
      .then((bawaan) => {
        setParalel(bawaan.parallelism);
        setCadanganParalel(bawaan.parallelism);
        setMaksItem(bawaan.max_items);
        setPola(bawaan.name_pattern);
      })
      .catch((kekeliruan: unknown) => setError(pesanError(kekeliruan)));
  }, []);

  const jalurTerdaftar = useRef<Set<string>>(new Set());

  /** Mengubah satu item tanpa menyentuh item lain. */
  const perbarui = useCallback((kunci: string, ubah: Partial<Item>) => {
    setItems((sebelum) =>
      sebelum.map((item) => (item.kunci === kunci ? { ...item, ...ubah } : item)),
    );
  }, []);

  /** Melengkapi daftar format tujuan tiap berkas, maksimal 8 permintaan sekaligus. */
  const lengkapiTarget = useCallback(
    async (daftar: Item[]) => {
      const sisa = [...daftar];
      const pekerja = 8;

      const kerja = async () => {
        for (;;) {
          const item = sisa.shift();
          if (item === undefined) {
            return;
          }
          try {
            const info = await listTargets(item.jalur);
            perbarui(item.kunci, {
              pilihan: info.targets,
              target: info.targets[0] ?? null,
              pesan:
                info.targets.length === 0 ? "Tidak ada format tujuan untuk berkas ini" : "",
            });
          } catch (kekeliruan) {
            perbarui(item.kunci, {
              status: "failed",
              pesan: pesanError(kekeliruan),
            });
          }
        }
      };

      await Promise.all(Array.from({ length: pekerja }, () => kerja()));
    },
    [perbarui],
  );

  /** Menambahkan berkas ke antrean (drag-drop maupun dialog). */
  const tambahJalur = useCallback(
    async (paths: string[]) => {
      setError(null);
      setRingkasan(null);

      const baru: Item[] = [];
      for (const jalur of paths) {
        if (jalurTerdaftar.current.has(jalur)) {
          continue;
        }
        jalurTerdaftar.current.add(jalur);
        nomor.current += 1;
        baru.push({
          kunci: `item-${nomor.current}`,
          jalur,
          target: null,
          pilihan: [],
          status: STATUS_AWAL,
          persen: 0,
          pesan: "",
          kode: null,
        });
      }

      if (baru.length === 0) {
        return;
      }

      let ditolak = false;
      setItems((sebelum) => {
        if (sebelum.length + baru.length > maksItem) {
          ditolak = true;
          return sebelum;
        }
        return [...sebelum, ...baru];
      });

      if (ditolak) {
        for (const item of baru) {
          jalurTerdaftar.current.delete(item.jalur);
        }
        setError(`Antrean dibatasi ${maksItem} berkas sekali jalan.`);
        return;
      }

      await lengkapiTarget(baru);
    },
    [lengkapiTarget, maksItem],
  );

  const tambahLewatDialog = useCallback(async () => {
    try {
      const paths = await pickFiles();
      await tambahJalur(paths);
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    }
  }, [tambahJalur]);

  const hapusItem = useCallback((kunci: string) => {
    setItems((sebelum) => {
      const dibuang = sebelum.find((item) => item.kunci === kunci);
      if (dibuang !== undefined) {
        jalurTerdaftar.current.delete(dibuang.jalur);
      }
      return sebelum.filter((item) => item.kunci !== kunci);
    });
  }, []);

  const ubahFolder = useCallback(async () => {
    try {
      const hasil = await pickOutputDir();
      if (hasil !== null) {
        setFolder(hasil);
      }
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    }
  }, []);

  // Event dari backend: status per item dan ringkasan akhir (tanpa polling).
  useEffect(() => {
    let dibatalkan = false;
    let lepasItem: (() => void) | null = null;
    let lepasRingkasan: (() => void) | null = null;
    let lepasDrag: (() => void) | null = null;

    onQueueItem((update) => {
      const kunci = kunciAktif.current[update.index];
      if (kunci === undefined) {
        return;
      }
      setItems((sebelum) =>
        sebelum.map((item) =>
          item.kunci === kunci
            ? {
                ...item,
                status: update.state,
                persen: update.percent,
                pesan: update.message,
                kode: update.code,
              }
            : item,
        ),
      );
    })
      .then((unlisten) => {
        if (dibatalkan) {
          unlisten();
        } else {
          lepasItem = unlisten;
        }
      })
      .catch((kekeliruan: unknown) => setError(pesanError(kekeliruan)));

    onQueueFinished((summary) => {
      setRingkasan(summary);
      setBerjalan(false);
      setJeda(false);
    })
      .then((unlisten) => {
        if (dibatalkan) {
          unlisten();
        } else {
          lepasRingkasan = unlisten;
        }
      })
      .catch((kekeliruan: unknown) => setError(pesanError(kekeliruan)));

    onDragDrop((paths) => {
      setDragAktif(false);
      void tambahJalur(paths);
    })
      .then((unlisten) => {
        if (dibatalkan) {
          unlisten();
        } else {
          lepasDrag = unlisten;
        }
      })
      .catch(() => {
        // Di luar jendela Tauri drag-drop native tidak tersedia (mis. tes UI).
      });

    return () => {
      dibatalkan = true;
      if (lepasItem !== null) {
        lepasItem();
      }
      if (lepasRingkasan !== null) {
        lepasRingkasan();
      }
      if (lepasDrag !== null) {
        lepasDrag();
      }
    };
  }, [tambahJalur]);

  const ubahTarget = useCallback(
    (kunci: string, target: Format) => {
      perbarui(kunci, { target });
    },
    [perbarui],
  );

  const mulaiAntrean = useCallback(async () => {
    if (berjalan) {
      return;
    }

    const siap = items.filter((item) => item.target !== null && item.status !== "failed");
    if (siap.length === 0) {
      setError("Tambahkan berkas yang punya format tujuan dulu sebelum memulai.");
      return;
    }

    const request = {
      id: buatIdAntrean(),
      items: siap.map((item) => ({
        input: item.jalur,
        target: item.target as Format,
      })),
      settings: {
        parallelism: paralel,
        output: {
          dir: folder,
          name_pattern: pola,
          on_exists: kebijakan,
        },
      },
    };

    kunciAktif.current = siap.map((item) => item.kunci);
    setError(null);
    setRingkasan(null);
    setJeda(false);
    setItems((sebelum) =>
      sebelum.map((item) =>
        kunciAktif.current.includes(item.kunci)
          ? { ...item, status: STATUS_AWAL, persen: 0, pesan: "Menunggu" }
          : item,
      ),
    );

    try {
      await startQueue(request);
      setBerjalan(true);
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
      setBerjalan(false);
    }
  }, [berjalan, items, paralel, folder, pola, kebijakan]);

  const jedakan = useCallback(async () => {
    try {
      if (await pauseQueue()) {
        setJeda(true);
      }
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    }
  }, []);

  const lanjutkan = useCallback(async () => {
    try {
      if (await resumeQueue()) {
        setJeda(false);
      }
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    }
  }, []);

  const batalkan = useCallback(async () => {
    try {
      await cancelQueue();
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    }
  }, []);

  const bersihkan = useCallback(() => {
    if (berjalan) {
      return;
    }
    jalurTerdaftar.current.clear();
    setItems([]);
    setRingkasan(null);
    setError(null);
  }, [berjalan]);

  const baris: BarisAntrean[] = items.map((item) => ({
    kunci: item.kunci,
    nama: baseName(item.jalur),
    jalur: item.jalur,
    target: item.target,
    pilihan: item.pilihan,
    status: item.status,
    persen: item.persen,
    pesan: item.pesan,
  }));

  const selesai = items.filter((item) =>
    ["done", "failed", "skipped", "cancelled"].includes(item.status),
  ).length;
  const persenTotal = items.length === 0 ? 0 : Math.round((selesai / items.length) * 100);
  const kodeGagal = Array.from(
    new Set(
      items
        .filter((item) => item.status === "failed")
        .map((item) => item.kode)
        .filter((kode): kode is string => kode !== null),
    ),
  ).slice(0, 3);



  return (
    <>
      <section
        className={`card dropzone${dragAktif ? " aktif" : ""}`}
        aria-label="Area jatuhkan berkas untuk antrean"
        onDragOver={(event) => {
          event.preventDefault();
          setDragAktif(true);
        }}
        onDragLeave={() => setDragAktif(false)}
        onDrop={(event) => {
          event.preventDefault();
          setDragAktif(false);
        }}
      >
        <strong>Jatuhkan banyak berkas ke sini</strong>
        <span className="kecil">
          Batch berjalan lokal. Satu antrean dibatasi {maksItem} berkas.
        </span>
        <div className="baris" style={{ gap: 8 }}>
          <button
            type="button"
            disabled={berjalan}
            onClick={() => {
              void tambahLewatDialog();
            }}
          >
            Tambah berkas
          </button>
          <button
            type="button"
            disabled={berjalan || items.length === 0}
            onClick={bersihkan}
          >
            Bersihkan daftar
          </button>
        </div>
      </section>

      <section className="card" aria-label="Pengaturan keluaran">
        <div className="baris">
          <span className="label">Folder tujuan</span>
          <span className="nilai">{folder === "" ? "folder asal tiap berkas" : folder}</span>
          <button
            type="button"
            disabled={berjalan}
            onClick={() => {
              void ubahFolder();
            }}
          >
            Ubah
          </button>
        </div>

        <div className="baris">
          <label className="label" htmlFor="pola-nama">
            Pola nama
          </label>
          <input
            id="pola-nama"
            value={pola}
            disabled={berjalan}
            onChange={(event) => setPola(event.target.value)}
          />
          <span className="kecil">token: {"{nama}"} {"{nomor}"} {"{format}"}</span>
        </div>

        <div className="baris">
          <label className="label" htmlFor="kebijakan-ada">
            Bila berkas sudah ada
          </label>
          <select
            id="kebijakan-ada"
            value={kebijakan}
            disabled={berjalan}
            onChange={(event) => setKebijakan(event.target.value as FileExistsPolicy)}
          >
            <option value="rename">Ganti nama</option>
            <option value="skip">Lewati</option>
            <option value="overwrite">Timpa</option>
          </select>
        </div>

        <div className="baris">
          <label className="label" htmlFor="paralel">
            Pekerja paralel
          </label>
          <input
            id="paralel"
            type="number"
            min={1}
            max={64}
            value={paralel}
            disabled={berjalan}
            onChange={(event) => setParalel(Number(event.target.value) || cadanganParalel)}
          />
          <span className="kecil">bawaan {cadanganParalel} (core fisik - 1)</span>
        </div>
      </section>


      <section className="card" aria-label="Daftar antrean">
        <div className="baris">
          <span className="label">Antrean</span>
          <span className="nilai">
            {items.length} berkas · {selesai} diproses
            {jeda ? " · dijeda" : ""}
          </span>
        </div>

        {items.length === 0 ? (
          <p className="kecil">Belum ada berkas. Tambahkan lewat tombol atau jatuhkan ke area di atas.</p>
        ) : (
          <AntreanList
            baris={baris}
            bisaDiubah={!berjalan}
            onUbahTarget={ubahTarget}
            onHapus={hapusItem}
          />
        )}

        <div
          className="progres"
          role="progressbar"
          aria-label="Progres antrean"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={persenTotal}
        >
          <div className="progres-isi" style={{ width: `${persenTotal}%` }} />
        </div>

        <div className="baris" style={{ marginTop: 12, gap: 8 }}>
          <button
            type="button"
            className="utama"
            disabled={berjalan || items.length === 0}
            onClick={() => {
              void mulaiAntrean();
            }}
          >
            Mulai antrean ({items.length})
          </button>
          <button
            type="button"
            disabled={!berjalan || jeda}
            onClick={() => {
              void jedakan();
            }}
          >
            Jeda
          </button>
          <button
            type="button"
            disabled={!berjalan || !jeda}
            onClick={() => {
              void lanjutkan();
            }}
          >
            Lanjut
          </button>
          <button
            type="button"
            disabled={!berjalan}
            onClick={() => {
              void batalkan();
            }}
          >
            Batal
          </button>
        </div>
      </section>

      {error === null ? null : (
        <div className="pesan error" role="alert">
          {error}
        </div>
      )}

      {ringkasan === null ? null : (
        <section className="card" aria-label="Ringkasan antrean">
          <div className="baris" role="status">
            <span className="label">Ringkasan</span>
            <span className="nilai">
              {ringkasan.done} selesai · {ringkasan.failed} gagal · {ringkasan.skipped} dilewati ·{" "}
              {ringkasan.cancelled} dibatalkan
            </span>
          </div>
          <div className="baris">
            <span className="label">Durasi</span>
            <span className="nilai">{(ringkasan.duration_ms / 1000).toFixed(1)} s</span>
          </div>
          {kodeGagal.length === 0 ? null : (
            <ul className="kecil" aria-label="Saran perbaikan">
              {kodeGagal.map((kode) => (
                <li key={kode}>
                  <strong>{kode}</strong>: {saranPerbaikan(kode)}
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </>
  );
}


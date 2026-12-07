import { useCallback, useEffect, useMemo, useState } from "react";

import type { ConvertOutput } from "./bindings/ConvertOutput";
import {
  baseName,
  mergePdfs,
  onDragDrop,
  onJobProgress,
  parentDir,
  pesanError,
  pickFiles,
  pickOutputDir,
} from "./api";
import {
  buatJobGabung,
  hapusBerkas,
  NAMA_HASIL_BAWAAN,
  pindahkan,
  rentangValid,
  ringkasDaftar,
  tambahBerkas,
  ubahRentang,
  type BerkasGabung,
} from "./merge";

/** Identitas job sederhana; cukup unik untuk satu sesi. */
function buatIdJob(): string {
  const api = globalThis.crypto as Crypto | undefined;
  if (api !== undefined && typeof api.randomUUID === "function") {
    return api.randomUUID();
  }
  return `gabung-${Date.now().toString(36)}`;
}

/** Panel "Gabung PDF": daftar berkas yang bisa diurutkan + rentang halaman. */
export default function MergePanel() {
  const [daftar, setDaftar] = useState<BerkasGabung[]>([]);
  const [namaHasil, setNamaHasil] = useState(NAMA_HASIL_BAWAAN);
  const [folder, setFolder] = useState("");
  const [sibuk, setSibuk] = useState(false);
  const [persen, setPersen] = useState(0);
  const [pesan, setPesan] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [hasil, setHasil] = useState<ConvertOutput | null>(null);
  const [dragDari, setDragDari] = useState<number | null>(null);
  const [dragAktif, setDragAktif] = useState(false);

  const tambah = useCallback((paths: readonly string[]) => {
    if (paths.length === 0) {
      return;
    }
    setError(null);
    setHasil(null);
    setDaftar((sebelum) => tambahBerkas(sebelum, paths));
    const pertama = paths[0];
    if (pertama !== undefined) {
      setFolder((sebelum) => (sebelum === "" ? parentDir(pertama) : sebelum));
    }
  }, []);

  // Progres datang lewat event; tidak ada polling (PRD 8.3).
  useEffect(() => {
    let dibatalkan = false;
    let lepasProgres: (() => void) | null = null;
    let lepasDrag: (() => void) | null = null;

    onJobProgress((event) => {
      setPersen(event.percent);
      setPesan(event.message);
    })
      .then((unlisten) => {
        if (dibatalkan) {
          unlisten();
          return;
        }
        lepasProgres = unlisten;
      })
      .catch((kekeliruan: unknown) => setError(pesanError(kekeliruan)));

    onDragDrop((paths) => {
      setDragAktif(false);
      tambah(paths);
    })
      .then((unlisten) => {
        if (dibatalkan) {
          unlisten();
          return;
        }
        lepasDrag = unlisten;
      })
      .catch(() => {
        // Di luar jendela Tauri (mis. tes UI) drag-drop native tidak tersedia.
      });

    return () => {
      dibatalkan = true;
      if (lepasProgres !== null) {
        lepasProgres();
      }
      if (lepasDrag !== null) {
        lepasDrag();
      }
    };
  }, [tambah]);

  const pilihLewatDialog = useCallback(async () => {
    try {
      const paths = await pickFiles();
      tambah(paths);
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    }
  }, [tambah]);

  const ubahFolder = useCallback(async () => {
    try {
      const dipilih = await pickOutputDir();
      if (dipilih !== null) {
        setFolder(dipilih);
      }
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    }
  }, []);

  const semuaRentangValid = useMemo(
    () => daftar.every((berkas) => rentangValid(berkas.rentang)),
    [daftar],
  );

  const bisaGabung = daftar.length >= 2 && folder !== "" && !sibuk && semuaRentangValid;

  const gabungkan = useCallback(async () => {
    if (!bisaGabung) {
      return;
    }
    setSibuk(true);
    setError(null);
    setHasil(null);
    setPersen(0);
    setPesan("Menyiapkan");

    try {
      const output = await mergePdfs(buatJobGabung(buatIdJob(), daftar, folder, namaHasil));
      setHasil(output);
      setPersen(100);
      setPesan("Selesai");
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    } finally {
      setSibuk(false);
    }
  }, [bisaGabung, daftar, folder, namaHasil]);

  return (
    <>
      <section
        className={`card dropzone${dragAktif ? " aktif" : ""}`}
        aria-label="Area jatuhkan berkas untuk digabung"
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
        <strong>Jatuhkan PDF atau gambar ke sini</strong>
        <span className="kecil">
          Semua berkas digabung menjadi satu PDF. Urutan bisa diatur dengan menarik baris.
        </span>
        <button
          type="button"
          onClick={() => {
            void pilihLewatDialog();
          }}
        >
          Tambah berkas
        </button>
      </section>

      {daftar.length === 0 ? null : (
        <section className="card" aria-label="Daftar berkas untuk digabung">
          <div className="baris">
            <span className="label">Berkas</span>
            <span className="nilai">{ringkasDaftar(daftar)}</span>
          </div>

          <ol className="daftar-berkas">
            {daftar.map((berkas, indeks) => (
              <li
                key={berkas.path}
                className={`baris-berkas${dragDari === indeks ? " menyeret" : ""}`}
                draggable
                onDragStart={() => setDragDari(indeks)}
                onDragEnd={() => setDragDari(null)}
                onDragOver={(event) => event.preventDefault()}
                onDrop={() => {
                  if (dragDari !== null) {
                    setDaftar((sebelum) => pindahkan(sebelum, dragDari, indeks));
                  }
                  setDragDari(null);
                }}
              >
                <span className="pegangan" aria-hidden="true">
                  ≡
                </span>
                <span className="nama-berkas" title={berkas.path}>
                  {indeks + 1}. {baseName(berkas.path)}
                </span>
                <input
                  type="text"
                  className={`rentang${rentangValid(berkas.rentang) ? "" : " salah"}`}
                  aria-label={`Rentang halaman untuk ${baseName(berkas.path)}`}
                  placeholder="semua"
                  value={berkas.rentang}
                  disabled={sibuk}
                  onChange={(event) =>
                    setDaftar((sebelum) => ubahRentang(sebelum, indeks, event.target.value))
                  }
                />
                <button
                  type="button"
                  className="kecil-tombol"
                  aria-label={`Naikkan ${baseName(berkas.path)}`}
                  disabled={sibuk || indeks === 0}
                  onClick={() => setDaftar((sebelum) => pindahkan(sebelum, indeks, indeks - 1))}
                >
                  ↑
                </button>
                <button
                  type="button"
                  className="kecil-tombol"
                  aria-label={`Turunkan ${baseName(berkas.path)}`}
                  disabled={sibuk || indeks === daftar.length - 1}
                  onClick={() => setDaftar((sebelum) => pindahkan(sebelum, indeks, indeks + 1))}
                >
                  ↓
                </button>
                <button
                  type="button"
                  className="kecil-tombol"
                  aria-label={`Hapus ${baseName(berkas.path)}`}
                  disabled={sibuk}
                  onClick={() => setDaftar((sebelum) => hapusBerkas(sebelum, indeks))}
                >
                  ✕
                </button>
              </li>
            ))}
          </ol>

          <p className="kecil">
            Rentang halaman contoh: <code>1-3,5</code>. Kosongkan untuk semua halaman.
          </p>

          <div className="baris">
            <label className="label" htmlFor="nama-hasil">
              Nama hasil
            </label>
            <input
              id="nama-hasil"
              type="text"
              value={namaHasil}
              disabled={sibuk}
              onChange={(event) => setNamaHasil(event.target.value)}
            />
          </div>

          <div className="baris">
            <span className="label">Folder hasil</span>
            <span className="nilai">{folder === "" ? "—" : folder}</span>
            <button
              type="button"
              disabled={sibuk}
              onClick={() => {
                void ubahFolder();
              }}
            >
              Ubah
            </button>
          </div>

          <div className="baris" style={{ marginTop: 12 }}>
            <button
              type="button"
              className="utama"
              disabled={!bisaGabung}
              onClick={() => {
                void gabungkan();
              }}
            >
              Gabungkan {daftar.length} berkas
            </button>
          </div>

          {semuaRentangValid ? null : (
            <p className="kecil salah">
              Ada rentang halaman yang tidak valid. Contoh yang benar: 1-3,5
            </p>
          )}
        </section>
      )}

      {sibuk ? (
        <section className="card" aria-label="Progres penggabungan">
          <div className="baris">
            <span className="label">Progres</span>
            <span className="nilai">{Math.round(persen)}%</span>
          </div>
          <div
            className="progres"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(persen)}
          >
            <div className="progres-isi" style={{ width: `${Math.round(persen)}%` }} />
          </div>
          {pesan === "" ? null : (
            <p className="kecil" aria-live="polite">
              {pesan}
            </p>
          )}
        </section>
      ) : null}

      {error === null ? null : (
        <div className="pesan error" role="alert">
          {error}
        </div>
      )}

      {hasil === null ? null : (
        <div className="pesan sukses" role="status">
          Hasil tersimpan: <span className="nilai">{hasil.output_path}</span> (
          {Math.max(1, Math.round(hasil.bytes_written / 1024))} KB, {hasil.duration_ms} ms)
        </div>
      )}
    </>
  );
}


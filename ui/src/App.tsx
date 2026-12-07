import { useCallback, useEffect, useState } from "react";

import type { ConvertOutput } from "./bindings/ConvertOutput";
import type { DetectedFormat } from "./bindings/DetectedFormat";
import type { Format } from "./bindings/Format";
import {
  baseName,
  convertFile,
  listTargets,
  onDragDrop,
  onJobProgress,
  parentDir,
  pesanError,
  pickFile,
  pickOutputDir,
} from "./api";

/** Label tampilan untuk sebuah format. */
function labelFormat(format: Format): string {
  return format.toUpperCase();
}

/** Keterangan asal deteksi (FR-02). */
function sumberDeteksi(sumber: DetectedFormat["source"]): string {
  return sumber === "content" ? "dari isi berkas" : "dari ekstensi nama berkas";
}

/** Identitas job sederhana; cukup unik untuk satu sesi. */
function buatIdJob(): string {
  const api = globalThis.crypto as Crypto | undefined;
  if (api !== undefined && typeof api.randomUUID === "function") {
    return api.randomUUID();
  }
  return `job-${Date.now().toString(36)}`;
}

export default function App() {
  const [berkas, setBerkas] = useState<string | null>(null);
  const [terdeteksi, setTerdeteksi] = useState<DetectedFormat | null>(null);
  const [target, setTarget] = useState<Format | null>(null);
  const [daftarTarget, setDaftarTarget] = useState<Format[]>([]);
  const [folderTujuan, setFolderTujuan] = useState("");
  const [sibuk, setSibuk] = useState(false);
  const [persen, setPersen] = useState(0);
  const [pesan, setPesan] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [hasil, setHasil] = useState<ConvertOutput | null>(null);
  const [dragAktif, setDragAktif] = useState(false);

  const pilihBerkas = useCallback(async (path: string) => {
    setError(null);
    setHasil(null);
    setPersen(0);
    setPesan("");
    try {
      const info = await listTargets(path);
      setBerkas(path);
      setTerdeteksi(info.detected);
      setDaftarTarget(info.targets);
      setTarget(info.targets[0] ?? null);
      setFolderTujuan(parentDir(path));
    } catch (kekeliruan) {
      setBerkas(null);
      setTerdeteksi(null);
      setDaftarTarget([]);
      setTarget(null);
      setError(pesanError(kekeliruan));
    }
  }, []);

  // Progres dan drag-drop datang sebagai event; tidak ada polling (PRD 8.3).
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
        } else {
          lepasProgres = unlisten;
        }
      })
      .catch((kekeliruan: unknown) => setError(pesanError(kekeliruan)));

    onDragDrop((paths) => {
      const pertama: string | undefined = paths[0];
      if (pertama !== undefined) {
        setDragAktif(false);
        void pilihBerkas(pertama);
      }
    })
      .then((unlisten) => {
        if (dibatalkan) {
          unlisten();
        } else {
          lepasDrag = unlisten;
        }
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
  }, [pilihBerkas]);

  const pilihLewatDialog = useCallback(async () => {
    try {
      const path = await pickFile();
      if (path !== null) {
        await pilihBerkas(path);
      }
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    }
  }, [pilihBerkas]);

  const ubahFolder = useCallback(async () => {
    try {
      const folder = await pickOutputDir();
      if (folder !== null) {
        setFolderTujuan(folder);
      }
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    }
  }, []);

  const mulaiKonversi = useCallback(async () => {
    if (berkas === null || target === null) {
      return;
    }
    setSibuk(true);
    setError(null);
    setHasil(null);
    setPersen(0);
    setPesan("Menyiapkan");

    try {
      const output = await convertFile({
        id: buatIdJob(),
        inputs: [berkas],
        op: { convert: { target } },
        output_dir: folderTujuan,
      });
      setHasil(output);
      setPersen(100);
      setPesan("Selesai");
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    } finally {
      setSibuk(false);
    }
  }, [berkas, target, folderTujuan]);

  const bisaKonversi = berkas !== null && target !== null && !sibuk;

  return (
    <div className="app">
      <header className="brand">
        <div className="brand-logo-panel">
          <img src="/logo-header.png" alt="Logo UniConvert" width={32} height={32} />
        </div>
        <div className="brand-text">
          <h1>UniConvert</h1>
          <p>Offline File Converter</p>
        </div>
      </header>

      <section
        className={`card dropzone${dragAktif ? " aktif" : ""}`}
        aria-label="Area jatuhkan berkas"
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
        <strong>Jatuhkan berkas ke sini</strong>
        <span className="kecil">
          Konversi berjalan lokal di komputer ini. Tidak ada berkas yang diunggah.
        </span>
        <button
          type="button"
          onClick={() => {
            void pilihLewatDialog();
          }}
        >
          Pilih berkas
        </button>
      </section>

      {terdeteksi !== null && berkas !== null ? (
        <section className="card" aria-label="Berkas terpilih">
          <div className="baris">
            <span className="label">Berkas</span>
            <span className="nilai">{baseName(berkas)}</span>
          </div>
          <div className="baris">
            <span className="label">Format terdeteksi</span>
            <span className="nilai">
              {labelFormat(terdeteksi.format)}{" "}
              <span className="kecil">({sumberDeteksi(terdeteksi.source)})</span>
            </span>
          </div>

          <div className="baris">
            <label className="label" htmlFor="target">
              Format tujuan
            </label>
            <select
              id="target"
              value={target ?? ""}
              disabled={sibuk || daftarTarget.length === 0}
              onChange={(event) =>
                setTarget(event.target.value === "" ? null : (event.target.value as Format))
              }
            >
              {daftarTarget.length === 0 && <option value="">Tidak ada tujuan tersedia</option>}
              {daftarTarget.map((format) => (
                <option key={format} value={format}>
                  {labelFormat(format)}
                </option>
              ))}
            </select>
          </div>

          <div className="baris">
            <span className="label">Folder hasil</span>
            <span className="nilai">{folderTujuan}</span>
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
              disabled={!bisaKonversi}
              onClick={() => {
                void mulaiKonversi();
              }}
            >
              Konversi ke {target === null ? "—" : labelFormat(target)}
            </button>
          </div>
        </section>
      ) : null}

      {sibuk ? (
        <section className="card" aria-label="Progres konversi">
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

      <footer>UniConvert 0.1.0 · berjalan offline · tema gelap</footer>
    </div>
  );
}


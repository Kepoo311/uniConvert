import { useCallback, useEffect, useState } from "react";

import type { UpdateInfo } from "./bindings/UpdateInfo";
import {
  checkUpdate,
  dismissUpdate,
  installUpdate,
  onUpdateAvailable,
  onUpdateProgress,
  pesanError,
  updateStatus,
} from "./api";

/**
 * Panel pembaruan (PRD bagian 7).
 *
 * Aturan penting: pembaruan **tidak pernah** dipasang sendiri. Pemasangan hanya
 * terjadi setelah pengguna menekan "Pasang sekarang"; "Nanti" menutup tawaran.
 */
export default function Pembaruan() {
  const [versiSekarang, setVersiSekarang] = useState("");
  const [info, setInfo] = useState<UpdateInfo | null>(null);
  const [memeriksa, setMemeriksa] = useState(false);
  const [memasang, setMemasang] = useState(false);
  const [persen, setPersen] = useState<number | null>(null);
  const [pesan, setPesan] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let dibatalkan = false;
    let lepasTersedia: (() => void) | null = null;
    let lepasProgres: (() => void) | null = null;

    updateStatus()
      .then((status) => {
        if (dibatalkan) {
          return;
        }
        setVersiSekarang(status.current_version);
        setInfo(status.available);
      })
      .catch(() => {
        // Status awal hanya informatif; kegagalan diabaikan diam-diam.
      });

    onUpdateAvailable((tersedia) => {
      setInfo(tersedia);
      setPersen(null);
      setPesan("");
    })
      .then((unlisten) => {
        if (dibatalkan) {
          unlisten();
        } else {
          lepasTersedia = unlisten;
        }
      })
      .catch(() => {
        // Di luar jendela Tauri (mis. tes UI) event tidak tersedia.
      });

    onUpdateProgress((progress) => {
      setPersen(progress.percent ?? null);
    })
      .then((unlisten) => {
        if (dibatalkan) {
          unlisten();
        } else {
          lepasProgres = unlisten;
        }
      })
      .catch(() => {});

    return () => {
      dibatalkan = true;
      if (lepasTersedia !== null) {
        lepasTersedia();
      }
      if (lepasProgres !== null) {
        lepasProgres();
      }
    };
  }, []);

  const periksa = useCallback(async () => {
    setMemeriksa(true);
    setError(null);
    setPesan("");
    try {
      const status = await checkUpdate();
      setVersiSekarang(status.current_version);
      if (status.available === null) {
        setInfo(null);
        setPesan("Aplikasi sudah versi terbaru.");
      } else {
        setInfo(status.available);
      }
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    } finally {
      setMemeriksa(false);
    }
  }, []);

  const pasang = useCallback(async () => {
    setMemasang(true);
    setError(null);
    setPersen(0);
    try {
      await installUpdate();
      setPesan("Pemasang dijalankan; aplikasi akan ditutup dan dibuka kembali.");
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
      setPersen(null);
    } finally {
      setMemasang(false);
    }
  }, []);

  const nanti = useCallback(async () => {
    try {
      await dismissUpdate();
      setInfo(null);
      setPesan("Pembaruan ditunda. Bisa diperiksa lagi kapan saja.");
    } catch (kekeliruan) {
      setError(pesanError(kekeliruan));
    }
  }, []);

  return (
    <section className="pembaruan" aria-label="Pembaruan aplikasi">
      <div className="baris">
        <span className="label">Versi</span>
        <span className="nilai">{versiSekarang === "" ? "—" : versiSekarang}</span>
        <button
          type="button"
          disabled={memeriksa || memasang}
          onClick={() => {
            void periksa();
          }}
        >
          {memeriksa ? "Memeriksa…" : "Cek pembaruan"}
        </button>
      </div>

      {info === null ? null : (
        <div className="pesan pembaruan-tersedia" role="status">
          <strong>Versi {info.version} tersedia</strong>
          {info.notes === null || info.notes === "" ? null : (
            <p className="kecil pembaruan-catatan">{info.notes}</p>
          )}
          <div className="baris" style={{ gap: 8, marginTop: 8 }}>
            <button
              type="button"
              className="utama"
              disabled={memasang}
              onClick={() => {
                void pasang();
              }}
            >
              {memasang ? "Memasang…" : "Pasang sekarang"}
            </button>
            <button
              type="button"
              disabled={memasang}
              onClick={() => {
                void nanti();
              }}
            >
              Nanti
            </button>
          </div>
          {persen === null ? null : (
            <div
              className="progres"
              role="progressbar"
              aria-label="Progres unduh pembaruan"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={persen}
            >
              <div className="progres-isi" style={{ width: `${persen}%` }} />
            </div>
          )}
        </div>
      )}

      {pesan === "" ? null : (
        <p className="kecil" aria-live="polite">
          {pesan}
        </p>
      )}

      {error === null ? null : (
        <div className="pesan error" role="alert">
          {error}
        </div>
      )}
    </section>
  );
}

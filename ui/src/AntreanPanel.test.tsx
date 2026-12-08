import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import AntreanPanel, { saranPerbaikan } from "./AntreanPanel";
import * as api from "./api";
import type { QueueItemUpdate } from "./bindings/QueueItemUpdate";
import type { QueueSummary } from "./bindings/QueueSummary";

// IPC Tauri diganti tiruan: tes UI tidak boleh butuh jendela Tauri.
const penerimaItem: ((update: QueueItemUpdate) => void)[] = [];
const penerimaRingkasan: ((summary: QueueSummary) => void)[] = [];

vi.mock("./api", async (importOriginal) => {
  const asli = await importOriginal<typeof import("./api")>();
  return {
    ...asli,
    queueDefaults: vi.fn(async () => ({
      parallelism: 3,
      max_items: 5000,
      physical_cores: 4,
      name_pattern: "{nama}",
    })),
    listTargets: vi.fn(async () => ({
      detected: { format: "jpg", source: "content" },
      targets: ["png"],
    })),
    pickFiles: vi.fn(async () => [] as string[]),
    pickOutputDir: vi.fn(async () => null),
    startQueue: vi.fn(async () => {}),
    pauseQueue: vi.fn(async () => true),
    resumeQueue: vi.fn(async () => true),
    cancelQueue: vi.fn(async () => true),
    onQueueItem: vi.fn(async (handler: (update: QueueItemUpdate) => void) => {
      penerimaItem.push(handler);
      return () => {};
    }),
    onQueueFinished: vi.fn(async (handler: (summary: QueueSummary) => void) => {
      penerimaRingkasan.push(handler);
      return () => {};
    }),
    onDragDrop: vi.fn(async () => () => {}),
  };
});

const BERKAS_A = "C:\\data\\a.jpg";
const BERKAS_B = "C:\\data\\b.jpg";

function updateItem(sebagian: Partial<QueueItemUpdate>): QueueItemUpdate {
  return {
    job_id: "antrean:0",
    index: 0,
    input: BERKAS_A,
    target: "png",
    state: "running",
    percent: 50,
    message: "Dikerjakan",
    output_path: null,
    code: null,
    ...sebagian,
  };
}

beforeEach(() => {
  penerimaItem.length = 0;
  penerimaRingkasan.length = 0;
  vi.mocked(api.pickFiles).mockResolvedValue([BERKAS_A, BERKAS_B]);
});

describe("AntreanPanel", () => {
  it("menambahkan banyak berkas dan memulai antrean dengan pengaturan keluaran", async () => {
    const user = userEvent.setup();
    render(<AntreanPanel />);

    await user.click(screen.getByRole("button", { name: /tambah berkas/i }));

    expect(await screen.findByText("a.jpg")).toBeInTheDocument();
    expect(screen.getByText("b.jpg")).toBeInTheDocument();
    expect(screen.getByText(/2 berkas/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /mulai antrean \(2\)/i }));

    await waitFor(() => {
      expect(api.startQueue).toHaveBeenCalledTimes(1);
    });

    const permintaan = vi.mocked(api.startQueue).mock.calls[0]?.[0];
    expect(permintaan?.items).toEqual([
      { input: BERKAS_A, target: "png" },
      { input: BERKAS_B, target: "png" },
    ]);
    expect(permintaan?.settings.parallelism).toBe(3);
    expect(permintaan?.settings.output).toEqual({
      dir: "",
      name_pattern: "{nama}",
      on_exists: "rename",
    });
  });

  it("memperbarui status per berkas dari event dan menampilkan ringkasan", async () => {
    const user = userEvent.setup();
    render(<AntreanPanel />);

    await user.click(screen.getByRole("button", { name: /tambah berkas/i }));
    await screen.findByText("a.jpg");
    await user.click(screen.getByRole("button", { name: /mulai antrean/i }));

    await waitFor(() => {
      expect(penerimaItem.length).toBeGreaterThan(0);
    });

    act(() => {
      for (const terima of penerimaItem) {
        terima(updateItem({ index: 0, state: "running", percent: 45 }));
        terima(
          updateItem({
            index: 0,
            state: "done",
            percent: 100,
            message: "Selesai",
            output_path: "C:\\data\\a.png",
          }),
        );
        terima(
          updateItem({
            index: 1,
            input: BERKAS_B,
            state: "failed",
            percent: 0,
            message: "Kesalahan I/O: disk penuh",
            code: "io_error",
          }),
        );
      }
    });

    expect(await screen.findByText("Selesai")).toBeInTheDocument();
    expect(screen.getByText("Gagal")).toBeInTheDocument();

    act(() => {
      for (const terima of penerimaRingkasan) {
        terima({
          id: "antrean-1",
          total: 2,
          done: 1,
          failed: 1,
          skipped: 0,
          cancelled: 0,
          duration_ms: 1500,
        });
      }
    });

    const ringkasan = await screen.findByRole("status");
    expect(ringkasan).toHaveTextContent("1 selesai");
    expect(ringkasan).toHaveTextContent("1 gagal");
    expect(screen.getByText(/periksa ruang disk/i)).toBeInTheDocument();
    expect(screen.getByText("1.5 s")).toBeInTheDocument();
  });

  it("mengirim jeda, lanjut, dan batal ke backend", async () => {
    const user = userEvent.setup();
    render(<AntreanPanel />);

    await user.click(screen.getByRole("button", { name: /tambah berkas/i }));
    await screen.findByText("a.jpg");
    await user.click(screen.getByRole("button", { name: /mulai antrean/i }));

    await waitFor(() => {
      expect(api.startQueue).toHaveBeenCalled();
    });

    await user.click(screen.getByRole("button", { name: "Jeda" }));
    expect(api.pauseQueue).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Lanjut" }));
    expect(api.resumeQueue).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Batal" }));
    expect(api.cancelQueue).toHaveBeenCalledTimes(1);
  });

  it("menghapus berkas dari daftar sebelum antrean dimulai", async () => {
    const user = userEvent.setup();
    render(<AntreanPanel />);

    await user.click(screen.getByRole("button", { name: /tambah berkas/i }));
    await screen.findByText("a.jpg");

    await user.click(screen.getByRole("button", { name: "Hapus a.jpg" }));

    expect(screen.queryByText("a.jpg")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /mulai antrean \(1\)/i })).toBeInTheDocument();
  });

  it("menahan tombol mulai bila antrean kosong", async () => {
    render(<AntreanPanel />);

    expect(screen.getByRole("button", { name: /mulai antrean \(0\)/i })).toBeDisabled();
    expect(api.startQueue).not.toHaveBeenCalled();
    expect(await screen.findByText(/belum ada berkas/i)).toBeInTheDocument();
  });

  it("memberi saran perbaikan untuk kode kesalahan yang dikenal", () => {
    expect(saranPerbaikan("io_error")).toMatch(/ruang disk/i);
    expect(saranPerbaikan("output_dir_unavailable")).toMatch(/folder tujuan/i);
    expect(saranPerbaikan("pdf_encrypted")).toMatch(/kata sandi/i);
    expect(saranPerbaikan("kode-aneh")).toMatch(/coba lagi/i);
    expect(saranPerbaikan(null)).toMatch(/folder tujuan/i);
  });
});


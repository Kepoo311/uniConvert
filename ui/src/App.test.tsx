import { describe, expect, it, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import App from "./App";
import * as api from "./api";

// IPC Tauri diganti tiruan: tes UI tidak boleh butuh jendela Tauri.
vi.mock("./api", async (importOriginal) => {
  const asli = await importOriginal<typeof import("./api")>();
  return {
    ...asli,
    listTargets: vi.fn(),
    convertFile: vi.fn(),
    mergePdfs: vi.fn(),
    pickFiles: vi.fn(),
    onJobProgress: vi.fn(async () => () => {}),
    onDragDrop: vi.fn(async () => () => {}),
    pickFile: vi.fn(),
    pickOutputDir: vi.fn(),
    queueDefaults: vi.fn(async () => ({
      parallelism: 3,
      max_items: 5000,
      physical_cores: 4,
      name_pattern: "{nama}",
    })),
    startQueue: vi.fn(async () => {}),
    pauseQueue: vi.fn(async () => true),
    resumeQueue: vi.fn(async () => true),
    cancelQueue: vi.fn(async () => true),
    onQueueItem: vi.fn(async () => () => {}),
    onQueueFinished: vi.fn(async () => () => {}),
    updateStatus: vi.fn(async () => ({
      current_version: "0.1.0",
      available: null,
      checked: false,
      error: null,
    })),
    checkUpdate: vi.fn(),
    installUpdate: vi.fn(async () => {}),
    dismissUpdate: vi.fn(async () => true),
    onUpdateAvailable: vi.fn(async () => () => {}),
    onUpdateProgress: vi.fn(async () => () => {}),
  };
});

const BERKAS_CONTOH = "C:\\data\\foto.jpg";

beforeEach(() => {
  vi.mocked(api.listTargets).mockResolvedValue({
    detected: { format: "jpg", source: "content" },
    targets: ["png"],
  });
  vi.mocked(api.convertFile).mockResolvedValue({
    output_path: "C:\\data\\foto.png",
    bytes_written: 2048,
    duration_ms: 12,
  });
  vi.mocked(api.pickFile).mockResolvedValue(BERKAS_CONTOH);
});

describe("App", () => {
  it("menampilkan identitas dan area jatuhkan berkas", () => {
    render(<App />);

    expect(screen.getByRole("heading", { name: "UniConvert" })).toBeInTheDocument();
    expect(screen.getByText("Offline File Converter")).toBeInTheDocument();
    expect(screen.getByLabelText("Area jatuhkan berkas")).toBeInTheDocument();
    expect(api.onDragDrop).toHaveBeenCalled();
    expect(api.onJobProgress).toHaveBeenCalled();
  });

  it("memilih berkas lalu mengonversi JPG ke PNG", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("button", { name: /pilih berkas/i }));

    await waitFor(() => {
      expect(api.listTargets).toHaveBeenCalledWith(BERKAS_CONTOH);
    });
    expect(await screen.findByText(/dari isi berkas/)).toBeInTheDocument();
    expect(screen.getByLabelText("Format tujuan")).toHaveValue("png");

    await user.click(screen.getByRole("button", { name: /konversi ke png/i }));

    await waitFor(() => {
      expect(api.convertFile).toHaveBeenCalledTimes(1);
    });

    const job = vi.mocked(api.convertFile).mock.calls[0]?.[0];
    expect(job?.inputs).toEqual([BERKAS_CONTOH]);
    expect(job?.page_ranges).toEqual([]);
    expect(job?.op).toEqual({ convert: { target: "png", output_name: null } });
    expect(job?.output_dir).toBe("C:\\data");

    expect(await screen.findByRole("status")).toHaveTextContent("foto.png");
  });

  it("menampilkan error yang mudah dibaca saat deteksi gagal", async () => {
    vi.mocked(api.listTargets).mockRejectedValue({
      code: "unknown_format",
      message: "Format berkas tidak dikenali: C:\\data\\aneh.bin",
    });

    const user = userEvent.setup();
    render(<App />);
    await user.click(screen.getByRole("button", { name: /pilih berkas/i }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("tidak dikenali");
    expect(screen.queryByRole("button", { name: /konversi ke/i })).not.toBeInTheDocument();
  });

  it("menampilkan error saat konversi gagal dan tombol bisa dipakai lagi", async () => {
    vi.mocked(api.convertFile).mockRejectedValue({
      code: "decode_failed",
      message: "Berkas tidak bisa dibaca: data rusak",
    });

    const user = userEvent.setup();
    render(<App />);
    await user.click(screen.getByRole("button", { name: /pilih berkas/i }));
    await screen.findByLabelText("Format tujuan");

    await user.click(screen.getByRole("button", { name: /konversi ke png/i }));

    expect(await screen.findByRole("alert")).toHaveTextContent("tidak bisa dibaca");
    expect(screen.getByRole("button", { name: /konversi ke png/i })).toBeEnabled();
  });

  it("berpindah ke mode gabung PDF lewat tab", async () => {
    const user = userEvent.setup();
    render(<App />);

    expect(screen.getByRole("tab", { name: "Konversi" })).toHaveAttribute(
      "aria-selected",
      "true",
    );

    await user.click(screen.getByRole("tab", { name: "Gabung PDF" }));

    expect(screen.getByRole("tab", { name: "Gabung PDF" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    expect(screen.getByLabelText("Area jatuhkan berkas untuk digabung")).toBeInTheDocument();
    expect(screen.queryByLabelText("Area jatuhkan berkas")).not.toBeInTheDocument();
  });
});

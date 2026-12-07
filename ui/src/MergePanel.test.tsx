import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import MergePanel from "./MergePanel";
import * as api from "./api";

// IPC Tauri diganti tiruan: tes UI tidak boleh butuh jendela Tauri.
vi.mock("./api", async (importOriginal) => {
  const asli = await importOriginal<typeof import("./api")>();
  return {
    ...asli,
    mergePdfs: vi.fn(),
    pickFiles: vi.fn(),
    pickOutputDir: vi.fn(),
    onJobProgress: vi.fn(async () => () => {}),
    onDragDrop: vi.fn(async () => () => {}),
  };
});

const BERKAS_A = "C:\\data\\bab1.pdf";
const BERKAS_B = "C:\\data\\bab2.pdf";

beforeEach(() => {
  vi.mocked(api.pickFiles).mockResolvedValue([BERKAS_A, BERKAS_B]);
  vi.mocked(api.mergePdfs).mockResolvedValue({
    output_path: "C:\\data\\gabungan.pdf",
    bytes_written: 4096,
    duration_ms: 22,
  });
});

describe("MergePanel", () => {
  it("menggabungkan berkas sesuai urutan dan rentang yang dipilih", async () => {
    const user = userEvent.setup();
    render(<MergePanel />);

    await user.click(screen.getByRole("button", { name: /tambah berkas/i }));

    expect(await screen.findByText(/1\. bab1\.pdf/)).toBeInTheDocument();
    expect(screen.getByText(/2\. bab2\.pdf/)).toBeInTheDocument();
    expect(screen.getByText(/2 berkas · semua halaman/)).toBeInTheDocument();

    const rentangB = screen.getByLabelText("Rentang halaman untuk bab2.pdf");
    await user.type(rentangB, "1-2");

    // B diangkat ke atas: urutan dan rentangnya harus ikut berpindah.
    await user.click(screen.getByRole("button", { name: "Naikkan bab2.pdf" }));
    expect(screen.getByText(/1\. bab2\.pdf/)).toBeInTheDocument();
    expect(screen.getByLabelText("Rentang halaman untuk bab2.pdf")).toHaveValue("1-2");

    await user.click(screen.getByRole("button", { name: /gabungkan 2 berkas/i }));

    await waitFor(() => {
      expect(api.mergePdfs).toHaveBeenCalledTimes(1);
    });

    const job = vi.mocked(api.mergePdfs).mock.calls[0]?.[0];
    expect(job?.inputs).toEqual([BERKAS_B, BERKAS_A]);
    expect(job?.page_ranges).toEqual(["1-2", ""]);
    expect(job?.op).toEqual({ merge: { output_name: "gabungan.pdf" } });
    expect(job?.output_dir).toBe("C:\\data");

    expect(await screen.findByRole("status")).toHaveTextContent("gabungan.pdf");
  });

  it("menonaktifkan tombol gabung bila berkas kurang dari dua", async () => {
    vi.mocked(api.pickFiles).mockResolvedValue([BERKAS_A]);
    const user = userEvent.setup();
    render(<MergePanel />);

    await user.click(screen.getByRole("button", { name: /tambah berkas/i }));
    await screen.findByText(/1\. bab1\.pdf/);

    expect(screen.getByRole("button", { name: /gabungkan 1 berkas/i })).toBeDisabled();
    expect(api.mergePdfs).not.toHaveBeenCalled();
  });

  it("menandai rentang halaman yang tidak valid dan menahan tombol", async () => {
    const user = userEvent.setup();
    render(<MergePanel />);

    await user.click(screen.getByRole("button", { name: /tambah berkas/i }));
    await screen.findByText(/1\. bab1\.pdf/);

    await user.type(screen.getByLabelText("Rentang halaman untuk bab1.pdf"), "3-1");

    expect(screen.getByText(/rentang halaman yang tidak valid/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /gabungkan 2 berkas/i })).toBeDisabled();
  });

  it("menghapus berkas dari daftar", async () => {
    const user = userEvent.setup();
    render(<MergePanel />);

    await user.click(screen.getByRole("button", { name: /tambah berkas/i }));
    await screen.findByText(/2\. bab2\.pdf/);

    await user.click(screen.getByRole("button", { name: "Hapus bab1.pdf" }));

    expect(screen.queryByText(/bab1\.pdf/)).not.toBeInTheDocument();
    expect(screen.getByText(/1\. bab2\.pdf/)).toBeInTheDocument();
  });

  it("menampilkan pesan error dari backend apa adanya", async () => {
    vi.mocked(api.mergePdfs).mockRejectedValue({
      code: "pdf_encrypted",
      message: "PDF terenkripsi atau bersandi tidak bisa dibuka: C:\\data\\bab1.pdf",
    });

    const user = userEvent.setup();
    render(<MergePanel />);

    await user.click(screen.getByRole("button", { name: /tambah berkas/i }));
    await screen.findByText(/1\. bab1\.pdf/);
    await user.click(screen.getByRole("button", { name: /gabungkan 2 berkas/i }));

    expect(await screen.findByRole("alert")).toHaveTextContent("terenkripsi");
    expect(screen.getByRole("button", { name: /gabungkan 2 berkas/i })).toBeEnabled();
  });
});

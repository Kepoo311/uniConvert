import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import Pembaruan from "./Pembaruan";
import * as api from "./api";
import type { UpdateInfo } from "./bindings/UpdateInfo";
import type { UpdateProgress } from "./bindings/UpdateProgress";

const penerimaTersedia: ((info: UpdateInfo) => void)[] = [];
const penerimaProgres: ((progress: UpdateProgress) => void)[] = [];

vi.mock("./api", async (importOriginal) => {
  const asli = await importOriginal<typeof import("./api")>();
  return {
    ...asli,
    updateStatus: vi.fn(async () => ({
      current_version: "0.1.0",
      available: null,
      checked: false,
      error: null,
    })),
    checkUpdate: vi.fn(),
    installUpdate: vi.fn(async () => {}),
    dismissUpdate: vi.fn(async () => true),
    onUpdateAvailable: vi.fn(async (handler: (info: UpdateInfo) => void) => {
      penerimaTersedia.push(handler);
      return () => {};
    }),
    onUpdateProgress: vi.fn(async (handler: (progress: UpdateProgress) => void) => {
      penerimaProgres.push(handler);
      return () => {};
    }),
  };
});

const INFO: UpdateInfo = {
  current_version: "0.1.0",
  version: "0.1.1",
  notes: "Perbaikan antrean dan log.",
  date: "2026-12-08 10:00:00.0 +00:00:00",
  download_url: "https://contoh.test/UniConvert_0.1.1_x64-setup.exe",
};

beforeEach(() => {
  penerimaTersedia.length = 0;
  penerimaProgres.length = 0;
});

describe("Pembaruan", () => {
  it("menampilkan versi terpasang dan tidak memasang apa pun sendiri", async () => {
    render(<Pembaruan />);

    expect(await screen.findByText("0.1.0")).toBeInTheDocument();
    expect(api.installUpdate).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: /pasang sekarang/i })).not.toBeInTheDocument();
  });

  it("menampilkan penawaran pembaruan tanpa memasang otomatis", async () => {
    render(<Pembaruan />);
    await screen.findByText("0.1.0");

    await waitFor(() => {
      expect(penerimaTersedia.length).toBeGreaterThan(0);
    });

    act(() => {
      for (const terima of penerimaTersedia) {
        terima(INFO);
      }
    });

    expect(await screen.findByText("Versi 0.1.1 tersedia")).toBeInTheDocument();
    expect(screen.getByText(/perbaikan antrean/i)).toBeInTheDocument();
    expect(api.installUpdate).not.toHaveBeenCalled();
  });

  it("memasang hanya setelah pengguna menekan pasang", async () => {
    const user = userEvent.setup();
    render(<Pembaruan />);
    await waitFor(() => expect(penerimaTersedia.length).toBeGreaterThan(0));
    act(() => {
      for (const terima of penerimaTersedia) {
        terima(INFO);
      }
    });

    await user.click(await screen.findByRole("button", { name: /pasang sekarang/i }));

    await waitFor(() => {
      expect(api.installUpdate).toHaveBeenCalledTimes(1);
    });
  });

  it("opsi nanti menutup tawaran tanpa memasang", async () => {
    const user = userEvent.setup();
    render(<Pembaruan />);
    await waitFor(() => expect(penerimaTersedia.length).toBeGreaterThan(0));
    act(() => {
      for (const terima of penerimaTersedia) {
        terima(INFO);
      }
    });

    await user.click(await screen.findByRole("button", { name: "Nanti" }));

    await waitFor(() => {
      expect(api.dismissUpdate).toHaveBeenCalledTimes(1);
    });
    expect(api.installUpdate).not.toHaveBeenCalled();
    expect(screen.queryByText("Versi 0.1.1 tersedia")).not.toBeInTheDocument();
    expect(screen.getByText(/ditunda/i)).toBeInTheDocument();
  });

  it("cek manual memberi tahu bila sudah versi terbaru", async () => {
    vi.mocked(api.checkUpdate).mockResolvedValue({
      current_version: "0.1.0",
      available: null,
      checked: true,
      error: null,
    });

    const user = userEvent.setup();
    render(<Pembaruan />);
    await user.click(screen.getByRole("button", { name: /cek pembaruan/i }));

    expect(await screen.findByText(/sudah versi terbaru/i)).toBeInTheDocument();
    expect(api.installUpdate).not.toHaveBeenCalled();
  });

  it("menampilkan pesan jelas bila pemeriksaan gagal", async () => {
    vi.mocked(api.checkUpdate).mockRejectedValue({
      code: "update_not_configured",
      message: "Pemeriksaan pembaruan belum dikonfigurasi: endpoint masih placeholder.",
    });

    const user = userEvent.setup();
    render(<Pembaruan />);
    await user.click(screen.getByRole("button", { name: /cek pembaruan/i }));

    expect(await screen.findByRole("alert")).toHaveTextContent("belum dikonfigurasi");
  });

  it("menampilkan progres unduh dari event", async () => {
    const user = userEvent.setup();
    render(<Pembaruan />);
    await waitFor(() => expect(penerimaTersedia.length).toBeGreaterThan(0));
    act(() => {
      for (const terima of penerimaTersedia) {
        terima(INFO);
      }
    });
    await user.click(await screen.findByRole("button", { name: /pasang sekarang/i }));

    act(() => {
      for (const terima of penerimaProgres) {
        terima({ downloaded: 512, total: 1024, percent: 50 });
      }
    });

    expect(
      await screen.findByRole("progressbar", { name: /progres unduh pembaruan/i }),
    ).toHaveAttribute("aria-valuenow", "50");
  });
});

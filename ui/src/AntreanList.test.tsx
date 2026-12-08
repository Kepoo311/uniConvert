import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";

import AntreanList, { TINGGI_BARIS, type BarisAntrean } from "./AntreanList";

function buatBaris(jumlah: number): BarisAntrean[] {
  return Array.from({ length: jumlah }, (_, i) => ({
    kunci: `kunci-${i}`,
    nama: `berkas-${i}.jpg`,
    jalur: `C:\\data\\berkas-${i}.jpg`,
    target: "png",
    pilihan: ["png"],
    status: "queued",
    persen: 0,
    pesan: "",
  }));
}

describe("AntreanList", () => {
  it("merender 5.000 berkas tanpa membebani DOM", () => {
    render(<AntreanList baris={buatBaris(5000)} />);

    const daftar = screen.getByRole("list", { name: "Daftar antrean" });
    expect(daftar).toHaveAttribute("data-total", "5000");

    const terpasang = daftar.querySelectorAll("[data-baris]");
    expect(terpasang.length).toBeGreaterThan(0);
    expect(terpasang.length).toBeLessThan(60);
    expect(screen.queryByText("berkas-4000.jpg")).not.toBeInTheDocument();
  });

  it("menampilkan baris lain setelah scroll", () => {
    render(<AntreanList baris={buatBaris(5000)} />);
    const daftar = screen.getByRole("list", { name: "Daftar antrean" });

    Object.defineProperty(daftar, "scrollTop", {
      value: TINGGI_BARIS * 4000,
      writable: true,
    });
    fireEvent.scroll(daftar);

    expect(screen.getByText("berkas-4000.jpg")).toBeInTheDocument();
    expect(screen.queryByText("berkas-0.jpg")).not.toBeInTheDocument();

    const terpasang = daftar.querySelectorAll("[data-baris]");
    expect(terpasang.length).toBeLessThan(60);
  });

  it("menampilkan status dan progres tiap baris", () => {
    const baris = buatBaris(2);
    baris[0] = { ...baris[0]!, status: "done", persen: 100 };
    baris[1] = { ...baris[1]!, status: "failed", persen: 40 };

    render(<AntreanList baris={baris} />);

    expect(screen.getByText("Selesai")).toBeInTheDocument();
    expect(screen.getByText("Gagal")).toBeInTheDocument();
    expect(screen.getByLabelText("Progres berkas-0.jpg")).toHaveAttribute(
      "aria-valuenow",
      "100",
    );
    expect(screen.getByLabelText("Progres berkas-1.jpg")).toHaveAttribute(
      "aria-valuenow",
      "40",
    );
  });

  it("menampilkan pilihan format dan tombol hapus saat bisa diubah", () => {
    render(
      <AntreanList
        baris={buatBaris(2)}
        bisaDiubah
        onUbahTarget={() => {}}
        onHapus={() => {}}
      />,
    );

    expect(screen.getByLabelText("Format tujuan untuk berkas-0.jpg")).toHaveValue("png");
    expect(screen.getByRole("button", { name: "Hapus berkas-1.jpg" })).toBeInTheDocument();
  });

  it("daftar kosong tidak merender baris apa pun", () => {
    render(<AntreanList baris={[]} />);
    const daftar = screen.getByRole("list", { name: "Daftar antrean" });
    expect(daftar.querySelectorAll("[data-baris]").length).toBe(0);
  });
});

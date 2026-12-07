import { describe, expect, it } from "vitest";

import {
  buatJobGabung,
  hapusBerkas,
  pindahkan,
  rentangValid,
  ringkasDaftar,
  tambahBerkas,
  ubahRentang,
} from "./merge";

const A = { path: "C:\\data\\a.pdf", rentang: "" };
const B = { path: "C:\\data\\b.pdf", rentang: "" };
const C = { path: "C:\\data\\c.pdf", rentang: "" };

describe("pindahkan", () => {
  it("memindahkan baris ke posisi lain", () => {
    expect(pindahkan([A, B, C], 0, 2).map((item) => item.path)).toEqual([
      B.path,
      C.path,
      A.path,
    ]);
    expect(pindahkan([A, B, C], 2, 0).map((item) => item.path)).toEqual([
      C.path,
      A.path,
      B.path,
    ]);
  });

  it("mengembalikan salinan saat indeks tidak valid", () => {
    const asli = [A, B];
    const hasil = pindahkan(asli, 5, 0);
    expect(hasil).toEqual(asli);
    expect(hasil).not.toBe(asli);
  });
});

describe("tambahBerkas", () => {
  it("menambahkan berkas baru tanpa duplikat", () => {
    const hasil = tambahBerkas([A], [B.path, A.path, "  ", "C:\\data\\a.PDF"]);
    expect(hasil.map((item) => item.path)).toEqual([A.path, B.path]);
    expect(hasil.every((item) => item.rentang === "")).toBe(true);
  });
});

describe("hapusBerkas", () => {
  it("menghapus baris pada indeks tertentu", () => {
    expect(hapusBerkas([A, B, C], 1).map((item) => item.path)).toEqual([A.path, C.path]);
  });
});

describe("ubahRentang", () => {
  it("hanya mengubah baris yang diminta", () => {
    const hasil = ubahRentang([A, B], 1, "1-3");
    expect(hasil[0]?.rentang).toBe("");
    expect(hasil[1]?.rentang).toBe("1-3");
  });
});

describe("rentangValid", () => {
  it("menerima bentuk yang didukung", () => {
    for (const teks of ["", "1", "1-3", "1-3,5", "2-", "-4", "1;3", " 1 - 2 "]) {
      expect(rentangValid(teks)).toBe(true);
    }
  });

  it("menolak bentuk yang salah", () => {
    for (const teks of ["abc", "0", "3-1", ",", "1,,2", "-", "1-2-3"]) {
      expect(rentangValid(teks)).toBe(false);
    }
  });
});

describe("buatJobGabung", () => {
  it("mengirim urutan berkas dan rentang halaman apa adanya", () => {
    const job = buatJobGabung("id-1", [B, A], "C:\\hasil", "  laporan  ");
    expect(job).toEqual({
      id: "id-1",
      inputs: [B.path, A.path],
      page_ranges: ["", ""],
      op: { merge: { output_name: "laporan" } },
      output_dir: "C:\\hasil",
    });
  });

  it("memakai null saat nama hasil dikosongkan", () => {
    const job = buatJobGabung("id-2", [A, B], "C:\\hasil", "   ");
    expect(job.op).toEqual({ merge: { output_name: null } });
  });
});

describe("ringkasDaftar", () => {
  it("menyebut jumlah berkas dan status rentang", () => {
    expect(ringkasDaftar([A, B])).toBe("2 berkas · semua halaman");
    expect(ringkasDaftar([A, { ...B, rentang: "1-2" }])).toBe(
      "2 berkas · rentang halaman dipilih",
    );
  });
});

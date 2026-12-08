import { describe, expect, it } from "vitest";

import { hitungRentang, tinggiDaftar } from "./virtualList";

describe("virtualList", () => {
  it("menghitung tinggi total daftar", () => {
    expect(tinggiDaftar(5000, 44)).toBe(220_000);
    expect(tinggiDaftar(0, 44)).toBe(0);
    expect(tinggiDaftar(-5, 44)).toBe(0);
  });

  it("hanya merender sebagian kecil baris pada awal daftar", () => {
    const { mulai, akhir } = hitungRentang(0, 44, 352, 5000);
    expect(mulai).toBe(0);
    expect(akhir).toBeLessThan(30);
    expect(akhir).toBeGreaterThan(0);
  });

  it("menggeser jendela saat daftar di-scroll", () => {
    const { mulai, akhir } = hitungRentang(44 * 1000, 44, 352, 5000);
    expect(mulai).toBeGreaterThan(990);
    expect(mulai).toBeLessThanOrEqual(1000);
    expect(akhir).toBeGreaterThan(1000);
    expect(akhir - mulai).toBeLessThan(30);
  });

  it("tidak melewati batas daftar di ujung bawah", () => {
    const { akhir } = hitungRentang(44 * 4999, 44, 352, 5000);
    expect(akhir).toBe(5000);
  });

  it("aman untuk daftar kosong atau ukuran tidak wajar", () => {
    expect(hitungRentang(0, 44, 352, 0)).toEqual({ mulai: 0, akhir: 0 });
    expect(hitungRentang(0, 0, 352, 10)).toEqual({ mulai: 0, akhir: 0 });
    expect(hitungRentang(0, 44, 0, 10)).toEqual({ mulai: 0, akhir: 0 });
    expect(hitungRentang(-100, 44, 352, 10).mulai).toBe(0);
  });
});

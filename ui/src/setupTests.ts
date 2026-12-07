import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

// DOM dibersihkan antar tes (RTL tidak melakukannya otomatis tanpa `globals`).
afterEach(() => {
  cleanup();
});

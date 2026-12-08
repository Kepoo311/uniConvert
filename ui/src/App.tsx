import { useState } from "react";

import AntreanPanel from "./AntreanPanel";
import KonversiPanel from "./KonversiPanel";
import MergePanel from "./MergePanel";
import Pembaruan from "./Pembaruan";

/** Mode kerja aplikasi. */
type Tab = "konversi" | "gabung" | "antrean";

const TAB: { id: Tab; label: string }[] = [
  { id: "konversi", label: "Konversi" },
  { id: "gabung", label: "Gabung PDF" },
  { id: "antrean", label: "Antrean" },
];

export default function App() {
  const [tab, setTab] = useState<Tab>("konversi");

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

      <nav className="tab" role="tablist" aria-label="Mode kerja">
        {TAB.map((item) => (
          <button
            key={item.id}
            type="button"
            role="tab"
            id={`tab-${item.id}`}
            aria-selected={tab === item.id}
            aria-controls={`panel-${item.id}`}
            onClick={() => setTab(item.id)}
          >
            {item.label}
          </button>
        ))}
      </nav>

      <div
        className="panel"
        role="tabpanel"
        id={`panel-${tab}`}
        aria-labelledby={`tab-${tab}`}
      >
        {tab === "konversi" ? <KonversiPanel /> : null}
        {tab === "gabung" ? <MergePanel /> : null}
        {tab === "antrean" ? <AntreanPanel /> : null}
      </div>

      <Pembaruan />

      <footer>UniConvert · berjalan offline · tema gelap</footer>
    </div>
  );
}

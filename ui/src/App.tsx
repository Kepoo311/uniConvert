import { useState } from "react";

import KonversiPanel from "./KonversiPanel";
import MergePanel from "./MergePanel";

/** Mode kerja aplikasi. */
type Tab = "konversi" | "gabung";

const TAB: { id: Tab; label: string }[] = [
  { id: "konversi", label: "Konversi" },
  { id: "gabung", label: "Gabung PDF" },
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
        {tab === "konversi" ? <KonversiPanel /> : <MergePanel />}
      </div>

      <footer>UniConvert 0.1.0 · berjalan offline · tema gelap</footer>
    </div>
  );
}

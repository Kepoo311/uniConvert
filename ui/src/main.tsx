import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import "./styles.css";

const container = document.getElementById("root");

if (container === null) {
  console.error("Elemen #root tidak ditemukan; UI tidak bisa dipasang.");
} else {
  ReactDOM.createRoot(container).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
}

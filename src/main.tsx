import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";

const params = new URLSearchParams(window.location.search);
const windowKind = params.get("window") ?? "settings";
const isOverlay = windowKind === "wheel" || windowKind === "island";
document.body.classList.add(isOverlay ? "ot-transparent" : "ot-window");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);

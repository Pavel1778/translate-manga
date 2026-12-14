import React from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import App from "./App";
import "./index.css";
import { applyTheme, loadTheme } from "./lib/theme";

applyTheme(loadTheme());

// Record frontend runtime errors to a local log so headless GUI acceptance can
// detect canvas/tile failures (e.g. RENDER-TILE-01) that never reach stderr.
const reportGuiError = (kind: string, detail: string) => {
  try {
    void invoke("append_gui_log", { message: `[${kind}] ${detail}` });
  } catch {
    /* logging must never break the app */
  }
};

window.addEventListener("error", (event) => {
  reportGuiError("error", `${event.message} @ ${event.filename}:${event.lineno}`);
});
window.addEventListener("unhandledrejection", (event) => {
  const reason = event.reason as { stack?: string } | undefined;
  reportGuiError("rejection", String(reason?.stack ?? event.reason));
});
const originalConsoleError = console.error.bind(console);
console.error = (...args: unknown[]) => {
  reportGuiError(
    "console",
    args
      .map((value) => (value instanceof Error ? value.stack ?? value.message : String(value)))
      .join(" ")
  );
  originalConsoleError(...args);
};

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);

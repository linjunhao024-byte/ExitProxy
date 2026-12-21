import "./theme-boot";
import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./design-tokens.css";
import "./index.css";

function mount() {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
}

const params = new URLSearchParams(window.location.search);
const inTauri = "__TAURI_INTERNALS__" in window;
const forcePreview = params.has("preview");

if (!inTauri || forcePreview) {
  // 浏览器 / Polypane 预览：注入样例数据，不调用真实 Tauri IPC。
  (window as unknown as { __GATEDOCK_PREVIEW__?: boolean }).__GATEDOCK_PREVIEW__ = true;
  void import("./preview-mock")
    .then(({ installPreviewMock }) => {
      installPreviewMock();
      mount();
    })
    .catch((err) => {
      console.error("Failed to install browser preview mock", err);
      mount();
    });
} else {
  mount();
}
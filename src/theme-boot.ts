// 在 React 挂载前同步应用主题，避免首屏闪烁。
// 独立为外部模块，便于生产环境启用严格 CSP（script-src 'self'）。
(function applyInitialTheme() {
  try {
    const params = new URLSearchParams(location.search);
    const forced = params.get("theme");
    if (forced === "light" || forced === "dark") {
      document.documentElement.dataset.theme = forced;
      return;
    }
    let pref = localStorage.getItem("v2rayn-theme-pref");
    if (pref !== "light" && pref !== "dark" && pref !== "system") {
      const legacy = localStorage.getItem("v2rayn-theme");
      pref = legacy === "light" || legacy === "dark" ? legacy : "system";
    }
    if (pref === "system") {
      const dark = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
      document.documentElement.dataset.theme = dark ? "dark" : "light";
    } else {
      document.documentElement.dataset.theme = pref;
    }
  } catch {
    document.documentElement.dataset.theme = "dark";
  }
})();
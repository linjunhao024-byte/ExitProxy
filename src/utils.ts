import type { DelayView, NodeInfo } from "./types";

export function protocolLabel(protocol: string): string {
  const key = (protocol || "unknown").toLowerCase();
  if (key === "shadowsocks") return "SS";
  if (key === "hysteria2") return "HY2";
  if (key === "wireguard") return "WG";
  if (key === "policy-group") return "GROUP";
  if (key === "proxy-chain") return "CHAIN";
  if (key === "unknown") return "未知";
  return key.toUpperCase();
}

export function networkLabel(network: string): string {
  const key = (network || "raw").toLowerCase();
  if (key === "raw" || key === "tcp") return "RAW";
  return key.toUpperCase();
}

export function securityLabel(security: string): string {
  const key = (security || "none").toLowerCase();
  if (key === "none" || key === "false") return "无加密流";
  return key.toUpperCase();
}

export function sysProxyLabel(value: number): string {
  switch (value) {
    case 1:
      return "已开启";
    case 3:
      return "PAC";
    case 0:
      return "已关闭";
    case 2:
      return "保持不变";
    default:
      return "未知";
  }
}

export function getDelayView(node: NodeInfo, measured?: { ok: boolean; delay: number; error?: string | null }): DelayView {
  if (measured) {
    if (measured.ok) {
      return { delay: measured.delay, ok: true, source: "live" };
    }
    return {
      delay: -1,
      ok: false,
      source: "failed",
      error: measured.error ?? "测速失败",
    };
  }
  if (node.delay > 0) {
    return { delay: node.delay, ok: true, source: "cached" };
  }
  return { delay: -1, ok: false, source: "idle" };
}

export function delayClass(view: DelayView): string {
  if (!view.ok || view.delay <= 0) return view.source === "failed" ? "is-error" : "is-idle";
  if (view.delay < 220) return "is-good";
  if (view.delay < 450) return "is-mid";
  return "is-slow";
}

export function delayLabel(view: DelayView): string {
  if (view.source === "failed") return "失败";
  if (!view.ok || view.delay <= 0) return "未测";
  return `${view.delay} ms`;
}

export function delaySourceLabel(view: DelayView): string {
  if (view.source === "live") return "实测结果";
  if (view.source === "cached") return "v2rayN 缓存";
  if (view.source === "failed") return view.error ? `失败：${view.error}` : "测速失败";
  return "尚无测速数据";
}

export function formatRefreshTime(unixSeconds: number): string {
  if (!unixSeconds) return "—";
  const date = new Date(unixSeconds * 1000);
  return date.toLocaleTimeString("zh-CN", { hour12: false, hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

export function formatSpeed(speed: number): string {
  if (!speed || speed <= 0) return "—";
  return `${speed.toFixed(1)} MB/s`;
}

export function flowLabel(flow: string): string {
  if (!flow) return "—";
  if (flow === "xtls-rprx-vision") return "Vision";
  if (flow === "xtls-rprx-vision-udp443") return "Vision UDP443";
  return flow;
}

export function formatRate(bytesPerSecond: number): string {
  if (!Number.isFinite(bytesPerSecond) || bytesPerSecond <= 0) return "0 B/s";
  if (bytesPerSecond < 1024) return `${bytesPerSecond.toFixed(0)} B/s`;
  if (bytesPerSecond < 1024 * 1024) return `${(bytesPerSecond / 1024).toFixed(1)} KB/s`;
  return `${(bytesPerSecond / 1024 / 1024).toFixed(2)} MB/s`;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes.toFixed(0)} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

export function formatDateTime(unixSeconds: number): string {
  if (!unixSeconds) return "—";
  return new Date(unixSeconds * 1000).toLocaleString("zh-CN", {
    hour12: false,
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export async function copyToClipboard(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // fall through to legacy copy
  }
  try {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(ta);
    return ok;
  } catch {
    return false;
  }
}
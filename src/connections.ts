import type { ConnectionInfo } from "./types";

export interface ConnectionFilters {
  keyword: string;
  process: string;
  rule: string;
  chain: string;
}

export interface AppTrafficRank {
  key: string;
  label: string;
  path: string;
  upload: number;
  download: number;
  total: number;
  count: number;
}

export const UNKNOWN_PROCESS_KEY = "__unknown__";

export function processLabel(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return "未知进程";
  const parts = trimmed.split(/[\\/]+/).filter(Boolean);
  return parts.length > 0 ? parts[parts.length - 1] : trimmed;
}

export function connectionProcessKey(conn: ConnectionInfo): string {
  return conn.process.trim() || UNKNOWN_PROCESS_KEY;
}

export function filterConnections(connections: ConnectionInfo[], filters: ConnectionFilters): ConnectionInfo[] {
  const keyword = filters.keyword.trim().toLowerCase();
  return connections.filter((conn) => {
    if (filters.process !== "all" && connectionProcessKey(conn) !== filters.process) return false;
    if (filters.rule !== "all" && (conn.rule || "") !== filters.rule) return false;
    if (filters.chain !== "all" && !conn.chains.includes(filters.chain)) return false;
    if (!keyword) return true;
    return [conn.host, conn.destination, conn.rule, conn.rulePayload, conn.process, ...conn.chains, String(conn.port)]
      .some((value) => value.toLowerCase().includes(keyword));
  });
}

export function buildAppTrafficRanks(connections: ConnectionInfo[]): AppTrafficRank[] {
  const map = new Map<string, AppTrafficRank>();
  for (const conn of connections) {
    const key = connectionProcessKey(conn);
    const rawPath = conn.process.trim();
    const current = map.get(key);
    if (current) {
      current.upload += conn.upload;
      current.download += conn.download;
      current.total += conn.upload + conn.download;
      current.count += 1;
    } else {
      map.set(key, {
        key,
        label: processLabel(rawPath),
        path: rawPath,
        upload: conn.upload,
        download: conn.download,
        total: conn.upload + conn.download,
        count: 1,
      });
    }
  }
  return [...map.values()].sort((a, b) => b.total - a.total || b.count - a.count || a.label.localeCompare(b.label));
}

export interface ConnectionGroup {
  key: string;
  label: string;
  count: number;
  upload: number;
  download: number;
  total: number;
  connections: ConnectionInfo[];
}

export type ConnectionGroupMode = "none" | "domain" | "process" | "chain";

export function groupConnections(connections: ConnectionInfo[], mode: ConnectionGroupMode): ConnectionGroup[] {
  if (mode === "none") return [];
  const map = new Map<string, ConnectionGroup>();
  for (const conn of connections) {
    let key = "";
    let label = "";
    if (mode === "domain") {
      const host = conn.host.trim() || conn.destination.trim() || "未知目标";
      key = host.toLowerCase();
      label = host;
    } else if (mode === "process") {
      key = connectionProcessKey(conn);
      label = processLabel(conn.process);
    } else {
      const chains = conn.chains.map((chain) => chain.trim()).filter(Boolean);
      key = chains.length > 0 ? chains.join(" → ") : "__no_chain__";
      label = chains.length > 0 ? chains.join(" → ") : "无链路信息";
    }
    const current = map.get(key);
    if (current) {
      current.count += 1;
      current.upload += conn.upload;
      current.download += conn.download;
      current.total += conn.upload + conn.download;
      current.connections.push(conn);
    } else {
      map.set(key, {
        key,
        label,
        count: 1,
        upload: conn.upload,
        download: conn.download,
        total: conn.upload + conn.download,
        connections: [conn],
      });
    }
  }
  return [...map.values()].sort(
    (a, b) => b.total - a.total || b.count - a.count || a.label.localeCompare(b.label),
  );
}

export function connectionTarget(conn: ConnectionInfo): string {
  const host = conn.host.trim();
  if (host) return host;
  return conn.destination.trim();
}

export function formatConnectionInfo(conn: ConnectionInfo): string {
  const host = conn.host.trim() || conn.destination.trim() || "未知目标";
  const target = conn.port ? `${host}:${conn.port}` : host;
  const chain = conn.chains.length > 0 ? conn.chains.join(" → ") : "—";
  const rule = conn.rule || conn.rulePayload ? `${conn.rule || "匹配"}${conn.rulePayload ? ` · ${conn.rulePayload}` : ""}` : "—";
  return [
    `目标：${target}`,
    `协议：${(conn.network || "tcp").toUpperCase()}`,
    `进程：${conn.process ? processLabel(conn.process) : "未记录"}`,
    `链路：${chain}`,
    `规则：${rule}`,
    `流量：↑ ${conn.upload} B / ↓ ${conn.download} B`,
  ].join("\n");
}

export function connectionFilterOptions(connections: ConnectionInfo[]): {
  processes: string[];
  rules: string[];
  chains: string[];
} {
  const processes = new Set<string>();
  const rules = new Set<string>();
  const chains = new Set<string>();
  for (const conn of connections) {
    const key = connectionProcessKey(conn);
    if (key !== UNKNOWN_PROCESS_KEY) processes.add(key);
    if (conn.rule.trim()) rules.add(conn.rule.trim());
    for (const chain of conn.chains) {
      if (chain.trim()) chains.add(chain);
    }
  }
  const collator = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: "base" }) || a.localeCompare(b);
  return {
    processes: [...processes].sort((a, b) => collator(processLabel(a), processLabel(b))),
    rules: [...rules].sort(collator),
    chains: [...chains].sort(collator),
  };
}
import type {
  ClashGroupMember,
  ClashGroupView,
  StandaloneDnsSettings,
  StandaloneInboundSettings,
  StandaloneNode,
  StandaloneProxyGroup,
  StandaloneRule,
  StandaloneRuleProvider,
  StandaloneSubscription,
  StandaloneTunSettings,
  StandaloneView,
} from "../../types";

export type Tab = "overview" | "native" | "nodes" | "groups" | "providers" | "routing" | "runtime" | "settings" | "diag";

export interface SettingsDraft {
  core: string;
  finalOutbound: string;
  domainStrategy: string;
  dns: StandaloneDnsSettings;
  tun: StandaloneTunSettings;
  inbound: StandaloneInboundSettings;
}

export interface RuleDraft extends StandaloneRule {
  domainsText: string;
  ipsText: string;
  processesText: string;
}

export function freshNode(): StandaloneNode {
  return {
    id: "",
    remarks: "",
    protocol: "vless",
    address: "",
    port: 443,
    secret: "",
    network: "raw",
    security: "reality",
    sni: "",
    flow: "xtls-rprx-vision",
    encryption: "none",
    vmessSecurity: "auto",
    ssMethod: "aes-128-gcm",
    alterId: 0,
    fingerprint: "chrome",
    publicKey: "",
    shortId: "",
    spiderX: "/",
    mldsa65Verify: "",
    transportHost: "",
    transportPath: "",
    allowInsecure: false,
    alpn: "",
    echConfigList: "",
    verifyPeerCertByName: "",
    headerType: "none",
    obfsType: "",
    obfsPassword: "",
    tuicPassword: "",
    subId: "",
    sortOrder: 9999,
  };
}

export function freshSub(): StandaloneSubscription {
  return { id: "", remarks: "", url: "", enabled: true, viaProxy: true, autoUpdateIntervalHours: 0, updateMode: "nodes", updatedAt: 0, lastError: "", nodeCount: 0 };
}

export function formatBytes(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "0 B";
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
  return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

export function formatSpeed(bytesPerSec: number): string {
  if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) return "0 B/s";
  return `${formatBytes(bytesPerSec)}/s`;
}

export function ruleDraft(rule?: StandaloneRule): RuleDraft {
  const base: StandaloneRule = rule ?? { id: "", remarks: "", outbound: "direct", groupId: "", enabled: true, domains: [], ips: [], ports: "", networks: [], processes: [] };
  return { ...base, groupId: base.groupId ?? "", domainsText: base.domains.join("\n"), ipsText: base.ips.join("\n"), processesText: base.processes.join("\n") };
}

export function freshGroup(): StandaloneProxyGroup {
  return {
    id: "",
    name: "",
    kind: "select",
    members: ["DIRECT"],
    url: "https://www.gstatic.com/generate_204",
    interval: 300,
    tolerance: 50,
    strategy: "consistent-hashing",
    lazy: true,
  };
}

export function freshProvider(): StandaloneRuleProvider {
  return {
    id: "",
    name: "",
    kind: "http",
    behavior: "domain",
    format: "yaml",
    url: "",
    path: "",
    interval: 86400,
    proxy: "",
    enabled: true,
    updatedAt: 0,
    lastError: "",
  };
}

export function coreDisplayLabel(core: string): string {
  if (core === "xray") return "Xray 适配器";
  if (core === "mihomo") return "Mihomo（Clash Meta）融合内核";
  return "sing-box 主内核";
}

export function groupKindLabel(kind: string): string {
  if (kind === "url-test") return "自动测速";
  if (kind === "fallback") return "故障回退";
  if (kind === "load-balance") return "负载均衡";
  return "手动选择";
}

export const CLASH_PSEUDO_KINDS = new Set(["group", "direct", "reject", "rejectdrop", "pass", "compatible"]);
export const CLASH_PSEUDO_NAMES = /^(DIRECT|REJECT|REJECT-DROP|PASS|COMPATIBLE)$/i;

export function testableClashMembers(group: ClashGroupView): ClashGroupMember[] {
  return group.members.filter((member) => {
    const kind = member.kind.trim().toLowerCase();
    if (CLASH_PSEUDO_KINDS.has(kind)) return false;
    return !CLASH_PSEUDO_NAMES.test(member.name);
  });
}

export function clashDelayLabel(value: number | undefined): string | null {
  if (value === undefined) return null;
  return value > 0 ? `${value} ms` : "测速失败";
}

export function splitList(text: string): string[] {
  return text.split(/[\n,]+/).map((s) => s.trim()).filter(Boolean);
}

export function splitLines(text: string): string[] {
  return text.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
}

export function settingsFromView(v: StandaloneView): SettingsDraft {
  return {
    core: v.core,
    finalOutbound: v.finalOutbound,
    domainStrategy: v.domainStrategy,
    dns: { ...v.dns },
    tun: { ...v.tun },
    inbound: { ...v.inbound },
  };
}

export function formatTime(ts: number): string {
  if (!ts) return "从未";
  return new Date(ts * 1000).toLocaleString("zh-CN", { hour12: false });
}

export function outboundLabel(outbound: string): string {
  if (outbound === "direct") return "直连";
  if (outbound === "block") return "阻断";
  return "代理";
}

export function outboundTagClass(outbound: string): string {
  if (outbound === "direct") return "route-tag is-direct";
  if (outbound === "block") return "route-tag is-block";
  return "route-tag is-proxy";
}

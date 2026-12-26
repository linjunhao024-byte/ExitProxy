import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type {
  BackupCenterView,
  BackupDiff,
  BackupEntry,
  BackupRestoreResult,
  ClashStatus,
  ConnectionInfo,
  Dashboard,
  DiagnosticsReport,
  ExitIpResult,
  GuardEvent,
  GuardRuntime,
  GuardSettings,
  GuardView,
  HistoryLatencyBucket,
  HistoryLatencyNode,
  HistorySettingsView,
  HistoryStats,
  HistoryTrafficBucket,
  LogSnapshot,
  NodeInfo,
  RouteDiagnosis,
  RouteMatchResult,
  RoutingView,
  RuntimeSnapshot,
  StandaloneCheckResult,
  StandaloneNode,
  StandaloneView,
  TrafficSnapshot,
  ConnectivityResult,
} from "./types";

const DEMO_PATH = "C:\\Tools\\v2rayN-7.25.6";
const now = () => Math.floor(Date.now() / 1000);

const baseNode: NodeInfo = {
  id: "",
  tag: "",
  protocol: "vless",
  address: "edge.example.net",
  port: 443,
  network: "raw",
  security: "reality",
  sni: "www.example.com",
  flow: "xtls-rprx-vision",
  encryption: "",
  fingerprint: "chrome",
  shortId: "abcd1234",
  transportHost: "",
  transportPath: "",
  delay: 0,
  speed: 0,
  message: "",
  subid: "sub-demo",
  configType: 1,
  active: false,
};

const demoNodeGroups: Dashboard["nodeGroups"] = [
  { id: "sub-us", name: "US" },
  { id: "sub-jp", name: "JP" },
  { id: "sub-hk", name: "HK" },
  { id: "sub-sg", name: "SG" },
  { id: "sub-home", name: "HOME" },
];

const demoNodes: NodeInfo[] = [
  { ...baseNode, id: "demo-us-01", subid: "sub-us", tag: "The-One-Line-in-US", address: "us.example.net", delay: 235 },
  { ...baseNode, id: "demo-jp-01", subid: "sub-jp", tag: "The-One-Line-in-JP", address: "jp.example.net", delay: 189, shortId: "jp01beef" },
  {
    ...baseNode,
    id: "demo-home",
    subid: "sub-home",
    tag: "The-One-Line-in-home",
    address: "home.example.net",
    delay: 142,
    active: true,
    shortId: "home5200",
  },
  { ...baseNode, id: "demo-sg-01", subid: "sub-sg", tag: "The-One-Line-SG", address: "sg.example.net", delay: 168, shortId: "sg02cafe" },
  {
    ...baseNode,
    id: "demo-hk-01",
    subid: "sub-hk",
    tag: "HK-Premium-01",
    protocol: "vmess",
    address: "hk1.example.net",
    port: 8443,
    network: "ws",
    security: "tls",
    flow: "",
    sni: "hk1.example.net",
    transportPath: "/ws",
    delay: 92,
    shortId: "",
  },
  {
    ...baseNode,
    id: "demo-hk-02",
    subid: "sub-hk",
    tag: "HK-Premium-02",
    protocol: "vmess",
    address: "hk2.example.net",
    port: 8443,
    network: "ws",
    security: "tls",
    flow: "",
    sni: "hk2.example.net",
    transportPath: "/ws",
    delay: 105,
    shortId: "",
  },
  {
    ...baseNode,
    id: "demo-jp-02",
    subid: "sub-jp",
    tag: "JP-Osaka-Trojan",
    protocol: "trojan",
    address: "osaka.example.net",
    port: 443,
    network: "tcp",
    security: "tls",
    flow: "",
    sni: "osaka.example.net",
    delay: 176,
    shortId: "",
  },
  {
    ...baseNode,
    id: "demo-sg-02",
    subid: "sub-sg",
    tag: "SG-Shadowsocks",
    protocol: "shadowsocks",
    address: "ss.example.net",
    port: 8388,
    network: "tcp",
    security: "none",
    flow: "",
    sni: "",
    shortId: "",
    delay: 204,
  },
  {
    ...baseNode,
    id: "demo-us-02",
    subid: "sub-us",
    tag: "US-LA-VLESS",
    address: "la.example.net",
    port: 443,
    network: "grpc",
    security: "tls",
    flow: "",
    sni: "la.example.net",
    transportPath: "grpc-demo",
    delay: 318,
    shortId: "",
  },
  {
    ...baseNode,
    id: "demo-tw-01",
    subid: "sub-home",
    tag: "TW-Taipei-VLESS",
    address: "tpe.example.net",
    delay: 131,
    shortId: "tpe01357" ,
  },
];

function getStressNodeCount(): number {
  if (typeof window === "undefined") return 0;
  const raw = new URLSearchParams(window.location.search).get("nodes");
  if (!raw) return 0;
  const count = Number(raw);
  if (!Number.isFinite(count) || count <= 0) return 0;
  return Math.min(320, Math.floor(count));
}

function makeStressNodes(count: number): NodeInfo[] {
  const protocols = ["vless", "vmess", "trojan", "shadowsocks"];
  return Array.from({ length: count }, (_, index) => {
    const number = index + 1;
    const protocol = protocols[index % protocols.length];
    const padded = String(number).padStart(3, "0");
    return {
      ...baseNode,
      id: `stress-${padded}`,
      subid: "sub-stress",
      tag: `Stress-Node-${padded}`,
      protocol,
      address: `stress-${padded}.example.net`,
      port: 443 + (index % 4) * 10,
      network: "tcp",
      security: protocol === "shadowsocks" ? "none" : "tls",
      flow: "",
      sni: protocol === "shadowsocks" ? "" : "stress.example.net",
      shortId: "",
      transportHost: "",
      transportPath: "",
      delay: 90 + ((index * 37) % 260),
    };
  });
}

function makePreviewNodes(): NodeInfo[] {
  const count = getStressNodeCount();
  return count > 0 ? [...demoNodes, ...makeStressNodes(count)] : demoNodes;
}

function makePreviewGroups(): Dashboard["nodeGroups"] {
  const count = getStressNodeCount();
  if (count <= 0) return demoNodeGroups;
  return [...demoNodeGroups, { id: "sub-stress", name: "压测订阅" }];
}

function makeDashboard(): Dashboard {
  return {
    configPath: DEMO_PATH,
    dbPath: `${DEMO_PATH}\\guiConfigs\\guiNDB.db`,
    nodes: makePreviewNodes(),
    nodeGroups: makePreviewGroups(),
    activeId: "demo-home",
    activeName: "The-One-Line-in-home",
    activeProtocol: "vless",
    activeEndpoint: "home.example.net:443",
    activeDelay: 142,
    proxyPort: 10808,
    proxyListening: true,
    tunConfigured: true,
    tunActive: true,
    sysProxyType: 1,
    routingName: "绕过大陆",
    v2raynRunning: true,
    runtimeMatches: true,
    runtimePort: 10808,
    runtimeAddress: "127.0.0.1",
    warnings: [],
    refreshedAt: now(),
  };
}

let trafficTick = 0;
const mockClosedConnIds = new Set<string>();

function makeTraffic(): TrafficSnapshot {
  trafficTick += 1;
  const t = trafficTick;
  const downBps = Math.max(900, Math.round(5200 + Math.sin(t * 0.65) * 2600 + Math.sin(t * 0.23) * 1300));
  const upBps = Math.max(700, Math.round(2800 + Math.cos(t * 0.5) * 1500 + Math.sin(t * 0.31) * 700));
  const connections: ConnectionInfo[] = [
    {
      id: "conn-1",
      host: "www.google.com",
      destination: "142.250.72.36",
      port: 443,
      network: "tcp",
      process: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
      chains: ["The-One-Line-in-home"],
      rule: "Match",
      rulePayload: "",
      upload: 8200 + t * 120,
      download: 241000 + t * 3600,
      start: "2026-12-18T09:00:00+08:00",
    },
    {
      id: "conn-2",
      host: "api.github.com",
      destination: "140.82.112.6",
      port: 443,
      network: "tcp",
      process: "C:\\Program Files\\Microsoft VS Code\\Code.exe",
      chains: ["The-One-Line-in-home"],
      rule: "DomainSuffix",
      rulePayload: "github.com",
      upload: 3200,
      download: 58400,
      start: "2026-12-18T09:01:12+08:00",
    },
    {
      id: "conn-3",
      host: "cdn.jsdelivr.net",
      destination: "104.16.85.20",
      port: 443,
      network: "tcp",
      process: "C:\\Program Files\\Mozilla Firefox\\firefox.exe",
      chains: ["DIRECT"],
      rule: "DomainKeyword",
      rulePayload: "jsdelivr",
      upload: 1200,
      download: 92800,
      start: "2026-12-18T09:02:03+08:00",
    },
    {
      id: "conn-4",
      host: "www.google.com",
      destination: "142.250.72.36",
      port: 443,
      network: "tcp",
      process: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
      chains: ["The-One-Line-in-home"],
      rule: "Match",
      rulePayload: "",
      upload: 1600 + t * 30,
      download: 128000 + t * 900,
      start: "2026-12-18T09:03:10+08:00",
    },
    {
      id: "conn-5",
      host: "api.telegram.org",
      destination: "149.154.167.220",
      port: 443,
      network: "tcp",
      process: "C:\\Users\\Demo\\AppData\\Local\\Telegram Desktop\\Telegram.exe",
      chains: ["The-One-Line-in-home"],
      rule: "DomainSuffix",
      rulePayload: "telegram.org",
      upload: 2100,
      download: 46200,
      start: "2026-12-18T09:04:05+08:00",
    },
    {
      id: "conn-6",
      host: "updates.cdn-apple.com",
      destination: "17.253.144.10",
      port: 443,
      network: "tcp",
      process: "C:\\Windows\\System32\\svchost.exe",
      chains: ["DIRECT"],
      rule: "DomainSuffix",
      rulePayload: "apple.com",
      upload: 900,
      download: 30500,
      start: "2026-12-18T09:05:20+08:00",
    },
  ].filter((conn) => !mockClosedConnIds.has(conn.id));
  return {
    available: true,
    apiPort: 10814,
    upBps,
    downBps,
    totalConnections: Math.max(0, 58 + (t % 5) - mockClosedConnIds.size),
    connections,
    sampledAt: now(),
    error: null,
  };
}

function makeDiagnostics(): DiagnosticsReport {
  return {
    generatedAt: now(),
    okCount: 4,
    warnCount: 1,
    errorCount: 0,
    infoCount: 1,
    checks: [
      { id: "config", title: "v2rayN 配置", status: "ok", detail: "已读取 config.json 与 guiConfigs", hint: null },
      { id: "proxy", title: "本地代理端口", status: "ok", detail: "127.0.0.1:10808 正在监听", hint: null },
      { id: "tun", title: "TUN 模式", status: "ok", detail: "v2ui_tun 适配器已启用", hint: null },
      {
        id: "sysproxy",
        title: "系统代理",
        status: "warn",
        detail: "系统代理与 TUN 同时开启，部分应用可能重复接管",
        hint: "建议只保留一种接管方式",
      },
      { id: "routing", title: "路由规则", status: "ok", detail: "已加载 18 条规则", hint: null },
      { id: "runtime", title: "运行时一致性", status: "info", detail: "运行配置与当前配置一致", hint: null },
    ],
  };
}

function makeRouting(): RoutingView {
  return {
    routingId: "demo-routing",
    routingName: "绕过大陆",
    ruleNum: 4,
    refreshedAt: now(),
    rules: [
      {
        id: "rule-1",
        outboundTag: "direct",
        enabled: true,
        remarks: "本地局域网直连",
        domains: ["domain:local"],
        ips: ["geoip:private"],
        ports: "",
        network: "tcp,udp",
        processes: [],
        managed: true,
      },
      {
        id: "rule-2",
        outboundTag: "direct",
        enabled: true,
        remarks: "国内站点直连",
        domains: ["geosite:cn"],
        ips: ["geoip:cn"],
        ports: "",
        network: "tcp,udp",
        processes: [],
        managed: true,
      },
      {
        id: "rule-3",
        outboundTag: "direct",
        enabled: true,
        remarks: "Google 静态资源直连",
        domains: ["domain:googleapis.com"],
        ips: [],
        ports: "",
        network: "",
        processes: [],
        managed: false,
      },
      {
        id: "rule-4",
        outboundTag: "proxy",
        enabled: true,
        remarks: "Google 服务代理",
        domains: ["domain:googleapis.com"],
        ips: [],
        ports: "",
        network: "",
        processes: [],
        managed: false,
      },
    ],
    issues: [
      {
        kind: "conflict",
        severity: "warn",
        ruleIndex: 3,
        relatedIndex: 2,
        message:
          "第 4 条「Google 服务代理」与第 3 条「Google 静态资源直连」同时匹配 domain:googleapis.com，但出站不同（直连 / 代理）；实际只会命中第 3 条",
      },
    ],
  };
}

function makeRouteMatch(payload: unknown): RouteMatchResult {
  const record = toRecord(payload);
  const target = String(record.target ?? "www.google.com").trim() || "www.google.com";
  const explicitPort =
    record.port === null || record.port === undefined || record.port === ""
      ? null
      : Number(record.port);
  const hasSchemePort = /^https?:\/\//i.test(target) ? (target.startsWith("https") ? 443 : 80) : null;
  const port = explicitPort ?? hasSchemePort;
  const hostMatch = target.match(/^[a-z]+:\/\/([^/:?#]+)/i);
  const host = (hostMatch?.[1] ?? target.split(/[/:?#]/)[0] ?? target).toLowerCase();
  const lower = `${host}${target}`;
  const network = String(record.network ?? "").toLowerCase();
  const process = String(record.process ?? "").trim();
  const base = {
    target,
    host,
    kind: /^\d{1,3}(\.\d{1,3}){3}$/.test(host) || host.includes(":") ? "ip" : "domain",
    port,
    network,
    process,
  };
  if (lower.includes("googleapis.com")) {
    return {
      ...base,
      outboundTag: "direct",
      defaultOutbound: "proxy",
      usedDefault: false,
      matchedRuleIndex: 2,
      matchedRuleId: "rule-3",
      matchedRemarks: "Google 静态资源直连",
      matchedOn: ["domain:googleapis.com"],
      summary: `${target} → 直连 · 第 3 条「Google 静态资源直连」`,
      evaluatedRules: 3,
      skippedRules: 2,
    };
  }
  if (lower.includes("google") || lower.includes("github")) {
    return {
      ...base,
      outboundTag: "proxy",
      defaultOutbound: "proxy",
      usedDefault: true,
      matchedRuleIndex: null,
      matchedRuleId: "",
      matchedRemarks: "",
      matchedOn: ["未命中显式规则"],
      summary: `${target} → 代理（未命中显式规则，使用默认出站）`,
      evaluatedRules: 4,
      skippedRules: 2,
    };
  }
  if (lower.includes(".cn") || lower.includes("baidu") || lower.includes("local")) {
    return {
      ...base,
      outboundTag: "direct",
      defaultOutbound: "proxy",
      usedDefault: false,
      matchedRuleIndex: 1,
      matchedRuleId: "rule-2",
      matchedRemarks: "国内站点直连",
      matchedOn: ["geosite:cn（样例）"],
      summary: `${target} → 直连 · 第 2 条「国内站点直连」`,
      evaluatedRules: 2,
      skippedRules: 0,
    };
  }
  return {
    ...base,
    outboundTag: "proxy",
    defaultOutbound: "proxy",
    usedDefault: true,
    matchedRuleIndex: null,
    matchedRuleId: "",
    matchedRemarks: "",
    matchedOn: ["未命中显式规则"],
    summary: `${target} → 代理（未命中显式规则，使用默认出站）`,
    evaluatedRules: 4,
    skippedRules: 2,
  };
}

function makeLogs(): LogSnapshot {
  const lines = [
    "2026/12/18 09:00:01 [Info] 正在读取 v2rayN 配置…",
    "2026/12/18 09:00:01 [Info] 已加载 10 个节点，当前活动节点：The-One-Line-in-home",
    "2026/12/18 09:00:02 [Info] 本地代理监听 127.0.0.1:10808",
    "2026/12/18 09:00:02 [Info] Clash API 监听 127.0.0.1:10814",
    "2026/12/18 09:00:03 [Info] TUN 适配器 v2ui_tun 已启用",
    "2026/12/18 09:00:03 [Info] 路由排除 100.64.0.0/10（保留管理流量）",
    "2026/12/18 09:00:04 [Debug] [tcp] www.google.com:443 --> 142.250.72.36:443 via proxy",
    "2026/12/18 09:00:05 [Debug] [tcp] api.github.com:443 --> 140.82.112.6:443 via proxy",
    "2026/12/18 09:00:06 [Debug] [tcp] cdn.jsdelivr.net:443 --> 104.16.85.20:443 via direct",
    "2026/12/18 09:00:08 [Info] 配置热重载完成，无错误",
  ];
  return {
    fileName: "2026-12-18.log",
    filePath: `${DEMO_PATH}\\guiLogs\\2026-12-18.log`,
    size: 18432,
    updatedAt: now(),
    lines,
  };
}

const demoStandaloneNode: StandaloneNode = {
  id: "standalone-hk",
  remarks: "演示-香港-01",
  protocol: "vless",
  address: "hk.example.net",
  port: 443,
  secret: "00000000-0000-0000-0000-000000000000",
  network: "raw",
  security: "reality",
  sni: "www.example.com",
  flow: "xtls-rprx-vision",
  encryption: "none",
  vmessSecurity: "auto",
  ssMethod: "aes-256-gcm",
  alterId: 0,
  fingerprint: "chrome",
  publicKey: "demo-public-key",
  shortId: "abcd1234",
  spiderX: "/",
  mldsa65Verify: "",
  transportHost: "",
  transportPath: "",
  allowInsecure: false,
  alpn: "",
  echConfigList: "",
  verifyPeerCertByName: "",
  headerType: "",
  obfsType: "",
  obfsPassword: "",
  tuicPassword: "",
  subId: "sub-demo",
  sortOrder: 1,
};

const demoStandaloneNodes: StandaloneNode[] = [
  demoStandaloneNode,
  { ...demoStandaloneNode, id: "standalone-jp", remarks: "演示-日本-01", address: "jp.example.net", port: 443, sortOrder: 2 },
  { ...demoStandaloneNode, id: "standalone-sg", remarks: "演示-新加坡-01", address: "sg.example.net", port: 443, sortOrder: 3 },
  { ...demoStandaloneNode, id: "standalone-us", remarks: "演示-美国-01", address: "us.example.net", port: 443, sortOrder: 4 },
  { ...demoStandaloneNode, id: "standalone-tr", remarks: "演示-土耳其-01", protocol: "trojan", address: "tr.example.net", port: 443, network: "tcp", security: "tls", sni: "tr.example.com", flow: "", sortOrder: 5 },
];

function makeStandaloneView(): StandaloneView {
  const dataDir = `${DEMO_PATH}\\webui-core`;
  return {
    initialized: true,
    storePath: `${dataDir}\\store.json`,
    dataDir,
    importedFrom: DEMO_PATH,
    importedAt: now() - 7200,
    updatedAt: now() - 120,
    core: "sing-box",
    mode: "rule",
    isAdmin: true,
    capabilities: {
      groups: true,
      groupKinds: ["select", "url-test", "fallback", "load-balance"],
      ruleProviders: true,
      tun: true,
      takeover: true,
      modeSwitch: true,
      protocols: ["vless", "vmess", "trojan", "shadowsocks"],
    },
    profile: "sing-box",
    coreInstalled: true,
    corePath: `${dataDir}\\bin\\sing-box.exe`,
    coreVersion: "1.11.0-demo",
    activeNodeId: "standalone-hk",
    activeNodeName: "演示-香港-01",
    activeNodeEndpoint: "hk.example.net:443",
    nodes: demoStandaloneNodes,
    subscriptions: [
      {
        id: "sub-demo",
        remarks: "演示订阅",
        url: "https://example.com/subscribe/demo",
        enabled: true,
        viaProxy: true,
        autoUpdateIntervalHours: 12,
        updateMode: "nodes",
        updatedAt: now() - 1800,
        lastError: "",
        nodeCount: demoStandaloneNodes.length,
      },
    ],
    proxyGroups: [
      {
        id: "group-demo",
        name: "节点选择",
        kind: "select",
        members: ["演示-香港-01", "演示-日本-01", "演示-新加坡-01", "演示-美国-01", "演示-土耳其-01", "故障转移", "DIRECT"],
        url: "https://www.gstatic.com/generate_204",
        interval: 300,
        tolerance: 50,
        strategy: "consistent-hashing",
        lazy: true,
        source: "local",
      },
      {
        id: "group-fallback",
        name: "故障转移",
        kind: "fallback",
        members: ["演示-美国-01", "演示-日本-01", "演示-香港-01"],
        url: "https://www.gstatic.com/generate_204",
        interval: 300,
        tolerance: 50,
        strategy: "consistent-hashing",
        lazy: true,
        source: "local",
      },
    ],
    ruleProviders: [],
    nativeProfiles: [],
    configSource: "managed",
    activeNativeProfileId: "",
    rules: [
      {
        id: "srule-1",
        remarks: "本地直连",
        outbound: "direct",
        enabled: true,
        domains: [],
        ips: ["geoip:private"],
        ports: "",
        networks: [],
        processes: [],
        source: "local",
      },
    ],
    routingRuleCount: 1,
    finalOutbound: "proxy",
    domainStrategy: "prefer_ipv4",
    dns: {
      directDns: "223.5.5.5",
      remoteDns: "1.1.1.1",
      bootstrapDns: "223.5.5.5",
      fakeIp: true,
    },
    tun: {
      enabled: true,
      autoRoute: true,
      strictRoute: true,
      stack: "system",
      mtu: 1500,
      interfaceName: "v2ui_tun",
      address: "172.19.0.1/30",
      ipv6: false,
    },
    inbound: { proxyPort: 20808, clashPort: 20814, allowLan: false },
    systemProxy: true,
    proxyPort: 20808,
    clashPort: 20814,
    runtime: {
      running: true,
      pid: 14556,
      core: "sing-box",
      profile: "sing-box",
      startedAt: now() - 540,
      proxyPort: 20808,
      proxyListening: true,
      clashListening: true,
      tunActive: true,
      configDirty: false,
      configPath: `${dataDir}\\runtime\\sing-box.json`,
      logPath: `${dataDir}\\runtime\\core.log`,
      message: "预览样例运行态",
    },
    configOk: true,
    configMessage: "配置校验通过（样例）",
    assets: { singBox: true, xray: true, mihomo: true, clashMmdb: true, wintun: true, geoData: true, rulesets: 2 },
    runtimeSources: [
      {
        id: "sing-box",
        name: "sing-box",
        version: "v1.14.10",
        core: "sing-box",
        asset: "sing-box-1.14.10-windows-amd64.zip",
        url: "https://github.com/SagerNet/sing-box/releases/download/v1.14.10/sing-box-1.14.10-windows-amd64.zip",
        sha256: "d7511909646e200c4e37ca518755d9c111d890eb41db7314e88c92c5f8005a77",
        exe: "sing-box.exe",
        license: "GPL-3.0-or-later",
        project: "https://github.com/SagerNet/sing-box",
        installed: true,
        executablePath: `${dataDir}\\cores\\sing-box\\sing-box.exe`,
        installedVersion: "1.14.10-demo",
        installedSha256: "d7511909646e200c4e37ca518755d9c111d890eb41db7314e88c92c5f8005a77",
        installedVerification: "verified",
        matchesManifestVersion: true,
        bundledAvailable: true,
        backupAvailable: true,
        backupVersion: "v1.14.9",
        backupPath: `${dataDir}\\cores\\.backup-sing-box-demo`,
        backupCount: 1,
      },
      {
        id: "xray",
        name: "Xray-core",
        version: "v26.11.9",
        core: "xray",
        asset: "Xray-windows-64.zip",
        url: "https://github.com/XTLS/Xray-core/releases/download/v26.11.9/Xray-windows-64.zip",
        sha256: "1262522266337b824f07beb8e1375786b437683b3890105469088f8e17e0a69d",
        exe: "xray.exe",
        license: "MPL-2.0",
        project: "https://github.com/XTLS/Xray-core",
        installed: true,
        executablePath: `${dataDir}\\cores\\xray\\xray.exe`,
        installedVersion: "26.11.9-demo",
        installedSha256: "1262522266337b824f07beb8e1375786b437683b3890105469088f8e17e0a69d",
        installedVerification: "verified",
        matchesManifestVersion: true,
        bundledAvailable: false,
        backupAvailable: false,
        backupVersion: "",
        backupPath: "",
        backupCount: 0,
      },
      {
        id: "mihomo",
        name: "Mihomo (Clash Meta)",
        version: "v1.19.35",
        core: "mihomo",
        asset: "mihomo-windows-amd64-v1.19.35.zip",
        url: "https://github.com/MetaCubeX/mihomo/releases/download/v1.19.35/mihomo-windows-amd64-v1.19.35.zip",
        sha256: "802bfedf75c9ae55dbf8140941467dffb38750e802a2332dc3f6ad66fc436a18",
        exe: "mihomo.exe",
        license: "GPL-3.0-or-later",
        project: "https://github.com/MetaCubeX/mihomo",
        installed: false,
        executablePath: `${dataDir}\\cores\\mihomo\\mihomo.exe`,
        installedVersion: "",
        installedSha256: "",
        installedVerification: "",
        matchesManifestVersion: false,
        bundledAvailable: false,
        backupAvailable: false,
        backupVersion: "",
        backupPath: "",
        backupCount: 0,
      },
    ],
    warnings: [],
  };
}

function makeRuntimeUpdates() {
  const checkedAt = now();
  const sources = makeStandaloneView().runtimeSources;
  const singBox = sources.find((item) => item.id === "sing-box");
  const xray = sources.find((item) => item.id === "xray");
  const mihomo = sources.find((item) => item.id === "mihomo");
  return {
    checkedAt,
    fromCache: false,
    sources: [
      {
        id: "sing-box",
        name: "sing-box",
        manifestVersion: "v1.14.10",
        installedVersion: "1.14.10",
        latestVersion: "v1.14.10",
        updateAvailable: false,
        verified: true,
        verificationMethod: "github-release-digest",
        sha256: singBox?.sha256 || "",
        assetName: "sing-box-1.14.10-windows-amd64.zip",
        downloadUrl: "https://github.com/SagerNet/sing-box/releases/download/v1.14.10/sing-box-1.14.10-windows-amd64.zip",
        releaseUrl: "https://github.com/SagerNet/sing-box/releases/tag/v1.14.10",
        publishedAt: "2026-12-18T08:28:58Z",
        notes: "预览样例：sing-box 已是最新稳定版。",
        checkedAt,
        error: "",
      },
      {
        id: "xray",
        name: "Xray-core",
        manifestVersion: "v26.11.9",
        installedVersion: "26.11.9",
        latestVersion: "v26.11.9",
        updateAvailable: false,
        verified: true,
        verificationMethod: "github-release-digest",
        sha256: xray?.sha256 || "",
        assetName: "Xray-windows-64.zip",
        downloadUrl: "https://github.com/XTLS/Xray-core/releases/download/v26.11.9/Xray-windows-64.zip",
        releaseUrl: "https://github.com/XTLS/Xray-core/releases/tag/v26.11.9",
        publishedAt: "2026-11-09T05:31:16Z",
        notes: "预览样例：Xray-core 已是最新稳定版。",
        checkedAt,
        error: "",
      },
      {
        id: "mihomo",
        name: "Mihomo (Clash Meta)",
        manifestVersion: "v1.19.35",
        installedVersion: "",
        latestVersion: "v1.20.0",
        updateAvailable: true,
        verified: true,
        verificationMethod: "github-release-digest",
        sha256: mihomo?.sha256 || "",
        assetName: "mihomo-windows-amd64-v1.20.0.zip",
        downloadUrl: "https://github.com/MetaCubeX/mihomo/releases/download/v1.20.0/mihomo-windows-amd64-v1.20.0.zip",
        releaseUrl: "https://github.com/MetaCubeX/mihomo/releases/tag/v1.20.0",
        publishedAt: "2026-12-20T09:47:27Z",
        notes: "预览样例：新增协议支持与稳定性改进。",
        checkedAt,
        error: "",
      },
    ],
  };
}

function makeRuntimeSnapshot(): RuntimeSnapshot {
  return {
    available: true,
    apiPort: 20814,
    mode: "rule",
    uploadTotal: 12_482_000,
    downloadTotal: 96_331_000,
    connections: [
      {
        id: "rconn-1",
        host: "www.google.com",
        destination: "142.250.72.36",
        network: "tcp",
        rule: "Match",
        rulePayload: "",
        chains: ["演示-香港-01"],
        upload: 8200,
        download: 241000,
        start: "2026-12-18T09:00:00+08:00",
      },
    ],
    logTail: "09:00:02 [Info] sing-box 已启动\n09:00:03 [Info] TUN v2ui_tun 已启用\n09:00:08 [Info] 配置热重载完成",
    message: "预览样例运行态",
  };
}

function makeClashStatus(): ClashStatus {
  return {
    available: true,
    apiPort: 20814,
    mode: "rule",
    groups: [
      {
        name: "节点选择",
        kind: "select",
        now: "演示-香港-01",
        members: [
          { name: "演示-香港-01", kind: "vless", delay: 96, selected: true },
          { name: "演示-日本-01", kind: "vless", delay: 132, selected: false },
          { name: "演示-新加坡-01", kind: "vless", delay: 168, selected: false },
          { name: "演示-美国-01", kind: "vless", delay: 224, selected: false },
          { name: "演示-土耳其-01", kind: "trojan", delay: 0, selected: false },
          { name: "故障转移", kind: "group", delay: 0, selected: false },
          { name: "DIRECT", kind: "direct", delay: 0, selected: false },
        ],
      },
      {
        name: "故障转移",
        kind: "fallback",
        now: "演示-美国-01",
        members: [
          { name: "演示-美国-01", kind: "vless", delay: 224, selected: true },
          { name: "演示-日本-01", kind: "vless", delay: 132, selected: false },
          { name: "演示-香港-01", kind: "vless", delay: 96, selected: false },
        ],
      },
    ],
    message: "预览样例",
  };
}

const DEMO_CLASH_DELAYS: Record<string, number> = {
  "演示-香港-01": 96,
  "演示-日本-01": 132,
  "演示-新加坡-01": 168,
  "演示-美国-01": 224,
  "演示-土耳其-01": 0,
};

function demoCheck(): StandaloneCheckResult {
  return {
    ok: true,
    core: "sing-box",
    message: "配置校验通过（样例）",
    configPath: `${DEMO_PATH}\\webui-core\\runtime\\sing-box.json`,
    warnings: [],
  };
}

function demoRouteDiagnosis(payload: unknown): RouteDiagnosis {
  const target =
    payload && typeof payload === "object" && "target" in payload ? String((payload as { target?: unknown }).target ?? "") : "www.google.com";
  return {
    target: target || "www.google.com",
    kind: "domain",
    outbound: "proxy",
    matchedRuleId: "srule-final",
    matchedRemarks: "默认代理兜底",
    matchedReason: "未命中直连规则，走 proxy 出站",
    summary: `${target || "目标"} → proxy（样例）`,
    evaluatedRules: 1,
    skippedRules: 0,
  };
}

function demoExitIp(): ExitIpResult {
  return {
    ok: true,
    ip: "203.0.113.42",
    latencyMs: 142,
    proxyPort: 20808,
    error: null,
    checkedAt: now(),
  };
}

function demoConnectivity(): ConnectivityResult {
  return {
    ok: true,
    status: 204,
    latencyMs: 38,
    detail: "https://www.gstatic.com/generate_204 返回 204（样例）",
    proxyPort: 20808,
  };
}

function toRecord(payload: unknown): Record<string, unknown> {
  return payload && typeof payload === "object" ? (payload as Record<string, unknown>) : {};
}

let mockAutostart = true;
const mockDelayTicks = new Map<string, number>();

function makeMockUrlProbe(payload: unknown) {
  const rec = toRecord(payload);
  const nodeId = String(rec.nodeId ?? "demo");
  const url = String(rec.url ?? "https://example.com");
  const timeoutSec = Number(rec.timeoutSec ?? 10) || 10;
  const seed = [...`${nodeId}|${url}`].reduce((sum, ch) => sum + ch.charCodeAt(0), 0);
  const total = 120 + (seed % 340);
  const is204 = url.toLowerCase().includes("generate_204");
  if (url.toLowerCase().includes("fail")) {
    return {
      nodeId,
      url,
      ok: false,
      status: 0,
      latencyMs: 0,
      ttfbMs: 0,
      error: `预览模拟：请求超时（${timeoutSec} 秒）`,
      testedAt: now(),
    };
  }
  const isHttps = url.toLowerCase().startsWith("https://");
  const dns = 6 + (seed % 14);
  const tcp = 10 + ((seed >> 2) % 22);
  const tls = isHttps ? 26 + (seed % 54) : 0;
  const rawTtfb = Math.max(24, Math.round(total * (0.48 + (seed % 27) / 100)));
  const ttfb = Math.min(total, Math.max(dns + tcp + tls + 14, rawTtfb));
  const wait = Math.max(0, ttfb - dns - tcp - tls);
  const status = is204 ? 204 : url.includes("404") && seed % 2 === 0 ? 404 : 200;
  const redirects = url.toLowerCase().includes("github") ? 1 : 0;
  return {
    nodeId,
    url,
    ok: true,
    status,
    latencyMs: total,
    ttfbMs: ttfb,
    finalUrl: redirects > 0 ? "https://github.com/" : url,
    remoteIp: `203.0.113.${10 + (seed % 200)}`,
    redirects,
    sizeBytes: is204 ? 0 : 640 + (seed % 8600),
    dnsMs: dns,
    tcpMs: tcp,
    tlsMs: tls,
    waitMs: wait,
    error: null,
    testedAt: now(),
  };
}

const mockRestoredBackupIds = new Set<string>();

function makeBackupEntries(): BackupEntry[] {
  const t = now();
  const base = {
    currentExists: true,
    restorable: true,
    unavailableReason: null as string | null,
  };
  return [
    {
      ...base,
      id: "main:guiNDB.db.bak-webui-1700001800",
      scope: "main",
      kind: "database",
      fileName: `guiNDB.db.bak-webui-${t - 1800}`,
      targetName: "guiNDB.db",
      path: `${DEMO_PATH}\\guiConfigs\\guiNDB.db.bak-webui-${t - 1800}`,
      currentPath: `${DEMO_PATH}\\guiConfigs\\guiNDB.db`,
      size: 2154496,
      modifiedAt: t - 1800,
      currentSize: 2199552,
      currentModifiedAt: t - 120,
    },
    {
      ...base,
      id: "standalone:store.json.bak-webui-1700000900",
      scope: "standalone",
      kind: "store",
      fileName: `store.json.bak-webui-${t - 900}`,
      targetName: "store.json",
      path: `C:\\Users\\Demo\\AppData\\Roaming\\com.gatedock.app\\standalone\\store.json.bak-webui-${t - 900}`,
      currentPath: "C:\\Users\\Demo\\AppData\\Roaming\\com.gatedock.app\\standalone\\store.json",
      size: 48261,
      modifiedAt: t - 900,
      currentSize: 49102,
      currentModifiedAt: t - 60,
    },
    {
      ...base,
      id: "main:guiNConfig.json.bak-webui-1700004200",
      scope: "main",
      kind: "config",
      fileName: `guiNConfig.json.bak-webui-${t - 4200}`,
      targetName: "guiNConfig.json",
      path: `${DEMO_PATH}\\guiConfigs\\guiNConfig.json.bak-webui-${t - 4200}`,
      currentPath: `${DEMO_PATH}\\guiConfigs\\guiNConfig.json`,
      size: 6890,
      modifiedAt: t - 4200,
      currentSize: 7012,
      currentModifiedAt: t - 300,
    },
    {
      ...base,
      id: "standalone:store.json.bak-webui-1700007200",
      scope: "standalone",
      kind: "store",
      fileName: `store.json.bak-webui-${t - 7200}`,
      targetName: "store.json",
      path: `C:\\Users\\Demo\\AppData\\Roaming\\com.gatedock.app\\standalone\\store.json.bak-webui-${t - 7200}`,
      currentPath: "C:\\Users\\Demo\\AppData\\Roaming\\com.gatedock.app\\standalone\\store.json",
      size: 46120,
      modifiedAt: t - 7200,
      currentSize: 49102,
      currentModifiedAt: t - 60,
    },
    {
      id: "standalone:takeover-backup.json",
      scope: "standalone",
      kind: "takeover",
      fileName: "takeover-backup.json",
      targetName: "takeover-backup.json",
      path: "C:\\Users\\Demo\\AppData\\Roaming\\com.gatedock.app\\standalone\\takeover-backup.json",
      currentPath: "",
      size: 52884,
      modifiedAt: t - 10800,
      currentExists: false,
      currentSize: 0,
      currentModifiedAt: 0,
      restorable: false,
      unavailableReason: "接管快照包含系统代理与 v2rayN 状态，请在独立内核中执行「回滚接管」",
    },
  ];
}

function makeBackupCenter(): BackupCenterView {
  return {
    entries: makeBackupEntries(),
    mainDir: `${DEMO_PATH}\\guiConfigs`,
    standaloneDir: "C:\\Users\\Demo\\AppData\\Roaming\\com.gatedock.app\\standalone",
    standaloneProfile: "isolated",
    generatedAt: now(),
  };
}

function makeBackupDiff(payload: unknown): BackupDiff {
  const entryId = String(toRecord(payload).entryId ?? "");
  const entry = makeBackupEntries().find((item) => item.id === entryId) ?? makeBackupEntries()[0];
  const restored = mockRestoredBackupIds.has(entryId);
  const base: BackupDiff = {
    entryId: entry.id,
    targetName: entry.targetName,
    mode: "json",
    identical: restored,
    summary: restored ? "字段内容与当前文件一致，无需恢复" : "",
    currentExists: entry.currentExists,
    backupSize: entry.size,
    currentSize: entry.currentSize,
    backupModifiedAt: entry.modifiedAt,
    currentModifiedAt: entry.currentModifiedAt,
    lines: [],
    tables: [],
    truncated: false,
  };
  if (restored) return base;

  if (entry.kind === "database") {
    return {
      ...base,
      mode: "sqlite",
      summary: "2 张表有差异：RoutingItem 行数不变但内容不同；ProfileItem 10 → 9 行",
      tables: [
        { table: "RoutingItem", currentRows: 4, backupRows: 4, delta: 0, contentChanged: true, status: "changed" },
        { table: "ProfileItem", currentRows: 10, backupRows: 9, delta: -1, contentChanged: false, status: "changed" },
        { table: "SubItem", currentRows: 5, backupRows: 5, delta: 0, contentChanged: false, status: "same" },
        { table: "DNSItem", currentRows: 3, backupRows: 3, delta: 0, contentChanged: false, status: "same" },
        { table: "RuleItem", currentRows: 2, backupRows: 0, delta: -2, contentChanged: false, status: "removed" },
      ],
    };
  }
  if (entry.kind === "takeover") {
    return {
      ...base,
      mode: "snapshot",
      summary: "接管快照只读预览：恢复系统代理与接管前配置请在独立内核中执行「回滚接管」",
      lines: [
        { kind: "info", text: "快照创建时间：2026-12-19 06:40:00" },
        { kind: "info", text: "接管前 v2rayN 正在运行：是" },
        { kind: "info", text: "接管前独立配置：节点 8 · 订阅 3 · 路由 8 · 策略组 3" },
        { kind: "info", text: "接管前独立配置档位：isolated" },
        { kind: "info", text: "接管前系统代理：ProxyEnable=0 · ProxyServer=127.0.0.1:10808" },
      ],
    };
  }
  if (entry.kind === "config") {
    return {
      ...base,
      mode: "json",
      summary: "恢复后将有 3 个字段变化",
      lines: [
        { kind: "change", text: "IndexId: 当前 \"demo-jp-02\" → 备份 \"demo-home\"" },
        { kind: "change", text: "EnableTun: 当前 true → 备份 false" },
        { kind: "change", text: "SystemProxyType: 当前 1 → 备份 0" },
      ],
    };
  }
  return {
    ...base,
    mode: "json",
    summary: "恢复后将有 2 个字段变化",
    lines: [
      { kind: "change", text: "nodes[1].remarks: 当前 \"JP-Osaka-Trojan\" → 备份 \"JP-Tokyo-Legacy\"" },
      { kind: "change", text: "activeNodeId: 当前 \"demo-hk-01\" → 备份 \"demo-home\"" },
    ],
  };
}

function makeBackupRestoreResult(payload: unknown): BackupRestoreResult {
  const entryId = String(toRecord(payload).entryId ?? "");
  const entry = makeBackupEntries().find((item) => item.id === entryId) ?? makeBackupEntries()[0];
  mockRestoredBackupIds.add(entryId);
  return {
    entryId: entry.id,
    scope: entry.scope,
    targetName: entry.targetName,
    message: entry.scope === "main"
      ? `已恢复 ${entry.targetName} 备份（预览模拟）`
      : "已恢复独立内核配置备份（预览模拟）",
    safetyBackup: entry.scope === "main" ? `${entry.targetName}.bak-webui-${now()}` : null,
    restartedV2rayn: false,
    restoredAt: now(),
  };
}

let mockHistorySettings = { enabled: false, retentionDays: 7 };
let mockHistoryHasData = false;

const historyDemoNodes = [
  { nodeId: "demo-hk-01", nodeName: "HK-Premium-01", avg: 96, jitter: 12, failRate: 0.012 },
  { nodeId: "demo-home", nodeName: "The-One-Line-in-home", avg: 142, jitter: 22, failRate: 0.02 },
  { nodeId: "demo-jp-01", nodeName: "The-One-Line-in-JP", avg: 188, jitter: 26, failRate: 0.028 },
  { nodeId: "demo-us-01", nodeName: "The-One-Line-in-US", avg: 236, jitter: 34, failRate: 0.045 },
];

function makeHistorySettingsView(): HistorySettingsView {
  const t = now();
  return {
    enabled: mockHistorySettings.enabled,
    retentionDays: mockHistorySettings.retentionDays,
    dbPath: "C:\\Users\\Demo\\AppData\\Roaming\\com.gatedock.app\\history.db",
    dbSizeBytes: mockHistoryHasData ? 286720 : 0,
    totalLatencySamples: mockHistoryHasData ? 1128 : 0,
    totalTrafficSamples: mockHistoryHasData ? 14168 : 0,
    oldestTs: mockHistoryHasData ? t - Math.min(mockHistorySettings.retentionDays, 7) * 86400 + 600 : 0,
    newestTs: mockHistoryHasData ? t - 14 : 0,
    sampleIntervalSecs: 30,
  };
}

function makeHistoryStats(payload: unknown): HistoryStats {
  const raw = toRecord(payload);
  const windowName = String(raw.window ?? "24h") === "7d" ? "7d" : "24h";
  const nodeFilter = String(raw.nodeId ?? "").trim();
  const is7d = windowName === "7d";
  const bucketSecs = is7d ? 21600 : 3600;
  const bucketCount = is7d ? 28 : 24;
  const windowSecs = is7d ? 604800 : 86400;
  const t = now();
  const lastBucket = Math.floor(t / bucketSecs) * bucketSecs;
  const firstBucket = lastBucket - (bucketCount - 1) * bucketSecs;
  const settings = mockHistorySettings;
  const base = {
    enabled: settings.enabled,
    retentionDays: settings.retentionDays,
    window: windowName,
    windowSecs,
    bucketSecs,
    generatedAt: t,
  };
  const emptyTraffic = (): HistoryTrafficBucket[] =>
    Array.from({ length: bucketCount }, (_, i) => ({
      ts: firstBucket + i * bucketSecs,
      upBps: 0,
      downBps: 0,
      samples: 0,
      available: 0,
    }));
  const emptyLatency = (): HistoryLatencyBucket[] =>
    Array.from({ length: bucketCount }, (_, i) => ({
      ts: firstBucket + i * bucketSecs,
      avgMs: 0,
      minMs: 0,
      maxMs: 0,
      samples: 0,
      ok: 0,
      fail: 0,
    }));
  if (!mockHistoryHasData) {
    return {
      ...base,
      trafficSamples: 0,
      trafficAvailable: 0,
      trafficAvailabilityPct: 0,
      upBytes: 0,
      downBytes: 0,
      latestUpBps: 0,
      latestDownBps: 0,
      latestSampleAt: 0,
      latencySamples: 0,
      latencyOk: 0,
      latencyFail: 0,
      latencyAvailabilityPct: 0,
      latencyAvgMs: 0,
      latencyMinMs: 0,
      latencyMaxMs: 0,
      trafficSeries: emptyTraffic(),
      latencySeries: emptyLatency(),
      nodes: [],
    };
  }

  const nodes: HistoryLatencyNode[] = historyDemoNodes.map((node, index) => {
    const samples = is7d ? 980 + index * 74 : 138 + index * 9;
    const ok = Math.max(0, samples - Math.round(samples * node.failRate) - (index === 3 ? 4 : 0));
    return {
      nodeId: node.nodeId,
      nodeName: node.nodeName,
      samples,
      ok,
      availablePct: Math.round((ok / samples) * 1000) / 10,
      avgMs: node.avg + (is7d ? 4 : 0),
      lastAt: t - 35 - index * 210,
    };
  });
  const selected = historyDemoNodes.find((node) => node.nodeId === nodeFilter) ?? null;
  const aggregateAvg = Math.round(
    historyDemoNodes.reduce((sum, node) => sum + node.avg, 0) / historyDemoNodes.length,
  );
  const latencyBase = selected?.avg ?? aggregateAvg;
  const latencyJitter = selected?.jitter ?? 26;
  const latSeed = selected ? historyDemoNodes.indexOf(selected) + 1 : 0;
  const perBucketSamples = selected ? (is7d ? 8 : 2) : is7d ? 26 : 6;

  const latencySeries = emptyLatency().map((bucket, i) => {
    if ((i + latSeed) % 19 === 0) return bucket;
    const wave = Math.sin((i + latSeed * 2) * 0.72);
    const jitter = ((i * 13 + latSeed * 7) % 17) - 8;
    const avgMs = Math.max(24, Math.round(latencyBase + wave * latencyJitter + jitter));
    const samples = perBucketSamples + ((i + latSeed) % 3 === 0 ? 1 : 0);
    const fail = (i + latSeed) % 11 === 0 ? 1 : 0;
    const ok = Math.max(0, samples - fail);
    return {
      ts: bucket.ts,
      avgMs,
      minMs: Math.max(16, avgMs - Math.round(latencyJitter * 0.7) - 4),
      maxMs: avgMs + Math.round(latencyJitter * 1.1) + 9,
      samples,
      ok,
      fail,
    };
  });
  const latencySamples = latencySeries.reduce((sum, bucket) => sum + bucket.samples, 0);
  const latencyOk = latencySeries.reduce((sum, bucket) => sum + bucket.ok, 0);
  const latencyAvgMs = latencySamples > 0
    ? Math.round(
        latencySeries.reduce((sum, bucket) => sum + bucket.avgMs * bucket.ok, 0) / Math.max(1, latencyOk),
      )
    : 0;
  const nonEmptyLatency = latencySeries.filter((bucket) => bucket.ok > 0);

  const trafficSeries = emptyTraffic().map((bucket, i) => {
    if (i === 0 && is7d) return bucket;
    const samples = bucketSecs / 30;
    const dayWave = Math.sin((i / bucketCount) * Math.PI * 2 - 0.9);
    const shortWave = Math.cos((i + 1) * 1.37);
    const seedShift = selected ? latSeed * 24000 : 0;
    const downBps = Math.max(
      180_000,
      Math.round(2_600_000 + dayWave * 1_450_000 + shortWave * 320_000 + seedShift),
    );
    const upBps = Math.max(
      42_000,
      Math.round(420_000 + dayWave * 210_000 + shortWave * 95_000 + seedShift * 0.12),
    );
    const outage = (i + latSeed) % 27 === 0;
    const dropped = outage ? Math.min(4, Math.floor(samples * 0.08) + 1) : ((i * 3) % 5 === 0 ? 1 : 0);
    const available = Math.max(0, samples - dropped);
    const factor = availabilityFactor(available, samples);
    return {
      ts: bucket.ts,
      upBps: Math.round(upBps * factor),
      downBps: Math.round(downBps * factor),
      samples,
      available,
    };
  });
  const trafficSamples = trafficSeries.reduce((sum, bucket) => sum + bucket.samples, 0);
  const trafficAvailable = trafficSeries.reduce((sum, bucket) => sum + bucket.available, 0);
  const upBytes = trafficSeries.reduce((sum, bucket) => sum + bucket.upBps * bucketSecs, 0);
  const downBytes = trafficSeries.reduce((sum, bucket) => sum + bucket.downBps * bucketSecs, 0);
  const latestTraffic = [...trafficSeries].reverse().find((bucket) => bucket.samples > 0);

  return {
    ...base,
    trafficSamples,
    trafficAvailable,
    trafficAvailabilityPct: trafficSamples > 0
      ? Math.round((trafficAvailable / trafficSamples) * 1000) / 10
      : 0,
    upBytes,
    downBytes,
    latestUpBps: latestTraffic?.upBps ?? 0,
    latestDownBps: latestTraffic?.downBps ?? 0,
    latestSampleAt: latestTraffic ? latestTraffic.ts + 18 : 0,
    latencySamples,
    latencyOk,
    latencyFail: latencySamples - latencyOk,
    latencyAvailabilityPct: latencySamples > 0
      ? Math.round((latencyOk / latencySamples) * 1000) / 10
      : 0,
    latencyAvgMs,
    latencyMinMs: nonEmptyLatency.length > 0 ? Math.min(...nonEmptyLatency.map((b) => b.minMs)) : 0,
    latencyMaxMs: nonEmptyLatency.length > 0 ? Math.max(...nonEmptyLatency.map((b) => b.maxMs)) : 0,
    trafficSeries,
    latencySeries,
    nodes,
  };
}

function availabilityFactor(available: number, samples: number): number {
  if (samples <= 0) return 0;
  const ratio = available / samples;
  return 0.62 + ratio * 0.38;
}

function makeHistoryUpdate(payload: unknown): HistorySettingsView {
  const raw = toRecord(payload);
  const enabled = Boolean(raw.enabled);
  const retention = Number(raw.retentionDays ?? mockHistorySettings.retentionDays);
  mockHistorySettings = {
    enabled,
    retentionDays: Number.isFinite(retention) ? Math.min(90, Math.max(1, Math.round(retention))) : 7,
  };
  if (enabled) mockHistoryHasData = true;
  return makeHistorySettingsView();
}

let mockGuardSettings: GuardSettings = {
  enabled: false,
  intervalSecs: 30,
  failureThreshold: 2,
  cooldownSecs: 300,
  probeUrl: "https://www.gstatic.com/generate_204",
  timeoutSecs: 8,
  backupNodeIds: [],
};

let mockGuardRuntime: GuardRuntime = {
  activeNodeId: "demo-home",
  activeNodeName: "The-One-Line-in-home",
  lastCheckedAt: 0,
  lastOkAt: 0,
  lastDelayMs: 0,
  lastStatus: 0,
  lastError: "",
  consecutiveFailures: 0,
  checksTotal: 0,
  checksFailed: 0,
  switchesTotal: 0,
  cooldownUntil: 0,
  lastSwitchAt: 0,
  lastSwitchFrom: "",
  lastSwitchFromId: "",
  lastSwitchTo: "",
  lastResult: "",
  lastMessage: "",
  switching: false,
};

let mockGuardMaintenanceUntil = 0;
let mockGuardEvents: GuardEvent[] = [];
let mockGuardEventSeq = 1;

function pushMockGuardEvent(
  ts: number,
  kind: string,
  ok: boolean,
  message: string,
  options: Partial<Pick<GuardEvent, "nodeId" | "nodeName" | "targetId" | "targetName" | "latencyMs">> = {},
): void {
  mockGuardEvents.unshift({
    id: `mock-guard-${ts}-${mockGuardEventSeq++}`,
    ts,
    kind,
    nodeId: options.nodeId ?? "",
    nodeName: options.nodeName ?? "",
    targetId: options.targetId ?? "",
    targetName: options.targetName ?? "",
    ok,
    latencyMs: options.latencyMs ?? 0,
    message,
  });
  if (mockGuardEvents.length > 80) mockGuardEvents = mockGuardEvents.slice(0, 80);
}

function seedMockGuardRuntime(): void {
  const t = now();
  mockGuardRuntime = {
    ...mockGuardRuntime,
    activeNodeId: "demo-home",
    activeNodeName: "The-One-Line-in-home",
    lastCheckedAt: t - 8,
    lastOkAt: t - 8,
    lastDelayMs: 118,
    lastStatus: 204,
    lastError: "",
    consecutiveFailures: 0,
    checksTotal: 86,
    checksFailed: 2,
    switchesTotal: 1,
    cooldownUntil: 0,
    lastSwitchAt: t - 3620,
    lastSwitchFrom: "HK-Premium-01",
    lastSwitchFromId: "demo-hk-01",
    lastSwitchTo: "The-One-Line-in-home",
    lastResult: "healthy",
    lastMessage: "节点健康 · 118 ms · HTTP 204",
    switching: false,
  };
  mockGuardEvents = [];
  pushMockGuardEvent(t - 3660, "enable", true, "已开启健康守护：每 30 秒探测一次，连续 2 次失败后自动切换，切换冷却 300 秒");
  pushMockGuardEvent(t - 3638, "fail", false, "活动节点「HK-Premium-01」探测失败（第 2 次，阈值 2）：请求超时", {
    nodeId: "demo-hk-01",
    nodeName: "HK-Premium-01",
  });
  pushMockGuardEvent(t - 3620, "switch", true, "活动节点「HK-Premium-01」连续失败，已自动切换到「The-One-Line-in-home」（探测 142 ms）", {
    nodeId: "demo-hk-01",
    nodeName: "HK-Premium-01",
    targetId: "demo-home",
    targetName: "The-One-Line-in-home",
    latencyMs: 142,
  });
  pushMockGuardEvent(t - 8, "recover", true, "连接已恢复：活动节点「The-One-Line-in-home」健康（118 ms，HTTP 204）", {
    nodeId: "demo-home",
    nodeName: "The-One-Line-in-home",
    latencyMs: 118,
  });
}

function makeGuardView(): GuardView {
  const t = now();
  const activeId = mockGuardRuntime.activeNodeId || "demo-home";
  const activeNode = demoNodes.find((node) => node.id === activeId) ?? demoNodes[2];
  const cooldownRemaining = Math.max(0, mockGuardRuntime.cooldownUntil - t);
  const maintenanceRemaining = Math.max(0, mockGuardMaintenanceUntil - t);
  let phase = "disabled";
  if (mockGuardSettings.enabled) {
    if (mockGuardRuntime.lastCheckedAt === 0) phase = "waiting";
    else if (mockGuardRuntime.lastResult === "healthy") phase = "healthy";
    else if (mockGuardRuntime.lastResult === "cooldown" || cooldownRemaining > 0) phase = "cooldown";
    else if (mockGuardRuntime.lastResult === "failed" || mockGuardRuntime.lastResult === "no_candidate") phase = "degraded";
    else phase = "waiting";
    if (maintenanceRemaining > 0 && phase !== "switching") phase = "maintenance";
  }
  const warnings: string[] = [];
  if (mockGuardSettings.enabled && mockGuardSettings.backupNodeIds.length === 0) {
    warnings.push("尚未选择备用节点：连续失败时只会记录告警，不会自动切换。");
  }
  if (mockGuardSettings.enabled && maintenanceRemaining > 0) {
    warnings.push(`处于维护窗口：剩余 ${Math.max(1, Math.round(maintenanceRemaining / 60))} 分钟，期间暂停自动探测与切换（可手动检测）。`);
  }
  return {
    settings: { ...mockGuardSettings, backupNodeIds: [...mockGuardSettings.backupNodeIds] },
    runtime: { ...mockGuardRuntime, activeNodeId: activeNode.id, activeNodeName: activeNode.tag },
    events: mockGuardEvents.map((event) => ({ ...event })),
    activeNodeId: activeNode.id,
    activeNodeName: activeNode.tag,
    now: t,
    cooldownRemainingSecs: cooldownRemaining,
    maintenanceUntil: mockGuardMaintenanceUntil,
    maintenanceRemainingSecs: maintenanceRemaining,
    phase,
    v2raynRunning: true,
    proxyPort: 10808,
    proxyListening: true,
    warnings,
  };
}

function makeGuardSettingsUpdate(payload: unknown): GuardView {
  const raw = toRecord(payload);
  const previousEnabled = mockGuardSettings.enabled;
  const enabled = Boolean(raw.enabled);
  const interval = Number(raw.intervalSecs);
  const threshold = Number(raw.failureThreshold);
  const cooldown = Number(raw.cooldownSecs);
  const timeout = Number(raw.timeoutSecs);
  let backupIds = Array.isArray(raw.backupNodeIds) ? raw.backupNodeIds.map((item) => String(item)) : [];
  if (enabled && backupIds.length === 0) {
    backupIds = ["demo-jp-01", "demo-hk-01", "demo-sg-01"];
  }
  mockGuardSettings = {
    enabled,
    intervalSecs: Number.isFinite(interval) ? Math.min(600, Math.max(10, Math.round(interval))) : 30,
    failureThreshold: Number.isFinite(threshold) ? Math.min(10, Math.max(1, Math.round(threshold))) : 2,
    cooldownSecs: Number.isFinite(cooldown) ? Math.min(86400, Math.max(30, Math.round(cooldown))) : 300,
    probeUrl: String(raw.probeUrl ?? mockGuardSettings.probeUrl).trim() || "https://www.gstatic.com/generate_204",
    timeoutSecs: Number.isFinite(timeout) ? Math.min(30, Math.max(3, Math.round(timeout))) : 8,
    backupNodeIds: backupIds.slice(0, 8),
  };
  if (enabled && !previousEnabled) {
    seedMockGuardRuntime();
  } else if (!enabled && previousEnabled) {
    mockGuardRuntime.lastResult = "idle";
    mockGuardRuntime.lastMessage = "健康守护已关闭，不再自动探测与切换";
    pushMockGuardEvent(now(), "disable", true, "已关闭健康守护，保留历史记录与统计");
  }
  return makeGuardView();
}

function makeGuardCheckNow(): GuardView {
  const t = now();
  const active = demoNodes.find((node) => node.id === mockGuardRuntime.activeNodeId) ?? demoNodes[2];
  const tick = mockGuardRuntime.checksTotal + 1;
  const delay = 104 + ((tick * 13) % 37);
  mockGuardRuntime.lastCheckedAt = t;
  mockGuardRuntime.lastOkAt = t;
  mockGuardRuntime.lastDelayMs = delay;
  mockGuardRuntime.lastStatus = 204;
  mockGuardRuntime.lastError = "";
  mockGuardRuntime.consecutiveFailures = 0;
  mockGuardRuntime.checksTotal = tick;
  mockGuardRuntime.lastResult = "healthy";
  mockGuardRuntime.lastMessage = `节点健康 · ${delay} ms · HTTP 204`;
  pushMockGuardEvent(t, "ok", true, `活动节点「${active.tag}」健康（${delay} ms，HTTP 204）`, {
    nodeId: active.id,
    nodeName: active.tag,
    latencyMs: delay,
  });
  return makeGuardView();
}

function makeGuardMaintenance(payload: unknown): GuardView {
  const raw = toRecord(payload);
  const minutesRaw = Number(raw.minutes);
  const minutes = Number.isFinite(minutesRaw) ? Math.min(24 * 60, Math.max(0, Math.round(minutesRaw))) : 0;
  const t = now();
  if (minutes === 0) {
    mockGuardMaintenanceUntil = 0;
    mockGuardRuntime.lastResult = mockGuardSettings.enabled ? "waiting" : "idle";
    mockGuardRuntime.lastMessage = "已结束维护窗口，恢复健康守护调度";
    pushMockGuardEvent(t, "maintenance_end", true, "已手动结束维护窗口，恢复自动探测与切换");
  } else {
    mockGuardMaintenanceUntil = t + minutes * 60;
    mockGuardRuntime.lastResult = "maintenance";
    mockGuardRuntime.lastMessage = `已开启维护窗口：${minutes} 分钟内暂停自动探测与切换`;
    pushMockGuardEvent(t, "maintenance", true, `已开启维护窗口 ${minutes} 分钟，期间暂停自动探测与切换`);
  }
  return makeGuardView();
}

function makeGuardRollback(): GuardView {
  const fromId = mockGuardRuntime.lastSwitchFromId.trim();
  if (!fromId) throw new Error("没有可回滚的上次自动切换记录");
  const target = demoNodes.find((node) => node.id === fromId);
  if (!target) throw new Error("上次自动切换前的节点已不在节点列表中，无法回滚");
  const currentId = mockGuardRuntime.activeNodeId;
  const current = demoNodes.find((node) => node.id === currentId);
  const currentName = current?.tag ?? mockGuardRuntime.lastSwitchTo;
  const t = now();
  mockGuardRuntime.activeNodeId = target.id;
  mockGuardRuntime.activeNodeName = target.tag;
  mockGuardRuntime.lastResult = "rolled_back";
  mockGuardRuntime.lastMessage = `已回滚到自动切换前的节点「${target.tag}」（原节点：${currentName}）`;
  mockGuardRuntime.lastSwitchFromId = "";
  mockGuardRuntime.consecutiveFailures = 0;
  mockGuardRuntime.cooldownUntil = t + mockGuardSettings.cooldownSecs;
  mockGuardRuntime.lastCheckedAt = t;
  pushMockGuardEvent(t, "rollback", true, mockGuardRuntime.lastMessage, {
    nodeId: currentId,
    nodeName: currentName,
    targetId: target.id,
    targetName: target.tag,
  });
  return makeGuardView();
}

function handleCommand(cmd: string, payload: unknown): unknown {
  switch (cmd) {
    case "get_history_settings":
      return makeHistorySettingsView();
    case "update_history_settings":
      return makeHistoryUpdate(payload);
    case "clear_history":
      mockHistoryHasData = false;
      return makeHistorySettingsView();
    case "get_history_stats":
      return makeHistoryStats(payload);
    case "get_guard_view":
      return makeGuardView();
    case "update_guard_settings":
      return makeGuardSettingsUpdate(payload);
    case "guard_run_check_now":
      return makeGuardCheckNow();
    case "guard_clear_events":
      mockGuardEvents = [];
      return makeGuardView();
    case "guard_set_maintenance":
      return makeGuardMaintenance(payload);
    case "guard_rollback_last_switch":
      return makeGuardRollback();
    case "get_v2rayn_path":
      return DEMO_PATH;
    case "get_dashboard":
      return makeDashboard();
    case "show_initial_window":
      return null;
    case "get_autostart":
      return mockAutostart;
    case "set_autostart": {
      mockAutostart = Boolean(toRecord(payload).enabled);
      return mockAutostart;
    }
    case "get_traffic_snapshot": {
      const snap = makeTraffic();
      const includeConnections = toRecord(payload).includeConnections;
      return includeConnections === false ? { ...snap, connections: [] } : snap;
    }
    case "close_connection": {
      const id = String(toRecord(payload).connectionId ?? "").trim();
      if (!id) throw new Error("连接 ID 为空");
      mockClosedConnIds.add(id);
      return null;
    }
    case "run_diagnostics":
      return makeDiagnostics();
    case "get_routing_rules":
    case "add_direct_rule":
    case "delete_webui_rule":
    case "move_routing_rule":
    case "set_routing_rule_enabled":
    case "update_routing_rule":
      return makeRouting();
    case "diagnose_routing":
      return makeRouteMatch(payload);
    case "get_backup_center":
      return makeBackupCenter();
    case "preview_backup_diff":
      return makeBackupDiff(payload);
    case "restore_backup_entry":
      return makeBackupRestoreResult(payload);
    case "get_recent_logs":
      return makeLogs();
    case "open_logs_dir":
    case "open_config_dir":
    case "launch_v2rayn":
      return null;
    case "restart_v2rayn":
      return "已重启 v2rayN（预览模拟）";
    case "switch_active_node":
      return "已切换活动节点（预览模拟）";
    case "test_node_delay": {
      const nodeId = String(toRecord(payload).nodeId ?? "demo");
      const tick = (mockDelayTicks.get(nodeId) ?? 0) + 1;
      mockDelayTicks.set(nodeId, tick);
      const seed = [...nodeId].reduce((sum, ch) => sum + ch.charCodeAt(0), 0);
      const wave = [0, 14, -9, 22, -6, 11, -13, 5, 18, -10];
      const delay = Math.max(28, 88 + ((nodeId.length * 17) % 70) + wave[(tick + seed) % wave.length]);
      const result = {
        nodeId,
        delay,
        ok: true,
        error: null,
        testedAt: now(),
      };
      return new Promise((resolve) => setTimeout(() => resolve(result), 120 + (seed % 140)));
    }
    case "test_node_url":
      return makeMockUrlProbe(payload);
    case "export_report_file":
      return `${DEMO_PATH}\\export-demo.txt`;
    case "export_history_file": {
      const fmt = String(toRecord(payload).format ?? "csv");
      return `${DEMO_PATH}\\Downloads\\gatedock-history-demo.${fmt}`;
    }
    case "export_url_batch_file": {
      const fmt = String(toRecord(payload).format ?? "json");
      return `${DEMO_PATH}\\Downloads\\gatedock-url-probe-demo.${fmt}`;
    }
    case "set_v2rayn_path":
      return DEMO_PATH;
    case "standalone_auto_update_subscriptions":
      return makeStandaloneView();
    case "standalone_get_view":
    case "standalone_import_v2rayn":
    case "standalone_save_dns":
    case "standalone_save_tun":
    case "standalone_save_inbound":
    case "standalone_add_node":
    case "standalone_update_node":
    case "standalone_delete_node":
    case "standalone_set_active_node":
    case "standalone_add_subscription":
    case "standalone_update_subscription":
    case "standalone_update_all_subscriptions":
    case "standalone_delete_subscription":
    case "standalone_add_rule":
    case "standalone_update_rule":
    case "standalone_delete_rule":
    case "standalone_move_rule":
    case "standalone_save_settings":
    case "standalone_restore_backup":
    case "standalone_clash_set_mode":
    case "standalone_start":
    case "standalone_stop":
    case "standalone_restart":
    case "standalone_generate_config":
    case "standalone_takeover_start":
    case "standalone_takeover_stop":
    case "standalone_set_system_proxy":
      return makeStandaloneView();
    case "standalone_runtime_sources":
      return makeStandaloneView().runtimeSources;
    case "standalone_check_runtime_updates":
      return makeRuntimeUpdates();
    case "standalone_install_runtime_source":
    case "standalone_import_runtime_archive":
    case "standalone_rollback_runtime_source":
    case "standalone_install_latest_runtime_source":
      return makeStandaloneView();
    case "standalone_restart_elevated":
      return "预览模式不执行提权重启";
    case "standalone_runtime_snapshot":
      return makeRuntimeSnapshot();
    case "standalone_close_connection":
      return makeRuntimeSnapshot();
    case "standalone_list_backups":
      return [];
    case "standalone_open_data_dir":
      return null;
    case "standalone_check_config":
      return demoCheck();
    case "standalone_test_node_delay": {
      const nodeId = String(toRecord(payload).nodeId ?? "standalone-hk");
      const node = demoStandaloneNodes.find((item) => item.id === nodeId);
      const delay = node ? DEMO_CLASH_DELAYS[node.remarks] ?? 120 : 96;
      return { nodeId, delay, ok: delay > 0, error: delay > 0 ? null : "超时", testedAt: now() };
    }
    case "standalone_clash_status":
      return makeClashStatus();
    case "standalone_clash_select":
      return makeClashStatus();
    case "standalone_clash_delay": {
      const name = String(toRecord(payload).name ?? "");
      const delay = DEMO_CLASH_DELAYS[name] ?? 120;
      return new Promise((resolve) => setTimeout(() => resolve(delay), 320));
    }
    case "standalone_import_clash_profile":
      return {
        view: makeStandaloneView(),
        nodesAdded: 1,
        groupsAdded: 1,
        rulesAdded: 1,
        providersAdded: 0,
        skippedProxies: 0,
        warnings: [],
      };
    case "standalone_export_clash_profile":
      return `${DEMO_PATH}\\webui-core\\export-demo.yaml`;
    case "standalone_test_connectivity":
      return demoConnectivity();
    case "standalone_exit_ip":
      return demoExitIp();
    case "standalone_diagnose_route":
      return demoRouteDiagnosis(payload);
    case "plugin:dialog|open":
      return null;
    case "plugin:dialog|confirm":
      return true;
    case "plugin:dialog|message":
      return null;
    default:
      return null;
  }
}

export function installPreviewMock() {
  document.documentElement.dataset.preview = "1";
  mockWindows("main");
  mockIPC((cmd, payload) => handleCommand(cmd, payload), { shouldMockEvents: true });
  console.info("[gatedock] 浏览器预览模式已启用：使用内置样例数据，不会连接真实 v2rayN。");
}
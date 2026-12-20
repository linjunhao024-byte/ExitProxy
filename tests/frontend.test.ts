import assert from "node:assert/strict";
import test from "node:test";
import { buildNodeGroupSections } from "../src/node-groups";
import {
  computeGridColumns,
  parseNodePrefs,
  parseUrlBatchPrefs,
  sliceVirtualRowIndices,
} from "../src/node-prefs";
import {
  isThemePref,
  nextThemePref,
  parseThemePref,
  resolveTheme,
  themePrefLabel,
} from "../src/theme-pref";
import {
  clashDelayLabel,
  freshGroup,
  freshNode,
  formatBytes,
  ruleDraft,
  testableClashMembers,
  outboundLabel,
  outboundTagClass,
  splitList,
  splitLines,
} from "../src/components/standalone/helpers";
import {
  delayClass,
  delayLabel,
  getDelayView,
  networkLabel,
  protocolLabel,
  securityLabel,
  sysProxyLabel,
} from "../src/utils";
import {
  buildAppTrafficRanks,
  connectionFilterOptions,
  filterConnections,
  formatConnectionInfo,
  groupConnections,
  processLabel,
} from "../src/connections";
import {
  filterAndSortNodes,
  parseNodeQuery,
  parseSavedNodeViews,
  upsertSavedNodeView,
} from "../src/node-filter";
import {
  buildAvailabilityTimeline,
  buildFaultWindows,
  buildHistoryCsv,
  buildHistoryReportText,
} from "../src/history-insights";
import {
  formatGuardAgo,
  formatGuardDuration,
  guardAvailabilityPct,
  guardEventActor,
  guardEventMeta,
  guardPhaseMeta,
  orderedBackupIds,
  validateGuardProbeUrl,
} from "../src/guard";
import type {
  ClashGroupView,
  ConnectionInfo,
  DelayResult,
  HistoryStats,
  NodeGroupInfo,
  NodeInfo,
} from "../src/types";

function node(id: string, subid = ""): NodeInfo {
  return { id, subid } as NodeInfo;
}

test("node groups keep subscription order and bucket unknown/ungrouped nodes", () => {
  const groups: NodeGroupInfo[] = [
    { id: "jp", name: "JP" },
    { id: "us", name: "US" },
    { id: "empty", name: "EMPTY" },
    { id: "jp", name: "JP" },
  ];
  const sections = buildNodeGroupSections(
    [node("a", "us"), node("b", "legacy"), node("c"), node("d", "jp"), node("e", "us")],
    groups,
  );
  assert.deepEqual(
    sections.map((section) => [section.key, section.name, section.nodes.map((n) => n.id)]),
    [
      ["jp", "JP", ["d"]],
      ["us", "US", ["a", "e"]],
      ["__unknown__", "历史订阅", ["b"]],
      ["__ungrouped__", "未分组", ["c"]],
    ],
  );
});

test("node groups return empty list when v2rayN has no subscription groups", () => {
  assert.deepEqual(buildNodeGroupSections([node("a", "us")], []), []);
});

test("clash policy-group batch testing skips pseudo members and nested groups", () => {
  const group = {
    name: "节点选择",
    kind: "select",
    now: "JP",
    members: [
      { name: "HK-01", kind: "vless", delay: 0, selected: false },
      { name: "故障转移", kind: "group", delay: 0, selected: false },
      { name: "DIRECT", kind: "direct", delay: 0, selected: false },
      { name: "REJECT", kind: "reject", delay: 0, selected: false },
      { name: "JP-01", kind: "Shadowsocks", delay: 0, selected: true },
    ],
  } as ClashGroupView;
  assert.deepEqual(
    testableClashMembers(group).map((member) => member.name),
    ["HK-01", "JP-01"],
  );
});

test("clash delay label distinguishes pending, success and failure", () => {
  assert.equal(clashDelayLabel(undefined), null);
  assert.equal(clashDelayLabel(0), "测速失败");
  assert.equal(clashDelayLabel(-1), "测速失败");
  assert.equal(clashDelayLabel(168), "168 ms");
});

test("standalone helpers normalize forms and labels", () => {
  assert.deepEqual(splitList("a.com, b.com\nc.com"), ["a.com", "b.com", "c.com"]);
  assert.deepEqual(splitLines("  chrome.exe \r\n qq.exe\n"), ["chrome.exe", "qq.exe"]);
  assert.equal(outboundLabel("direct"), "直连");
  assert.equal(outboundLabel("block"), "阻断");
  assert.equal(outboundLabel("proxy"), "代理");
  assert.equal(outboundTagClass("direct"), "route-tag is-direct");
  assert.equal(outboundTagClass("proxy"), "route-tag is-proxy");
  assert.equal(formatBytes(1536), "1.5 KB");
  assert.equal(freshGroup().members[0], "DIRECT");
  assert.equal(freshNode().protocol, "vless");
  const draft = ruleDraft();
  assert.equal(draft.outbound, "direct");
  assert.equal(draft.domainsText, "");
});

test("delay helpers map sources to styles and labels", () => {
  assert.equal(protocolLabel("shadowsocks"), "SS");
  assert.equal(protocolLabel("hysteria2"), "HY2");
  assert.equal(protocolLabel("trojan"), "TROJAN");
  assert.equal(networkLabel("tcp"), "RAW");
  assert.equal(networkLabel("ws"), "WS");
  assert.equal(securityLabel("none"), "无加密流");
  assert.equal(securityLabel("reality"), "REALITY");
  assert.equal(sysProxyLabel(3), "PAC");

  const cached = getDelayView({ delay: 180 } as NodeInfo);
  assert.deepEqual(cached, { delay: 180, ok: true, source: "cached" });
  assert.equal(delayLabel(cached), "180 ms");
  assert.equal(delayClass(cached), "is-good");

  const liveFail = getDelayView({ delay: 180 } as NodeInfo, { ok: false, delay: 0, error: "timeout" });
  assert.equal(liveFail.source, "failed");
  assert.equal(delayLabel(liveFail), "失败");
  assert.equal(delayClass(liveFail), "is-error");

  const idle = getDelayView({ delay: 0 } as NodeInfo);
  assert.equal(idle.source, "idle");
  assert.equal(delayLabel(idle), "未测");
  assert.equal(delayClass(idle), "is-idle");
  assert.equal(delayClass({ delay: 300, ok: true, source: "live" }), "is-mid");
  assert.equal(delayClass({ delay: 520, ok: true, source: "live" }), "is-slow");
});

function conn(
  id: string,
  host: string,
  process: string,
  rule: string,
  chains: string[],
  upload: number,
  download: number,
): ConnectionInfo {
  return {
    id,
    host,
    destination: "",
    port: 443,
    network: "tcp",
    process,
    chains,
    rule,
    rulePayload: "",
    upload,
    download,
    start: "",
  };
}

test("connection filters and app traffic aggregation work together", () => {
  const chrome = "C:\\Apps\\chrome.exe";
  const conns = [
    conn("1", "a.com", chrome, "DomainSuffix", ["proxy", "auto"], 100, 300),
    conn("2", "b.com", "C:\\Apps\\Code.exe", "Match", ["DIRECT"], 50, 150),
    conn("3", "c.com", chrome, "Match", ["proxy"], 20, 80),
    conn("4", "d.com", "", "", [], 10, 10),
  ];
  assert.equal(processLabel(chrome), "chrome.exe");
  assert.equal(processLabel(""), "未知进程");

  const ranks = buildAppTrafficRanks(conns);
  assert.deepEqual(
    ranks.map((rank) => [rank.label, rank.total, rank.count]),
    [
      ["chrome.exe", 500, 2],
      ["Code.exe", 200, 1],
      ["未知进程", 20, 1],
    ],
  );

  const ids = (filters: { keyword: string; process: string; rule: string; chain: string }) =>
    filterConnections(conns, filters).map((item) => item.id);
  assert.deepEqual(ids({ keyword: "", process: chrome, rule: "all", chain: "all" }), ["1", "3"]);
  assert.deepEqual(ids({ keyword: "B.COM", process: "all", rule: "all", chain: "all" }), ["2"]);
  assert.deepEqual(ids({ keyword: "", process: "all", rule: "Match", chain: "all" }), ["2", "3"]);
  assert.deepEqual(ids({ keyword: "", process: "all", rule: "all", chain: "proxy" }), ["1", "3"]);
  assert.deepEqual(ids({ keyword: "chrome", process: chrome, rule: "Match", chain: "proxy" }), ["3"]);

  const options = connectionFilterOptions(conns);
  assert.equal(options.processes.length, 2);
  assert.deepEqual(options.rules, ["DomainSuffix", "Match"]);
  assert.deepEqual(options.chains, ["auto", "DIRECT", "proxy"]);
});

test("guard helpers describe phases, events and durations", () => {
  assert.deepEqual(
    ["healthy", "degraded", "cooldown", "switching", "paused", "waiting", "disabled", "unknown"].map(
      (phase) => guardPhaseMeta(phase).tone,
    ),
    ["ok", "err", "warn", "info", "warn", "info", "idle", "idle"],
  );
  assert.equal(guardPhaseMeta("healthy").label, "运行中 · 节点健康");
  assert.equal(guardPhaseMeta("disabled").label, "已关闭");
  assert.equal(guardEventMeta("switch").tone, "ok");
  assert.equal(guardEventMeta("fail").label, "探测失败");
  assert.equal(guardEventMeta("recover").tone, "ok");
  assert.equal(guardEventMeta("no_candidate").tone, "warn");

  assert.equal(formatGuardDuration(0), "0 秒");
  assert.equal(formatGuardDuration(45), "45 秒");
  assert.equal(formatGuardDuration(65), "1 分 05 秒");
  assert.equal(formatGuardDuration(300), "5 分钟");
  assert.equal(formatGuardDuration(3660), "1 小时 01 分");
  assert.equal(formatGuardDuration(-5), "0 秒");

  assert.equal(formatGuardAgo(0, 1000), "—");
  assert.equal(formatGuardAgo(997, 1000), "刚刚");
  assert.equal(formatGuardAgo(940, 1000), "1 分钟前");
  assert.equal(formatGuardAgo(1000 - 7200, 1000), "2 小时前");

  assert.equal(guardAvailabilityPct(0, 0), null);
  assert.equal(guardAvailabilityPct(86, 2), 97.7);
  assert.equal(guardAvailabilityPct(4, 4), 0);
});

test("guard probe URL validation and ordered backup selection", () => {
  assert.equal(validateGuardProbeUrl(""), "探测网址不能为空");
  assert.equal(validateGuardProbeUrl("https://www.gstatic.com/generate_204"), null);
  assert.equal(validateGuardProbeUrl("http://127.0.0.1:8080/health"), null);
  assert.match(validateGuardProbeUrl("ftp://example.com/probe") ?? "", /http/);
  assert.equal(validateGuardProbeUrl("not a url"), "探测网址格式无效");

  const nodes = Array.from({ length: 12 }, (_, index) => ({ id: `n${index}` }));
  const selected = new Set(nodes.map((node) => node.id));
  assert.deepEqual(
    orderedBackupIds(nodes, selected),
    ["n0", "n1", "n2", "n3", "n4", "n5", "n6", "n7"],
  );
  assert.deepEqual(orderedBackupIds(nodes, new Set(["n9", "n2"])), ["n2", "n9"]);
  assert.equal(
    guardEventActor({ nodeName: "HK-01", targetName: "JP-01", message: "switch" }),
    "HK-01 → JP-01",
  );
  assert.equal(guardEventActor({ nodeName: "", targetName: "", message: "已开启健康守护" }), "已开启健康守护");
});

test("node view preferences parse safely and clamp values", () => {
  assert.deepEqual(parseNodePrefs(null), {
    grouped: true,
    sortBy: "default",
    collapsedGroups: [],
    delayConcurrency: 3,
    layout: "cards",
  });
  assert.deepEqual(parseNodePrefs("{bad json"), parseNodePrefs(null));
  assert.deepEqual(parseNodePrefs("[]"), parseNodePrefs(null));
  assert.deepEqual(
    parseNodePrefs(
      JSON.stringify({
        grouped: false,
        sortBy: "delay-asc",
        collapsedGroups: ["us", " us ", "", 3, "jp", "us"],
        delayConcurrency: 99,
        layout: "compact",
      }),
    ),
    {
      grouped: false,
      sortBy: "delay-asc",
      collapsedGroups: ["us", "jp"],
      delayConcurrency: 8,
      layout: "compact",
    },
  );
  assert.equal(parseNodePrefs(JSON.stringify({ sortBy: "unknown" })).sortBy, "default");
  assert.equal(parseNodePrefs(JSON.stringify({ delayConcurrency: 0 })).delayConcurrency, 1);
  assert.equal(parseNodePrefs(JSON.stringify({ delayConcurrency: "9" })).delayConcurrency, 3);
  assert.equal(parseNodePrefs(JSON.stringify({ layout: "table" })).layout, "cards");
});

test("theme preference supports dark, light and follow-system states", () => {
  assert.equal(isThemePref("system"), true);
  assert.equal(isThemePref("auto"), false);
  assert.equal(parseThemePref("light", "dark"), "light");
  assert.equal(parseThemePref(null, "dark"), "dark");
  assert.equal(parseThemePref("invalid", "light"), "light");
  assert.equal(parseThemePref(null, null), "system");
  assert.equal(resolveTheme("system", true), "dark");
  assert.equal(resolveTheme("system", false), "light");
  assert.equal(resolveTheme("light", true), "light");
  assert.equal(nextThemePref("dark"), "light");
  assert.equal(nextThemePref("light"), "system");
  assert.equal(nextThemePref("system"), "dark");
  assert.equal(themePrefLabel("system"), "跟随系统");
});

test("url batch preferences validate and clamp values", () => {
  assert.deepEqual(parseUrlBatchPrefs(null), { concurrency: 3, timeoutSec: 10, retries: 0 });
  assert.deepEqual(parseUrlBatchPrefs("null"), { concurrency: 3, timeoutSec: 10, retries: 0 });
  assert.deepEqual(
    parseUrlBatchPrefs(JSON.stringify({ concurrency: 20, timeoutSec: 1, retries: 9 })),
    { concurrency: 8, timeoutSec: 3, retries: 3 },
  );
  assert.deepEqual(
    parseUrlBatchPrefs(JSON.stringify({ concurrency: 0, timeoutSec: 60, retries: -2 })),
    { concurrency: 1, timeoutSec: 30, retries: 0 },
  );
});

test("node query syntax parses filters and combines with saved views", () => {
  const parsed = parseNodeQuery("JP delay<=150 proto:vless group:us fav:1 port:443 addr:example");
  assert.equal(parsed.delayMax, 150);
  assert.equal(parsed.delayMin, null);
  assert.equal(parsed.protocol, "vless");
  assert.equal(parsed.group, "us");
  assert.equal(parsed.favoriteOnly, true);
  assert.equal(parsed.port, 443);
  assert.equal(parsed.address, "example");
  assert.deepEqual(parsed.terms, ["jp"]);

  const nodes = [
    {
      id: "a",
      tag: "JP-Tokyo",
      protocol: "vless",
      address: "jp.example.com",
      port: 443,
      sni: "",
      transportHost: "",
      subid: "us",
      delay: 120,
    },
    {
      id: "b",
      tag: "US-LA",
      protocol: "trojan",
      address: "us.example.com",
      port: 8443,
      sni: "",
      transportHost: "",
      subid: "us",
      delay: 80,
    },
    {
      id: "c",
      tag: "JP-Osaka",
      protocol: "vless",
      address: "osaka.example.com",
      port: 443,
      sni: "",
      transportHost: "",
      subid: "jp",
      delay: 260,
    },
  ] as NodeInfo[];
  const groups: NodeGroupInfo[] = [
    { id: "us", name: "US" },
    { id: "jp", name: "JP" },
  ];
  const measured: Record<string, DelayResult> = {};
  const filtered = filterAndSortNodes(nodes, {
    query: "delay<=150 proto:vless group:us fav:1",
    protocol: "all",
    favoritesOnly: false,
    favorites: new Set(["a"]),
    measured,
    nodeGroups: groups,
    sortBy: "delay-asc",
  });
  assert.deepEqual(filtered.map((item) => item.id), ["a"]);
  const sorted = filterAndSortNodes(nodes, {
    query: "",
    protocol: "all",
    favoritesOnly: false,
    favorites: new Set(),
    measured,
    nodeGroups: groups,
    sortBy: "delay-asc",
  });
  assert.deepEqual(sorted.map((item) => item.id), ["b", "a", "c"]);

  const raw = JSON.stringify([
    { id: "v1", name: "低延迟", query: "delay<150", protocol: "all", favoritesOnly: false, sortBy: "delay-asc", createdAt: 1 },
    { id: "v2", name: "重复", query: "delay<150", protocol: "all", favoritesOnly: false, sortBy: "delay-asc", createdAt: 2 },
    { id: "v3", name: "坏数据", query: 3, protocol: "all", favoritesOnly: false, sortBy: "name" },
  ]);
  const views = parseSavedNodeViews(raw);
  assert.deepEqual(views.map((view) => view.id), ["v1"]);
  const next = upsertSavedNodeView(views, {
    query: "delay<150",
    protocol: "all",
    favoritesOnly: false,
    sortBy: "delay-asc",
  }, 99);
  assert.equal(next.length, 1);
  assert.equal(next[0].id, "v1");
  const added = upsertSavedNodeView(views, {
    query: "proto:vless",
    protocol: "all",
    favoritesOnly: true,
    sortBy: "name",
  }, 100);
  assert.equal(added.length, 2);
  assert.match(added[0].name, /proto:vless/);
});

test("connection grouping aggregates by domain, process and chain", () => {
  const conns = [
    conn("1", "a.com", "C:\\Apps\\chrome.exe", "Match", ["proxy", "auto"], 100, 300),
    conn("2", "a.com", "C:\\Apps\\chrome.exe", "Match", ["proxy"], 50, 100),
    conn("3", "b.com", "C:\\Apps\\Code.exe", "Match", ["DIRECT"], 20, 30),
  ];
  const byDomain = groupConnections(conns, "domain");
  assert.deepEqual(
    byDomain.map((group) => [group.label, group.count, group.upload, group.download]),
    [
      ["a.com", 2, 150, 400],
      ["b.com", 1, 20, 30],
    ],
  );
  const byProcess = groupConnections(conns, "process");
  assert.equal(byProcess[0].label, "chrome.exe");
  assert.equal(byProcess[0].count, 2);
  const byChain = groupConnections(conns, "chain");
  assert.equal(byChain[0].label, "proxy → auto");
  const info = formatConnectionInfo(conns[0]);
  assert.match(info, /目标：a\.com:443/);
  assert.match(info, /规则：Match/);
  assert.deepEqual(groupConnections(conns, "none"), []);
});

function historyBucket(ts: number, samples: number, available: number, downBps = 1000) {
  return { ts, upBps: 200, downBps, samples, available };
}

function latencyBucket(ts: number, samples: number, ok: number, avgMs = 100) {
  return { ts, avgMs, minMs: avgMs - 10, maxMs: avgMs + 10, samples, ok, fail: samples - ok };
}

test("history insights build CSV, availability timeline and fault windows", () => {
  const base = {
    enabled: true,
    retentionDays: 7,
    window: "24h",
    windowSecs: 86400,
    bucketSecs: 1800,
    generatedAt: 1_700_000_000,
    trafficSamples: 6,
    trafficAvailable: 3,
    trafficAvailabilityPct: 50,
    upBytes: 1024 * 1024,
    downBytes: 4 * 1024 * 1024,
    latestUpBps: 200,
    latestDownBps: 1000,
    latestSampleAt: 1_700_000_000,
    latencySamples: 4,
    latencyOk: 2,
    latencyFail: 2,
    latencyAvailabilityPct: 50,
    latencyAvgMs: 100,
    latencyMinMs: 80,
    latencyMaxMs: 130,
    trafficSeries: [
      historyBucket(1000, 10, 10),
      historyBucket(2800, 10, 0),
      historyBucket(4600, 10, 0),
      historyBucket(6400, 10, 3),
    ],
    latencySeries: [
      latencyBucket(1000, 2, 2),
      latencyBucket(2800, 2, 1),
      latencyBucket(4600, 2, 0),
      latencyBucket(6400, 2, 1, 140),
    ],
    nodes: [],
  } as unknown as HistoryStats;
  const csv = buildHistoryCsv(base);
  const lines = csv.split("\r\n");
  assert.equal(lines.length, 5);
  assert.match(lines[0], /^time,traffic_down_bps/);
  assert.match(lines[1], /,1000,200,10,10,100,90,110,2,2,0$/);

  const timeline = buildAvailabilityTimeline(base);
  assert.deepEqual(timeline.map((point) => point.tone), ["ok", "bad", "bad", "bad"]);
  assert.equal(timeline[0].pct, 100);

  const faults = buildFaultWindows(base, "JP-Tokyo");
  assert.equal(faults.length, 2);
  assert.ok(faults.some((fault) => fault.kind === "traffic" && fault.severity === "degraded"));
  assert.ok(faults.some((fault) => fault.kind === "latency"));
  const text = buildHistoryReportText(base, "24 小时", "JP-Tokyo");
  assert.match(text, /异常时段：共 2 段/);
  assert.match(text, /核心可用率：50\.0%/);
});

test("guard maintenance window and rollback helpers are described", () => {
  assert.equal(guardPhaseMeta("maintenance").tone, "warn");
  assert.equal(guardPhaseMeta("maintenance").label, "维护窗口");
  assert.equal(guardEventMeta("maintenance").tone, "warn");
  assert.equal(guardEventMeta("maintenance_end").label, "结束维护");
  assert.equal(guardEventMeta("rollback").tone, "ok");
  assert.equal(guardEventMeta("rollback_failed").tone, "err");
});

test("virtual grid column count and visible row range stay bounded", () => {
  assert.equal(computeGridColumns(0), 1);
  assert.equal(computeGridColumns(320), 1);
  assert.equal(computeGridColumns(500), 1);
  assert.equal(computeGridColumns(560), 2);
  assert.equal(computeGridColumns(844), 3);
  assert.equal(computeGridColumns(1120), 4);

  const offsets = [0, 200, 400, 600];
  assert.deepEqual(sliceVirtualRowIndices(offsets, -50, 150), { start: 0, end: 1 });
  assert.deepEqual(sliceVirtualRowIndices(offsets, 250, 450), { start: 1, end: 3 });
  assert.deepEqual(sliceVirtualRowIndices(offsets, 500, 550), { start: 2, end: 3 });
  assert.deepEqual(sliceVirtualRowIndices(offsets, 700, 900), { start: 3, end: 3 });
  assert.deepEqual(sliceVirtualRowIndices([], 0, 500), { start: 0, end: 0 });
});
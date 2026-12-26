export interface NodeInfo {
  id: string;
  tag: string;
  protocol: string;
  address: string;
  port: number;
  network: string;
  security: string;
  sni: string;
  flow: string;
  encryption: string;
  fingerprint: string;
  shortId: string;
  transportHost: string;
  transportPath: string;
  delay: number;
  speed: number;
  message: string;
  subid: string;
  configType: number;
  active: boolean;
}

export interface NodeGroupInfo {
  id: string;
  name: string;
}

export interface Dashboard {
  configPath: string;
  dbPath: string;
  nodes: NodeInfo[];
  nodeGroups: NodeGroupInfo[];
  activeId: string;
  activeName: string;
  activeProtocol: string;
  activeEndpoint: string;
  activeDelay: number;
  proxyPort: number;
  proxyListening: boolean;
  tunConfigured: boolean;
  tunActive: boolean;
  sysProxyType: number;
  routingName: string;
  v2raynRunning: boolean;
  runtimeMatches: boolean;
  runtimePort: number;
  runtimeAddress: string;
  warnings: string[];
  refreshedAt: number;
}

export interface DelayResult {
  nodeId: string;
  delay: number;
  ok: boolean;
  error?: string | null;
  testedAt: number;
}

export interface DelayPoint {
  /** Unix 秒级时间戳 */
  t: number;
  /** 延迟毫秒；失败时为 -1 */
  delay: number;
  ok: boolean;
}

export interface UrlProbeResult {
  nodeId: string;
  url: string;
  ok: boolean;
  status: number;
  latencyMs: number;
  ttfbMs: number;
  finalUrl?: string;
  remoteIp?: string;
  redirects?: number;
  sizeBytes?: number;
  dnsMs?: number;
  tcpMs?: number;
  tlsMs?: number;
  waitMs?: number;
  attempts?: number;
  error?: string | null;
  testedAt: number;
}

export type UrlBatchScope = "all" | "filtered" | "favorites";

export interface UrlBatchConfig {
  scope: UrlBatchScope;
  concurrency: number;
  timeoutSec: number;
  retries: number;
}

export interface UrlBatchRequest {
  url: string;
  nodeIds: string[];
  config: UrlBatchConfig;
}

export interface UrlBatchState {
  url: string;
  nodeIds: string[];
  config: UrlBatchConfig;
  running: boolean;
  stopping: boolean;
  done: number;
  total: number;
  startedAt: number;
  results: Record<string, UrlProbeResult>;
}

export type DelaySource = "cached" | "live" | "failed" | "idle";

export interface DelayView {
  delay: number;
  ok: boolean;
  source: DelaySource;
  error?: string;
}

export type SortKey = "default" | "delay-asc" | "delay-desc" | "name" | "port";

export interface DiagnosticCheck {
  id: string;
  title: string;
  status: "ok" | "warn" | "error" | "info";
  detail: string;
  hint?: string | null;
}

export interface DiagnosticsReport {
  generatedAt: number;
  okCount: number;
  warnCount: number;
  errorCount: number;
  infoCount: number;
  checks: DiagnosticCheck[];
}

export interface RoutingRuleInfo {
  id: string;
  outboundTag: string;
  enabled: boolean;
  remarks: string;
  domains: string[];
  ips: string[];
  ports: string;
  network: string;
  processes: string[];
  managed: boolean;
}

export interface RoutingRulePatch {
  remarks: string;
  outboundTag: string;
  enabled: boolean;
  domains: string[];
  ips: string[];
  ports: string;
  network: string;
  processes: string[];
}

export interface RouteRuleIssue {
  kind: "duplicate" | "conflict" | "unreachable" | string;
  severity: "info" | "warn" | string;
  ruleIndex: number;
  relatedIndex: number | null;
  message: string;
}

export interface RoutingView {
  routingId: string;
  routingName: string;
  ruleNum: number;
  rules: RoutingRuleInfo[];
  issues: RouteRuleIssue[];
  refreshedAt: number;
}

export interface RouteMatchResult {
  target: string;
  host: string;
  kind: string;
  port: number | null;
  network: string;
  process: string;
  outboundTag: string;
  defaultOutbound: string;
  usedDefault: boolean;
  matchedRuleIndex: number | null;
  matchedRuleId: string;
  matchedRemarks: string;
  matchedOn: string[];
  summary: string;
  evaluatedRules: number;
  skippedRules: number;
}

export interface ConnectionInfo {
  id: string;
  host: string;
  destination: string;
  port: number;
  network: string;
  process: string;
  chains: string[];
  rule: string;
  rulePayload: string;
  upload: number;
  download: number;
  start: string;
}

export interface TrafficSnapshot {
  available: boolean;
  apiPort: number;
  upBps: number;
  downBps: number;
  totalConnections: number;
  connections: ConnectionInfo[];
  sampledAt: number;
  error?: string | null;
}

export interface LogSnapshot {
  fileName: string;
  filePath: string;
  size: number;
  updatedAt: number;
  lines: string[];
}

export type PanelKind = "diagnostics" | "routing" | "connections" | "logs" | "standalone" | "backups" | "history" | "guard";

export interface GuardSettings {
  enabled: boolean;
  intervalSecs: number;
  failureThreshold: number;
  cooldownSecs: number;
  probeUrl: string;
  timeoutSecs: number;
  backupNodeIds: string[];
}

export interface GuardRuntime {
  activeNodeId: string;
  activeNodeName: string;
  lastCheckedAt: number;
  lastOkAt: number;
  lastDelayMs: number;
  lastStatus: number;
  lastError: string;
  consecutiveFailures: number;
  checksTotal: number;
  checksFailed: number;
  switchesTotal: number;
  cooldownUntil: number;
  lastSwitchAt: number;
  lastSwitchFrom: string;
  lastSwitchFromId: string;
  lastSwitchTo: string;
  lastResult: string;
  lastMessage: string;
  switching: boolean;
}

export interface GuardEvent {
  id: string;
  ts: number;
  kind: string;
  nodeId: string;
  nodeName: string;
  targetId: string;
  targetName: string;
  ok: boolean;
  latencyMs: number;
  message: string;
}

export interface GuardView {
  settings: GuardSettings;
  runtime: GuardRuntime;
  events: GuardEvent[];
  activeNodeId: string;
  activeNodeName: string;
  now: number;
  cooldownRemainingSecs: number;
  maintenanceUntil: number;
  maintenanceRemainingSecs: number;
  phase: string;
  v2raynRunning: boolean;
  proxyPort: number;
  proxyListening: boolean;
  warnings: string[];
}

export interface StandaloneNode {
  id: string;
  remarks: string;
  protocol: string;
  address: string;
  port: number;
  secret: string;
  network: string;
  security: string;
  sni: string;
  flow: string;
  encryption: string;
  vmessSecurity: string;
  ssMethod: string;
  alterId: number;
  fingerprint: string;
  publicKey: string;
  shortId: string;
  spiderX: string;
  mldsa65Verify: string;
  transportHost: string;
  transportPath: string;
  allowInsecure: boolean;
  alpn: string;
  echConfigList: string;
  verifyPeerCertByName: string;
  headerType: string;
  obfsType: string;
  obfsPassword: string;
  tuicPassword: string;
  subId: string;
  sortOrder: number;
}

export interface StandaloneSubscription {
  id: string;
  remarks: string;
  url: string;
  enabled: boolean;
  viaProxy: boolean;
  autoUpdateIntervalHours: number;
  updateMode: "nodes" | "full" | string;
  updatedAt: number;
  lastError: string;
  nodeCount: number;
}

export interface StandaloneRule {
  id: string;
  remarks: string;
  outbound: "direct" | "proxy" | "block" | string;
  groupId?: string;
  enabled: boolean;
  domains: string[];
  ips: string[];
  ports: string;
  networks: string[];
  processes: string[];
  source?: string;
}

export interface StandaloneProxyGroup {
  id: string;
  name: string;
  kind: string;
  members: string[];
  url: string;
  interval: number;
  tolerance: number;
  strategy: string;
  lazy: boolean;
  source?: string;
}

export interface StandaloneRuleProvider {
  id: string;
  name: string;
  kind: string;
  behavior: string;
  format: string;
  url: string;
  path: string;
  interval: number;
  proxy: string;
  enabled: boolean;
  updatedAt: number;
  lastError: string;
  source?: string;
}

export interface StandaloneImportResult {
  view: StandaloneView;
  nodesAdded: number;
  groupsAdded: number;
  rulesAdded: number;
  providersAdded: number;
  skippedProxies: number;
  warnings: string[];
}

export interface ClashGroupMember {
  name: string;
  kind: string;
  delay: number;
  selected: boolean;
}

export interface ClashGroupView {
  name: string;
  kind: string;
  now: string;
  members: ClashGroupMember[];
}

export interface ClashStatus {
  available: boolean;
  apiPort: number;
  mode: string;
  groups: ClashGroupView[];
  message: string;
}

export interface StandaloneDnsSettings {
  directDns: string;
  remoteDns: string;
  bootstrapDns: string;
  fakeIp: boolean;
}

export interface StandaloneTunSettings {
  enabled: boolean;
  autoRoute: boolean;
  strictRoute: boolean;
  stack: string;
  mtu: number;
  interfaceName: string;
  address: string;
  ipv6: boolean;
}

export interface StandaloneInboundSettings {
  proxyPort: number;
  clashPort: number;
  allowLan: boolean;
}

export interface StandaloneRuntimeView {
  running: boolean;
  pid?: number | null;
  core: string;
  profile: string;
  startedAt: number;
  proxyPort: number;
  proxyListening: boolean;
  clashListening: boolean;
  tunActive: boolean;
  configDirty: boolean;
  configPath: string;
  logPath: string;
  message: string;
}

export interface CoreCapabilities {
  groups: boolean;
  groupKinds: string[];
  ruleProviders: boolean;
  tun: boolean;
  takeover: boolean;
  modeSwitch: boolean;
  protocols: string[];
}

export interface RuntimeConnection {
  id: string;
  host: string;
  destination: string;
  network: string;
  rule: string;
  rulePayload: string;
  chains: string[];
  upload: number;
  download: number;
  start: string;
}

export interface RuntimeSnapshot {
  available: boolean;
  apiPort: number;
  mode: string;
  uploadTotal: number;
  downloadTotal: number;
  connections: RuntimeConnection[];
  logTail: string;
  message: string;
}

export interface StoreBackupEntry {
  name: string;
  path: string;
  size: number;
  modifiedAt: number;
}

export interface BackupEntry {
  id: string;
  scope: "main" | "standalone" | string;
  kind: "database" | "config" | "store" | "takeover" | string;
  fileName: string;
  targetName: string;
  path: string;
  currentPath: string;
  size: number;
  modifiedAt: number;
  currentExists: boolean;
  currentSize: number;
  currentModifiedAt: number;
  restorable: boolean;
  unavailableReason?: string | null;
}

export interface BackupCenterView {
  entries: BackupEntry[];
  mainDir: string;
  standaloneDir: string;
  standaloneProfile: string;
  generatedAt: number;
}

export interface BackupDiffLine {
  kind: "add" | "remove" | "change" | "info" | string;
  text: string;
}

export interface BackupTableDiff {
  table: string;
  currentRows: number;
  backupRows: number;
  delta: number;
  contentChanged: boolean;
  status: "same" | "changed" | "added" | "removed" | string;
}

export interface BackupDiff {
  entryId: string;
  targetName: string;
  mode: "json" | "sqlite" | "binary" | "snapshot" | string;
  identical: boolean;
  summary: string;
  currentExists: boolean;
  backupSize: number;
  currentSize: number;
  backupModifiedAt: number;
  currentModifiedAt: number;
  lines: BackupDiffLine[];
  tables: BackupTableDiff[];
  truncated: boolean;
}

export interface BackupRestoreResult {
  entryId: string;
  scope: string;
  targetName: string;
  message: string;
  safetyBackup?: string | null;
  restartedV2rayn: boolean;
  restoredAt: number;
}

export interface HistorySettingsView {
  enabled: boolean;
  retentionDays: number;
  dbPath: string;
  dbSizeBytes: number;
  totalLatencySamples: number;
  totalTrafficSamples: number;
  oldestTs: number;
  newestTs: number;
  sampleIntervalSecs: number;
}

export interface HistoryLatencyNode {
  nodeId: string;
  nodeName: string;
  samples: number;
  ok: number;
  availablePct: number;
  avgMs: number;
  lastAt: number;
}

export interface HistoryTrafficBucket {
  ts: number;
  upBps: number;
  downBps: number;
  samples: number;
  available: number;
}

export interface HistoryLatencyBucket {
  ts: number;
  avgMs: number;
  minMs: number;
  maxMs: number;
  samples: number;
  ok: number;
  fail: number;
}

export interface HistoryStats {
  enabled: boolean;
  retentionDays: number;
  window: "24h" | "7d" | string;
  windowSecs: number;
  bucketSecs: number;
  generatedAt: number;
  trafficSamples: number;
  trafficAvailable: number;
  trafficAvailabilityPct: number;
  upBytes: number;
  downBytes: number;
  latestUpBps: number;
  latestDownBps: number;
  latestSampleAt: number;
  latencySamples: number;
  latencyOk: number;
  latencyFail: number;
  latencyAvailabilityPct: number;
  latencyAvgMs: number;
  latencyMinMs: number;
  latencyMaxMs: number;
  trafficSeries: HistoryTrafficBucket[];
  latencySeries: HistoryLatencyBucket[];
  nodes: HistoryLatencyNode[];
}

export interface RuntimeSourceRecord {
  id: string;
  version: string;
  asset: string;
  sha256: string;
  url: string;
  installedAt: number;
  verification?: string;
}

export interface RuntimeSourceView {
  id: string;
  name: string;
  version: string;
  core: string;
  asset: string;
  url: string;
  sha256: string;
  exe: string;
  license: string;
  project: string;
  installed: boolean;
  executablePath: string;
  installedVersion: string;
  installedSha256: string;
  installedRecord?: RuntimeSourceRecord | null;
  installedVerification: string;
  matchesManifestVersion: boolean;
  bundledAvailable: boolean;
  backupAvailable: boolean;
  backupVersion: string;
  backupPath: string;
  backupCount: number;
}

export interface RuntimeUpdateView {
  id: string;
  name: string;
  manifestVersion: string;
  installedVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  verified: boolean;
  verificationMethod: string;
  sha256: string;
  assetName: string;
  downloadUrl: string;
  releaseUrl: string;
  publishedAt: string;
  notes: string;
  checkedAt: number;
  error: string;
}

export interface RuntimeUpdateCheckView {
  checkedAt: number;
  fromCache: boolean;
  sources: RuntimeUpdateView[];
}

export interface StandaloneAssets {
  singBox: boolean;
  xray: boolean;
  mihomo: boolean;
  clashMmdb: boolean;
  wintun: boolean;
  geoData: boolean;
  rulesets: number;
}

export interface AppUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  available: boolean;
  releaseUrl: string;
  assetName: string;
  installUrl: string;
  sha256: string;
  publishedAt: string;
  notes: string;
  kind: string;
  checkedAt: number;
}

export interface StandaloneNativeProfile {
  id: string;
  name: string;
  core: string;
  sourcePath: string;
  fileName: string;
  format: string;
  importedAt: number;
  proxyPort: number;
  clashPort: number;
  tun: boolean;
  sizeBytes: number;
  sha256: string;
}

export interface StandaloneView {
  initialized: boolean;
  storePath: string;
  dataDir: string;
  importedFrom: string;
  importedAt: number;
  updatedAt: number;
  core: string;
  mode: string;
  isAdmin: boolean;
  capabilities: CoreCapabilities;
  profile: string;
  coreInstalled: boolean;
  corePath: string;
  coreVersion: string;
  activeNodeId: string;
  activeNodeName: string;
  activeNodeEndpoint: string;
  nodes: StandaloneNode[];
  subscriptions: StandaloneSubscription[];
  proxyGroups: StandaloneProxyGroup[];
  ruleProviders: StandaloneRuleProvider[];
  nativeProfiles: StandaloneNativeProfile[];
  configSource: string;
  activeNativeProfileId: string;
  rules: StandaloneRule[];
  routingRuleCount: number;
  finalOutbound: string;
  domainStrategy: string;
  dns: StandaloneDnsSettings;
  tun: StandaloneTunSettings;
  inbound: StandaloneInboundSettings;
  systemProxy: boolean;
  proxyPort: number;
  clashPort: number;
  runtime: StandaloneRuntimeView;
  runtimeSources: RuntimeSourceView[];
  configOk?: boolean | null;
  configMessage: string;
  assets: StandaloneAssets;
  warnings: string[];
}

export interface StandaloneCheckResult {
  ok: boolean;
  core: string;
  message: string;
  configPath: string;
  warnings: string[];
}

export interface StandaloneDelayResult {
  nodeId: string;
  delay: number;
  ok: boolean;
  error?: string | null;
  testedAt: number;
}

export interface RouteDiagnosis {
  target: string;
  kind: string;
  outbound: string;
  matchedRuleId: string;
  matchedRemarks: string;
  matchedReason: string;
  summary: string;
  evaluatedRules: number;
  skippedRules: number;
}

export interface ExitIpResult {
  ok: boolean;
  ip: string;
  latencyMs: number;
  proxyPort: number;
  error?: string | null;
  checkedAt: number;
}

export interface ConnectivityResult {
  ok: boolean;
  status: number;
  latencyMs: number;
  detail: string;
  proxyPort: number;
}
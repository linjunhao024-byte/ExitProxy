import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { confirm, open } from "@tauri-apps/plugin-dialog";
import type {
  ClashGroupView,
  ClashStatus,
  ConnectivityResult,
  ExitIpResult,
  RouteDiagnosis,
  RuntimeSnapshot,
  StandaloneCheckResult,
  StandaloneDelayResult,
  StandaloneImportResult,
  StandaloneNode,
  StandaloneProxyGroup,
  StandaloneRule,
  StandaloneRuleProvider,
  StandaloneSubscription,
  StandaloneView,
  StoreBackupEntry,
  RuntimeSourceView,
  RuntimeUpdateCheckView,
  RuntimeUpdateView,
} from "../../types";
import {
  settingsFromView,
  splitLines,
  splitList,
  testableClashMembers,
  type RuleDraft,
  type SettingsDraft,
  type Tab,
} from "./helpers";

export interface StandalonePanelProps {
  configPath: string;
  onClose: () => void;
  onToast: (message: string) => void;
}

export function useStandaloneController({ configPath, onToast }: StandalonePanelProps) {
  const [view, setView] = useState<StandaloneView | null>(null);
  const [tab, setTab] = useState<Tab>("overview");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [importPath, setImportPath] = useState(configPath);
  const [settings, setSettings] = useState<SettingsDraft | null>(null);
  const [nodeForm, setNodeForm] = useState<StandaloneNode | null>(null);
  const [subForm, setSubForm] = useState<StandaloneSubscription | null>(null);
  const [ruleForm, setRuleForm] = useState<RuleDraft | null>(null);
  const [testingNodeId, setTestingNodeId] = useState<string | null>(null);
  const [measured, setMeasured] = useState<Record<string, StandaloneDelayResult>>({});
  const [diagTarget, setDiagTarget] = useState("https://client.falixnodes.net/create");
  const [diagResult, setDiagResult] = useState<RouteDiagnosis | null>(null);
  const [exitIp, setExitIp] = useState<ExitIpResult | null>(null);
  const [connectivity, setConnectivity] = useState<ConnectivityResult | null>(null);
  const [checkResult, setCheckResult] = useState<StandaloneCheckResult | null>(null);
  const [groupForm, setGroupForm] = useState<StandaloneProxyGroup | null>(null);
  const [providerForm, setProviderForm] = useState<StandaloneRuleProvider | null>(null);
  const [clashStatus, setClashStatus] = useState<ClashStatus | null>(null);
  const [clashBusy, setClashBusy] = useState<string | null>(null);
  const [clashDelays, setClashDelays] = useState<Record<string, number>>({});
  const [clashGroupProgress, setClashGroupProgress] = useState<{ group: string; done: number; total: number; failed: number } | null>(null);
  const [clashGroupSummary, setClashGroupSummary] = useState<Record<string, { ok: number; failed: number }>>({});
  const clashBatchRef = useRef(false);
  const [importResult, setImportResult] = useState<StandaloneImportResult | null>(null);
  const [exportPath, setExportPath] = useState("");
  const [snapshot, setSnapshot] = useState<RuntimeSnapshot | null>(null);
  const [runtimeRates, setRuntimeRates] = useState({ up: 0, down: 0 });
  const lastSnapRef = useRef<{ t: number; up: number; down: number } | null>(null);
  const [modeBusy, setModeBusy] = useState(false);
  const [backups, setBackups] = useState<StoreBackupEntry[]>([]);
  const [backupsBusy, setBackupsBusy] = useState(false);
  const [runtimeMirrorUrl, setRuntimeMirrorUrlState] = useState(() => {
    try { return window.localStorage.getItem("gatedock-runtime-mirror") || ""; } catch { return ""; }
  });
  const [runtimeUpdates, setRuntimeUpdates] = useState<RuntimeUpdateCheckView | null>(null);
  const [runtimeUpdateChecking, setRuntimeUpdateChecking] = useState(false);

  function setRuntimeMirrorUrl(value: string) {
    setRuntimeMirrorUrlState(value);
    try {
      if (value.trim()) window.localStorage.setItem("gatedock-runtime-mirror", value.trim());
      else window.localStorage.removeItem("gatedock-runtime-mirror");
    } catch {
      // localStorage may be unavailable in restricted webviews; keep the in-memory value.
    }
  }

  async function installRuntimeSource(source: RuntimeSourceView) {
    if (view?.runtime.running) {
      onToast("独立内核正在运行，请先停止内核再安装或更新内核");
      return;
    }
    setBusy(`安装内核来源：${source.name}`);
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_install_runtime_source", {
        sourceId: source.id,
        mirrorBaseUrl: runtimeMirrorUrl.trim() || null,
      });
      setView(next);
      onToast(`已安装/更新 ${source.name} ${source.version}（SHA-256 校验通过）`);
    } catch (err) {
      setError(String(err));
      onToast(`安装内核失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function importRuntimeArchive(source: RuntimeSourceView) {
    if (view?.runtime.running) {
      onToast("独立内核正在运行，请先停止内核再离线导入内核");
      return;
    }
    try {
      const selected = await open({
        multiple: false,
        title: `选择 ${source.name} ${source.version} 官方 ZIP 压缩包`,
        filters: [{ name: "ZIP archive", extensions: ["zip"] }],
      });
      if (typeof selected !== "string" || !selected.trim()) return;
      setBusy(`离线导入内核：${source.name}`);
      setError(null);
      const next = await invoke<StandaloneView>("standalone_import_runtime_archive", {
        sourceId: source.id,
        archivePath: selected,
      });
      setView(next);
      onToast(`已离线导入 ${source.name} ${source.version}（SHA-256 校验通过）`);
    } catch (err) {
      setError(String(err));
      onToast(`离线导入内核失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function rollbackRuntimeSource(source: RuntimeSourceView) {
    if (view?.runtime.running) {
      onToast("独立内核正在运行，请先停止内核再回滚内核");
      return;
    }
    const target = source.backupVersion || "上一版本";
    const ok = await confirm(`确定将 ${source.name} 回滚到历史备份 ${target} 吗？当前内核会被替换为该备份。`, {
      title: "回滚独立内核",
      kind: "warning",
      okLabel: "回滚",
      cancelLabel: "取消",
    });
    if (!ok) return;
    setBusy(`回滚内核：${source.name}`);
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_rollback_runtime_source", { sourceId: source.id });
      setView(next);
      onToast(`${source.name} 已回滚到 ${target}`);
    } catch (err) {
      setError(String(err));
      onToast(`回滚内核失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function checkRuntimeUpdates(force = false) {
    setRuntimeUpdateChecking(true);
    try {
      const result = await invoke<RuntimeUpdateCheckView>("standalone_check_runtime_updates", { force });
      setRuntimeUpdates(result);
    } catch (err) {
      onToast(`检查内核更新失败：${err}`);
    } finally {
      setRuntimeUpdateChecking(false);
    }
  }

  async function installLatestRuntimeSource(source: RuntimeSourceView, update: RuntimeUpdateView) {
    if (view?.runtime.running) {
      onToast("独立内核正在运行，请先停止内核再更新内核");
      return;
    }
    let acceptUnverified = false;
    if (!update.verified) {
      const ok = await confirm(
        `上游 ${source.name} ${update.latestVersion} 未提供可校验的官方 SHA-256 摘要。继续更新将无法验证下载的压缩包，但 GateDock 会先备份当前内核并保留回滚。确定继续更新吗？`,
        { title: "更新未校验的内核", kind: "warning", okLabel: "仍然更新", cancelLabel: "取消" },
      );
      if (!ok) return;
      acceptUnverified = true;
    }
    setBusy(`更新内核到最新版：${source.name}`);
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_install_latest_runtime_source", {
        sourceId: source.id,
        mirrorBaseUrl: runtimeMirrorUrl.trim() || null,
        acceptUnverified,
      });
      setView(next);
      onToast(`${source.name} 已更新到 ${update.latestVersion}${update.verified ? "（SHA-256 校验通过）" : "（未校验，已保留回滚备份）"}`);
      setRuntimeUpdates((prev) => prev
        ? {
            ...prev,
            sources: prev.sources.map((item) => item.id === source.id
              ? { ...item, installedVersion: update.latestVersion, updateAvailable: false, manifestVersion: update.latestVersion }
              : item),
          }
        : prev);
      void checkRuntimeUpdates(true);
    } catch (err) {
      setError(String(err));
      onToast(`更新内核失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function reload(showError = true) {
    try {
      const next = await invoke<StandaloneView>("standalone_get_view", { configPath });
      setView(next);
      if (showError) setError(null);
    } catch (err) {
      if (showError) setError(String(err));
    }
  }

  useEffect(() => {
    void invoke<StandaloneView>("standalone_get_view", { configPath })
      .then((first) => {
        setView(first);
        if (first.initialized) {
          void invoke<StandaloneView>("standalone_auto_update_subscriptions")
            .then((updated) => setView(updated))
            .catch(() => undefined);
        }
      })
      .catch((err) => setError(String(err)));
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen("standalone-updated", () => {
      if (disposed) return;
      void invoke<StandaloneView>("standalone_get_view", { configPath }).then((next) => setView(next)).catch(() => undefined);
    }).then((off) => {
      if (disposed) off();
      else unlisten = off;
    }).catch(() => undefined);
    const timer = window.setInterval(() => {
      if (document.visibilityState !== "visible") return;
      void invoke<StandaloneView>("standalone_get_view", { configPath }).then((next) => setView(next)).catch(() => undefined);
    }, 5000);
    return () => {
      disposed = true;
      unlisten?.();
      window.clearInterval(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [configPath]);

  useEffect(() => {
    if (!view) return;
    setSettings(settingsFromView(view));
    if (!importPath.trim()) setImportPath(view.importedFrom || configPath);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view?.updatedAt, view?.initialized, view?.importedFrom]);

  useEffect(() => {
    if (tab === "groups" && view?.runtime.running) {
      void refreshClashStatus(true);
    } else if (tab !== "groups") {
      setClashStatus(null);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, view?.runtime.running, view?.runtime.clashListening]);

  useEffect(() => {
    if (tab !== "runtime" || !view?.runtime.running) {
      setSnapshot(null);
      lastSnapRef.current = null;
      setRuntimeRates({ up: 0, down: 0 });
      return;
    }
    let cancelled = false;
    const pull = async () => {
      try {
        const next = await invoke<RuntimeSnapshot>("standalone_runtime_snapshot");
        if (cancelled) return;
        const now = Date.now();
        const prev = lastSnapRef.current;
        if (prev && now > prev.t) {
          const dt = (now - prev.t) / 1000;
          setRuntimeRates({
            up: Math.max(0, (next.uploadTotal - prev.up) / dt),
            down: Math.max(0, (next.downloadTotal - prev.down) / dt),
          });
        }
        lastSnapRef.current = { t: now, up: next.uploadTotal, down: next.downloadTotal };
        setSnapshot(next);
      } catch (err) {
        if (!cancelled) setSnapshot({ available: false, apiPort: view.clashPort, mode: view.mode, uploadTotal: 0, downloadTotal: 0, connections: [], logTail: "", message: String(err) });
      }
    };
    void pull();
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") void pull();
    }, 2000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, view?.runtime.running, view?.runtime.clashListening, view?.clashPort]);

  useEffect(() => {
    if (tab === "diag" && view?.initialized) void loadBackups();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, view?.initialized]);

  async function loadBackups() {
    try {
      const list = await invoke<StoreBackupEntry[]>("standalone_list_backups");
      setBackups(list);
    } catch (err) {
      onToast(`读取配置备份失败：${err}`);
    }
  }

  async function restoreBackup(entry: StoreBackupEntry) {
    if (view?.runtime.running) {
      const ok = await confirm("内核正在运行。恢复备份会立即覆盖当前独立配置，但需要手动重启内核后才会生效。确定恢复吗？", {
        title: "恢复配置备份",
        kind: "warning",
        okLabel: "恢复",
        cancelLabel: "取消",
      });
      if (!ok) return;
    }
    setBackupsBusy(true);
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_restore_backup", { path: entry.path });
      setView(next);
      onToast("已恢复配置备份（当前配置已自动另存为备份）");
      await loadBackups();
    } catch (err) {
      setError(String(err));
      onToast(`恢复备份失败：${err}`);
    } finally {
      setBackupsBusy(false);
    }
  }

  async function restartElevated() {
    const ok = await confirm("将通过 Windows UAC 以管理员身份重新启动 GateDock，用于启用 TUN 与接管。确定继续吗？", {
      title: "以管理员身份重启",
      kind: "warning",
      okLabel: "继续",
      cancelLabel: "取消",
    });
    if (!ok) return;
    try {
      await invoke<string>("standalone_restart_elevated");
      onToast("已请求管理员权限，正在重启…");
    } catch (err) {
      setError(String(err));
      onToast(`提权重启失败：${err}`);
    }
  }

  async function setClashMode(mode: string) {
    setModeBusy(true);
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_clash_set_mode", { mode });
      setView(next);
      onToast(`Mihomo 模式已切换为 ${mode}`);
      if (tab === "groups" && next.runtime.running) void refreshClashStatus(true);
    } catch (err) {
      setError(String(err));
      onToast(`切换模式失败：${err}`);
    } finally {
      setModeBusy(false);
    }
  }

  async function closeConnection(id: string) {
    try {
      const next = await invoke<RuntimeSnapshot>("standalone_close_connection", { id });
      setSnapshot(next);
      onToast("连接已关闭");
    } catch (err) {
      onToast(`关闭连接失败：${err}`);
    }
  }

  async function makeHostDirect(host: string) {
    const cleaned = host.trim();
    if (!cleaned) return;
    const rule: StandaloneRule = {
      id: "",
      remarks: `直连 ${cleaned}`,
      outbound: "direct",
      groupId: "",
      enabled: true,
      domains: [`domain:${cleaned}`],
      ips: [],
      ports: "",
      networks: [],
      processes: [],
      source: "manual",
    };
    const next = await callView("添加直连规则", "standalone_save_rule", { rule }, `已添加直连规则：${cleaned}（重启内核后生效）`);
    if (next) setTab("routing");
  }

  async function callView(label: string, command: string, args: Record<string, unknown> | undefined, okMessage: string) {
    setBusy(label);
    setError(null);
    try {
      const next = await invoke<StandaloneView>(command, args);
      setView(next);
      if (okMessage) onToast(okMessage);
      return next;
    } catch (err) {
      const message = String(err);
      setError(message);
      onToast(`${label}失败：${message}`);
      return null;
    } finally {
      setBusy(null);
    }
  }

  async function chooseImportFolder() {
    try {
      const selected = await open({ directory: true, multiple: false, title: "选择 v2rayN 安装目录" });
      if (typeof selected === "string" && selected.trim()) setImportPath(selected);
    } catch (err) {
      onToast(`选择目录失败：${err}`);
    }
  }

  async function importNativeConfigFile() {
    try {
      const selected = await open({
        multiple: false,
        title: "选择 sing-box / Xray / Mihomo 配置文件",
        filters: [{ name: "配置文件", extensions: ["json", "yaml", "yml"] }],
      });
      if (typeof selected !== "string" || !selected.trim()) return;
      setBusy("导入原生配置");
      setError(null);
      const next = await invoke<StandaloneView>("standalone_import_native_profile", { path: selected, core: null });
      setView(next);
      setTab("overview");
      onToast("原生配置已导入并校验通过");
    } catch (err) {
      setError(String(err));
      onToast(`导入原生配置失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function activateNativeProfile(profileId: string) {
    setBusy("切换原生配置");
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_activate_native_profile", { profileId });
      setView(next);
      setTab("overview");
      onToast("已切换到原生配置");
    } catch (err) {
      setError(String(err));
      onToast(`切换原生配置失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function useManagedConfig() {
    setBusy("切换托管配置");
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_use_managed_config");
      setView(next);
      onToast("已切换回托管配置");
    } catch (err) {
      setError(String(err));
      onToast(`切换托管配置失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function deleteNativeProfile(profileId: string, name: string) {
    const ok = await confirm(`删除原生配置「${name}」？原文件副本也会删除。`, {
      title: "删除原生配置",
      kind: "warning",
      okLabel: "删除",
      cancelLabel: "取消",
    });
    if (!ok) return;
    setBusy("删除原生配置");
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_delete_native_profile", { profileId });
      setView(next);
      onToast(`已删除原生配置「${name}」`);
    } catch (err) {
      setError(String(err));
      onToast(`删除原生配置失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function importFromV2rayn() {
    if (!importPath.trim()) {
      setError("请先选择或填写 v2rayN 安装目录");
      return;
    }
    setBusy("导入 v2rayN 配置");
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_import_v2rayn", { configPath: importPath.trim() });
      setView(next);
      setTab("overview");
      onToast("已只读导入 v2rayN 配置并复制核心与规则集");
    } catch (err) {
      setError(String(err));
      onToast(`导入失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function syncAssets() {
    await callView("同步核心与规则集", "standalone_sync_assets", { configPath: view?.importedFrom || configPath }, "核心与规则集已同步");
  }

  async function checkConfig() {
    setBusy("校验配置");
    setError(null);
    try {
      const result = await invoke<StandaloneCheckResult>("standalone_check_config");
      setCheckResult(result);
      await reload(false);
      if (result.ok) onToast(result.message || "配置校验通过");
      else onToast(`配置校验失败：${result.message}`);
    } catch (err) {
      setError(String(err));
      onToast(`校验失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function startCore() {
    const next = await callView("启动内核", "standalone_start_core", undefined, "独立内核已启动");
    if (next) setCheckResult(null);
  }

  async function stopCore() {
    await callView("停止内核", "standalone_stop_core", undefined, "独立内核已停止");
  }

  async function restartCore() {
    await callView("重启内核", "standalone_restart_core", undefined, "独立内核已重启");
  }

  async function openDataDir() {
    try {
      await invoke<string>("standalone_open_data_dir");
    } catch (err) {
      onToast(`打开目录失败：${err}`);
    }
  }

  async function startTakeover() {
    const ok = await confirm(
      "接管会先备份当前配置和系统代理，关闭 v2rayN 后切换 10808/10814 并启用 TUN 与系统代理。失败会自动恢复。确定继续吗？",
      { title: "接管", kind: "warning", okLabel: "开始接管", cancelLabel: "取消" },
    );
    if (!ok) return;
    await callView("接管", "standalone_takeover_start", undefined, "已接管 10808 + TUN + 系统代理");
  }

  async function rollbackTakeover() {
    const ok = await confirm("将停止独立内核、恢复接管前的独立配置与系统代理，并重新打开 v2rayN。确定回滚吗？", {
      title: "回滚接管",
      kind: "warning",
      okLabel: "回滚",
      cancelLabel: "取消",
    });
    if (!ok) return;
    await callView("回滚接管", "standalone_takeover_rollback", undefined, "已回滚并恢复 v2rayN");
  }

  async function setActiveNode(node: StandaloneNode) {
    await callView("切换节点", "standalone_set_active_node", { nodeId: node.id }, `已切换到 ${node.remarks}`);
  }

  async function saveNode() {
    if (!nodeForm) return;
    const saved = await callView("保存节点", "standalone_save_node", { node: nodeForm }, nodeForm.id ? "节点已更新" : "节点已添加");
    if (saved) {
      setNodeForm(null);
      await reload(false);
    }
  }

  async function deleteNode(node: StandaloneNode) {
    const ok = await confirm(`确定删除节点「${node.remarks || node.address}」吗？`, {
      title: "删除节点",
      kind: "warning",
      okLabel: "删除",
      cancelLabel: "取消",
    });
    if (!ok) return;
    await callView("删除节点", "standalone_delete_node", { nodeId: node.id }, "节点已删除");
    if (nodeForm?.id === node.id) setNodeForm(null);
  }

  async function testNode(node: StandaloneNode) {
    setTestingNodeId(node.id);
    try {
      const result = await invoke<StandaloneDelayResult>("standalone_test_node_delay", { nodeId: node.id });
      setMeasured((prev) => ({ ...prev, [node.id]: result }));
      if (result.ok) onToast(`${node.remarks || node.address}：${result.delay} ms`);
      else onToast(`${node.remarks || node.address} 测速失败：${result.error ?? "超时"}`);
    } catch (err) {
      setError(String(err));
      onToast(`测速失败：${err}`);
    } finally {
      setTestingNodeId(null);
    }
  }

  async function saveSubscription() {
    if (!subForm) return;
    const saved = await callView("保存订阅", "standalone_save_subscription", { subscription: subForm }, "订阅已保存");
    if (saved) {
      setSubForm(null);
      await reload(false);
    }
  }

  async function deleteSubscription(sub: StandaloneSubscription) {
    const ok = await confirm(`确定删除订阅「${sub.remarks || "未命名订阅"}」以及它导入的 ${sub.nodeCount} 个节点吗？`, {
      title: "删除订阅",
      kind: "warning",
      okLabel: "删除",
      cancelLabel: "取消",
    });
    if (!ok) return;
    await callView("删除订阅", "standalone_delete_subscription", { subscriptionId: sub.id }, "订阅及其节点已删除");
    if (subForm?.id === sub.id) setSubForm(null);
  }

  async function updateSubscription(sub: StandaloneSubscription) {
    setBusy(`更新订阅：${sub.remarks}`);
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_update_subscription", { subscriptionId: sub.id });
      setView(next);
      onToast("订阅已更新");
    } catch (err) {
      setError(String(err));
      onToast(`订阅更新失败：${err}`);
      await reload(false);
    } finally {
      setBusy(null);
    }
  }

  async function updateAllSubscriptions() {
    setBusy("更新全部订阅");
    setError(null);
    try {
      const next = await invoke<StandaloneView>("standalone_update_all_subscriptions");
      setView(next);
      onToast("已尝试更新全部启用订阅");
    } catch (err) {
      setError(String(err));
      onToast(`批量更新失败：${err}`);
      await reload(false);
    } finally {
      setBusy(null);
    }
  }

  async function saveRule() {
    if (!ruleForm) return;
    const payload: StandaloneRule = {
      id: ruleForm.id,
      remarks: ruleForm.remarks,
      outbound: ruleForm.outbound,
      groupId: ruleForm.groupId ?? "",
      enabled: ruleForm.enabled,
      domains: splitList(ruleForm.domainsText),
      ips: splitList(ruleForm.ipsText),
      ports: ruleForm.ports,
      networks: ruleForm.networks,
      processes: splitLines(ruleForm.processesText),
    };
    const saved = await callView("保存规则", "standalone_save_rule", { rule: payload }, ruleForm.id ? "规则已更新" : "规则已添加");
    if (saved) setRuleForm(null);
  }

  async function toggleRule(rule: StandaloneRule) {
    const payload: StandaloneRule = { ...rule, enabled: !rule.enabled };
    await callView("切换规则", "standalone_save_rule", { rule: payload }, payload.enabled ? "规则已启用" : "规则已禁用");
  }

  async function deleteRule(rule: StandaloneRule) {
    const ok = await confirm(`确定删除规则「${rule.remarks || "未命名规则"}」吗？`, {
      title: "删除规则",
      kind: "warning",
      okLabel: "删除",
      cancelLabel: "取消",
    });
    if (!ok) return;
    await callView("删除规则", "standalone_delete_rule", { ruleId: rule.id }, "规则已删除");
    if (ruleForm?.id === rule.id) setRuleForm(null);
  }

  async function moveRule(rule: StandaloneRule, direction: "up" | "down") {
    await callView(direction === "up" ? "上移规则" : "下移规则", "standalone_move_rule", { ruleId: rule.id, direction }, "");
  }

  async function saveSettings() {
    if (!settings) return;
    await callView("保存设置", "standalone_update_settings", { settings }, "设置已保存；重启内核后完全生效");
  }

  async function refreshClashStatus(silent = false) {
    setClashBusy("读取 Clash 状态");
    try {
      const status = await invoke<ClashStatus>("standalone_clash_status");
      setClashStatus(status);
      if (!silent) {
        if (status.available) onToast(`Clash API 在线 · ${status.groups.length} 个策略组`);
        else onToast(status.message || "Clash API 不可用");
      }
    } catch (err) {
      if (!silent) {
        setError(String(err));
        onToast(`读取 Clash 状态失败：${err}`);
      }
    } finally {
      setClashBusy(null);
    }
  }

  async function selectClashMember(group: string, member: string) {
    if (!member) return;
    setClashBusy(`切换 ${group}`);
    try {
      const status = await invoke<ClashStatus>("standalone_clash_select", { group, member });
      setClashStatus(status);
      onToast(`策略组 ${group} 已切换到 ${member}`);
    } catch (err) {
      setError(String(err));
      onToast(`切换策略组失败：${err}`);
    } finally {
      setClashBusy(null);
    }
  }

  async function testClashMember(name: string) {
    if (!name || clashBusy || clashBatchRef.current) return;
    setClashBusy(`测速 ${name}`);
    try {
      const delay = await invoke<number>("standalone_clash_delay", { name });
      const safeDelay = delay > 0 ? delay : -1;
      setClashDelays((prev) => ({ ...prev, [name]: safeDelay }));
      onToast(safeDelay > 0 ? `${name}：${delay} ms` : `${name} 测速失败`);
    } catch (err) {
      setClashDelays((prev) => ({ ...prev, [name]: -1 }));
      setError(String(err));
      onToast(`${name} 测速失败：${err}`);
    } finally {
      setClashBusy(null);
    }
  }

  async function testClashGroup(group: ClashGroupView) {
    if (clashBatchRef.current || clashBusy) return;
    const members = testableClashMembers(group);
    if (!members.length) {
      onToast(`策略组 ${group.name} 没有可直接测速的代理节点`);
      return;
    }
    const total = members.length;
    clashBatchRef.current = true;
    setClashBusy(`批量测速 ${group.name}`);
    setClashGroupProgress({ group: group.name, done: 0, total, failed: 0 });
    setClashDelays((prev) => {
      const next = { ...prev };
      for (const member of members) delete next[member.name];
      return next;
    });
    let cursor = 0;
    let done = 0;
    let failed = 0;
    try {
      const worker = async () => {
        while (cursor < total) {
          const index = cursor;
          cursor += 1;
          const member = members[index];
          let delay = -1;
          try {
            const value = await invoke<number>("standalone_clash_delay", { name: member.name });
            delay = value > 0 ? value : -1;
          } catch {
            delay = -1;
          }
          if (delay > 0) {
            setClashDelays((prev) => ({ ...prev, [member.name]: delay }));
          } else {
            failed += 1;
            setClashDelays((prev) => ({ ...prev, [member.name]: -1 }));
          }
          done += 1;
          setClashGroupProgress({ group: group.name, done, total, failed });
        }
      };
      await Promise.all(Array.from({ length: Math.min(3, total) }, () => worker()));
      const summary = { ok: done - failed, failed };
      setClashGroupSummary((prev) => ({ ...prev, [group.name]: summary }));
      onToast(`策略组 ${group.name} 批测完成：成功 ${summary.ok} · 失败 ${summary.failed}`);
    } finally {
      clashBatchRef.current = false;
      setClashGroupProgress(null);
      setClashBusy(null);
    }
  }

  function toggleGroupMember(token: string, checked: boolean) {
    if (!groupForm) return;
    const next = checked ? Array.from(new Set([...groupForm.members, token])) : groupForm.members.filter((m) => m !== token);
    setGroupForm({ ...groupForm, members: next });
  }

  async function saveGroup() {
    if (!groupForm) return;
    const saved = await callView("保存策略组", "standalone_save_proxy_group", { group: groupForm }, groupForm.id ? "策略组已更新" : "策略组已添加");
    if (saved) setGroupForm(null);
  }

  async function deleteGroup(group: StandaloneProxyGroup) {
    const ok = await confirm(`确定删除策略组「${group.name}」吗？引用该策略组的规则将回退到基础出站。`, {
      title: "删除策略组",
      kind: "warning",
      okLabel: "删除",
      cancelLabel: "取消",
    });
    if (!ok) return;
    await callView("删除策略组", "standalone_delete_proxy_group", { groupId: group.id }, "策略组已删除");
    if (groupForm?.id === group.id) setGroupForm(null);
  }

  async function saveProvider() {
    if (!providerForm) return;
    const saved = await callView("保存规则提供者", "standalone_save_rule_provider", { provider: providerForm }, providerForm.id ? "规则提供者已更新" : "规则提供者已添加");
    if (saved) setProviderForm(null);
  }

  async function deleteProvider(provider: StandaloneRuleProvider) {
    const ok = await confirm(`确定删除规则提供者「${provider.name}」吗？引用它的规则会跳过该条件。`, {
      title: "删除规则提供者",
      kind: "warning",
      okLabel: "删除",
      cancelLabel: "取消",
    });
    if (!ok) return;
    await callView("删除规则提供者", "standalone_delete_rule_provider", { providerId: provider.id }, "规则提供者已删除");
    if (providerForm?.id === provider.id) setProviderForm(null);
  }

  async function updateProvider(provider: StandaloneRuleProvider) {
    await callView(`更新规则提供者：${provider.name}`, "standalone_update_rule_provider", { providerId: provider.id }, "规则提供者已更新");
  }

  async function updateAllProviders() {
    await callView("更新全部规则提供者", "standalone_update_all_rule_providers", undefined, "已尝试更新全部启用的 HTTP 规则提供者");
  }

  async function importClashProfile(replace: boolean) {
    try {
      const selected = await open({
        multiple: false,
        title: replace ? "选择 Clash YAML（替换现有独立配置）" : "选择 Clash YAML（合并到现有配置）",
        filters: [{ name: "Clash YAML", extensions: ["yaml", "yml"] }],
      });
      if (typeof selected !== "string" || !selected.trim()) return;
      if (replace) {
        const ok = await confirm("替换导入会清空当前独立配置中的节点、策略组、规则与规则提供者（保留订阅地址），再写入 Clash 配置。确定继续吗？", {
          title: "导入并替换",
          kind: "warning",
          okLabel: "替换导入",
          cancelLabel: "取消",
        });
        if (!ok) return;
      }
      setBusy(replace ? "替换导入 Clash 配置" : "合并导入 Clash 配置");
      setError(null);
      const result = await invoke<StandaloneImportResult>("standalone_import_clash_profile", { path: selected, replace });
      setView(result.view);
      setImportResult(result);
      setTab("overview");
      onToast(`已导入：节点 +${result.nodesAdded}、策略组 +${result.groupsAdded}、规则 +${result.rulesAdded}、提供者 +${result.providersAdded}`);
    } catch (err) {
      setError(String(err));
      onToast(`导入 Clash 配置失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function exportClashProfile() {
    setBusy("导出 Clash 配置");
    setError(null);
    try {
      const path = await invoke<string>("standalone_export_clash_profile");
      setExportPath(path);
      onToast(`已导出 Clash YAML：${path}`);
    } catch (err) {
      setError(String(err));
      onToast(`导出 Clash 配置失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function runConnectivity() {
    setBusy("连通性测试");
    try {
      const result = await invoke<ConnectivityResult>("standalone_test_connectivity");
      setConnectivity(result);
      onToast(result.ok ? `连通正常 · ${result.latencyMs} ms` : `连通测试失败：${result.detail}`);
    } catch (err) {
      setError(String(err));
      onToast(`连通性测试失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function queryExitIp() {
    setBusy("查询出口 IP");
    try {
      const result = await invoke<ExitIpResult>("standalone_exit_ip");
      setExitIp(result);
      onToast(result.ok ? `出口 IP：${result.ip}` : `出口 IP 查询失败：${result.error ?? "未知错误"}`);
    } catch (err) {
      setError(String(err));
      onToast(`出口 IP 查询失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  async function diagnoseRoute() {
    if (!diagTarget.trim()) return;
    setBusy("路由诊断");
    try {
      const result = await invoke<RouteDiagnosis>("standalone_diagnose_route", { target: diagTarget.trim() });
      setDiagResult(result);
    } catch (err) {
      setError(String(err));
      onToast(`路由诊断失败：${err}`);
    } finally {
      setBusy(null);
    }
  }

  const nativeActive = view?.configSource === "native";
  useEffect(() => {
    if (nativeActive && ["nodes", "groups", "providers", "routing"].includes(tab)) {
      setTab("overview");
    }
  }, [nativeActive, tab]);

  const initialized = Boolean(view?.initialized);
  const headers = [
    { id: "overview" as Tab, label: "概览", count: null as number | null },
    { id: "native" as Tab, label: "原生配置", count: view?.nativeProfiles.length ?? 0 },
    ...(nativeActive
      ? []
      : [
          { id: "nodes" as Tab, label: "节点与订阅", count: view?.nodes.length ?? 0 },
          { id: "groups" as Tab, label: "策略组", count: view?.proxyGroups.length ?? 0 },
          { id: "providers" as Tab, label: "规则提供者", count: view?.ruleProviders.length ?? 0 },
          { id: "routing" as Tab, label: "路由规则", count: view?.rules.length ?? 0 },
        ]),
    { id: "runtime" as Tab, label: "运行监控", count: null },
    { id: "settings" as Tab, label: "设置与内核", count: null },
    { id: "diag" as Tab, label: "诊断与备份", count: null },
  ];

  return {
    view, setView, tab, setTab, busy, setBusy, error, setError,
    importPath, setImportPath, settings, setSettings,
    nodeForm, setNodeForm, subForm, setSubForm, ruleForm, setRuleForm,
    testingNodeId, setTestingNodeId, measured, setMeasured,
    diagTarget, setDiagTarget, diagResult, setDiagResult,
    exitIp, setExitIp, connectivity, setConnectivity, checkResult, setCheckResult,
    groupForm, setGroupForm, providerForm, setProviderForm,
    clashStatus, setClashStatus, clashBusy, setClashBusy, clashDelays, setClashDelays,
    clashGroupProgress, setClashGroupProgress, clashGroupSummary, setClashGroupSummary,
    importResult, setImportResult, exportPath, setExportPath,
    snapshot, setSnapshot, runtimeRates, setRuntimeRates, modeBusy, setModeBusy,
    backups, setBackups, backupsBusy, setBackupsBusy,
    runtimeMirrorUrl, setRuntimeMirrorUrl, installRuntimeSource, importRuntimeArchive, rollbackRuntimeSource,
    runtimeUpdates, runtimeUpdateChecking, checkRuntimeUpdates, installLatestRuntimeSource,
    reload, loadBackups, restoreBackup, restartElevated, setClashMode, closeConnection,
    makeHostDirect, callView, chooseImportFolder, importFromV2rayn, importNativeConfigFile,
    activateNativeProfile, useManagedConfig, deleteNativeProfile, syncAssets, checkConfig,
    startCore, stopCore, restartCore, openDataDir, startTakeover, rollbackTakeover,
    setActiveNode, saveNode, deleteNode, testNode, saveSubscription, deleteSubscription,
    updateSubscription, updateAllSubscriptions, saveRule, toggleRule, deleteRule, moveRule,
    saveSettings, refreshClashStatus, selectClashMember, testClashMember, testClashGroup,
    toggleGroupMember, saveGroup, deleteGroup, saveProvider, deleteProvider, updateProvider,
    updateAllProviders, importClashProfile, exportClashProfile, runConnectivity, queryExitIp,
    diagnoseRoute, initialized, headers, onToast,
  };
}

export type StandaloneController = ReturnType<typeof useStandaloneController>;
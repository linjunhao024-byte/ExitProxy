import { lazy, Suspense, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { confirm, open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  ArrowUpDown,
  BookmarkPlus,
  ChevronDown,
  ChevronRight,
  Cpu,
  Download,
  FolderCog,
  Layers,
  LayoutGrid,
  List,
  Loader2,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Square,
  Star,
  Trash2,
  X,
  Zap,
} from "lucide-react";
import StatusBar from "./components/StatusBar";
import SearchBar from "./components/SearchBar";
import Overview from "./components/Overview";
import NodeCard from "./components/NodeCard";
import TrafficStrip from "./components/TrafficStrip";
import VirtualNodeGrid from "./components/VirtualNodeGrid";
import VirtualNodeList from "./components/VirtualNodeList";
import NodeTableRow, { NodeTableHeader } from "./components/NodeTableRow";
import { buildNodeGroupSections } from "./node-groups";
import {
  filterAndSortNodes,
  loadSavedNodeViews,
  saveSavedNodeViews,
  upsertSavedNodeView,
  type SavedNodeView,
} from "./node-filter";
import {
  DELAY_CONCURRENCY_OPTIONS,
  VIRTUAL_NODE_THRESHOLD,
  loadNodePrefs,
  saveNodePrefs,
  type NodeLayout,
} from "./node-prefs";
import type {
  AppUpdateInfo,
  Dashboard,
  DelayPoint,
  DelayResult,
  NodeInfo,
  PanelKind,
  SortKey,
  UrlBatchRequest,
  UrlBatchState,
  UrlProbeResult,
} from "./types";
import { getDelayView } from "./utils";
import {
  THEME_PREF_STORAGE_KEY,
  loadThemePref,
  nextThemePref,
  resolveTheme,
  themePrefLabel,
  type ThemePref,
} from "./theme-pref";

const StandalonePanel = lazy(() => import("./components/StandalonePanel"));
const NodeDetail = lazy(() => import("./components/NodeDetail"));
const DiagnosticsPanel = lazy(() => import("./components/DiagnosticsPanel"));
const RoutingPanel = lazy(() => import("./components/RoutingPanel"));
const ConnectionsPanel = lazy(() => import("./components/ConnectionsPanel"));
const LogsPanel = lazy(() => import("./components/LogsPanel"));
const BackupCenterPanel = lazy(() => import("./components/BackupCenterPanel"));
const HistoryPanel = lazy(() => import("./components/HistoryPanel"));
const GuardPanel = lazy(() => import("./components/GuardPanel"));
const CommandPalette = lazy(() => import("./components/CommandPalette"));
const OnboardingWizard = lazy(() => import("./components/OnboardingWizard"));

function PanelLoading() {
  return (
    <div className="modal-overlay">
      <div className="modal-panel panel-loading" role="status">
        正在加载面板…
      </div>
    </div>
  );
}

function forcedThemeFromQuery(): "dark" | "light" | null {
  const value = new URLSearchParams(window.location.search).get("theme");
  return value === "dark" || value === "light" ? value : null;
}

function loadFavorites(): Set<string> {
  try {
    const raw = localStorage.getItem("v2rayn-favorites");
    if (!raw) return new Set();
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return new Set();
    return new Set(parsed.filter((item): item is string => typeof item === "string"));
  } catch {
    return new Set();
  }
}

function App() {
  const initialNodePrefs = useRef(loadNodePrefs()).current;
  const [dashboard, setDashboard] = useState<Dashboard | null>(null);
  const [configPath, setConfigPath] = useState("");
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const deferredSearchQuery = useDeferredValue(searchQuery);
  const [filterProtocol, setFilterProtocol] = useState("all");
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [favorites, setFavorites] = useState<Set<string>>(loadFavorites);
  const [savedViews, setSavedViews] = useState<SavedNodeView[]>(loadSavedNodeViews);
  const [activeViewId, setActiveViewId] = useState("");
  const [sortBy, setSortBy] = useState<SortKey>(initialNodePrefs.sortBy);
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);
  const [measured, setMeasured] = useState<Record<string, DelayResult>>({});
  const [delayHistory, setDelayHistory] = useState<Record<string, DelayPoint[]>>({});
  const [testingIds, setTestingIds] = useState<Set<string>>(new Set());
  const testingRef = useRef<Set<string>>(new Set());
  const delayBatchRef = useRef(false);
  const delayBatchStopRef = useRef(false);
  const [delayStopping, setDelayStopping] = useState(false);
  const [delayConcurrency, setDelayConcurrency] = useState(initialNodePrefs.delayConcurrency);
  const [testProgress, setTestProgress] = useState<{ key: string; label: string; done: number; total: number } | null>(null);
  const [grouped, setGrouped] = useState(initialNodePrefs.grouped);
  const [nodeLayout, setNodeLayout] = useState<NodeLayout>(initialNodePrefs.layout);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [collapsedGroups, setCollapsedGroups] = useState<Set<string>>(() => new Set(initialNodePrefs.collapsedGroups));
  const [urlBatch, setUrlBatch] = useState<UrlBatchState | null>(null);
  const urlBatchRunRef = useRef(0);
  const urlBatchActiveRef = useRef(false);
  const urlBatchStopRef = useRef(false);
  const [toast, setToast] = useState<string | null>(null);
  const forcedTheme = useRef(forcedThemeFromQuery()).current;
  const initialThemePref = useRef(loadThemePref()).current;
  const [themePref, setThemePref] = useState<ThemePref>(forcedTheme ?? initialThemePref);
  const [systemDark, setSystemDark] = useState(() => {
    if (typeof window === "undefined" || !window.matchMedia) return true;
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  });
  const theme = useMemo(() => resolveTheme(themePref, systemDark), [themePref, systemDark]);
  const [appUpdate, setAppUpdate] = useState<AppUpdateInfo | null>(null);
  const [appUpdateDismissed, setAppUpdateDismissed] = useState(false);
  const [appUpdating, setAppUpdating] = useState(false);
  const [standaloneMode, setStandaloneMode] = useState<"main" | "takeover">("main");
  const [activePanel, setActivePanel] = useState<PanelKind | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [routingPrefill, setRoutingPrefill] = useState("");
  const [routingDiag, setRoutingDiag] = useState<{ target: string; port: string } | null>(null);
  const [autostart, setAutostart] = useState(false);
  const [onboardingOpen, setOnboardingOpen] = useState(false);
  const toastTimer = useRef<number | null>(null);
  const configPathRef = useRef("");
  const autoRefreshing = useRef(false);
  const refreshExternalRef = useRef<() => void>(() => {});
  const restartFromTrayRef = useRef<() => void>(() => {});

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      localStorage.setItem("v2rayn-theme", theme);
      if (!forcedTheme) localStorage.setItem(THEME_PREF_STORAGE_KEY, themePref);
    } catch {
      // ignore storage failures
    }
  }, [theme, themePref, forcedTheme]);

  useEffect(() => {
    if (typeof window === "undefined" || !window.matchMedia) return;
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (event: MediaQueryListEvent) => setSystemDark(event.matches);
    setSystemDark(media.matches);
    if (media.addEventListener) media.addEventListener("change", onChange);
    else media.addListener(onChange);
    return () => {
      if (media.removeEventListener) media.removeEventListener("change", onChange);
      else media.removeListener(onChange);
    };
  }, []);

  useEffect(() => {
    try {
      localStorage.setItem("v2rayn-favorites", JSON.stringify(Array.from(favorites)));
    } catch {
      // ignore storage failures
    }
  }, [favorites]);

  useEffect(() => {
    saveNodePrefs({
      grouped,
      sortBy,
      collapsedGroups: Array.from(collapsedGroups).sort(),
      delayConcurrency,
      layout: nodeLayout,
    });
  }, [grouped, sortBy, collapsedGroups, delayConcurrency, nodeLayout]);

  useEffect(() => {
    saveSavedNodeViews(savedViews);
  }, [savedViews]);

  useEffect(() => {
    return () => {
      if (toastTimer.current !== null) window.clearTimeout(toastTimer.current);
    };
  }, []);

  useEffect(() => {
    if (loading) return;
    if (new URLSearchParams(window.location.search).get("onboarding") === "1") {
      setOnboardingOpen(true);
      return;
    }
    if ((window as unknown as { __GATEDOCK_PREVIEW__?: boolean }).__GATEDOCK_PREVIEW__) return;
    if (!("__TAURI_INTERNALS__" in window)) return;
    try {
      if (!localStorage.getItem("gatedock-onboarding-v1")) setOnboardingOpen(true);
    } catch {
      // localStorage unavailable: don't block startup with the wizard
    }
  }, [loading]);

  function dismissOnboarding() {
    setOnboardingOpen(false);
    try {
      localStorage.setItem("gatedock-onboarding-v1", "1");
    } catch {
      // ignore storage failures
    }
  }

  useEffect(() => {
    void bootstrap();
    void invoke("show_initial_window").catch(() => {
      // running outside Tauri (e.g. plain browser preview)
    });
    void invoke<boolean>("get_autostart")
      .then((value) => setAutostart(Boolean(value)))
      .catch(() => {
        // registry query unavailable outside Tauri
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const onGlobalKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPaletteOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onGlobalKeyDown);
    return () => window.removeEventListener("keydown", onGlobalKeyDown);
  }, []);

  useEffect(() => {
    configPathRef.current = dashboard?.configPath ?? configPath;
  }, [dashboard, configPath]);

  useEffect(() => {
    const timer = window.setInterval(() => {
      if (document.visibilityState !== "visible" || autoRefreshing.current) return;
      void silentRefresh(false);
    }, 30000);
    const onVisible = () => {
      if (document.visibilityState === "visible") {
        void silentRefresh(false);
      }
    };
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisible);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    let cancelled = false;
    const unlisteners: Array<() => void> = [];
    async function register() {
      try {
        const refreshUn = await listen("refresh-dashboard", () => {
          refreshExternalRef.current();
        });
        if (cancelled) refreshUn();
        else unlisteners.push(refreshUn);

        const trayUn = await listen("tray-hidden", () => {
          showToast("已最小化到系统托盘；点击托盘图标或按 Ctrl+Alt+V 可重新打开");
        });
        if (cancelled) trayUn();
        else unlisteners.push(trayUn);

        const configUn = await listen("config-changed", () => {
          if (document.visibilityState === "visible") {
            void silentRefresh(false);
          }
        });
        if (cancelled) configUn();
        else unlisteners.push(configUn);

        const panelUn = await listen<string>("open-panel", (event) => {
          if (event.payload === "diagnostics" || event.payload === "routing" || event.payload === "connections" || event.payload === "logs" || event.payload === "backups" || event.payload === "history" || event.payload === "guard") {
            setActivePanel(event.payload);
          }
        });
        if (cancelled) panelUn();
        else unlisteners.push(panelUn);

        const guardSwitchedUn = await listen<{ message?: string }>("guard-switched", (event) => {
          showToast(event.payload?.message ?? "健康守护已自动切换活动节点");
          refreshExternalRef.current();
          window.setTimeout(() => refreshExternalRef.current(), 4000);
        });
        if (cancelled) guardSwitchedUn();
        else unlisteners.push(guardSwitchedUn);

        const trayRestartUn = await listen("tray-restart-v2rayn", () => {
          restartFromTrayRef.current();
        });
        if (cancelled) trayRestartUn();
        else unlisteners.push(trayRestartUn);

        const autostartUn = await listen<boolean>("autostart-changed", (event) => {
          setAutostart(Boolean(event.payload));
        });
        if (cancelled) autostartUn();
        else unlisteners.push(autostartUn);

        const autostartErrUn = await listen<string>("autostart-error", (event) => {
          showToast(`开机自启设置失败：${event.payload}`);
        });
        if (cancelled) autostartErrUn();
        else unlisteners.push(autostartErrUn);

        const healthUn = await listen<{ issues?: string[] }>("health-alert", (event) => {
          const issues = event.payload?.issues ?? [];
          if (document.visibilityState === "visible") {
            if (issues.length > 0) {
              showToast(`运行提醒：${issues.join("；")}`);
            } else {
              showToast("运行状态已恢复");
            }
          }
        });
        if (cancelled) healthUn();
        else unlisteners.push(healthUn);
      } catch {
        // running outside Tauri (e.g. plain browser preview)
      }
    }
    void register();
    return () => {
      cancelled = true;
      unlisteners.forEach((fn) => fn());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    let cancelled = false;
    invoke<AppUpdateInfo>("app_update_check", { force: false })
      .then((info) => {
        if (!cancelled) setAppUpdate(info);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);

  function showToast(message: string) {
    setToast(message);
    if (toastTimer.current !== null) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 3200);
  }

  async function installAppUpdate() {
    if (appUpdating) return;
    setAppUpdating(true);
    try {
      const message = await invoke<string>("app_update_install");
      showToast(message);
    } catch (err) {
      showToast(`更新失败：${err}`);
      setAppUpdating(false);
    }
  }

  function setThemePreference(pref: ThemePref) {
    setThemePref(pref);
    showToast(`界面主题：${themePrefLabel(pref)}`);
  }

  async function refreshStandaloneMode() {
    try {
      const view = await invoke<{ initialized?: boolean; profile?: string }>("standalone_get_view");
      setStandaloneMode(view?.initialized && view.profile === "takeover" ? "takeover" : "main");
    } catch {
      setStandaloneMode("main");
    }
  }

  function scrollToSection(section: "nodes" | "traffic") {
    const id = section === "nodes" ? "nodes-section" : "traffic-section";
    const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    document.getElementById(id)?.scrollIntoView({ behavior: reduce ? "auto" : "smooth", block: "start" });
  }

  async function bootstrap(pathOverride?: string) {
    urlBatchRunRef.current += 1;
    urlBatchActiveRef.current = false;
    urlBatchStopRef.current = false;
    setUrlBatch(null);
    setLoading(true);
    setError(null);
    try {
      const path = pathOverride ?? (await invoke<string>("get_v2rayn_path"));
      const data = await invoke<Dashboard>("get_dashboard", { configPath: path });
      setDashboard(data);
      setConfigPath(data.configPath);
      configPathRef.current = data.configPath;
      setMeasured({});
      setDelayHistory({});
      setSelectedNodeId(null);
      setSelectedIds(new Set());
      setFilterProtocol("all");
      setSearchQuery("");
      setFavoritesOnly(false);
      void invoke("standalone_auto_update_subscriptions").catch(() => {
        // 独立内核尚未初始化或没有到期的自动更新订阅
      });
      void refreshStandaloneMode();
    } catch (err) {
      setDashboard(null);
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }

  async function silentRefresh(notify = false) {
    const path = configPathRef.current;
    if (!path || autoRefreshing.current) return;
    autoRefreshing.current = true;
    try {
      const data = await invoke<Dashboard>("get_dashboard", { configPath: path });
      setDashboard(data);
      setConfigPath(data.configPath);
      configPathRef.current = data.configPath;
      if (notify) showToast("已重新读取 v2rayN 配置");
    } catch (err) {
      if (notify) showToast(`刷新失败：${err}`);
    } finally {
      autoRefreshing.current = false;
    }
  }

  refreshExternalRef.current = () => {
    void silentRefresh(true);
  };

  async function refresh() {
    if (!dashboard) {
      await bootstrap();
      return;
    }
    setRefreshing(true);
    try {
      const data = await invoke<Dashboard>("get_dashboard", {
        configPath: dashboard.configPath,
      });
      setDashboard(data);
      setConfigPath(data.configPath);
      configPathRef.current = data.configPath;
      void refreshStandaloneMode();
      showToast("已重新读取 v2rayN 配置");
    } catch (err) {
      showToast(`刷新失败：${err}`);
    } finally {
      setRefreshing(false);
    }
  }

  function scheduleRefresh() {
    window.setTimeout(() => void silentRefresh(false), 4000);
    window.setTimeout(() => void silentRefresh(false), 9000);
  }

  async function restartFromTray() {
    const path = configPathRef.current;
    if (!path) return;
    try {
      const ok = await confirm("确定要重启 v2rayN 吗？当前连接会短暂中断。", {
        title: "重启 v2rayN",
        kind: "warning",
        okLabel: "重启",
        cancelLabel: "取消",
      });
      if (!ok) return;
      showToast("正在重启 v2rayN…");
      const message = await invoke<string>("restart_v2rayn", { configPath: path });
      showToast(message);
      scheduleRefresh();
    } catch (err) {
      showToast(`重启失败：${err}`);
    }
  }
  restartFromTrayRef.current = () => {
    void restartFromTray();
  };

  async function toggleAutostart() {
    try {
      const next = await invoke<boolean>("set_autostart", { enabled: !autostart });
      setAutostart(Boolean(next));
      showToast(next ? "已开启开机自启并最小化到托盘" : "已关闭开机自启");
    } catch (err) {
      showToast(`设置开机自启失败：${err}`);
    }
  }

  function openRoutingPanel() {
    setRoutingPrefill("");
    setRoutingDiag(null);
    setActivePanel("routing");
  }

  function openDirectTarget(target: string) {
    setRoutingPrefill(target);
    setRoutingDiag(null);
    setActivePanel("routing");
  }

  function openExplainRoute(target: string, port?: number) {
    setRoutingPrefill("");
    setRoutingDiag({ target, port: port && port > 0 ? String(port) : "" });
    setActivePanel("routing");
  }

  async function chooseFolder() {
    try {
      const picked = await open({
        directory: true,
        multiple: false,
        title: "选择 v2rayN 安装目录",
      });
      if (typeof picked !== "string") return;
      const saved = await invoke<string>("set_v2rayn_path", { path: picked });
      await bootstrap(saved);
    } catch (err) {
      showToast(String(err));
    }
  }

  async function openConfigFolder() {
    if (!dashboard) return;
    try {
      await invoke("open_config_dir", { configPath: dashboard.configPath });
    } catch (err) {
      showToast(String(err));
    }
  }

  async function switchActiveFromPalette(node: NodeInfo) {
    setPaletteOpen(false);
    const path = dashboard?.configPath ?? configPath;
    if (!path) return;
    try {
      const ok = await confirm(`将活动节点切换为「${node.tag}」？`, {
        title: "切换活动节点",
        kind: "warning",
        okLabel: "切换",
        cancelLabel: "取消",
      });
      if (!ok) return;
      showToast("正在切换活动节点…");
      const message = await invoke<string>("switch_active_node", {
        configPath: path,
        nodeId: node.id,
      });
      showToast(message || "已切换活动节点");
      scheduleRefresh();
    } catch (err) {
      showToast(`切换失败：${err}`);
    }
  }

  async function launchV2rayN() {
    if (!dashboard) return;
    try {
      await invoke("launch_v2rayn", { configPath: dashboard.configPath });
      showToast("已请求启动 v2rayN");
    } catch (err) {
      showToast(String(err));
    }
  }

  function toggleFavorite(id: string) {
    setFavorites((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function toggleSelectNode(id: string) {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function clearSelectedNodes() {
    setSelectedIds(new Set());
  }

  function selectAllVisibleNodes() {
    setSelectedIds(new Set(visibleNodes.map((node) => node.id)));
  }

  function favoriteSelectedNodes() {
    if (!selectedIds.size) return;
    const ids = Array.from(selectedIds);
    setFavorites((prev) => {
      const next = new Set(prev);
      for (const id of ids) next.add(id);
      return next;
    });
    showToast(`已收藏 ${ids.length} 个节点`);
  }

  function testSelectedNodes() {
    if (!selectedVisibleNodes.length || testProgress) return;
    void runDelayBatch(selectedVisibleNodes, "selected", `已选 ${selectedVisibleNodes.length} 个节点`);
  }

  const nodes = useMemo<NodeInfo[]>(() => dashboard?.nodes ?? [], [dashboard]);

  const protocols = useMemo(() => {
    const counts = new Map<string, number>();
    for (const node of nodes) {
      const key = node.protocol.toLowerCase();
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
    return Array.from(counts.entries()).sort(
      (a, b) => b[1] - a[1] || a[0].localeCompare(b[0]),
    );
  }, [nodes]);

  useEffect(() => {
    if (filterProtocol !== "all" && !protocols.some(([key]) => key === filterProtocol)) {
      setFilterProtocol("all");
    }
  }, [protocols, filterProtocol]);

  const favoriteNodeIds = useMemo(
    () => nodes.filter((node) => favorites.has(node.id)).map((node) => node.id),
    [nodes, favorites],
  );
  const favoriteCount = favoriteNodeIds.length;
  const nodeGroups = useMemo(() => dashboard?.nodeGroups ?? [], [dashboard?.nodeGroups]);

  const visibleNodes = useMemo(
    () =>
      filterAndSortNodes(nodes, {
        query: deferredSearchQuery,
        protocol: filterProtocol,
        favoritesOnly,
        favorites,
        measured,
        nodeGroups,
        sortBy,
      }),
    [nodes, filterProtocol, favoritesOnly, favorites, deferredSearchQuery, sortBy, measured, nodeGroups],
  );
  const nodeGroupSections = useMemo(
    () => buildNodeGroupSections(visibleNodes, nodeGroups),
    [nodeGroups, visibleNodes],
  );

  useEffect(() => {
    setSelectedIds((prev) => {
      if (prev.size === 0) return prev;
      const visibleIds = new Set(visibleNodes.map((node) => node.id));
      let changed = false;
      const next = new Set<string>();
      for (const id of prev) {
        if (visibleIds.has(id)) next.add(id);
        else changed = true;
      }
      return changed ? next : prev;
    });
  }, [visibleNodes]);

  const selectedVisibleNodes = useMemo(
    () => visibleNodes.filter((node) => selectedIds.has(node.id)),
    [visibleNodes, selectedIds],
  );

  const virtualNodesActive = useMemo(() => {
    if (grouped && nodeGroupSections.length > 0) {
      return nodeGroupSections.some(
        (group) => !collapsedGroups.has(group.key) && group.nodes.length >= VIRTUAL_NODE_THRESHOLD,
      );
    }
    return visibleNodes.length >= VIRTUAL_NODE_THRESHOLD;
  }, [grouped, nodeGroupSections, collapsedGroups, visibleNodes.length]);

  const activeNode = useMemo(
    () => nodes.find((n) => n.id === dashboard?.activeId) ?? nodes.find((n) => n.active) ?? null,
    [nodes, dashboard],
  );

  const activeDelay = useMemo(
    () => (activeNode ? getDelayView(activeNode, measured[activeNode.id]) : { delay: -1, ok: false, source: "idle" as const }),
    [activeNode, measured],
  );

  const fastest = useMemo(() => {
    let best: { node: NodeInfo; delay: number } | null = null;
    for (const node of nodes) {
      const view = getDelayView(node, measured[node.id]);
      if (view.ok && view.delay > 0 && (!best || view.delay < best.delay)) {
        best = { node, delay: view.delay };
      }
    }
    return best;
  }, [nodes, measured]);

  const testedCount = useMemo(
    () => nodes.filter((node) => getDelayView(node, measured[node.id]).ok).length,
    [nodes, measured],
  );

  const selectedNode = useMemo(
    () => (selectedNodeId ? nodes.find((node) => node.id === selectedNodeId) ?? null : null),
    [nodes, selectedNodeId],
  );

  function recordDelayPoint(nodeId: string, result: DelayResult) {
    const point: DelayPoint = {
      t: result.testedAt || Math.floor(Date.now() / 1000),
      delay: result.ok && result.delay > 0 ? result.delay : -1,
      ok: Boolean(result.ok && result.delay > 0),
    };
    setDelayHistory((prev) => {
      const list = prev[nodeId] ?? [];
      const next = [...list, point].slice(-60);
      return { ...prev, [nodeId]: next };
    });
  }

  async function runNodeTest(node: NodeInfo) {
    const path = dashboard?.configPath ?? configPath;
    if (!path || testingRef.current.has(node.id)) return;
    testingRef.current.add(node.id);
    setTestingIds((prev) => new Set(prev).add(node.id));
    try {
      const result = await invoke<DelayResult>("test_node_delay", {
        configPath: path,
        nodeId: node.id,
        nodeName: node.tag,
      });
      setMeasured((prev) => ({ ...prev, [node.id]: result }));
      recordDelayPoint(node.id, result);
    } catch (err) {
      const failed: DelayResult = {
        nodeId: node.id,
        delay: -1,
        ok: false,
        error: String(err),
        testedAt: Math.floor(Date.now() / 1000),
      };
      setMeasured((prev) => ({ ...prev, [node.id]: failed }));
      recordDelayPoint(node.id, failed);
    } finally {
      testingRef.current.delete(node.id);
      setTestingIds((prev) => {
        const next = new Set(prev);
        next.delete(node.id);
        return next;
      });
    }
  }

  async function runDelayBatch(list: NodeInfo[], key: string, label: string) {
    if (!list.length || delayBatchRef.current) return;
    delayBatchRef.current = true;
    delayBatchStopRef.current = false;
    setDelayStopping(false);
    const total = list.length;
    const concurrency = Math.max(1, Math.min(8, Math.round(delayConcurrency || 3)));
    let cursor = 0;
    let done = 0;
    setTestProgress({ key, label, done: 0, total });
    try {
      const worker = async () => {
        while (cursor < total && !delayBatchStopRef.current) {
          const index = cursor;
          cursor += 1;
          const node = list[index];
          await runNodeTest(node);
          done += 1;
          setTestProgress({ key, label, done, total });
        }
      };
      await Promise.all(Array.from({ length: Math.min(concurrency, total) }, () => worker()));
      if (delayBatchStopRef.current) {
        showToast(`已停止测速：完成 ${done}/${total} 个节点`);
      } else {
        showToast(`已完成 ${label} ${done} 个节点的实测延迟`);
      }
    } finally {
      delayBatchRef.current = false;
      delayBatchStopRef.current = false;
      setDelayStopping(false);
      setTestProgress(null);
    }
  }

  function cancelDelayBatch() {
    if (!delayBatchRef.current || delayBatchStopRef.current) return;
    delayBatchStopRef.current = true;
    setDelayStopping(true);
  }

  function testAllVisible() {
    void runDelayBatch(visibleNodes, "all", "当前列表");
  }

  function toggleGroupCollapsed(key: string) {
    setCollapsedGroups((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }

  async function runUrlBatch(request: UrlBatchRequest) {
    const path = dashboard?.configPath ?? configPath;
    if (!path || urlBatchActiveRef.current) return;
    const target = request.url;
    const nodeMap = new Map(nodes.map((node) => [node.id, node]));
    const list = request.nodeIds
      .map((id) => nodeMap.get(id))
      .filter((node): node is NodeInfo => Boolean(node));
    const total = list.length;
    if (!total) {
      showToast("当前范围内没有可测试的节点");
      return;
    }
    const config = {
      scope: request.config.scope,
      concurrency: Math.max(1, Math.min(8, Math.round(request.config.concurrency || 3))),
      timeoutSec: Math.max(3, Math.min(30, Math.round(request.config.timeoutSec || 10))),
      retries: Math.max(0, Math.min(3, Math.round(request.config.retries || 0))),
    };
    urlBatchActiveRef.current = true;
    urlBatchStopRef.current = false;
    const runToken = ++urlBatchRunRef.current;
    const startedAt = Math.floor(Date.now() / 1000);
    setUrlBatch({
      url: target,
      nodeIds: list.map((node) => node.id),
      config,
      running: true,
      stopping: false,
      done: 0,
      total,
      startedAt,
      results: {},
    });

    let cursor = 0;
    let completed = 0;
    let normalCount = 0;
    let abnormalCount = 0;
    let failedCount = 0;
    let retriedCount = 0;

    const worker = async () => {
      while (cursor < total && !urlBatchStopRef.current && runToken === urlBatchRunRef.current) {
        const index = cursor;
        cursor += 1;
        const node = list[index];
        let result: UrlProbeResult | null = null;
        let attemptsUsed = 0;
        const maxAttempts = 1 + config.retries;
        for (let attempt = 1; attempt <= maxAttempts; attempt += 1) {
          attemptsUsed = attempt;
          try {
            result = await invoke<UrlProbeResult>("test_node_url", {
              configPath: path,
              nodeId: node.id,
              url: target,
              timeoutSec: config.timeoutSec,
            });
          } catch (err) {
            result = {
              nodeId: node.id,
              url: target,
              ok: false,
              status: 0,
              latencyMs: 0,
              ttfbMs: 0,
              error: String(err),
              testedAt: Math.floor(Date.now() / 1000),
            };
          }
          if (result.ok) break;
          if (urlBatchStopRef.current || runToken !== urlBatchRunRef.current) break;
          if (attempt < maxAttempts) {
            retriedCount += 1;
            await new Promise((resolve) => window.setTimeout(resolve, 220));
          }
        }
        if (!result || runToken !== urlBatchRunRef.current) return;
        result = { ...result, attempts: Math.max(1, attemptsUsed) };
        completed += 1;
        if (result.ok && result.status < 400) normalCount += 1;
        else if (result.ok) abnormalCount += 1;
        else failedCount += 1;
        setUrlBatch((prev) =>
          prev
            ? {
                ...prev,
                done: completed,
                results: { ...prev.results, [node.id]: result as UrlProbeResult },
              }
            : prev,
        );
      }
    };

    try {
      await Promise.all(Array.from({ length: Math.min(config.concurrency, total) }, () => worker()));
    } finally {
      if (runToken === urlBatchRunRef.current) {
        const stopped = urlBatchStopRef.current;
        urlBatchActiveRef.current = false;
        urlBatchStopRef.current = false;
        setUrlBatch((prev) => (prev ? { ...prev, running: false, stopping: false, done: completed } : prev));
        if (stopped) {
          showToast(`已停止网址批测：完成 ${completed}/${total} 个节点`);
        } else {
          showToast(
            `网址批测完成：正常 ${normalCount} · 异常 ${abnormalCount} · 失败 ${failedCount}` +
              (retriedCount > 0 ? ` · 重试 ${retriedCount} 次` : ""),
          );
        }
      }
    }
  }

  function cancelUrlBatch() {
    if (!urlBatchActiveRef.current || urlBatchStopRef.current) return;
    urlBatchStopRef.current = true;
    setUrlBatch((prev) => (prev && prev.running ? { ...prev, stopping: true } : prev));
  }

  function resetFilters() {
    setSearchQuery("");
    setFilterProtocol("all");
    setFavoritesOnly(false);
    setActiveViewId("");
  }

  function applySavedView(view: SavedNodeView) {
    setSearchQuery(view.query);
    setFilterProtocol(view.protocol);
    setFavoritesOnly(view.favoritesOnly);
    setSortBy(view.sortBy);
    setActiveViewId(view.id);
    showToast(`已应用筛选预设：${view.name}`);
  }

  function saveCurrentView() {
    const state = {
      query: searchQuery,
      protocol: filterProtocol,
      favoritesOnly,
      sortBy,
    };
    const next = upsertSavedNodeView(savedViews, state);
    setSavedViews(next);
    const matched = next.find(
      (view) =>
        view.query === state.query &&
        view.protocol === state.protocol &&
        view.favoritesOnly === state.favoritesOnly &&
        view.sortBy === state.sortBy,
    );
    setActiveViewId(matched?.id ?? "");
    showToast(matched ? `已更新筛选预设：${matched.name}` : `已保存筛选预设：${next[0]?.name ?? "当前视图"}`);
  }

  function deleteActiveView() {
    if (!activeViewId) return;
    const target = savedViews.find((view) => view.id === activeViewId);
    setSavedViews((prev) => prev.filter((view) => view.id !== activeViewId));
    setActiveViewId("");
    showToast(`已删除筛选预设：${target?.name ?? activeViewId}`);
  }

  function renderNodeCard(node: NodeInfo) {
    return (
      <NodeCard
        key={node.id}
        node={node}
        active={node.active || node.id === dashboard?.activeId}
        delay={getDelayView(node, measured[node.id])}
        history={delayHistory[node.id] ?? []}
        testing={testingIds.has(node.id)}
        favorite={favorites.has(node.id)}
        selected={selectedIds.has(node.id)}
        onOpen={() => setSelectedNodeId(node.id)}
        onTest={() => void runNodeTest(node)}
        onToggleFavorite={() => toggleFavorite(node.id)}
        onToggleSelect={() => toggleSelectNode(node.id)}
      />
    );
  }

  function renderNodeRow(node: NodeInfo) {
    return (
      <NodeTableRow
        key={node.id}
        node={node}
        active={node.active || node.id === dashboard?.activeId}
        delay={getDelayView(node, measured[node.id])}
        testing={testingIds.has(node.id)}
        favorite={favorites.has(node.id)}
        selected={selectedIds.has(node.id)}
        onOpen={() => setSelectedNodeId(node.id)}
        onTest={() => void runNodeTest(node)}
        onToggleFavorite={() => toggleFavorite(node.id)}
        onToggleSelect={() => toggleSelectNode(node.id)}
      />
    );
  }

  function renderNodeCollection(list: NodeInfo[]) {
    if (nodeLayout === "compact") {
      return (
        <div className="node-table-wrap" role="table" aria-label="节点紧凑列表">
          <NodeTableHeader />
          <VirtualNodeList nodes={list} renderRow={renderNodeRow} />
        </div>
      );
    }
    return <VirtualNodeGrid nodes={list} renderNode={renderNodeCard} />;
  }

  if (loading) {
    return (
      <div className="boot-screen">
        <div className="boot-card">
          <div className="brand-mark" aria-hidden="true">
            <ShieldCheck size={24} strokeWidth={2} />
          </div>
          <div>
            <h1>GateDock</h1>
            <p>正在读取 v2rayN 节点与运行状态…</p>
          </div>
          <div className="boot-bars" aria-hidden="true">
            <span />
            <span />
            <span />
          </div>
        </div>
      </div>
    );
  }

  if (error || !dashboard) {
    return (
      <div className="error-screen">
        <div className="error-card">
          <div className="error-icon" aria-hidden="true">
            <AlertTriangle size={22} />
          </div>
          <div>
            <h1>无法读取 v2rayN 配置</h1>
            <p className="error-lead">请确认 v2rayN 7.x 已安装，并选择包含 guiConfigs 的安装目录。</p>
          </div>
          <pre className="error-detail">{error ?? "未找到 v2rayN 数据目录"}</pre>
          <div className="error-actions">
            <button type="button" className="btn btn-primary" onClick={chooseFolder}>
              <FolderCog size={16} aria-hidden="true" />
              选择 v2rayN 目录
            </button>
            <button type="button" className="btn btn-secondary" onClick={() => void bootstrap()}>
              <RefreshCw size={16} aria-hidden="true" />
              重新自动检测
            </button>
            <button type="button" className="btn btn-primary" onClick={() => setActivePanel("standalone")}>
              <Cpu size={16} aria-hidden="true" />
              打开独立内核
            </button>
          </div>
        </div>
        {activePanel === "standalone" && (
          <Suspense
            fallback={
              <div className="modal-overlay">
                <div className="modal-panel panel-loading" role="status">
                  正在加载独立内核面板…
                </div>
              </div>
            }
          >
            <StandalonePanel
              configPath={configPath}
              onClose={() => {
                setActivePanel(null);
                void refreshStandaloneMode();
              }}
              onToast={showToast}
            />
          </Suspense>
        )}
        {onboardingOpen && (
          <Suspense fallback={<PanelLoading />}>
            <OnboardingWizard
              onClose={dismissOnboarding}
              onChooseFolder={() => {
                dismissOnboarding();
                void chooseFolder();
              }}
              onOpenStandalone={() => {
                dismissOnboarding();
                setActivePanel("standalone");
              }}
            />
          </Suspense>
        )}
        {toast && (
          <div className="toast" role="status">
            {toast}
          </div>
        )}
      </div>
    );
  }

  const detailView = selectedNode ? getDelayView(selectedNode, measured[selectedNode.id]) : null;

  return (
    <div className="app-shell">
      <StatusBar
        configPath={configPath}
        proxyListening={dashboard.proxyListening}
        v2raynRunning={dashboard.v2raynRunning}
        refreshing={refreshing}
        theme={theme}
        themePref={themePref}
        autostart={autostart}
        standaloneMode={standaloneMode}
        onRefresh={() => void refresh()}
        onChangePath={() => void chooseFolder()}
        onOpenFolder={() => void openConfigFolder()}
        onSetThemePref={setThemePreference}
        onToggleAutostart={() => void toggleAutostart()}
        onOpenPalette={() => setPaletteOpen(true)}
        onOpenDiagnostics={() => setActivePanel("diagnostics")}
        onOpenConnections={() => setActivePanel("connections")}
        onOpenLogs={() => setActivePanel("logs")}
        onOpenRouting={openRoutingPanel}
        onOpenHistory={() => setActivePanel("history")}
        onOpenBackups={() => setActivePanel("backups")}
        onOpenGuard={() => setActivePanel("guard")}
        onOpenStandalone={() => setActivePanel("standalone")}
        onOpenSection={scrollToSection}
        onToast={showToast}
      />

      <main className="page">
        {appUpdate?.available && !appUpdateDismissed && (
          <div className="notice-banner app-update-banner" role="status">
            <Download size={16} aria-hidden="true" />
            <div className="notice-copy">
              <p>GateDock v{appUpdate.latestVersion} 可用，当前 v{appUpdate.currentVersion}</p>
            </div>
            <div className="app-update-actions">
              <button type="button" className="btn btn-primary btn-sm" disabled={appUpdating} onClick={() => void installAppUpdate()}>
                {appUpdating ? <Loader2 size={14} className="spin" aria-hidden="true" /> : <Download size={14} aria-hidden="true" />}
                {appUpdating ? "正在下载" : "下载并安装"}
              </button>
              <button type="button" className="btn btn-ghost btn-sm" disabled={appUpdating} onClick={() => setAppUpdateDismissed(true)}>
                忽略
              </button>
            </div>
          </div>
        )}
        {dashboard.warnings.length > 0 && (
          <div className="notice-banner" role="status">
            <AlertTriangle size={16} aria-hidden="true" />
            <div className="notice-copy">
              {dashboard.warnings.map((warning) => (
                <p key={warning}>{warning}</p>
              ))}
            </div>
          </div>
        )}

        <Overview
          dashboard={dashboard}
          activeNode={activeNode}
          activeDelay={activeDelay}
          fastest={fastest}
          testedCount={testedCount}
          protocolCount={protocols.length}
          testingActive={Boolean(activeNode && testingIds.has(activeNode.id))}
          onTestActive={() => {
            if (activeNode) void runNodeTest(activeNode);
          }}
          onSwitchEntry={() => setPaletteOpen(true)}
          onLaunchV2rayN={() => void launchV2rayN()}
        />

        <TrafficStrip
          configPath={dashboard.configPath}
          onOpenConnections={() => setActivePanel("connections")}
          onOpenLogs={() => setActivePanel("logs")}
        />

        <section className="nodes-section" id="nodes-section" aria-label="节点列表">
          <div className="section-head">
            <div>
              <h2>节点列表</h2>
              <p>
                显示 {visibleNodes.length} / {nodes.length} 个节点
                {favoritesOnly ? " · 仅收藏" : ""}
                {virtualNodesActive ? " · 虚拟滚动" : ""}
                {testProgress ? ` · 正在测速 ${testProgress.label} ${testProgress.done}/${testProgress.total}` : ""}
              </p>
            </div>
            <div className="section-actions">
              <div className="view-density-switch" role="group" aria-label="节点列表视图密度">
                <button
                  type="button"
                  className={nodeLayout === "cards" ? "is-active" : ""}
                  aria-pressed={nodeLayout === "cards"}
                  onClick={() => setNodeLayout("cards")}
                  title="卡片视图"
                >
                  <LayoutGrid size={14} aria-hidden="true" />
                  <span>卡片</span>
                </button>
                <button
                  type="button"
                  className={nodeLayout === "compact" ? "is-active" : ""}
                  aria-pressed={nodeLayout === "compact"}
                  onClick={() => setNodeLayout("compact")}
                  title="紧凑表格视图"
                >
                  <List size={14} aria-hidden="true" />
                  <span>紧凑</span>
                </button>
              </div>
              <label className="sort-control" title="节点排序方式">
                <ArrowUpDown size={15} aria-hidden="true" />
                <select
                  value={sortBy}
                  onChange={(e) => setSortBy(e.target.value as SortKey)}
                  aria-label="节点排序方式"
                >
                  <option value="default">v2rayN 默认顺序</option>
                  <option value="delay-asc">延迟从低到高</option>
                  <option value="delay-desc">延迟从高到低</option>
                  <option value="name">名称 A → Z</option>
                  <option value="port">端口从小到大</option>
                </select>
              </label>
              {(dashboard.nodeGroups?.length ?? 0) > 0 && (
                <button
                  type="button"
                  className={`btn btn-secondary btn-sm group-view-toggle ${grouped ? "is-active" : ""}`}
                  aria-pressed={grouped}
                  onClick={() => setGrouped((prev) => !prev)}
                  title="按 v2rayN 订阅分组显示节点"
                >
                  <Layers size={15} aria-hidden="true" />
                  <span>{grouped ? "已分组" : "分组"}</span>
                </button>
              )}
              <label className="sort-control batch-concurrency-control" title="节点批测并发数量（1–8）">
                <span className="batch-concurrency-label">并发</span>
                <select
                  value={delayConcurrency}
                  onChange={(e) => setDelayConcurrency(Number(e.target.value))}
                  disabled={Boolean(testProgress)}
                  aria-label="节点测速并发数"
                >
                  {DELAY_CONCURRENCY_OPTIONS.map((option) => (
                    <option key={option} value={option}>
                      {option}
                    </option>
                  ))}
                </select>
              </label>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={testAllVisible}
                disabled={!visibleNodes.length || Boolean(testProgress)}
              >
                {testProgress ? (
                  <Loader2 size={15} className="btn-spin" aria-hidden="true" />
                ) : (
                  <Zap size={15} aria-hidden="true" />
                )}
                <span>{testProgress ? "测速中…" : "测速当前列表"}</span>
              </button>
              {testProgress && (
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={cancelDelayBatch}
                  disabled={delayStopping}
                >
                  {delayStopping ? (
                    <Loader2 size={15} className="btn-spin" aria-hidden="true" />
                  ) : (
                    <Square size={15} aria-hidden="true" />
                  )}
                  <span>{delayStopping ? "停止中…" : "停止测速"}</span>
                </button>
              )}
            </div>
          </div>

          <div className="toolbar">
            {testProgress && (
              <div
                className="test-progress"
                role="progressbar"
                aria-label={`测速进度 ${testProgress.label}`}
                aria-valuemin={0}
                aria-valuemax={testProgress.total}
                aria-valuenow={testProgress.done}
              >
                <span
                  style={{
                    width: `${testProgress.total > 0 ? Math.round((testProgress.done / testProgress.total) * 100) : 0}%`,
                  }}
                />
              </div>
            )}
            <div className="toolbar-row">
              <SearchBar value={searchQuery} onChange={setSearchQuery} />

              {selectedVisibleNodes.length > 0 ? (
                <div className="selection-bar" role="group" aria-label="已选节点批量操作">
                  <span className="selection-count">
                    已选 <b>{selectedVisibleNodes.length}</b> 个
                  </span>
                  <button
                    type="button"
                    className="btn btn-ghost btn-xs"
                    onClick={selectAllVisibleNodes}
                    disabled={selectedVisibleNodes.length === visibleNodes.length}
                  >
                    全选当前
                  </button>
                  <button
                    type="button"
                    className="btn btn-secondary btn-xs"
                    onClick={testSelectedNodes}
                    disabled={Boolean(testProgress) || selectedVisibleNodes.length === 0}
                  >
                    {testProgress && testProgress.key === "selected" ? (
                      <Loader2 size={12} className="btn-spin" aria-hidden="true" />
                    ) : (
                      <Zap size={12} aria-hidden="true" />
                    )}
                    批量测速
                  </button>
                  <button
                    type="button"
                    className="btn btn-secondary btn-xs"
                    onClick={favoriteSelectedNodes}
                    disabled={selectedVisibleNodes.length === 0}
                  >
                    <Star size={12} aria-hidden="true" />
                    批量收藏
                  </button>
                  <button type="button" className="btn btn-ghost btn-xs" onClick={clearSelectedNodes}>
                    <X size={12} aria-hidden="true" />
                    取消选择
                  </button>
                </div>
              ) : (
                <div className="filter-chips" role="group" aria-label="按协议或收藏筛选">
                  <button
                    type="button"
                    className={`filter-chip ${!favoritesOnly && filterProtocol === "all" ? "is-active" : ""}`}
                    aria-pressed={!favoritesOnly && filterProtocol === "all"}
                    onClick={() => {
                      setFavoritesOnly(false);
                      setFilterProtocol("all");
                    }}
                  >
                    全部
                    <span className="chip-count">{nodes.length}</span>
                  </button>
                  <button
                    type="button"
                    className={`filter-chip chip-favorite ${favoritesOnly ? "is-active" : ""}`}
                    aria-pressed={favoritesOnly}
                    onClick={() => {
                      setFavoritesOnly(true);
                      setFilterProtocol("all");
                    }}
                  >
                    <Star size={13} fill={favoritesOnly ? "currentColor" : "none"} aria-hidden="true" />
                    收藏
                    <span className="chip-count">{favoriteCount}</span>
                  </button>
                  {protocols.map(([protocol, count]) => (
                    <button
                      key={protocol}
                      type="button"
                      className={`filter-chip ${!favoritesOnly && filterProtocol === protocol ? "is-active" : ""}`}
                      aria-pressed={!favoritesOnly && filterProtocol === protocol}
                      onClick={() => {
                        setFavoritesOnly(false);
                        setFilterProtocol(protocol);
                      }}
                    >
                      {protocol === "shadowsocks" ? "SHADOWSOCKS" : protocol.toUpperCase()}
                      <span className="chip-count">{count}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
            <div className="saved-views-bar" role="group" aria-label="节点筛选预设">
              <label className="saved-view-select">
                <BookmarkPlus size={14} aria-hidden="true" />
                <span>预设</span>
                <select
                  value={activeViewId}
                  onChange={(event) => {
                    const id = event.target.value;
                    const view = savedViews.find((item) => item.id === id);
                    if (view) applySavedView(view);
                    else setActiveViewId("");
                  }}
                  aria-label="选择节点筛选预设"
                >
                  <option value="">选择筛选预设（{savedViews.length}）</option>
                  {savedViews.map((view) => (
                    <option key={view.id} value={view.id}>
                      {view.name}
                    </option>
                  ))}
                </select>
              </label>
              <button
                type="button"
                className="btn btn-secondary btn-xs"
                onClick={saveCurrentView}
                disabled={savedViews.length >= 12 && !activeViewId}
                title="将当前搜索语法、协议、收藏筛选和排序保存为预设"
              >
                <BookmarkPlus size={12} aria-hidden="true" />
                保存当前
              </button>
              <button
                type="button"
                className="btn btn-ghost btn-xs"
                onClick={deleteActiveView}
                disabled={!activeViewId}
              >
                <Trash2 size={12} aria-hidden="true" />
                删除
              </button>
              <span className="saved-view-hint" title="在搜索框输入高级筛选语法，可与关键词组合">
                语法：<code>delay&lt;150</code> · <code>proto:vless</code> · <code>group:US</code> · <code>fav:1</code>
              </span>
            </div>
          </div>

          {visibleNodes.length > 0 && grouped && nodeGroupSections.length > 0 ? (
            <div className="node-group-list">
              {nodeGroupSections.map((group) => {
                const collapsed = collapsedGroups.has(group.key);
                const groupProgress = testProgress?.key === group.key ? testProgress : null;
                const groupDelays = group.nodes.map((node) => getDelayView(node, measured[node.id]));
                const validDelays = groupDelays.filter((view) => view.ok && view.delay > 0).map((view) => view.delay);
                const bestDelay = validDelays.length > 0 ? Math.min(...validDelays) : null;
                return (
                  <section className="node-group" key={group.key} aria-label={`${group.name} 节点分组`}>
                    <div className="node-group-head">
                      <button
                        type="button"
                        className="node-group-toggle"
                        aria-expanded={!collapsed}
                        onClick={() => toggleGroupCollapsed(group.key)}
                      >
                        {collapsed ? (
                          <ChevronRight size={16} aria-hidden="true" />
                        ) : (
                          <ChevronDown size={16} aria-hidden="true" />
                        )}
                        <span className="node-group-name">{group.name}</span>
                        <span className="chip-count">{group.nodes.length}</span>
                        <span className="node-group-meta">
                          {groupProgress
                            ? `正在测速 ${groupProgress.done}/${groupProgress.total}`
                            : `已测 ${validDelays.length}/${group.nodes.length}${bestDelay !== null ? ` · 最低 ${bestDelay} ms` : ""}`}
                        </span>
                      </button>
                      <button
                        type="button"
                        className="btn btn-secondary btn-xs"
                        onClick={() => {
                          if (groupProgress) cancelDelayBatch();
                          else void runDelayBatch(group.nodes, group.key, group.name);
                        }}
                        disabled={groupProgress ? delayStopping : Boolean(testProgress)}
                        aria-label={groupProgress ? `停止 ${group.name} 测速` : `测速 ${group.name} 分组`}
                      >
                        {groupProgress ? (
                          delayStopping ? (
                            <Loader2 size={13} className="btn-spin" aria-hidden="true" />
                          ) : (
                            <Square size={13} aria-hidden="true" />
                          )
                        ) : (
                          <Zap size={13} aria-hidden="true" />
                        )}
                        <span>{groupProgress ? (delayStopping ? "停止中…" : "停止测速") : "测速本组"}</span>
                      </button>
                    </div>
                    {!collapsed && renderNodeCollection(group.nodes)}
                  </section>
                );
              })}
            </div>
          ) : visibleNodes.length > 0 ? (
            renderNodeCollection(visibleNodes)
          ) : (
            <div className="empty-state">
              <div className="empty-icon" aria-hidden="true">
                {nodes.length === 0 ? <ShieldCheck size={24} /> : <RotateCcw size={22} />}
              </div>
              <h3>
                {nodes.length === 0
                  ? "数据库里还没有节点"
                  : favoritesOnly && favoriteCount === 0
                    ? "还没有收藏节点"
                    : "没有匹配当前条件的节点"}
              </h3>
              <p>
                {nodes.length === 0
                  ? "请先在 v2rayN 中添加节点或更新订阅，然后点击右上角刷新。"
                  : favoritesOnly && favoriteCount === 0
                    ? "点击节点卡片右上角的星标即可收藏常用节点。"
                    : "换一个关键词，或者清除搜索与协议筛选。"}
              </p>
              {nodes.length > 0 && (
                <button type="button" className="btn btn-secondary btn-sm" onClick={resetFilters}>
                  清除筛选
                </button>
              )}
            </div>
          )}
        </section>

        <footer className="page-footer">
          <span>GateDock · 本地桌面面板</span>
          <span>
            配置变更实时同步 · 自动校准 30s · 最近刷新{" "}
            {new Date(dashboard.refreshedAt * 1000).toLocaleTimeString("zh-CN", { hour12: false })}
            {" "}· Ctrl+K 快捷搜索 · Ctrl+Alt+V 呼出/隐藏 · 关闭窗口最小化到托盘
          </span>
        </footer>
      </main>

      <Suspense fallback={<PanelLoading />}>
        {selectedNode && detailView && (
          <NodeDetail
          node={selectedNode}
          nodes={nodes}
          configPath={dashboard.configPath}
          delay={detailView}
          history={delayHistory[selectedNode.id] ?? []}
          testing={testingIds.has(selectedNode.id)}
          favorite={favorites.has(selectedNode.id)}
          urlBatch={urlBatch}
          onClose={() => setSelectedNodeId(null)}
          onTest={() => void runNodeTest(selectedNode)}
          onToggleFavorite={() => toggleFavorite(selectedNode.id)}
          visibleNodeIds={visibleNodes.map((node) => node.id)}
          favoriteNodeIds={favoriteNodeIds}
          onRunUrlBatch={(request) => void runUrlBatch(request)}
          onCancelUrlBatch={cancelUrlBatch}
          onSelectNode={setSelectedNodeId}
          onSwitched={scheduleRefresh}
          onToast={showToast}
        />
      )}

      {activePanel === "diagnostics" && (
        <DiagnosticsPanel
          configPath={dashboard.configPath}
          onClose={() => setActivePanel(null)}
          onToast={showToast}
          onOpenPanel={(panel) => setActivePanel(panel)}
        />
      )}
      {activePanel === "routing" && (
        <RoutingPanel
          configPath={dashboard.configPath}
          initialEntries={routingPrefill}
          initialDiagTarget={routingDiag?.target ?? ""}
          initialDiagPort={routingDiag?.port ?? ""}
          activeNodeName={dashboard.activeName}
          onClose={() => {
            setActivePanel(null);
            setRoutingPrefill("");
            setRoutingDiag(null);
          }}
          onToast={showToast}
          onRestarted={scheduleRefresh}
        />
      )}
      {activePanel === "connections" && (
        <ConnectionsPanel
          configPath={dashboard.configPath}
          onClose={() => setActivePanel(null)}
          onDirectTarget={openDirectTarget}
          onExplainRoute={openExplainRoute}
          onToast={showToast}
        />
      )}
      {activePanel === "logs" && (
        <LogsPanel configPath={dashboard.configPath} onClose={() => setActivePanel(null)} onToast={showToast} />
      )}
      {activePanel === "history" && (
        <HistoryPanel
          onClose={() => setActivePanel(null)}
          onToast={showToast}
        />
      )}
      {activePanel === "guard" && (
        <GuardPanel
          configPath={dashboard.configPath}
          nodes={nodes}
          activeNodeId={dashboard.activeId}
          onClose={() => setActivePanel(null)}
          onToast={showToast}
          onChanged={scheduleRefresh}
        />
      )}
      {activePanel === "backups" && (
        <BackupCenterPanel
          configPath={dashboard.configPath}
          onClose={() => setActivePanel(null)}
          onToast={showToast}
          onRestored={scheduleRefresh}
        />
      )}
      {activePanel === "standalone" && (
        <Suspense
          fallback={
            <div className="modal-overlay">
              <div className="modal-panel panel-loading" role="status">
                正在加载独立内核面板…
              </div>
            </div>
          }
        >
          <StandalonePanel
            configPath={dashboard.configPath}
            onClose={() => {
              setActivePanel(null);
              void refreshStandaloneMode();
            }}
            onToast={showToast}
          />
        </Suspense>
      )}

      {paletteOpen && (
        <CommandPalette
          open={paletteOpen}
          configPath={dashboard.configPath}
          nodes={nodes}
          activeId={dashboard.activeId}
          theme={theme}
          autostart={autostart}
          onClose={() => setPaletteOpen(false)}
          onOpenNode={(nodeId) => {
            setActivePanel(null);
            setSelectedNodeId(nodeId);
            setPaletteOpen(false);
          }}
          onSwitchNode={(node) => void switchActiveFromPalette(node)}
          onOpenPanel={(panel) => {
            setSelectedNodeId(null);
            if (panel === "routing") {
              setRoutingPrefill("");
              setRoutingDiag(null);
            }
            setActivePanel(panel);
            setPaletteOpen(false);
          }}
          onRefresh={() => {
            setPaletteOpen(false);
            void refresh();
          }}
          onToggleTheme={() => {
            setPaletteOpen(false);
            setThemePreference(nextThemePref(themePref));
          }}
          onOpenFolder={() => {
            setPaletteOpen(false);
            void openConfigFolder();
          }}
          onToggleAutostart={() => {
            setPaletteOpen(false);
            void toggleAutostart();
          }}
        />
      )}

      {onboardingOpen && (
        <OnboardingWizard
          onClose={dismissOnboarding}
          onChooseFolder={() => {
            dismissOnboarding();
            void chooseFolder();
          }}
          onOpenStandalone={() => {
            dismissOnboarding();
            setActivePanel("standalone");
          }}
        />
      )}
      </Suspense>

      {toast && (
        <div className="toast" role="status">
          {toast}
        </div>
      )}
    </div>
  );
}

export default App;
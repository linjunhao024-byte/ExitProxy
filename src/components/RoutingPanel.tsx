import { useEffect, useRef, useState, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  Copy,
  GitBranch,
  Info,
  Loader2,
  Pencil,
  Plus,
  Power,
  RefreshCw,
  RotateCw,
  Save,
  Search,
  ShieldCheck,
  Trash2,
  XCircle,
} from "lucide-react";
import Modal from "./Modal";
import type { RouteMatchResult, RouteRuleIssue, RoutingRuleInfo, RoutingRulePatch, RoutingView } from "../types";
import { copyToClipboard, formatRefreshTime } from "../utils";

interface RoutingPanelProps {
  configPath: string;
  initialEntries?: string;
  initialDiagTarget?: string;
  initialDiagPort?: string;
  activeNodeName?: string;
  onClose: () => void;
  onToast: (message: string) => void;
  onRestarted: () => void;
}

interface RuleDraft {
  remarks: string;
  outboundTag: string;
  enabled: boolean;
  domainsText: string;
  ipsText: string;
  ports: string;
  network: string;
  processesText: string;
}

interface DiffItem {
  kind: "add" | "remove" | "change";
  text: string;
}

const OUTBOUND_LABEL: Record<string, string> = {
  direct: "直连",
  proxy: "代理",
  block: "阻断",
};

function outboundLabel(tag: string): string {
  return OUTBOUND_LABEL[tag.toLowerCase()] ?? tag.toUpperCase();
}

function outboundClass(tag: string): string {
  const key = tag.toLowerCase();
  if (key === "direct" || key === "proxy" || key === "block") return `is-${key}`;
  return "is-unknown";
}

function issueKindLabel(kind: string): string {
  if (kind === "conflict") return "冲突";
  if (kind === "duplicate") return "重复";
  if (kind === "unreachable") return "不可达";
  return kind.toUpperCase();
}

function ruleEntries(rule: RoutingRuleInfo): Array<{ value: string; kind: "domain" | "ip" }> {
  return [
    ...rule.domains.map((value) => ({ value, kind: "domain" as const })),
    ...rule.ips.map((value) => ({ value, kind: "ip" as const })),
  ];
}

function splitEditLines(raw: string): string[] {
  return raw
    .split(/[\r\n,，]+/)
    .map((value) => value.trim())
    .filter(Boolean);
}

function draftFromRule(rule: RoutingRuleInfo): RuleDraft {
  return {
    remarks: rule.remarks,
    outboundTag: (rule.outboundTag || "direct").toLowerCase(),
    enabled: rule.enabled,
    domainsText: rule.domains.join("\n"),
    ipsText: rule.ips.join("\n"),
    ports: rule.ports,
    network: rule.network.toLowerCase(),
    processesText: rule.processes.join("\n"),
  };
}

function patchFromDraft(draft: RuleDraft): RoutingRulePatch {
  return {
    remarks: draft.remarks,
    outboundTag: draft.outboundTag,
    enabled: draft.enabled,
    domains: splitEditLines(draft.domainsText),
    ips: splitEditLines(draft.ipsText),
    ports: draft.ports,
    network: draft.network,
    processes: splitEditLines(draft.processesText),
  };
}

function listDiff(before: string[], after: string[], label: string): DiffItem[] {
  const beforeMap = new Map(before.map((value) => [value.toLowerCase(), value]));
  const afterMap = new Map(after.map((value) => [value.toLowerCase(), value]));
  const diff: DiffItem[] = [];
  for (const [key, value] of beforeMap) {
    if (!afterMap.has(key)) diff.push({ kind: "remove", text: `移除${label}：${value}` });
  }
  for (const [key, value] of afterMap) {
    if (!beforeMap.has(key)) diff.push({ kind: "add", text: `添加${label}：${value}` });
  }
  return diff;
}

function buildRuleDiff(rule: RoutingRuleInfo, draft: RuleDraft): DiffItem[] {
  const diff: DiffItem[] = [];
  if (rule.remarks.trim() !== draft.remarks.trim()) {
    diff.push({
      kind: "change",
      text: `备注：${rule.remarks.trim() || "（空）"} → ${draft.remarks.trim() || "（空）"}`,
    });
  }
  if (rule.outboundTag.toLowerCase() !== draft.outboundTag.toLowerCase()) {
    diff.push({
      kind: "change",
      text: `出站：${outboundLabel(rule.outboundTag)} → ${outboundLabel(draft.outboundTag)}`,
    });
  }
  if (rule.enabled !== draft.enabled) {
    diff.push({
      kind: "change",
      text: `状态：${rule.enabled ? "启用" : "禁用"} → ${draft.enabled ? "启用" : "禁用"}`,
    });
  }
  diff.push(...listDiff(rule.domains, splitEditLines(draft.domainsText), "域名"));
  diff.push(...listDiff(rule.ips, splitEditLines(draft.ipsText), "IP"));
  if (rule.ports.trim() !== draft.ports.trim()) {
    diff.push({
      kind: "change",
      text: `端口：${rule.ports.trim() || "（空）"} → ${draft.ports.trim() || "（空）"}`,
    });
  }
  if (rule.network.toLowerCase() !== draft.network.toLowerCase()) {
    diff.push({
      kind: "change",
      text: `网络：${rule.network || "（全部）"} → ${draft.network || "（全部）"}`,
    });
  }
  diff.push(...listDiff(rule.processes, splitEditLines(draft.processesText), "进程"));
  return diff;
}

export default function RoutingPanel({
  configPath,
  initialEntries = "",
  initialDiagTarget = "",
  initialDiagPort = "",
  activeNodeName = "",
  onClose,
  onToast,
  onRestarted,
}: RoutingPanelProps) {
  const [view, setView] = useState<RoutingView | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [entries, setEntries] = useState(initialEntries);
  const [remarks, setRemarks] = useState("");
  const [prefilled, setPrefilled] = useState(Boolean(initialEntries.trim()));
  const [saving, setSaving] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [editingIndex, setEditingIndex] = useState<number | null>(null);
  const [editDraft, setEditDraft] = useState<RuleDraft | null>(null);
  const [editSaving, setEditSaving] = useState(false);
  const [editError, setEditError] = useState<string | null>(null);
  const [confirmRestart, setConfirmRestart] = useState(false);
  const [restarting, setRestarting] = useState(false);
  const [diagTarget, setDiagTarget] = useState(initialDiagTarget);
  const [diagPort, setDiagPort] = useState(initialDiagPort);
  const [diagNetwork, setDiagNetwork] = useState("");
  const [diagProcess, setDiagProcess] = useState("");
  const [diagBusy, setDiagBusy] = useState(false);
  const [diagError, setDiagError] = useState<string | null>(null);
  const [diagResult, setDiagResult] = useState<RouteMatchResult | null>(null);
  const autoDiagRef = useRef(false);
  const mounted = useRef(true);

  useEffect(() => {
    mounted.current = true;
    void load();
    return () => {
      mounted.current = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function load() {
    setLoading(true);
    setError(null);
    try {
      const data = await invoke<RoutingView>("get_routing_rules", { configPath });
      if (mounted.current) {
        setView(data);
        setDiagResult(null);
        setDiagError(null);
        setEditingIndex(null);
        setEditDraft(null);
        setEditError(null);
        setConfirmDeleteId(null);
      }
    } catch (err) {
      if (mounted.current) setError(String(err));
    } finally {
      if (mounted.current) setLoading(false);
    }
  }

  async function diagnose(
    targetText: string,
    portText: string,
    networkValue: string,
    processValue: string,
  ) {
    if (!view || diagBusy) return;
    setDiagError(null);
    const trimmedTarget = targetText.trim();
    if (!trimmedTarget) {
      setDiagError("请输入要诊断的域名、网址或 IP。");
      return;
    }
    let portValue: number | null = null;
    if (portText.trim()) {
      const parsed = Number(portText.trim());
      if (!Number.isInteger(parsed) || parsed < 1 || parsed > 65535) {
        setDiagError("端口需为 1-65535 的整数。");
        return;
      }
      portValue = parsed;
    }
    setDiagBusy(true);
    try {
      const result = await invoke<RouteMatchResult>("diagnose_routing", {
        configPath,
        routingId: view.routingId,
        target: trimmedTarget,
        port: portValue,
        network: networkValue,
        process: processValue.trim(),
      });
      if (!mounted.current) return;
      setDiagResult(result);
      setDiagError(null);
    } catch (err) {
      if (!mounted.current) return;
      setDiagResult(null);
      setDiagError(String(err));
    } finally {
      if (mounted.current) setDiagBusy(false);
    }
  }

  useEffect(() => {
    if (!view || autoDiagRef.current || !initialDiagTarget.trim()) return;
    autoDiagRef.current = true;
    void diagnose(initialDiagTarget, initialDiagPort, "", "");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, initialDiagTarget, initialDiagPort]);

  async function submitDiagnosis(e: FormEvent) {
    e.preventDefault();
    await diagnose(diagTarget, diagPort, diagNetwork, diagProcess);
  }

  async function copyDiagResult() {
    if (!diagResult) return;
    const text = [
      `目标：${diagResult.host}${diagResult.port ? `:${diagResult.port}` : ""}`,
      `命中：${diagResult.summary}`,
      `出口：${outboundLabel(diagResult.outboundTag)}`,
      diagResult.matchedOn.length > 0 ? `依据：${diagResult.matchedOn.join("；")}` : "",
      `评估 ${diagResult.evaluatedRules} 条 · 跳过 ${diagResult.skippedRules} 条`,
    ]
      .filter(Boolean)
      .join("\n");
    const ok = await copyToClipboard(text);
    onToast(ok ? "已复制路由命中结论" : "复制失败，请检查剪贴板权限");
  }

  async function submitRule(e: FormEvent) {
    e.preventDefault();
    if (!view || saving || editSaving || busyAction) return;
    setActionError(null);
    if (!entries.trim()) {
      setActionError("请输入至少一个域名或 IP。");
      return;
    }
    setSaving(true);
    try {
      const next = await invoke<RoutingView>("add_direct_rule", {
        configPath,
        routingId: view.routingId,
        entries,
        remarks,
      });
      if (!mounted.current) return;
      setView(next);
      setDiagResult(null);
      setDiagError(null);
      setEntries("");
      setRemarks("");
      setPrefilled(false);
      setEditingIndex(null);
      setEditDraft(null);
      setEditError(null);
      onToast("直连规则已写入数据库；重启 v2rayN 服务后生效");
    } catch (err) {
      if (mounted.current) setActionError(String(err));
    } finally {
      if (mounted.current) setSaving(false);
    }
  }

  async function removeRule(ruleId: string) {
    if (!view || deletingId) return;
    setDeletingId(ruleId);
    try {
      const next = await invoke<RoutingView>("delete_webui_rule", {
        configPath,
        routingId: view.routingId,
        ruleId,
      });
      if (!mounted.current) return;
      setView(next);
      setDiagResult(null);
      setConfirmDeleteId(null);
      onToast("已删除该 WebUI 直连规则；重启 v2rayN 服务后生效");
    } catch (err) {
      onToast(`删除失败：${err}`);
    } finally {
      if (mounted.current) setDeletingId(null);
    }
  }

  async function moveRule(index: number, direction: "up" | "down") {
    if (!view || busyAction) return;
    setBusyAction(`move:${index}:${direction}`);
    try {
      const next = await invoke<RoutingView>("move_routing_rule", {
        configPath,
        routingId: view.routingId,
        index,
        direction,
      });
      if (!mounted.current) return;
      setView(next);
      setDiagResult(null);
      onToast(direction === "up" ? "已上移规则，优先级提高；重启 v2rayN 服务后生效" : "已下移规则，优先级降低；重启 v2rayN 服务后生效");
    } catch (err) {
      onToast(`调整顺序失败：${err}`);
    } finally {
      if (mounted.current) setBusyAction(null);
    }
  }

  async function toggleRule(index: number, nextEnabled: boolean) {
    if (!view || busyAction) return;
    setBusyAction(`toggle:${index}`);
    try {
      const next = await invoke<RoutingView>("set_routing_rule_enabled", {
        configPath,
        routingId: view.routingId,
        index,
        enabled: nextEnabled,
      });
      if (!mounted.current) return;
      setView(next);
      setDiagResult(null);
      onToast(nextEnabled ? "已启用该规则；重启 v2rayN 服务后生效" : "已禁用该规则；重启 v2rayN 服务后生效");
    } catch (err) {
      onToast(`切换规则状态失败：${err}`);
    } finally {
      if (mounted.current) setBusyAction(null);
    }
  }

  function startEdit(index: number, rule: RoutingRuleInfo) {
    setEditingIndex(index);
    setEditDraft(draftFromRule(rule));
    setEditError(null);
    setConfirmDeleteId(null);
    setActionError(null);
  }

  function cancelEdit() {
    setEditingIndex(null);
    setEditDraft(null);
    setEditError(null);
  }

  function updateEditDraft(patch: Partial<RuleDraft>) {
    setEditDraft((prev) => (prev ? { ...prev, ...patch } : prev));
  }

  async function saveEdit(index: number) {
    if (!view || !editDraft || editSaving) return;
    const rule = view.rules[index];
    if (!rule) return;
    if (buildRuleDiff(rule, editDraft).length === 0) {
      onToast("没有检测到修改");
      return;
    }
    setEditSaving(true);
    setEditError(null);
    try {
      const next = await invoke<RoutingView>("update_routing_rule", {
        configPath,
        routingId: view.routingId,
        index,
        rule: patchFromDraft(editDraft),
      });
      if (!mounted.current) return;
      setView(next);
      setDiagResult(null);
      setEditingIndex(null);
      setEditDraft(null);
      onToast("规则修改已保存；重启 v2rayN 服务后生效");
    } catch (err) {
      if (mounted.current) setEditError(String(err));
    } finally {
      if (mounted.current) setEditSaving(false);
    }
  }

  async function restartCore() {
    if (restarting) return;
    setActionError(null);
    setRestarting(true);
    try {
      const message = await invoke<string>("restart_v2rayn", { configPath });
      if (!mounted.current) return;
      setConfirmRestart(false);
      onToast(message);
      onRestarted();
    } catch (err) {
      if (mounted.current) setActionError(String(err));
    } finally {
      if (mounted.current) setRestarting(false);
    }
  }

  const actionsLocked = busyAction !== null || editSaving || editingIndex !== null;
  const currentDraft = editDraft;
  const outboundOptions = ["direct", "proxy", "block"];
  if (currentDraft && currentDraft.outboundTag && !outboundOptions.includes(currentDraft.outboundTag)) {
    outboundOptions.push(currentDraft.outboundTag);
  }
  const networkOptions = ["", "tcp", "udp", "tcp,udp"];
  if (currentDraft && currentDraft.network && !networkOptions.includes(currentDraft.network)) {
    networkOptions.push(currentDraft.network);
  }
  const issuesByRule = new Map<number, RouteRuleIssue[]>();
  for (const issue of view?.issues ?? []) {
    const list = issuesByRule.get(issue.ruleIndex) ?? [];
    list.push(issue);
    issuesByRule.set(issue.ruleIndex, list);
  }

  return (
    <Modal
      title="路由与直连规则"
      eyebrow="Routing"
      icon={<GitBranch size={19} aria-hidden="true" />}
      size="xl"
      onClose={onClose}
      subtitle={
        view
          ? `${view.routingName} · 共 ${view.ruleNum} 条规则 · ${formatRefreshTime(view.refreshedAt)} 读取`
          : "正在读取当前启用的路由规则…"
      }
      footer={
        view ? (
          confirmRestart ? (
            <>
              <span className="foot-warning">
                <AlertTriangle size={14} aria-hidden="true" />
                重启会短暂中断当前连接
              </span>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => setConfirmRestart(false)}
                disabled={restarting}
              >
                取消
              </button>
              <button type="button" className="btn btn-primary btn-sm" onClick={() => void restartCore()} disabled={restarting}>
                {restarting ? (
                  <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                ) : (
                  <RotateCw size={14} aria-hidden="true" />
                )}
                {restarting ? "正在重启…" : "确认重启 v2rayN"}
              </button>
            </>
          ) : (
            <>
              <button type="button" className="btn btn-secondary btn-sm" onClick={() => void load()} disabled={loading}>
                <RefreshCw size={14} className={loading ? "btn-spin" : ""} aria-hidden="true" />
                重新读取
              </button>
              <button type="button" className="btn btn-secondary btn-sm" onClick={() => setConfirmRestart(true)}>
                <RotateCw size={14} aria-hidden="true" />
                重启 v2rayN 服务
              </button>
            </>
          )
        ) : undefined
      }
    >
      {loading && !view ? (
        <div className="panel-empty">
          <Loader2 size={20} className="btn-spin" aria-hidden="true" />
          <span>正在解析路由规则…</span>
        </div>
      ) : error ? (
        <div className="panel-error">
          <XCircle size={18} aria-hidden="true" />
          <span>{error}</span>
        </div>
      ) : view ? (
        <>
          <div className="inline-note">
            <Info size={15} aria-hidden="true" />
            <span>
              新增规则会插在规则列表最前面优先匹配；所有写操作（新增、编辑、启停、移动、删除）都会先自动备份 <code>guiNDB.db</code>；修改后需重启 v2rayN 服务才会生效。
            </span>
          </div>

          <section className="route-diag" aria-label="路由命中诊断">
            <div className="route-diag-head">
              <div className="route-diag-title">
                <span className="route-diag-icon" aria-hidden="true">
                  <Search size={16} />
                </span>
                <div>
                  <strong>命中诊断</strong>
                  <p>按当前规则顺序预演域名、网址或 IP 的命中规则与最终出口</p>
                </div>
              </div>
            </div>
            <form className="route-diag-form" onSubmit={(e) => void submitDiagnosis(e)}>
              <input
                className="route-input route-diag-target"
                type="text"
                value={diagTarget}
                onChange={(e) => setDiagTarget(e.target.value)}
                placeholder="example.com 或 https://example.com/path"
                aria-label="诊断目标"
                spellCheck={false}
              />
              <input
                className="route-input route-diag-port"
                type="text"
                inputMode="numeric"
                value={diagPort}
                onChange={(e) => setDiagPort(e.target.value)}
                placeholder="端口"
                aria-label="诊断端口（可选）"
              />
              <select
                className="route-input route-diag-net"
                value={diagNetwork}
                onChange={(e) => setDiagNetwork(e.target.value)}
                aria-label="诊断网络类型"
              >
                <option value="">网络自动</option>
                <option value="tcp">TCP</option>
                <option value="udp">UDP</option>
              </select>
              <input
                className="route-input route-diag-proc"
                type="text"
                value={diagProcess}
                onChange={(e) => setDiagProcess(e.target.value)}
                placeholder="进程（可选，如 chrome.exe）"
                aria-label="诊断进程（可选）"
                spellCheck={false}
              />
              <button type="submit" className="btn btn-secondary btn-sm" disabled={diagBusy}>
                {diagBusy ? (
                  <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                ) : (
                  <Search size={14} aria-hidden="true" />
                )}
                {diagBusy ? "诊断中…" : "诊断命中"}
              </button>
            </form>
            {diagError && (
              <div className="route-error" role="alert">
                <XCircle size={14} aria-hidden="true" />
                <span>{diagError}</span>
              </div>
            )}
            {diagResult && (
              <div className="route-diag-result" aria-live="polite">
                <div className="route-diag-result-head">
                  <span className="route-diag-out-label">最终出口</span>
                  <span className={`route-tag ${outboundClass(diagResult.outboundTag)}`}>
                    {outboundLabel(diagResult.outboundTag)}
                  </span>
                  <strong>{diagResult.summary}</strong>
                  <span className="mini-tag mini-tag-quiet">
                    {diagResult.usedDefault
                      ? "默认出站"
                      : `命中第 ${(diagResult.matchedRuleIndex ?? 0) + 1} 条`}
                  </span>
                  <button type="button" className="btn btn-ghost btn-xs route-diag-copy" onClick={() => void copyDiagResult()}>
                    <Copy size={12} aria-hidden="true" />
                    复制结论
                  </button>
                </div>
                <div className="route-diag-chain" aria-label="命中路径">
                  <div className="route-chain-node">
                    <small>目标</small>
                    <strong>{diagResult.host}{diagResult.port ? `:${diagResult.port}` : ""}</strong>
                    <span>{diagResult.kind === "ip" ? "IP" : "域名"}</span>
                  </div>
                  <span className="route-chain-arrow" aria-hidden="true">→</span>
                  <div className="route-chain-node">
                    <small>命中规则</small>
                    <strong>
                      {diagResult.usedDefault
                        ? "默认出站"
                        : `#${(diagResult.matchedRuleIndex ?? 0) + 1} ${diagResult.matchedRemarks || "未备注"}`}
                    </strong>
                    <span>{diagResult.matchedOn.length > 0 ? diagResult.matchedOn.join(" · ") : "无条件限制"}</span>
                  </div>
                  <span className="route-chain-arrow" aria-hidden="true">→</span>
                  <div className="route-chain-node">
                    <small>最终出口</small>
                    <strong>{outboundLabel(diagResult.outboundTag)}</strong>
                    <span>
                      {diagResult.outboundTag.toLowerCase() === "proxy" && activeNodeName
                        ? `当前节点：${activeNodeName}`
                        : diagResult.outboundTag.toLowerCase() === "proxy"
                          ? "经代理出站"
                          : `出站标签：${diagResult.outboundTag}`}
                    </span>
                  </div>
                </div>
                <div className="route-diag-meta">
                  <span>
                    目标：{diagResult.host}
                    {diagResult.port ? `:${diagResult.port}` : ""}（{diagResult.kind === "ip" ? "IP" : "域名"}）
                  </span>
                  <span>
                    评估 {diagResult.evaluatedRules} 条 · 跳过 {diagResult.skippedRules} 条
                  </span>
                  {diagResult.network && <span>网络：{diagResult.network.toUpperCase()}</span>}
                  {diagResult.process && <span>进程：{diagResult.process}</span>}
                </div>
                {diagResult.matchedOn.length > 0 && (
                  <div className="route-chips route-diag-reasons">
                    {diagResult.matchedOn.map((reason) => (
                      <span key={reason} className="route-chip mono">
                        {reason}
                      </span>
                    ))}
                  </div>
                )}
                {diagResult.skippedRules > 0 && (
                  <p className="route-diag-note">
                    <AlertTriangle size={13} aria-hidden="true" />
                    <span>
                      有 {diagResult.skippedRules} 条规则依赖 GeoSite/GeoIP、DNS 解析或缺失的端口/进程条件，已跳过；实际运行时可能提前命中，结果仅供参考。
                    </span>
                  </p>
                )}
              </div>
            )}
          </section>

          <section className={`route-check ${view.issues.length === 0 ? "is-ok" : "has-issues"}`} aria-label="规则体检">
            <div className="route-check-head">
              <div className="route-check-title">
                {view.issues.length === 0 ? (
                  <ShieldCheck size={16} aria-hidden="true" />
                ) : (
                  <AlertTriangle size={16} aria-hidden="true" />
                )}
                <strong>规则体检</strong>
              </div>
              <span>
                {view.issues.length === 0
                  ? "未发现重复、冲突或不可达规则"
                  : `发现 ${view.issues.length} 项需关注`}
              </span>
            </div>
            {view.issues.length > 0 && (
              <ul className="route-issue-list">
                {view.issues.map((issue, issueIndex) => (
                  <li
                    key={`${issue.kind}-${issue.ruleIndex}-${issue.relatedIndex ?? "x"}-${issueIndex}`}
                    className={`route-issue-item is-${issue.severity}`}
                  >
                    <span className={`route-issue-kind is-${issue.kind}`}>{issueKindLabel(issue.kind)}</span>
                    <span>{issue.message}</span>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <form className="route-form" onSubmit={(e) => void submitRule(e)}>
            <div className="route-form-head">
              <strong>添加本地直连</strong>
              <span>支持域名、完整网址、IP 或 CIDR，每行一个</span>
            </div>
            {prefilled && (
              <div className="inline-note">
                <Info size={15} aria-hidden="true" />
                <span>
                  已从活动连接填入 <code>{initialEntries}</code>，确认后点击“添加直连规则”即可。
                </span>
              </div>
            )}
            <textarea
              className="route-textarea"
              value={entries}
              onChange={(e) => setEntries(e.target.value)}
              placeholder={"client.falixnodes.net\nhttps://code.phanthy.com/\n203.0.113.10"}
              rows={4}
              spellCheck={false}
              autoFocus={prefilled}
              aria-label="直连域名或 IP 列表"
            />
            <div className="route-form-row">
              <input
                className="route-input"
                type="text"
                value={remarks}
                onChange={(e) => setRemarks(e.target.value)}
                placeholder="备注（可选，例如 Falix 直连）"
                aria-label="直连规则备注"
              />
              <button type="submit" className="btn btn-primary btn-sm" disabled={saving || editSaving || busyAction !== null}>
                {saving ? (
                  <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                ) : (
                  <Plus size={14} aria-hidden="true" />
                )}
                {saving ? "保存中…" : "添加直连规则"}
              </button>
            </div>
            {actionError && (
              <div className="route-error" role="alert">
                <XCircle size={14} aria-hidden="true" />
                <span>{actionError}</span>
              </div>
            )}
          </form>

          <div className="route-list-head">
            <strong>规则列表</strong>
            <span>按匹配优先级从高到低排列 · 可上移/下移、启停或编辑</span>
          </div>
          <ol className="route-list">
            {view.rules.map((rule, index) => {
              const entriesList = ruleEntries(rule);
              const ruleIssues = issuesByRule.get(index) ?? [];
              const isDeleting = deletingId === rule.id;
              const isEditing = editingIndex === index;
              const diff = isEditing && editDraft ? buildRuleDiff(rule, editDraft) : [];
              const moveUpBusy = busyAction === `move:${index}:up`;
              const moveDownBusy = busyAction === `move:${index}:down`;
              const toggleBusy = busyAction === `toggle:${index}`;
              return (
                <li
                  key={`${rule.id || "rule"}-${index}`}
                  className={`route-item ${rule.enabled ? "" : "is-disabled"} ${isEditing ? "is-editing" : ""} ${ruleIssues.length > 0 ? "has-issue" : ""}`}
                >
                  <div className="route-index" aria-hidden="true">
                    {index + 1}
                  </div>
                  <div className="route-main">
                    <div className="route-title-row">
                      <span className={`route-tag ${outboundClass(rule.outboundTag)}`}>
                        {outboundLabel(rule.outboundTag)}
                      </span>
                      <strong className="route-remarks">{rule.remarks || "未命名规则"}</strong>
                      {!rule.enabled && <span className="mini-tag mini-tag-quiet">已禁用</span>}
                      {rule.managed && <span className="managed-badge">WebUI 添加</span>}
                      {ruleIssues.length > 0 && (
                        <span
                          className={`route-issue-badge is-${ruleIssues[0].kind}`}
                          title={ruleIssues.map((issue) => issue.message).join("\n")}
                        >
                          <AlertTriangle size={11} aria-hidden="true" />
                          {issueKindLabel(ruleIssues[0].kind)}
                        </span>
                      )}
                      <div className="route-actions">
                        <button
                          type="button"
                          className="btn btn-ghost btn-icon btn-xs"
                          onClick={() => void moveRule(index, "up")}
                          disabled={actionsLocked || index === 0}
                          aria-label="上移规则，提高匹配优先级"
                          title="上移（提高优先级）"
                        >
                          {moveUpBusy ? (
                            <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                          ) : (
                            <ArrowUp size={14} aria-hidden="true" />
                          )}
                        </button>
                        <button
                          type="button"
                          className="btn btn-ghost btn-icon btn-xs"
                          onClick={() => void moveRule(index, "down")}
                          disabled={actionsLocked || index === view.rules.length - 1}
                          aria-label="下移规则，降低匹配优先级"
                          title="下移（降低优先级）"
                        >
                          {moveDownBusy ? (
                            <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                          ) : (
                            <ArrowDown size={14} aria-hidden="true" />
                          )}
                        </button>
                        <button
                          type="button"
                          className="btn btn-ghost btn-icon btn-xs"
                          onClick={() => void toggleRule(index, !rule.enabled)}
                          disabled={actionsLocked}
                          aria-label={rule.enabled ? "禁用这条规则" : "启用这条规则"}
                          title={rule.enabled ? "禁用这条规则" : "启用这条规则"}
                        >
                          {toggleBusy ? (
                            <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                          ) : (
                            <Power size={14} aria-hidden="true" />
                          )}
                        </button>
                        <button
                          type="button"
                          className="btn btn-ghost btn-icon btn-xs"
                          onClick={() => startEdit(index, rule)}
                          disabled={actionsLocked}
                          aria-label="编辑这条规则"
                          title="编辑这条规则"
                        >
                          <Pencil size={14} aria-hidden="true" />
                        </button>
                        {rule.managed && (
                          <button
                            type="button"
                            className="btn btn-ghost btn-icon btn-xs"
                            onClick={() => setConfirmDeleteId(rule.id)}
                            disabled={actionsLocked || isDeleting}
                            aria-label="删除这条 WebUI 直连规则"
                            title="删除这条 WebUI 直连规则"
                          >
                            {isDeleting ? (
                              <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                            ) : (
                              <Trash2 size={14} aria-hidden="true" />
                            )}
                          </button>
                        )}
                      </div>
                    </div>

                    {!isEditing && entriesList.length > 0 && (
                      <div className="route-chips">
                        {entriesList.map((entry) => (
                          <span key={`${entry.kind}-${entry.value}`} className="route-chip mono">
                            {entry.value}
                          </span>
                        ))}
                      </div>
                    )}

                    {!isEditing && (rule.ports || rule.network || rule.processes.length > 0) && (
                      <div className="route-meta">
                        {rule.network && <span>网络：{rule.network.toUpperCase()}</span>}
                        {rule.ports && <span>端口：{rule.ports}</span>}
                        {rule.processes.map((proc) => (
                          <span key={proc} className="route-proc" title={proc}>
                            进程：{proc}
                          </span>
                        ))}
                      </div>
                    )}

                    {isEditing && editDraft && (
                      <div className="route-edit">
                        <div className="route-edit-grid">
                          <label className="route-field route-field-wide">
                            <span>备注</span>
                            <input
                              className="route-input"
                              type="text"
                              value={editDraft.remarks}
                              onChange={(e) => updateEditDraft({ remarks: e.target.value })}
                              placeholder="规则备注"
                            />
                          </label>
                          <label className="route-field">
                            <span>出站</span>
                            <select
                              className="route-input"
                              value={editDraft.outboundTag}
                              onChange={(e) => updateEditDraft({ outboundTag: e.target.value })}
                            >
                              {outboundOptions.map((tag) => (
                                <option key={tag} value={tag}>
                                  {outboundLabel(tag)}
                                  {!["direct", "proxy", "block"].includes(tag) ? "（当前）" : ""}
                                </option>
                              ))}
                            </select>
                          </label>
                          <label className="route-field route-field-check">
                            <input
                              type="checkbox"
                              checked={editDraft.enabled}
                              onChange={(e) => updateEditDraft({ enabled: e.target.checked })}
                            />
                            <span>启用规则</span>
                          </label>
                        </div>

                        <div className="route-edit-grid route-edit-grid-2">
                          <label className="route-field">
                            <span>域名（每行一个，支持 domain: / full: / 正则）</span>
                            <textarea
                              className="route-textarea route-edit-textarea"
                              rows={3}
                              value={editDraft.domainsText}
                              onChange={(e) => updateEditDraft({ domainsText: e.target.value })}
                              placeholder={"domain:example.com\nfull:api.example.com"}
                              spellCheck={false}
                            />
                          </label>
                          <label className="route-field">
                            <span>IP / CIDR（每行一个，支持 geoip:）</span>
                            <textarea
                              className="route-textarea route-edit-textarea"
                              rows={3}
                              value={editDraft.ipsText}
                              onChange={(e) => updateEditDraft({ ipsText: e.target.value })}
                              placeholder={"203.0.113.10\n192.0.2.0/24"}
                              spellCheck={false}
                            />
                          </label>
                        </div>

                        <div className="route-edit-grid">
                          <label className="route-field">
                            <span>端口</span>
                            <input
                              className="route-input"
                              type="text"
                              value={editDraft.ports}
                              onChange={(e) => updateEditDraft({ ports: e.target.value })}
                              placeholder="例如 443,80 或 0-65535"
                            />
                          </label>
                          <label className="route-field">
                            <span>网络</span>
                            <select
                              className="route-input"
                              value={editDraft.network}
                              onChange={(e) => updateEditDraft({ network: e.target.value })}
                            >
                              {networkOptions.map((value) => (
                                <option key={value || "all"} value={value}>
                                  {value === "" ? "全部网络" : value.toUpperCase()}
                                </option>
                              ))}
                            </select>
                          </label>
                          <label className="route-field">
                            <span>进程（每行一个）</span>
                            <textarea
                              className="route-textarea route-edit-textarea"
                              rows={2}
                              value={editDraft.processesText}
                              onChange={(e) => updateEditDraft({ processesText: e.target.value })}
                              placeholder={"chrome.exe"}
                              spellCheck={false}
                            />
                          </label>
                        </div>

                        <div className="route-diff">
                          <div className="route-diff-head">
                            <strong>修改对比预览</strong>
                            <span>保存前自动备份 guiNDB.db</span>
                          </div>
                          {diff.length === 0 ? (
                            <p className="route-diff-empty">未检测到修改</p>
                          ) : (
                            <ul className="route-diff-list">
                              {diff.map((item, diffIndex) => (
                                <li key={`${item.kind}-${diffIndex}`} className={`route-diff-item is-${item.kind}`}>
                                  <span className="route-diff-mark" aria-hidden="true">
                                    {item.kind === "add" ? "+" : item.kind === "remove" ? "-" : "~"}
                                  </span>
                                  <span>{item.text}</span>
                                </li>
                              ))}
                            </ul>
                          )}
                        </div>

                        {editError && (
                          <div className="route-error" role="alert">
                            <XCircle size={14} aria-hidden="true" />
                            <span>{editError}</span>
                          </div>
                        )}
                        <div className="route-edit-actions">
                          <button type="button" className="btn btn-ghost btn-sm" onClick={cancelEdit} disabled={editSaving}>
                            取消
                          </button>
                          <button
                            type="button"
                            className="btn btn-primary btn-sm"
                            onClick={() => void saveEdit(index)}
                            disabled={editSaving || diff.length === 0}
                          >
                            {editSaving ? (
                              <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                            ) : (
                              <Save size={14} aria-hidden="true" />
                            )}
                            {editSaving ? "保存中…" : "保存修改"}
                          </button>
                        </div>
                      </div>
                    )}

                    {!isEditing && confirmDeleteId === rule.id && (
                      <div className="inline-confirm">
                        <span>确认删除这条由 WebUI 添加的直连规则？</span>
                        <button
                          type="button"
                          className="btn btn-ghost btn-xs"
                          onClick={() => setConfirmDeleteId(null)}
                          disabled={isDeleting}
                        >
                          取消
                        </button>
                        <button
                          type="button"
                          className="btn btn-danger btn-xs"
                          onClick={() => void removeRule(rule.id)}
                          disabled={isDeleting}
                        >
                          {isDeleting ? "删除中…" : "确认删除"}
                        </button>
                      </div>
                    )}
                  </div>
                </li>
              );
            })}
          </ol>
        </>
      ) : null}
    </Modal>
  );
}
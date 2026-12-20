import { AlertTriangle, Cpu, Download, FolderOpen, Loader2, RefreshCw, ShieldCheck, X } from "lucide-react";
import { useStandaloneController, type StandalonePanelProps } from "./standalone/useStandaloneController";
import OverviewTab from "./standalone/OverviewTab";
import NodesTab from "./standalone/NodesTab";
import GroupsTab from "./standalone/GroupsTab";
import ProvidersTab from "./standalone/ProvidersTab";
import RoutingTab from "./standalone/RoutingTab";
import RuntimeTab from "./standalone/RuntimeTab";
import SettingsTab from "./standalone/SettingsTab";
import DiagTab from "./standalone/DiagTab";

export default function StandalonePanel(props: StandalonePanelProps) {
  const c = useStandaloneController(props);
  const onClose = props.onClose;
  const { view, tab, setTab, busy, error, initialized, headers, importPath, setImportPath, reload, checkConfig, importFromV2rayn, chooseImportFolder } = c;
  return (
    <div className="modal-overlay" role="presentation">
      <div className="modal-panel modal-xl core-panel" role="dialog" aria-modal="true" aria-label="独立内核管理">
        <div className="modal-head">
          <div className="modal-title-wrap">
            <p className="eyebrow">Standalone Core · 长期路线</p>
            <h2 className="modal-title">
              <Cpu size={22} aria-hidden="true" />
              独立内核
              {view && (
                <span className={`mini-tag ${view.runtime.running ? "core-tag-ok" : "mini-tag-quiet"}`}>
                  {view.runtime.running ? "运行中" : "未运行"}
                </span>
              )}
            </h2>
            <p className="modal-sub">融合 v2rayN 与 Clash Verge Rev 的强项：sing-box 与 Mihomo（Clash Meta）双主力内核、Xray 适配器；支持 Hysteria2 / TUIC / AnyTLS、策略组、规则提供者、完整 Clash YAML 订阅、实时连接/流量/日志与自动更新调度，v2rayN 仍作为只读导入来源与过渡兼容。</p>
          </div>
          <div className="core-head-actions">
            {busy && (
              <span className="core-busy">
                <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                {busy}
              </span>
            )}
            <button type="button" className="btn btn-secondary btn-sm btn-icon" onClick={() => void reload()} disabled={Boolean(busy)} title="刷新独立内核状态">
              <RefreshCw size={15} aria-hidden="true" />
            </button>
            {initialized && (
              <button type="button" className="btn btn-secondary btn-sm" onClick={() => void checkConfig()} disabled={Boolean(busy)}>
                <ShieldCheck size={15} aria-hidden="true" />
                校验配置
              </button>
            )}
            <button type="button" className="btn btn-ghost btn-sm btn-icon" onClick={onClose} title="关闭" aria-label="关闭独立内核面板">
              <X size={18} aria-hidden="true" />
            </button>
          </div>
        </div>

        {error && (
          <div className="core-error-bar">
            <div className="panel-error" role="alert">
              <AlertTriangle size={16} aria-hidden="true" />
              <span>{error}</span>
            </div>
          </div>
        )}

        {initialized && (
          <div className="core-tabs" role="tablist" aria-label="独立内核功能页">
            {headers.map((item) => (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={tab === item.id}
                className={`core-tab ${tab === item.id ? "is-active" : ""}`}
                onClick={() => setTab(item.id)}
              >
                {item.label}
                {item.count !== null && <span className="core-tab-count">{item.count}</span>}
              </button>
            ))}
          </div>
        )}

        <div className="modal-body core-body">
          {!view && (
            <div className="panel-empty">
              <Loader2 size={18} className="btn-spin" aria-hidden="true" />
              正在读取独立内核状态…
            </div>
          )}

          {view && !initialized && (
            <section className="core-card">
              <div className="route-list-head">
                <strong>初始化独立配置</strong>
                <span>只读 v2rayN 数据，不修改其数据库</span>
              </div>
              <div className="inline-note">
                <ShieldCheck size={16} aria-hidden="true" />
                <span>
                  将从 v2rayN 只读导入节点、路由规则、DNS/TUN 偏好与带地址的订阅；核心二进制（sing-box / Xray / Mihomo）、geo 数据与全部 <code>.srs</code> 规则集会复制到
                  独立目录 <code>{view.dataDir}</code>，之后卸载 v2rayN 也能独立运行。Mihomo 内核额外支持 Clash YAML 订阅、策略组与规则提供者。默认使用隔离端口 20808 / 20814，TUN 与系统代理保持关闭，不影响现有连接。
                </span>
              </div>
              <form
                className="route-form"
                onSubmit={(e) => {
                  e.preventDefault();
                  void importFromV2rayn();
                }}
              >
                <div className="route-form-row">
                  <input className="route-input" value={importPath} onChange={(e) => setImportPath(e.target.value)} placeholder="v2rayN 安装目录，例如 C:\Apps\v2rayN-7.25.6" aria-label="v2rayN 安装目录" />
                  <button type="button" className="btn btn-secondary btn-sm" onClick={() => void chooseImportFolder()}>
                    <FolderOpen size={15} aria-hidden="true" />
                    选择目录
                  </button>
                  <button type="submit" className="btn btn-primary btn-sm" disabled={Boolean(busy)}>
                    {busy ? <Loader2 size={14} className="btn-spin" aria-hidden="true" /> : <Download size={15} aria-hidden="true" />}
                    只读导入
                  </button>
                </div>
              </form>
              {view.warnings.length > 0 && (
                <ul className="core-warning-list">
                  {view.warnings.map((w) => (
                    <li key={w}>{w}</li>
                  ))}
                </ul>
              )}
            </section>
          )}


          {view && initialized && tab === "overview" && <OverviewTab c={c} />}
          {view && initialized && tab === "nodes" && <NodesTab c={c} />}
          {view && initialized && tab === "groups" && <GroupsTab c={c} />}
          {view && initialized && tab === "providers" && <ProvidersTab c={c} />}
          {view && initialized && tab === "routing" && <RoutingTab c={c} />}
          {view && initialized && tab === "runtime" && <RuntimeTab c={c} />}
          {view && initialized && tab === "settings" && <SettingsTab c={c} />}
          {view && initialized && tab === "diag" && <DiagTab c={c} />}
        </div>

        <div className="modal-foot">
          <span className="foot-hint">
            {view?.initialized ? `数据目录：${view.dataDir}` : "尚未初始化独立数据目录"}
          </span>
          <button type="button" className="btn btn-secondary btn-sm" onClick={onClose}>
            关闭
          </button>
        </div>
      </div>
    </div>
  );
}

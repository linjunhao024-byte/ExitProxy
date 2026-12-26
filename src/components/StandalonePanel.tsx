import { AlertTriangle, Cpu, Download, FolderOpen, Loader2, RefreshCw, ShieldCheck, X } from "lucide-react";
import { useStandaloneController, type StandalonePanelProps } from "./standalone/useStandaloneController";
import OverviewTab from "./standalone/OverviewTab";
import NativeTab from "./standalone/NativeTab";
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
  const { view, tab, setTab, busy, error, initialized, headers, importPath, setImportPath, reload, checkConfig, importFromV2rayn, importNativeConfigFile, chooseImportFolder } = c;
  return (
    <div className="modal-overlay" role="presentation">
      <div className="modal-panel modal-xl core-panel" role="dialog" aria-modal="true" aria-label="独立内核管理">
        <div className="modal-head">
          <div className="modal-title-wrap">
            <p className="eyebrow">sing-box · Mihomo · Xray</p>
            <h2 className="modal-title">
              <Cpu size={22} aria-hidden="true" />
              独立内核
              {view && (
                <span className={`mini-tag ${view.runtime.running ? "core-tag-ok" : "mini-tag-quiet"}`}>
                  {view.runtime.running ? "运行中" : "未运行"}
                </span>
              )}
            </h2>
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
            <>
              <section className="core-card">
                <div className="route-list-head">
                  <strong>导入原生配置</strong>
                  <span>sing-box / Xray / Mihomo</span>
                </div>
                <p className="core-inline-hint">直接使用现有配置文件，自动识别内核，只补齐本地代理入站。</p>
                <div className="core-actions">
                  <button type="button" className="btn btn-primary btn-sm" onClick={() => void importNativeConfigFile()} disabled={Boolean(busy)}>
                    {busy === "导入原生配置" ? <Loader2 size={14} className="btn-spin" aria-hidden="true" /> : <Download size={15} aria-hidden="true" />}
                    选择配置文件
                  </button>
                </div>
              </section>
              <section className="core-card">
                <div className="route-list-head">
                  <strong>从 v2rayN 导入</strong>
                  <span>读取节点、路由与订阅</span>
                </div>
                <form
                  className="route-form"
                  onSubmit={(e) => {
                    e.preventDefault();
                    void importFromV2rayn();
                  }}
                >
                  <div className="route-form-row">
                    <input className="route-input" value={importPath} onChange={(e) => setImportPath(e.target.value)} placeholder="v2rayN 安装目录" aria-label="v2rayN 安装目录" />
                    <button type="button" className="btn btn-secondary btn-sm" onClick={() => void chooseImportFolder()}>
                      <FolderOpen size={15} aria-hidden="true" />
                      选择目录
                    </button>
                    <button type="submit" className="btn btn-secondary btn-sm" disabled={Boolean(busy)}>
                      导入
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
            </>
          )}


          {view && initialized && tab === "overview" && <OverviewTab c={c} />}
          {view && initialized && tab === "native" && <NativeTab c={c} />}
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

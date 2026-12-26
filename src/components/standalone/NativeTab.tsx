import { CheckCircle2, Download, FolderOpen, Loader2, Play, Trash2 } from "lucide-react";
import { coreDisplayLabel, formatBytes, formatTime } from "./helpers";
import type { StandaloneController } from "./useStandaloneController";

export default function NativeTab({ c }: { c: StandaloneController }) {
  const view = c.view;
  if (!view) return null;
  const { busy, importNativeConfigFile, activateNativeProfile, useManagedConfig, deleteNativeProfile, openDataDir } = c;
  const nativeActive = view.configSource === "native";
  const active = nativeActive ? view.nativeProfiles.find((p) => p.id === view.activeNativeProfileId) : undefined;
  const running = view.runtime.running;

  return (
    <>
      <section className="core-card">
        <div className="route-list-head">
          <strong>原生配置</strong>
          <span>sing-box JSON · Xray JSON · Mihomo YAML</span>
        </div>
        <div className="inline-note">
          <Download size={16} aria-hidden="true" />
          <span>原文件直通内核执行；GateDock 只补齐本地代理入站并做校验、启停与回滚。</span>
        </div>
        <div className="core-actions">
          <button type="button" className="btn btn-primary btn-sm" onClick={() => void importNativeConfigFile()} disabled={Boolean(busy) || running}>
            {busy === "导入原生配置" ? <Loader2 size={14} className="btn-spin" aria-hidden="true" /> : <Download size={14} aria-hidden="true" />}
            导入配置文件
          </button>
          {nativeActive && (
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => void useManagedConfig()} disabled={Boolean(busy) || running}>
              切换回托管配置
            </button>
          )}
          <button type="button" className="btn btn-secondary btn-sm" onClick={() => void openDataDir()}>
            <FolderOpen size={14} aria-hidden="true" />
            打开数据目录
          </button>
          {running && <span className="core-inline-hint">运行中，停止内核后可导入或切换。</span>}
        </div>
        {active && (
          <div className="core-kv">
            <span>当前生效</span>
            <strong>{active.name}</strong>
            <code>{coreDisplayLabel(active.core)} · {active.format.toUpperCase()} · {active.proxyPort}{active.clashPort ? ` / ${active.clashPort}` : ""}</code>
          </div>
        )}
      </section>

      {view.nativeProfiles.length === 0 ? (
        <section className="core-card">
          <div className="route-list-head">
            <strong>已导入配置</strong>
            <span>0 个</span>
          </div>
          <p className="core-inline-hint">还没有原生配置。点击“导入配置文件”选择现有 sing-box、Xray 或 Mihomo 配置。</p>
        </section>
      ) : (
        view.nativeProfiles.map((p) => {
          const isActive = nativeActive && p.id === view.activeNativeProfileId;
          return (
            <section className="core-card" key={p.id}>
              <div className="route-list-head">
                <strong>
                  {p.name}
                  {isActive && <span className="mini-tag core-tag-ok" style={{ marginLeft: 8 }}><CheckCircle2 size={12} aria-hidden="true" /> 使用中</span>}
                </strong>
                <span>{formatBytes(p.sizeBytes)} · {formatTime(p.importedAt)}</span>
              </div>
              <div className="core-kv">
                <span>内核 / 端口</span>
                <strong>{coreDisplayLabel(p.core)}</strong>
                <code>{p.proxyPort}{p.clashPort ? ` / ${p.clashPort}` : ""}{p.tun ? " · TUN" : ""}</code>
              </div>
              <div className="core-kv">
                <span>来源</span>
                <strong title={p.sourcePath}>{p.sourcePath || "—"}</strong>
                <code>{p.sha256.slice(0, 12)}</code>
              </div>
              <div className="core-actions">
                {!isActive && (
                  <button type="button" className="btn btn-primary btn-sm" onClick={() => void activateNativeProfile(p.id)} disabled={Boolean(busy) || running}>
                    <Play size={14} aria-hidden="true" />
                    使用此配置
                  </button>
                )}
                <button type="button" className="btn btn-danger btn-sm" onClick={() => void deleteNativeProfile(p.id, p.name)} disabled={Boolean(busy) || running}>
                  <Trash2 size={14} aria-hidden="true" />
                  删除
                </button>
                {!isActive && running && <span className="core-inline-hint">请先停止内核再切换。</span>}
              </div>
            </section>
          );
        })
      )}
    </>
  );
}
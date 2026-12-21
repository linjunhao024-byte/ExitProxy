import { AlertTriangle, CheckCircle2, Download, FolderOpen, Loader2, RotateCw, ShieldCheck } from "lucide-react";
import type { RuntimeSourceView } from "../../types";
import type { StandaloneController } from "./useStandaloneController";

function SourceRow({ source, c }: { source: RuntimeSourceView; c: StandaloneController }) {
  const { busy, view, installRuntimeSource, importRuntimeArchive, rollbackRuntimeSource } = c;
  const running = Boolean(view?.runtime.running);
  return (
    <li className="core-list-item">
      <div className="core-list-main">
        <div className="core-list-title">
          <strong>{source.name}</strong>
          <span className="mini-tag mini-tag-quiet">{source.version}</span>
          <span className={`mini-tag ${source.installed ? (source.matchesManifestVersion ? "core-tag-ok" : "core-tag-warn") : "mini-tag-quiet"}`}>
            {source.installed ? (source.matchesManifestVersion ? "已安装 · 匹配清单" : `已安装 ${source.installedVersion || "未知版本"}`) : "未安装"}
          </span>
          {source.backupAvailable && (
            <span className="mini-tag core-tag-warn">可回滚 {source.backupVersion || "上一版本"} · {source.backupCount} 份</span>
          )}
          <span className="mini-tag mini-tag-quiet">{source.license}</span>
        </div>
        <div className="core-list-meta">
          <span>{source.asset}</span>
          <span>SHA-256 {source.sha256 ? `${source.sha256.slice(0, 12)}…` : "—"}</span>
          <span>{source.installed ? source.executablePath : source.project}</span>
        </div>
      </div>
      <div className="route-actions">
        <button
          type="button"
          className="btn btn-primary btn-xs"
          disabled={Boolean(busy) || running}
          title={running ? "请先停止内核" : "从官方地址或自定义镜像下载并校验安装"}
          onClick={() => void installRuntimeSource(source)}
        >
          {busy === `安装内核来源：${source.name}` ? <Loader2 size={13} className="btn-spin" aria-hidden="true" /> : <Download size={13} aria-hidden="true" />}
          {source.installed ? "重装 / 更新" : "安装"} {source.version}
        </button>
        <button
          type="button"
          className="btn btn-secondary btn-xs"
          disabled={Boolean(busy) || running}
          title={running ? "请先停止内核" : "选择官方 ZIP 压缩包离线校验并安装"}
          onClick={() => void importRuntimeArchive(source)}
        >
          <FolderOpen size={13} aria-hidden="true" />
          离线导入
        </button>
        <button
          type="button"
          className="btn btn-secondary btn-xs"
          disabled={Boolean(busy) || running || !source.backupAvailable}
          title={source.backupAvailable ? `回滚到 ${source.backupVersion || "上一版本"}` : "没有可回滚的历史内核备份"}
          onClick={() => void rollbackRuntimeSource(source)}
        >
          <RotateCw size={13} aria-hidden="true" />
          回滚
        </button>
      </div>
    </li>
  );
}

export default function RuntimeSourcesCard({ c }: { c: StandaloneController }) {
  const view = c.view;
  if (!view) return null;
  const { runtimeMirrorUrl, setRuntimeMirrorUrl } = c;
  const sources = view.runtimeSources || [];
  return (
    <section className="core-card">
      <div className="route-list-head">
        <strong>独立内核来源与版本管理</strong>
        <span>官方清单 · SHA-256 校验 · 自定义镜像 / 离线导入 / 回滚</span>
      </div>
      <div className="inline-note">
        <ShieldCheck size={16} aria-hidden="true" />
        <span>
          官方版本、下载地址与 SHA-256 内嵌于 <code>runtime-sources.json</code>。通过自定义镜像或离线 ZIP 安装时仍强制校验官方 SHA-256；校验失败会丢弃临时文件且不改动现有内核。安装、离线导入或回滚前需要先停止内核。
        </span>
      </div>
      <div className="route-edit-grid route-edit-grid-2">
        <label className="route-field">
          <span>自定义下载镜像前缀（可选，留空使用官方 GitHub Release）</span>
          <input
            className="route-input"
            value={runtimeMirrorUrl}
            onChange={(e) => setRuntimeMirrorUrl(e.target.value)}
            placeholder="https://mirror.example/ 或 https://mirror.example/?url={url}"
            aria-label="自定义内核下载镜像前缀"
          />
        </label>
      </div>
      {sources.length === 0 ? (
        <p className="core-empty">当前没有可用的内核来源清单。</p>
      ) : (
        <ul className="core-list">
          {sources.map((source) => (
            <SourceRow key={source.id} source={source} c={c} />
          ))}
        </ul>
      )}
      <div className="inline-note is-warn">
        <AlertTriangle size={16} aria-hidden="true" />
        <span>
          TUN 模式依赖第三方 <code>wintun.dll</code>（Wintun，GPL-2.0，WireGuard 项目；详见仓库 <code>THIRD_PARTY_NOTICES.md</code>）。GateDock 不随包分发该 DLL：请在启用 TUN 前从 WireGuard 官方渠道或本机 v2rayN 安装目录获取并放入内核目录，再分发时请遵守其许可要求。
        </span>
      </div>
      {view.assets.wintun ? (
        <p className="core-config-line">
          <CheckCircle2 size={14} aria-hidden="true" />
          <span>已检测到本地 wintun.dll；仍请确认其来源与许可。</span>
        </p>
      ) : (
        <p className="core-config-line is-bad">
          <AlertTriangle size={14} aria-hidden="true" />
          <span>尚未检测到 wintun.dll；TUN 模式可能无法启动。</span>
        </p>
      )}
    </section>
  );
}
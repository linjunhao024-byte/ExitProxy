import { useEffect } from "react";
import { AlertTriangle, CheckCircle2, Download, FolderOpen, Loader2, RotateCw, ShieldCheck } from "lucide-react";
import type { RuntimeSourceView, RuntimeUpdateView } from "../../types";
import type { StandaloneController } from "./useStandaloneController";

function formatCheckTime(unixSeconds: number) {
  if (!unixSeconds) return "";
  try {
    return new Date(unixSeconds * 1000).toLocaleString("zh-CN", { hour12: false });
  } catch {
    return "";
  }
}

function SourceRow({ source, c, update }: { source: RuntimeSourceView; c: StandaloneController; update?: RuntimeUpdateView }) {
  const {
    busy,
    view,
    installRuntimeSource,
    importRuntimeArchive,
    rollbackRuntimeSource,
    installLatestRuntimeSource,
  } = c;
  const running = Boolean(view?.runtime.running);
  const updatingLatest = busy === `更新内核到最新版：${source.name}`;
  const installingSource = busy === `安装内核来源：${source.name}`;
  const unverifiedInstalled = source.installed && source.installedVerification === "unverified";
  return (
    <li className="core-list-item">
      <div className="core-list-main">
        <div className="core-list-title">
          <strong>{source.name}</strong>
          <span className="mini-tag mini-tag-quiet">{source.version}</span>
          {source.bundledAvailable && <span className="mini-tag core-tag-ok">完整包内置</span>}
          <span className={`mini-tag ${source.installed ? (source.matchesManifestVersion ? "core-tag-ok" : "core-tag-warn") : "mini-tag-quiet"}`}>
            {source.installed ? (source.matchesManifestVersion ? "已安装 · 匹配清单" : `已安装 ${source.installedVersion || "未知版本"}`) : "未安装"}
          </span>
          {unverifiedInstalled && <span className="mini-tag core-tag-warn">未经官方摘要校验</span>}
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
        {update?.error && (
          <p className="core-text-bad">更新检查失败：{update.error}</p>
        )}
        {!update?.error && update?.latestVersion && (
          <div className="core-list-meta">
            <span>上游最新 {update.latestVersion}</span>
            <span>{update.verified ? "官方摘要可校验" : "无官方摘要，更新前需确认"}</span>
            {update.releaseUrl && <span>来源 {update.releaseUrl}</span>}
          </div>
        )}
        {!update?.error && update?.updateAvailable && update.notes && (
          <p className="core-subline">更新说明：{update.notes}</p>
        )}
      </div>
      <div className="route-actions">
        {update?.updateAvailable && (
          <button
            type="button"
            className="btn btn-primary btn-xs"
            disabled={Boolean(busy) || running}
            title={running
              ? "请先停止内核"
              : update.verified
                ? "下载上游最新版本并按官方 SHA-256 摘要校验安装，保留回滚备份"
                : "上游未提供官方摘要，确认后可继续安装并保留回滚备份"}
            onClick={() => void installLatestRuntimeSource(source, update)}
          >
            {updatingLatest ? <Loader2 size={13} className="btn-spin" aria-hidden="true" /> : <Download size={13} aria-hidden="true" />}
            更新到 {update.latestVersion}
          </button>
        )}
        <button
          type="button"
          className="btn btn-secondary btn-xs"
          disabled={Boolean(busy) || running}
          title={running
            ? "请先停止内核"
            : source.bundledAvailable
              ? "从完整包内置内核离线启用并校验，无需联网下载"
              : "从官方地址或自定义镜像下载并校验安装"}
          onClick={() => void installRuntimeSource(source)}
        >
          {installingSource ? <Loader2 size={13} className="btn-spin" aria-hidden="true" /> : <Download size={13} aria-hidden="true" />}
          {source.bundledAvailable
            ? (source.installed ? `用内置 ${source.version} 重装` : `启用内置 ${source.version}`)
            : (source.installed ? "重装" : "安装")} {source.bundledAvailable ? "" : source.version}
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
  const {
    runtimeMirrorUrl,
    setRuntimeMirrorUrl,
    runtimeUpdates,
    runtimeUpdateChecking,
    checkRuntimeUpdates,
  } = c;

  useEffect(() => {
    void checkRuntimeUpdates(false);
    // Run once when the card mounts; manual refreshes force a new upstream query.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  if (!view) return null;
  const sources = view.runtimeSources || [];
  const updatesById = new Map((runtimeUpdates?.sources || []).map((item) => [item.id, item]));
  const checkedAt = formatCheckTime(runtimeUpdates?.checkedAt || 0);
  return (
    <section className="core-card">
      <div className="route-list-head">
        <strong>独立内核来源与版本管理</strong>
        <span>
          完整包内置 · 官方 Release 更新检查 · SHA-256 校验 · 自定义镜像 / 离线导入 / 回滚
          {checkedAt ? ` · 上次检查 ${checkedAt}${runtimeUpdates?.fromCache ? "（缓存）" : ""}` : ""}
        </span>
        <button
          type="button"
          className="btn btn-secondary btn-xs"
          disabled={runtimeUpdateChecking}
          title="查询 sing-box、Xray-core 与 Mihomo 的 GitHub 最新稳定 Release，并核对官方资产摘要"
          onClick={() => void checkRuntimeUpdates(true)}
        >
          {runtimeUpdateChecking ? <Loader2 size={13} className="btn-spin" aria-hidden="true" /> : <RotateCw size={13} aria-hidden="true" />}
          检查内核更新
        </button>
      </div>
      <div className="inline-note">
        <ShieldCheck size={16} aria-hidden="true" />
        <span>
          官方版本、下载地址与 SHA-256 内嵌于 <code>runtime-sources.json</code>。完整包已内置固定版本的 sing-box 与 wintun.dll，首次启动会自动启用内置内核，无需先联网下载。检查更新会查询上游 GitHub Release，优先使用 GitHub 提供的官方 SHA-256 资产摘要校验下载包；若上游未提供摘要，会在更新前明确提示确认，并先备份旧内核以支持回滚。安装、离线导入、更新或回滚前需要先停止内核。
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
            <SourceRow key={source.id} source={source} c={c} update={updatesById.get(source.id)} />
          ))}
        </ul>
      )}
      <div className="inline-note is-warn">
        <AlertTriangle size={16} aria-hidden="true" />
        <span>
          TUN 模式依赖第三方 <code>wintun.dll</code>（Wintun 0.14.1，WireGuard LLC 的 Prebuilt Binaries License；该许可允许在仅通过其公开 API 使用的软件旁随包分发，完整许可文本随完整包提供并收录于仓库 <code>THIRD_PARTY_NOTICES.md</code>）。完整包已内置官方 <code>wintun.dll</code>；精简包不会内置，需要用户自行通过官方渠道或离线导入获取。
        </span>
      </div>
      {view.assets.wintun ? (
        <p className="core-config-line">
          <CheckCircle2 size={14} aria-hidden="true" />
          <span>已检测到本地 wintun.dll；完整包内置版本会在首次启动时自动启用。</span>
        </p>
      ) : (
        <p className="core-config-line is-bad">
          <AlertTriangle size={14} aria-hidden="true" />
          <span>尚未检测到 wintun.dll；TUN 模式可能无法启动（完整包可直接启用内置版本，精简包需自行获取）。</span>
        </p>
      )}
    </section>
  );
}
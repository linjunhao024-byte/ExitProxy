import { AlertTriangle, CheckCircle2, Download, FolderOpen, Play, RotateCw, ShieldCheck, Square, XCircle } from "lucide-react";
import { coreDisplayLabel, outboundLabel } from "./helpers";
import type { StandaloneController } from "./useStandaloneController";

export default function OverviewTab({ c }: { c: StandaloneController }) {
  const view = c.view;
  if (!view) return null;
  const { busy, checkResult, importResult, restartElevated, syncAssets, checkConfig, startCore, stopCore, restartCore, openDataDir, startTakeover, rollbackTakeover } = c;
  const nativeActive = view.configSource === "native";
  const activeNative = nativeActive ? view.nativeProfiles.find((p) => p.id === view.activeNativeProfileId) : undefined;
  return (
    <>
            <>
              {view.warnings.length > 0 && (
                <div className="inline-note is-warn">
                  <AlertTriangle size={16} aria-hidden="true" />
                  <div>
                    {view.warnings.map((w) => (
                      <p key={w} className="core-note-line">{w}</p>
                    ))}
                  </div>
                </div>
              )}

              {view.runtime.configDirty && (
                    <div className="inline-note is-warn">
                      <AlertTriangle size={16} aria-hidden="true" />
                      <div className="core-note-line">
                        配置已变更，当前运行中的内核尚未应用新配置。
                        <button type="button" className="btn btn-secondary btn-xs" style={{ marginLeft: 8 }} onClick={() => void restartCore()} disabled={Boolean(busy)}>
                          <RotateCw size={13} aria-hidden="true" />
                          重启内核生效
                        </button>
                      </div>
                    </div>
                  )}
                  {view.tun.enabled && !view.isAdmin && (
                    <div className="inline-note is-warn">
                      <AlertTriangle size={16} aria-hidden="true" />
                      <div className="core-note-line">
                        当前进程不是管理员权限，TUN 与接管需要管理员权限。
                        <button type="button" className="btn btn-secondary btn-xs" onClick={() => void restartElevated()}>
                          <ShieldCheck size={13} aria-hidden="true" />
                          以管理员身份重启
                        </button>
                      </div>
                    </div>
                  )}

              {importResult && (
                <div className="inline-note">
                  <CheckCircle2 size={16} aria-hidden="true" />
                  <div>
                    <p className="core-note-line">
                      上次导入：节点 +{importResult.nodesAdded}、策略组 +{importResult.groupsAdded}、规则 +{importResult.rulesAdded}、规则提供者 +{importResult.providersAdded}{importResult.skippedProxies > 0 ? `、跳过 ${importResult.skippedProxies} 个` : ""}。
                    </p>
                    {importResult.warnings.slice(0, 6).map((w) => (
                      <p key={w} className="core-note-line">{w}</p>
                    ))}
                  </div>
                </div>
              )}

              <section className="core-hero">
                <div className="core-hero-main">
                  <span className={`status-dot ${view.runtime.running ? "is-online" : "is-offline"}`} aria-hidden="true" />
                  <div>
                    <strong>{view.runtime.running ? "独立内核运行中" : "独立内核未运行"}</strong>
                    <p className="core-subline">
                      {view.runtime.message || (view.runtime.running ? "核心进程正常" : "点击“启动内核”在隔离端口自检")}
                    </p>
                  </div>
                </div>
                <div className="core-hero-tags">
                  <span className="mini-tag">{coreDisplayLabel(view.core)}</span>
                  <span className={`mini-tag ${view.profile === "takeover" ? "core-tag-warn" : "mini-tag-quiet"}`}>
                    {nativeActive ? "原生配置" : view.profile === "takeover" ? "接管中" : "隔离模式"}
                  </span>
                  <span className={`mini-tag ${view.configOk ? "core-tag-ok" : view.configOk === false ? "core-tag-bad" : "mini-tag-quiet"}`}>
                    {view.configOk === true ? "配置有效" : view.configOk === false ? "配置有误" : "未校验"}
                  </span>
                  <span className={`mini-tag ${view.isAdmin ? "core-tag-ok" : "mini-tag-quiet"}`}>{view.isAdmin ? "管理员权限" : "普通权限"}</span>
                </div>
              </section>

              <div className="core-stats">
                <div className="core-stat">
                  <span>本地代理端口</span>
                  <strong>{view.proxyPort}</strong>
                  <em>{view.runtime.proxyListening ? "监听中" : "未监听"}</em>
                </div>
                <div className="core-stat">
                  <span>Clash API</span>
                  <strong>{view.clashPort || "关闭"}</strong>
                  <em>{view.runtime.clashListening ? "监听中" : "未监听"}</em>
                </div>
                <div className="core-stat">
                  <span>TUN 网卡</span>
                  <strong>{view.tun.enabled ? view.tun.interfaceName || "v2ui_tun" : "关闭"}</strong>
                  <em>{view.runtime.tunActive ? "已接管" : "未启用"}</em>
                </div>
                <div className="core-stat">
                  {nativeActive ? (
                    <>
                      <span>配置来源</span>
                      <strong>原生配置</strong>
                      <em>{activeNative?.name || "未选择"}</em>
                    </>
                  ) : (
                    <>
                      <span>节点 / 规则 / 策略组</span>
                      <strong>{view.nodes.length} / {view.rules.length} / {view.proxyGroups.length}</strong>
                      <em>最终出站：{outboundLabel(view.finalOutbound)}</em>
                    </>
                  )}
                </div>
              </div>

              <section className="core-card">
                <div className="route-list-head">
                  <strong>{nativeActive ? "当前原生配置" : "当前节点与核心"}</strong>
                  <span>{view.coreVersion || "版本未知"}</span>
                </div>
                {nativeActive && activeNative ? (
                  <>
                    <div className="core-kv">
                      <span>配置文件</span>
                      <strong>{activeNative.name}</strong>
                      <code>{coreDisplayLabel(activeNative.core)} · {activeNative.format.toUpperCase()}</code>
                    </div>
                    <div className="core-kv">
                      <span>来源与校验</span>
                      <strong title={activeNative.sourcePath}>{activeNative.sourcePath || "—"}</strong>
                      <code>{activeNative.sha256.slice(0, 12)}</code>
                    </div>
                  </>
                ) : (
                  <div className="core-kv">
                    <span>活动节点</span>
                    <strong>{view.activeNodeName || "未选择"}</strong>
                    <code>{view.activeNodeEndpoint || "—"}</code>
                  </div>
                )}
                <div className="core-assets">
                  <span className={`mini-tag ${view.assets.singBox ? "core-tag-ok" : "core-tag-bad"}`}>sing-box {view.assets.singBox ? "✓" : "缺失"}</span>
                  <span className={`mini-tag ${view.assets.xray ? "core-tag-ok" : "mini-tag-quiet"}`}>Xray {view.assets.xray ? "✓" : "缺失"}</span>
                  <span className={`mini-tag ${view.assets.mihomo ? "core-tag-ok" : "mini-tag-quiet"}`}>Mihomo {view.assets.mihomo ? "✓" : "缺失"}</span>
                  <span className={`mini-tag ${view.assets.clashMmdb ? "core-tag-ok" : "mini-tag-quiet"}`}>Clash mmdb {view.assets.clashMmdb ? "✓" : "缺失"}</span>
                  <span className={`mini-tag ${view.assets.wintun ? "core-tag-ok" : "mini-tag-quiet"}`}>wintun {view.assets.wintun ? "✓" : "缺失"}</span>
                  <span className={`mini-tag ${view.assets.geoData ? "core-tag-ok" : "mini-tag-quiet"}`}>geo 数据 {view.assets.geoData ? "✓" : "缺失"}</span>
                  <span className="mini-tag mini-tag-quiet">规则集 {view.assets.rulesets} 个</span>
                </div>
                {view.configMessage && (
                  <p className={`core-config-line ${view.configOk === false ? "is-bad" : ""}`}>
                    {view.configOk === true ? <CheckCircle2 size={14} aria-hidden="true" /> : view.configOk === false ? <XCircle size={14} aria-hidden="true" /> : <AlertTriangle size={14} aria-hidden="true" />}
                    <span>{checkResult && !checkResult.ok ? checkResult.message : view.configMessage}</span>
                  </p>
                )}
                <div className="core-actions">
                  {view.runtime.running ? (
                    <>
                      <button type="button" className="btn btn-danger btn-sm" onClick={() => void stopCore()} disabled={Boolean(busy)}>
                        <Square size={14} aria-hidden="true" />
                        停止内核
                      </button>
                      <button type="button" className="btn btn-primary btn-sm" onClick={() => void restartCore()} disabled={Boolean(busy)}>
                        <RotateCw size={14} aria-hidden="true" />
                        重启内核
                      </button>
                    </>
                  ) : (
                    <button type="button" className="btn btn-primary btn-sm" onClick={() => void startCore()} disabled={Boolean(busy) || !view.coreInstalled}>
                      <Play size={14} aria-hidden="true" />
                      启动内核
                    </button>
                  )}
                  <button type="button" className="btn btn-secondary btn-sm" onClick={() => void checkConfig()} disabled={Boolean(busy)}>
                    <ShieldCheck size={14} aria-hidden="true" />
                    校验配置
                  </button>
                  {!nativeActive && (
                    <button type="button" className="btn btn-secondary btn-sm" onClick={() => void syncAssets()} disabled={Boolean(busy) || view.runtime.running} title={view.runtime.running ? "请先停止内核再同步核心" : "重新复制核心与规则集"}>
                      <Download size={14} aria-hidden="true" />
                      同步核心 / 规则集
                    </button>
                  )}
                  <button type="button" className="btn btn-secondary btn-sm" onClick={() => void openDataDir()}>
                    <FolderOpen size={14} aria-hidden="true" />
                    打开数据目录
                  </button>
                  {!view.isAdmin && (
                    <button type="button" className="btn btn-secondary btn-sm" onClick={() => void restartElevated()}>
                      <ShieldCheck size={14} aria-hidden="true" />
                      以管理员身份重启
                    </button>
                  )}
                </div>
              </section>

              <section className="core-card">
                <div className="route-list-head">
                  <strong>接管</strong>
                  <span>10808 / 10814 · TUN · 系统代理</span>
                </div>
                {nativeActive ? (
                  <div className="inline-note">
                    <ShieldCheck size={16} aria-hidden="true" />
                    <span>原生配置模式使用配置内的本地端口，不执行界面接管。需要接管时切回托管配置。</span>
                  </div>
                ) : view.profile === "takeover" ? (
                  <>
                    <div className="inline-note is-warn">
                      <AlertTriangle size={16} aria-hidden="true" />
                      <span>已接管 10808 / 10814、TUN 与系统代理。原配置已备份。</span>
                    </div>
                    <div className="core-actions">
                      <button type="button" className="btn btn-danger btn-sm" onClick={() => void rollbackTakeover()} disabled={Boolean(busy)}>
                        <RotateCw size={14} aria-hidden="true" />
                        回滚到隔离模式
                      </button>
                    </div>
                  </>
                ) : (
                  <>
                    <div className="inline-note">
                      <ShieldCheck size={16} aria-hidden="true" />
                      <span>关闭 v2rayN 后接管 10808 / 10814、TUN 与系统代理。需要管理员权限，失败会自动恢复。</span>
                    </div>
                    <div className="core-actions">
                      <button type="button" className="btn btn-primary btn-sm" onClick={() => void startTakeover()} disabled={Boolean(busy) || !view.capabilities.takeover || !view.coreInstalled || !view.isAdmin}>
                        <ShieldCheck size={14} aria-hidden="true" />
                        开始接管
                      </button>
                      {!view.capabilities.takeover && <span className="core-inline-hint">{coreDisplayLabel(view.core)} 不支持接管，请切换至 sing-box 或 Mihomo。</span>}
                      {view.capabilities.takeover && !view.isAdmin && <span className="core-inline-hint">需要管理员权限。</span>}
                    </div>
                  </>
                )}
              </section>
            </>
    </>
  );
}

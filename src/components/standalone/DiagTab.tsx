import { Activity, AlertTriangle, Globe, History, Loader2, RotateCw } from "lucide-react";
import { formatBytes, formatTime, outboundLabel, outboundTagClass } from "./helpers";
import type { StandaloneController } from "./useStandaloneController";

export default function DiagTab({ c }: { c: StandaloneController }) {
  const view = c.view;
  if (!view) return null;
  const { busy, diagTarget, setDiagTarget, diagResult, exitIp, connectivity, backups, backupsBusy, loadBackups, restoreBackup, runConnectivity, queryExitIp, diagnoseRoute } = c;
  return (
    <>
            <>
              <section className="core-card">
                <div className="route-list-head">
                  <strong>出口与连通性</strong>
                  <span>通过 127.0.0.1:{view.proxyPort} 测试</span>
                </div>
                <div className="core-actions">
                  <button type="button" className="btn btn-primary btn-sm" onClick={() => void runConnectivity()} disabled={Boolean(busy)}>
                    <Activity size={14} aria-hidden="true" />
                    测试连通性（generate_204）
                  </button>
                  <button type="button" className="btn btn-secondary btn-sm" onClick={() => void queryExitIp()} disabled={Boolean(busy)}>
                    <Globe size={14} aria-hidden="true" />
                    查询出口 IP
                  </button>
                </div>
                {(connectivity || exitIp) && (
                  <div className="core-diag-grid">
                    {connectivity && (
                      <div className={`core-diag-card ${connectivity.ok ? "is-ok" : "is-bad"}`}>
                        <strong>{connectivity.ok ? "连通正常" : "连通失败"}</strong>
                        <p>HTTP {connectivity.status} · {connectivity.latencyMs} ms · 端口 {connectivity.proxyPort}</p>
                        <code>{connectivity.detail}</code>
                      </div>
                    )}
                    {exitIp && (
                      <div className={`core-diag-card ${exitIp.ok ? "is-ok" : "is-bad"}`}>
                        <strong>{exitIp.ok ? `出口 IP：${exitIp.ip}` : "出口 IP 查询失败"}</strong>
                        <p>{exitIp.latencyMs} ms · 端口 {exitIp.proxyPort}</p>
                        <code>{exitIp.error || "api.ipify.org"}</code>
                      </div>
                    )}
                  </div>
                )}
              </section>

              <section className="core-card">
                <div className="route-list-head">
                  <strong>本地路由命中诊断</strong>
                  <span>按独立路由规则判断目标域名 / IP 的出站（geosite/geoip 规则集仅计入跳过数）</span>
                </div>
                <form
                  className="route-form"
                  onSubmit={(e) => {
                    e.preventDefault();
                    void diagnoseRoute();
                  }}
                >
                  <div className="route-form-row">
                    <input className="route-input" value={diagTarget} onChange={(e) => setDiagTarget(e.target.value)} placeholder="https://client.falixnodes.net/create 或 example.com / 1.1.1.1" aria-label="诊断目标" />
                    <button type="submit" className="btn btn-primary btn-sm" disabled={Boolean(busy)}>
                      <Activity size={14} aria-hidden="true" />
                      诊断路由
                    </button>
                  </div>
                </form>
                {diagResult && (
                  <div className="core-diag-result">
                    <div className="core-diag-result-head">
                      <span className={outboundTagClass(diagResult.outbound)}>{outboundLabel(diagResult.outbound)}</span>
                      <strong>{diagResult.target}</strong>
                    </div>
                    <p>{diagResult.summary}</p>
                    <div className="core-list-meta">
                      <span>目标类型：{diagResult.kind}</span>
                      {diagResult.matchedRemarks && <span>命中规则：{diagResult.matchedRemarks}</span>}
                      <span>已评估：{diagResult.evaluatedRules} 条</span>
                      <span>跳过：{diagResult.skippedRules} 条</span>
                    </div>
                  </div>
                )}
              </section>

              <section className="core-card">
                <div className="route-list-head">
                  <strong>配置备份与恢复中心</strong>
                  <span>{backups.length} 个 store 备份 · 恢复前会自动备份当前配置</span>
                  <div className="core-inline-actions">
                    <button type="button" className="btn btn-secondary btn-sm" onClick={() => void loadBackups()} disabled={backupsBusy}>
                      {backupsBusy ? <Loader2 size={14} className="btn-spin" aria-hidden="true" /> : <History size={14} aria-hidden="true" />}
                      刷新备份
                    </button>
                  </div>
                </div>
                {view.profile === "takeover" && (
                  <div className="inline-note is-warn">
                    <AlertTriangle size={16} aria-hidden="true" />
                    <span>正式接管模式中禁止恢复配置备份，请先回滚到隔离模式。</span>
                  </div>
                )}
                {backups.length === 0 ? (
                  <p className="core-empty">还没有可用备份。每次保存独立配置时系统会自动生成 store.json.bak-webui-时间戳 备份；可点击“刷新备份”。</p>
                ) : (
                  <ul className="core-list">
                    {backups.map((entry) => (
                      <li key={entry.path} className="core-list-item">
                        <div className="core-list-main">
                          <div className="core-list-title">
                            <strong>{entry.name}</strong>
                            <span className="mini-tag mini-tag-quiet">{formatBytes(entry.size)}</span>
                          </div>
                          <div className="core-list-meta">
                            <span>备份时间：{formatTime(entry.modifiedAt)}</span>
                          </div>
                        </div>
                        <div className="route-actions">
                          <button type="button" className="btn btn-secondary btn-xs" onClick={() => void restoreBackup(entry)} disabled={backupsBusy || view.profile === "takeover"}>
                            <RotateCw size={13} aria-hidden="true" />
                            恢复此备份
                          </button>
                        </div>
                      </li>
                    ))}
                  </ul>
                )}
              </section>

              <section className="core-card">
                <div className="route-list-head">
                  <strong>配置与数据目录</strong>
                  <span>{view.profile === "takeover" ? "正式接管" : "隔离模式"}</span>
                </div>
                <div className="core-path-list">
                  <div><span>独立配置</span><code>{view.storePath}</code></div>
                  <div><span>内核配置</span><code>{view.runtime.configPath}</code></div>
                  <div><span>内核日志</span><code>{view.runtime.logPath}</code></div>
                  <div><span>导入来源</span><code>{view.importedFrom || "—"}</code></div>
                </div>
              </section>
            </>
    </>
  );
}

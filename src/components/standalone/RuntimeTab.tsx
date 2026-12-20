
import { invoke } from "@tauri-apps/api/core";
import { ArrowDown, ArrowUp, RefreshCw, Terminal, XCircle } from "lucide-react";
import type { RuntimeSnapshot } from "../../types";
import { formatBytes, formatSpeed } from "./helpers";
import type { StandaloneController } from "./useStandaloneController";

export default function RuntimeTab({ c }: { c: StandaloneController }) {
  const view = c.view;
  if (!view) return null;
  const { busy, snapshot, setSnapshot, runtimeRates, closeConnection, makeHostDirect, onToast } = c;
  return (
    <>
            <>
              {!view.runtime.running ? (
                <section className="core-card">
                  <div className="route-list-head">
                    <strong>运行监控</strong>
                    <span>实时流量 / 连接 / 日志</span>
                  </div>
                  <p className="core-empty">内核未运行。请先在“概览”启动内核；启动后这里会每 2 秒刷新 Clash API 流量、活动连接与内核日志尾部。</p>
                </section>
              ) : (
                <>
                  <div className="core-stats">
                    <div className="core-stat">
                      <span>实时下载</span>
                      <strong>{formatSpeed(runtimeRates.down)}</strong>
                      <em><ArrowDown size={12} aria-hidden="true" /> 累计 {formatBytes(snapshot?.downloadTotal ?? 0)}</em>
                    </div>
                    <div className="core-stat">
                      <span>实时上传</span>
                      <strong>{formatSpeed(runtimeRates.up)}</strong>
                      <em><ArrowUp size={12} aria-hidden="true" /> 累计 {formatBytes(snapshot?.uploadTotal ?? 0)}</em>
                    </div>
                    <div className="core-stat">
                      <span>活动连接</span>
                      <strong>{snapshot?.connections.length ?? 0}</strong>
                      <em>Clash API 端口 {view.clashPort || "关闭"}</em>
                    </div>
                    <div className="core-stat">
                      <span>运行模式</span>
                      <strong>{snapshot?.mode || view.mode || "rule"}</strong>
                      <em>{snapshot?.available ? "快照正常" : "等待 Clash API"}</em>
                    </div>
                  </div>

                  <section className="core-card">
                    <div className="route-list-head">
                      <strong>实时连接</strong>
                      <span>{snapshot?.available ? `${snapshot.connections.length} 条活动连接` : (snapshot?.message || "正在读取运行快照…")}</span>
                      <div className="core-inline-actions">
                        <button type="button" className="btn btn-secondary btn-sm" onClick={() => void invoke<RuntimeSnapshot>("standalone_runtime_snapshot").then(setSnapshot).catch((err) => onToast(`刷新失败：${err}`))}>
                          <RefreshCw size={14} aria-hidden="true" />
                          刷新快照
                        </button>
                      </div>
                    </div>
                    {!snapshot ? (
                      <p className="core-empty">正在读取实时连接…</p>
                    ) : !snapshot.available ? (
                      <p className="core-empty">{snapshot.message || "Clash API 暂不可用"}。可在设置中检查 Clash API 端口（非 0）并重启内核。</p>
                    ) : snapshot.connections.length === 0 ? (
                      <p className="core-empty">当前没有活动连接。发起代理流量（或打开本页时刷新）后会在这里显示目标、命中规则、链路与流量。</p>
                    ) : (
                      <ul className="core-list">
                        {snapshot.connections.slice(0, 60).map((conn) => (
                          <li key={conn.id} className="core-list-item">
                            <div className="core-list-main">
                              <div className="core-list-title">
                                <strong>{conn.destination || conn.host || "未知目标"}</strong>
                                <span className="mini-tag mini-tag-quiet">{conn.network || "tcp"}</span>
                                {conn.rule && <span className="mini-tag">{conn.rule}{conn.rulePayload ? ` · ${conn.rulePayload}` : ""}</span>}
                                {conn.chains.length > 0 && <span className="mini-tag core-tag-ok">{conn.chains.join(" ← ")}</span>}
                              </div>
                              <div className="core-list-meta">
                                <span>上传 {formatBytes(conn.upload)}</span>
                                <span>下载 {formatBytes(conn.download)}</span>
                                {conn.start && <span>开始：{conn.start.replace("T", " ").slice(0, 19)}</span>}
                              </div>
                            </div>
                            <div className="route-actions">
                              <button type="button" className="btn btn-secondary btn-xs" onClick={() => void makeHostDirect(conn.host)} disabled={Boolean(busy) || !conn.host}>
                                直连此域名
                              </button>
                              <button type="button" className="btn btn-ghost btn-icon btn-xs" title="关闭连接" aria-label="关闭连接" onClick={() => void closeConnection(conn.id)}>
                                <XCircle size={14} aria-hidden="true" />
                              </button>
                            </div>
                          </li>
                        ))}
                      </ul>
                    )}
                    {snapshot?.available && snapshot.connections.length > 60 && (
                      <p className="core-empty">仅显示前 60 条连接（共 {snapshot.connections.length} 条）。</p>
                    )}
                  </section>

                  <section className="core-card">
                    <div className="route-list-head">
                      <strong>内核日志尾部</strong>
                      <span><Terminal size={13} aria-hidden="true" /> {view.runtime.logPath}</span>
                    </div>
                    <pre className="core-log-tail">{snapshot?.logTail?.trim() ? snapshot.logTail : "暂无日志输出（内核日志写入 runtime/core.log）"}</pre>
                  </section>
                </>
              )}
            </>
    </>
  );
}

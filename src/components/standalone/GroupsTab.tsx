import { Activity, AlertTriangle, CheckCircle2, Download, FolderOpen, Loader2, Pencil, Plus, RefreshCw, Save, ShieldCheck, Trash2, Zap } from "lucide-react";
import { freshGroup, coreDisplayLabel, groupKindLabel, testableClashMembers, clashDelayLabel } from "./helpers";
import type { StandaloneController } from "./useStandaloneController";

export default function GroupsTab({ c }: { c: StandaloneController }) {
  const view = c.view;
  if (!view) return null;
  const { busy, groupForm, setGroupForm, clashStatus, clashBusy, clashDelays, clashGroupProgress, clashGroupSummary, exportPath, modeBusy, setClashMode, refreshClashStatus, selectClashMember, testClashMember, testClashGroup, toggleGroupMember, saveGroup, deleteGroup, importClashProfile, exportClashProfile } = c;
  return (
    <>
            <>
              <section className="core-card">
                <div className="route-list-head">
                  <strong>Clash 实时策略组</strong>
                  <span>{view.runtime.running ? `通过 Clash API 读取 · 端口 ${view.clashPort || "关闭"}` : "内核未运行，启动后可实时切换与测速"}</span>
                  <div className="core-inline-actions">
                    {view.core === "mihomo" && (
                      <label className="core-mode-select">
                        <span>模式</span>
                        <select
                          className="route-input"
                          value={clashStatus?.mode || view.mode || "rule"}
                          disabled={!view.runtime.running || modeBusy}
                          onChange={(e) => void setClashMode(e.target.value)}
                          aria-label="Mihomo 运行模式"
                        >
                          <option value="rule">rule（按规则分流）</option>
                          <option value="global">global（全局代理）</option>
                          <option value="direct">direct（全部直连）</option>
                        </select>
                      </label>
                    )}
                    <button type="button" className="btn btn-secondary btn-sm" onClick={() => void refreshClashStatus(false)} disabled={Boolean(clashBusy) || !view.runtime.running}>
                      {clashBusy === "读取 Clash 状态" ? <Loader2 size={14} className="btn-spin" aria-hidden="true" /> : <RefreshCw size={14} aria-hidden="true" />}
                      刷新状态
                    </button>
                  </div>
                </div>
                {!view.capabilities.groups && (
                  <div className="inline-note is-warn">
                    <AlertTriangle size={16} aria-hidden="true" />
                    <span>{coreDisplayLabel(view.core)} 不支持实时策略组，请切换至 sing-box 或 Mihomo。</span>
                  </div>
                )}
                {view.core === "sing-box" && (
                  <div className="inline-note">
                    <ShieldCheck size={16} aria-hidden="true" />
                    <span>sing-box 支持 select / url-test；fallback 与 load-balance 需要 Mihomo。</span>
                  </div>
                )}
                {!view.runtime.running && (
                  <p className="core-empty">内核未运行，请先在“概览”启动内核。</p>
                )}
                {view.runtime.running && clashStatus?.available && (
                  <ul className="core-list">
                    {clashStatus.groups.map((group) => {
                      const progress = clashGroupProgress?.group === group.name ? clashGroupProgress : null;
                      const summary = clashGroupSummary[group.name];
                      const testable = testableClashMembers(group);
                      const currentDelay = clashDelayLabel(clashDelays[group.now]);
                      return (
                        <li key={group.name} className="core-list-item">
                          <div className="core-list-main">
                            <div className="core-list-title">
                              <strong>{group.name}</strong>
                              <span className="mini-tag mini-tag-quiet">{group.kind}</span>
                              <span className={`mini-tag ${group.now === "REJECT" || group.now === "REJECT-DROP" ? "core-tag-bad" : "core-tag-ok"}`}>当前：{group.now || "—"}</span>
                              <span className="mini-tag mini-tag-quiet">{group.members.length} 个成员</span>
                              {currentDelay && (
                                <span className={`mini-tag ${clashDelays[group.now] > 0 ? "core-tag-ok" : "core-tag-bad"}`}>{currentDelay}</span>
                              )}
                              {progress ? (
                                <span className="mini-tag core-tag-warn">
                                  批量测速 {progress.done}/{progress.total}{progress.failed > 0 ? ` · 失败 ${progress.failed}` : ""}
                                </span>
                              ) : summary ? (
                                <span className="mini-tag mini-tag-quiet">上次批测 成功 {summary.ok} · 失败 {summary.failed}</span>
                              ) : null}
                            </div>
                            <div className="core-list-meta">
                              {group.members.slice(0, 10).map((member) => {
                                const live = clashDelays[member.name];
                                const failed = live !== undefined && live <= 0;
                                const delay = live !== undefined ? live : member.delay;
                                return (
                                  <span
                                    key={member.name}
                                    className={`route-chip mono${member.selected ? " is-selected" : ""}${failed ? " is-bad" : ""}`}
                                  >
                                    {member.selected ? "● " : ""}{member.name}
                                    {failed ? " · 失败" : delay > 0 ? ` · ${delay}ms` : ""}
                                  </span>
                                );
                              })}
                              {group.members.length > 10 && <span className="route-chip">+{group.members.length - 10}</span>}
                            </div>
                          </div>
                          <div className="route-actions">
                            <select
                              className="route-input core-live-select"
                              value={group.now}
                              aria-label={`切换策略组 ${group.name}`}
                              disabled={Boolean(clashBusy)}
                              onChange={(e) => void selectClashMember(group.name, e.target.value)}
                            >
                              {!group.members.some((m) => m.name === group.now) && <option value={group.now}>{group.now || "未选择"}</option>}
                              {group.members.map((member) => (
                                <option key={member.name} value={member.name}>
                                  {member.name}{clashDelayLabel(clashDelays[member.name]) ? ` · ${clashDelayLabel(clashDelays[member.name])}` : ""}
                                </option>
                              ))}
                            </select>
                            <button type="button" className="btn btn-secondary btn-xs" onClick={() => void testClashMember(group.now)} disabled={Boolean(clashBusy) || !group.now}>
                              <Zap size={13} aria-hidden="true" />
                              测速当前
                            </button>
                            <button
                              type="button"
                              className="btn btn-primary btn-xs clash-group-test"
                              onClick={() => void testClashGroup(group)}
                              disabled={Boolean(clashBusy) || !testable.length}
                              title={testable.length ? `批量测速本组 ${testable.length} 个代理成员` : "该策略组没有可直接测速的代理节点"}
                            >
                              {progress ? (
                                <Loader2 size={13} className="btn-spin" aria-hidden="true" />
                              ) : (
                                <Zap size={13} aria-hidden="true" />
                              )}
                              {progress ? "批测中…" : "测速本组"}
                            </button>
                          </div>
                        </li>
                      );
                    })}
                  </ul>
                )}
                {view.runtime.running && (!clashStatus || !clashStatus.available) && (
                  <p className="core-empty">{clashBusy ? "正在读取…" : (clashStatus?.message || "点击“刷新状态”读取策略组。")}</p>
                )}
                {clashStatus?.available && (
                  <p className="core-config-line">
                    <Activity size={14} aria-hidden="true" />
                    <span>模式：{clashStatus.mode || view.mode || "rule"} · 策略组 {clashStatus.groups.length} 个</span>
                  </p>
                )}
              </section>

              <section className="core-card">
                <div className="route-list-head">
                  <strong>Clash 配置导入 / 导出</strong>
                  <span>兼容 Clash Verge Rev / Meta 配置格式</span>
                </div>
                <p className="core-empty">支持 Clash YAML 的 proxies、proxy-groups、rule-providers、rules 与 DNS。</p>
                <div className="core-actions">
                  <button type="button" className="btn btn-primary btn-sm" onClick={() => void importClashProfile(false)} disabled={Boolean(busy)}>
                    <Download size={14} aria-hidden="true" />
                    导入 Clash YAML（合并）
                  </button>
                  <button type="button" className="btn btn-secondary btn-sm" onClick={() => void importClashProfile(true)} disabled={Boolean(busy)}>
                    <Download size={14} aria-hidden="true" />
                    导入并替换
                  </button>
                  <button type="button" className="btn btn-secondary btn-sm" onClick={() => void exportClashProfile()} disabled={Boolean(busy)}>
                    <FolderOpen size={14} aria-hidden="true" />
                    导出 Clash YAML
                  </button>
                </div>
                {exportPath && (
                  <p className="core-config-line">
                    <CheckCircle2 size={14} aria-hidden="true" />
                    <span>已导出：{exportPath}</span>
                  </p>
                )}
              </section>

              <section className="core-card">
                <div className="route-list-head">
                  <strong>策略组管理</strong>
                  <span>{view.proxyGroups.length} 个策略组</span>
                  <div className="core-inline-actions">
                    <button type="button" className="btn btn-primary btn-sm" onClick={() => setGroupForm(freshGroup())} disabled={Boolean(busy)}>
                      <Plus size={14} aria-hidden="true" />
                      添加策略组
                    </button>
                  </div>
                </div>

                {groupForm && (
                  <div className="route-edit core-edit-box">
                    <div className="route-edit-grid core-grid-3">
                      <label className="route-field">
                        <span>策略组名称</span>
                        <input className="route-input" value={groupForm.name} onChange={(e) => setGroupForm({ ...groupForm, name: e.target.value })} placeholder="例如：PROXY / 自动选择" />
                      </label>
                      <label className="route-field">
                        <span>类型</span>
                        <select className="route-input" value={groupForm.kind} onChange={(e) => setGroupForm({ ...groupForm, kind: e.target.value })}>
                          <option value="select">select（手动选择）</option>
                          <option value="url-test">url-test（自动测速选优）</option>
                          <option value="fallback">fallback（故障回退）</option>
                          <option value="load-balance">load-balance（负载均衡）</option>
                        </select>
                      </label>
                      <label className="route-field">
                        <span>测速 URL</span>
                        <input className="route-input" value={groupForm.url} onChange={(e) => setGroupForm({ ...groupForm, url: e.target.value })} placeholder="https://www.gstatic.com/generate_204" />
                      </label>
                      <label className="route-field">
                        <span>测速间隔（秒）</span>
                        <input className="route-input" type="number" min={1} max={86400} value={groupForm.interval} onChange={(e) => setGroupForm({ ...groupForm, interval: Math.max(1, Number(e.target.value) || 1) })} />
                      </label>
                      <label className="route-field">
                        <span>容差（毫秒）</span>
                        <input className="route-input" type="number" min={0} max={5000} value={groupForm.tolerance} onChange={(e) => setGroupForm({ ...groupForm, tolerance: Math.max(0, Number(e.target.value) || 0) })} />
                      </label>
                      <label className="route-field">
                        <span>负载均衡策略</span>
                        <select className="route-input" value={groupForm.strategy} onChange={(e) => setGroupForm({ ...groupForm, strategy: e.target.value })}>
                          <option value="consistent-hashing">consistent-hashing</option>
                          <option value="round-robin">round-robin</option>
                          <option value="sticky-sessions">sticky-sessions</option>
                        </select>
                      </label>
                    </div>
                    <div className="core-check-row">
                      <label className="route-field-check">
                        <input type="checkbox" checked={groupForm.lazy} onChange={(e) => setGroupForm({ ...groupForm, lazy: e.target.checked })} />
                        <span>懒测速（lazy，仅在有流量时测速）</span>
                      </label>
                    </div>
                    <div className="route-field">
                      <span>成员（至少选择一个；可混合节点、其他策略组、DIRECT / REJECT）</span>
                      <div className="core-check-row">
                        {[
                          { token: "DIRECT", label: "DIRECT（直连）" },
                          { token: "REJECT", label: "REJECT（阻断）" },
                          ...view.nodes.map((node) => ({ token: `node:${node.id}`, label: `${node.remarks || node.address}（${node.protocol.toUpperCase()}）` })),
                          ...view.proxyGroups.filter((g) => g.id !== groupForm.id).map((g) => ({ token: `group:${g.id}`, label: `策略组：${g.name}` })),
                        ].map((opt) => (
                          <label key={opt.token} className="route-field-check">
                            <input type="checkbox" checked={groupForm.members.includes(opt.token)} onChange={(e) => toggleGroupMember(opt.token, e.target.checked)} />
                            <span>{opt.label}</span>
                          </label>
                        ))}
                      </div>
                    </div>
                    <div className="core-edit-actions">
                      <button type="button" className="btn btn-ghost btn-sm" onClick={() => setGroupForm(null)}>
                        取消
                      </button>
                      <button type="button" className="btn btn-primary btn-sm" onClick={() => void saveGroup()} disabled={Boolean(busy)}>
                        <Save size={14} aria-hidden="true" />
                        保存策略组
                      </button>
                    </div>
                  </div>
                )}

                {view.proxyGroups.length === 0 ? (
                  <p className="core-empty">还没有策略组。Mihomo 会自动生成默认 PROXY 组，也可以手动添加。</p>
                ) : (
                  <ul className="core-list">
                    {view.proxyGroups.map((group) => (
                      <li key={group.id} className="core-list-item">
                        <div className="core-list-main">
                          <div className="core-list-title">
                            <strong>{group.name}</strong>
                            <span className="mini-tag">{groupKindLabel(group.kind)}</span>
                            <span className="mini-tag mini-tag-quiet">{group.members.length} 个成员</span>
                          </div>
                          <div className="core-list-meta">
                            {group.members.slice(0, 8).map((member) => {
                              const node = member.startsWith("node:") ? view.nodes.find((n) => `node:${n.id}` === member) : undefined;
                              const sub = member.startsWith("group:") ? view.proxyGroups.find((g) => `group:${g.id}` === member) : undefined;
                              const label = node ? (node.remarks || node.address) : sub ? `策略组：${sub.name}` : member;
                              return <span key={member} className="route-chip mono">{label}</span>;
                            })}
                            {group.members.length > 8 && <span className="route-chip">+{group.members.length - 8}</span>}
                          </div>
                          {group.kind !== "select" && (
                            <div className="core-list-meta">
                              <span>URL：{group.url}</span>
                              <span>间隔：{group.interval}s</span>
                              {group.kind === "url-test" && <span>容差：{group.tolerance}ms</span>}
                              {group.kind === "load-balance" && <span>策略：{group.strategy}</span>}
                              {group.lazy && <span>lazy</span>}
                            </div>
                          )}
                        </div>
                        <div className="route-actions">
                          <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => setGroupForm({ ...group })} title="编辑策略组" aria-label="编辑策略组">
                            <Pencil size={14} aria-hidden="true" />
                          </button>
                          <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => void deleteGroup(group)} title="删除策略组" aria-label="删除策略组">
                            <Trash2 size={14} aria-hidden="true" />
                          </button>
                        </div>
                      </li>
                    ))}
                  </ul>
                )}
              </section>
            </>
    </>
  );
}

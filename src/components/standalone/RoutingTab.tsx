import { ChevronDown, ChevronUp, Pencil, Plus, Save, Trash2 } from "lucide-react";
import { ruleDraft, groupKindLabel, outboundLabel, outboundTagClass } from "./helpers";
import type { StandaloneController } from "./useStandaloneController";

export default function RoutingTab({ c }: { c: StandaloneController }) {
  const view = c.view;
  if (!view) return null;
  const { busy, ruleForm, setRuleForm, saveRule, toggleRule, deleteRule, moveRule } = c;
  return (
    <>
            <section className="core-card">
              <div className="route-list-head">
                <strong>路由规则</strong>
                <span>{view.rules.length} 条 · 从上到下匹配，第一条命中生效；修改后重启内核生效</span>
                <div className="core-inline-actions">
                  <button type="button" className="btn btn-primary btn-sm" onClick={() => setRuleForm(ruleDraft())} disabled={Boolean(busy)}>
                    <Plus size={14} aria-hidden="true" />
                    添加规则
                  </button>
                </div>
              </div>

              {ruleForm && (
                <div className="route-edit core-edit-box">
                  <div className="route-edit-grid core-grid-3">
                    <label className="route-field">
                      <span>规则名称</span>
                      <input className="route-input" value={ruleForm.remarks} onChange={(e) => setRuleForm({ ...ruleForm, remarks: e.target.value })} placeholder="例如：Falix 本地直连" />
                    </label>
                    <label className="route-field">
                      <span>出站</span>
                      <select className="route-input" value={ruleForm.outbound} onChange={(e) => setRuleForm({ ...ruleForm, outbound: e.target.value })}>
                        <option value="direct">直连（direct）</option>
                        <option value="proxy">代理（proxy）</option>
                        <option value="block">阻断（block）</option>
                      </select>
                    </label>
                    <label className="route-field">
                      <span>目标策略组（Mihomo，可选）</span>
                      <select className="route-input" value={ruleForm.groupId ?? ""} onChange={(e) => setRuleForm({ ...ruleForm, groupId: e.target.value })}>
                        <option value="">按出站基础目标（不指定策略组）</option>
                        {view.proxyGroups.map((group) => (
                          <option key={group.id} value={group.id}>{group.name}（{groupKindLabel(group.kind)}）</option>
                        ))}
                      </select>
                    </label>
                  </div>
                  <label className="route-field">
                    <span>域名条件（每行一个；支持 domain: / full: / keyword: / regexp: / geosite:）</span>
                    <textarea className="route-textarea route-edit-textarea" value={ruleForm.domainsText} onChange={(e) => setRuleForm({ ...ruleForm, domainsText: e.target.value })} placeholder={"domain:falixnodes.net\ndomain:falixnodes.com\ngeosite:private"} />
                  </label>
                  <label className="route-field">
                    <span>IP 条件（每行一个；支持 CIDR / geoip:）</span>
                    <textarea className="route-textarea route-edit-textarea" value={ruleForm.ipsText} onChange={(e) => setRuleForm({ ...ruleForm, ipsText: e.target.value })} placeholder={"100.64.0.0/10\ngeoip:private"} />
                  </label>
                  <div className="route-edit-grid route-edit-grid-2">
                    <label className="route-field">
                      <span>端口（逗号分隔，如 443,1000-2000）</span>
                      <input className="route-input" value={ruleForm.ports} onChange={(e) => setRuleForm({ ...ruleForm, ports: e.target.value })} />
                    </label>
                    <label className="route-field">
                      <span>进程路径（每行一个）</span>
                      <textarea className="route-textarea route-edit-textarea" value={ruleForm.processesText} onChange={(e) => setRuleForm({ ...ruleForm, processesText: e.target.value })} placeholder="C:\\Program Files\\App\\app.exe" />
                    </label>
                  </div>
                  <div className="core-check-row">
                    <label className="route-field-check">
                      <input type="checkbox" checked={ruleForm.networks.includes("tcp")} onChange={(e) => setRuleForm({ ...ruleForm, networks: e.target.checked ? Array.from(new Set([...ruleForm.networks, "tcp"])) : ruleForm.networks.filter((n) => n !== "tcp") })} />
                      <span>TCP</span>
                    </label>
                    <label className="route-field-check">
                      <input type="checkbox" checked={ruleForm.networks.includes("udp")} onChange={(e) => setRuleForm({ ...ruleForm, networks: e.target.checked ? Array.from(new Set([...ruleForm.networks, "udp"])) : ruleForm.networks.filter((n) => n !== "udp") })} />
                      <span>UDP</span>
                    </label>
                  </div>
                  <div className="core-edit-actions">
                    <button type="button" className="btn btn-ghost btn-sm" onClick={() => setRuleForm(null)}>
                      取消
                    </button>
                    <button type="button" className="btn btn-primary btn-sm" onClick={() => void saveRule()} disabled={Boolean(busy)}>
                      <Save size={14} aria-hidden="true" />
                      保存规则
                    </button>
                  </div>
                </div>
              )}

              {view.rules.length === 0 ? (
                <p className="core-empty">还没有路由规则。默认最终出站为{outboundLabel(view.finalOutbound)}。</p>
              ) : (
                <ol className="route-list">
                  {view.rules.map((rule, index) => (
                    <li key={rule.id} className={`route-item ${rule.enabled ? "" : "is-disabled"}`}>
                      <div className="route-index" aria-hidden="true">{index + 1}</div>
                      <div className="route-main">
                        <div className="route-title-row">
                          <span className={outboundTagClass(rule.outbound)}>{outboundLabel(rule.outbound)}</span>
                          {rule.groupId && view.proxyGroups.some((g) => g.id === rule.groupId) && (
                            <span className="mini-tag">→ {view.proxyGroups.find((g) => g.id === rule.groupId)?.name}</span>
                          )}
                          <strong className="route-remarks">{rule.remarks || "未命名规则"}</strong>
                          {!rule.enabled && <span className="mini-tag mini-tag-quiet">已禁用</span>}
                        </div>
                        <div className="route-chips">
                          {rule.domains.slice(0, 6).map((d) => (
                            <span key={`d-${d}`} className="route-chip mono">{d}</span>
                          ))}
                          {rule.domains.length > 6 && <span className="route-chip">+{rule.domains.length - 6}</span>}
                          {rule.ips.slice(0, 5).map((i) => (
                            <span key={`i-${i}`} className="route-chip mono">{i}</span>
                          ))}
                          {rule.ips.length > 5 && <span className="route-chip">+{rule.ips.length - 5}</span>}
                          {rule.ports && <span className="route-chip mono">port {rule.ports}</span>}
                          {rule.networks.map((n) => (
                            <span key={n} className="route-chip">{n.toUpperCase()}</span>
                          ))}
                          {rule.processes.slice(0, 2).map((p) => (
                            <span key={p} className="route-chip mono" title={p}>{p.split("\\").pop()}</span>
                          ))}
                          {rule.processes.length > 2 && <span className="route-chip">+{rule.processes.length - 2}</span>}
                        </div>
                        <div className="route-meta">
                          <span>{rule.id}</span>
                        </div>
                      </div>
                      <div className="route-actions">
                        <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => void moveRule(rule, "up")} disabled={Boolean(busy) || index === 0} title="上移" aria-label="上移规则">
                          <ChevronUp size={15} aria-hidden="true" />
                        </button>
                        <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => void moveRule(rule, "down")} disabled={Boolean(busy) || index === view.rules.length - 1} title="下移" aria-label="下移规则">
                          <ChevronDown size={15} aria-hidden="true" />
                        </button>
                        <button type="button" className="btn btn-secondary btn-xs" onClick={() => void toggleRule(rule)} disabled={Boolean(busy)}>
                          {rule.enabled ? "禁用" : "启用"}
                        </button>
                        <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => setRuleForm(ruleDraft(rule))} title="编辑规则" aria-label="编辑规则">
                          <Pencil size={14} aria-hidden="true" />
                        </button>
                        <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => void deleteRule(rule)} title="删除规则" aria-label="删除规则">
                          <Trash2 size={14} aria-hidden="true" />
                        </button>
                      </div>
                    </li>
                  ))}
                </ol>
              )}
            </section>
    </>
  );
}

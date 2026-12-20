import { Pencil, Plus, RefreshCw, Save, Trash2 } from "lucide-react";
import { freshProvider, formatTime } from "./helpers";
import type { StandaloneController } from "./useStandaloneController";

export default function ProvidersTab({ c }: { c: StandaloneController }) {
  const view = c.view;
  if (!view) return null;
  const { busy, providerForm, setProviderForm, saveProvider, deleteProvider, updateProvider, updateAllProviders } = c;
  return (
    <>
            <section className="core-card">
              <div className="route-list-head">
                <strong>规则提供者（rule-providers）</strong>
                <span>{view.ruleProviders.length} 个提供者 · 供 Mihomo 规则通过 rule-provider 引用</span>
                <div className="core-inline-actions">
                  <button type="button" className="btn btn-secondary btn-sm" onClick={() => void updateAllProviders()} disabled={Boolean(busy) || !view.ruleProviders.some((p) => p.enabled && p.kind === "http")}>
                    <RefreshCw size={14} aria-hidden="true" />
                    全部更新
                  </button>
                  <button type="button" className="btn btn-primary btn-sm" onClick={() => setProviderForm(freshProvider())} disabled={Boolean(busy)}>
                    <Plus size={14} aria-hidden="true" />
                    添加规则提供者
                  </button>
                </div>
              </div>

              {providerForm && (
                <div className="route-edit core-edit-box">
                  <div className="route-edit-grid core-grid-3">
                    <label className="route-field">
                      <span>名称（字母数字 _ - .）</span>
                      <input className="route-input" value={providerForm.name} onChange={(e) => setProviderForm({ ...providerForm, name: e.target.value })} placeholder="例如：local-domain" />
                    </label>
                    <label className="route-field">
                      <span>来源类型</span>
                      <select className="route-input" value={providerForm.kind} onChange={(e) => setProviderForm({ ...providerForm, kind: e.target.value })}>
                        <option value="http">http（远程下载并缓存）</option>
                        <option value="file">file（本地文件）</option>
                      </select>
                    </label>
                    <label className="route-field">
                      <span>行为（behavior）</span>
                      <select className="route-input" value={providerForm.behavior} onChange={(e) => setProviderForm({ ...providerForm, behavior: e.target.value })}>
                        <option value="domain">domain</option>
                        <option value="ipcidr">ipcidr</option>
                        <option value="classical">classical</option>
                      </select>
                    </label>
                    <label className="route-field">
                      <span>格式（format）</span>
                      <select className="route-input" value={providerForm.format} onChange={(e) => setProviderForm({ ...providerForm, format: e.target.value })}>
                        <option value="yaml">yaml</option>
                        <option value="mrs">mrs</option>
                        <option value="text">text</option>
                      </select>
                    </label>
                    <label className="route-field">
                      <span>更新间隔（秒）</span>
                      <input className="route-input" type="number" min={0} max={31536000} value={providerForm.interval} onChange={(e) => setProviderForm({ ...providerForm, interval: Math.max(0, Number(e.target.value) || 0) })} />
                    </label>
                    <label className="route-field">
                      <span>下载代理（可选）</span>
                      <input className="route-input" value={providerForm.proxy} onChange={(e) => setProviderForm({ ...providerForm, proxy: e.target.value })} placeholder="http://127.0.0.1:20808" />
                    </label>
                  </div>
                  {providerForm.kind === "http" ? (
                    <label className="route-field">
                      <span>远程 URL</span>
                      <input className="route-input" value={providerForm.url} onChange={(e) => setProviderForm({ ...providerForm, url: e.target.value })} placeholder="https://example.com/rule-provider.yaml" />
                    </label>
                  ) : (
                    <label className="route-field">
                      <span>本地文件路径（绝对路径，或相对数据目录）</span>
                      <input className="route-input" value={providerForm.path} onChange={(e) => setProviderForm({ ...providerForm, path: e.target.value })} placeholder="providers/local-domain.yaml" />
                    </label>
                  )}
                  <div className="core-check-row">
                    <label className="route-field-check">
                      <input type="checkbox" checked={providerForm.enabled} onChange={(e) => setProviderForm({ ...providerForm, enabled: e.target.checked })} />
                      <span>启用规则提供者</span>
                    </label>
                  </div>
                  <div className="core-edit-actions">
                    <button type="button" className="btn btn-ghost btn-sm" onClick={() => setProviderForm(null)}>
                      取消
                    </button>
                    <button type="button" className="btn btn-primary btn-sm" onClick={() => void saveProvider()} disabled={Boolean(busy)}>
                      <Save size={14} aria-hidden="true" />
                      保存规则提供者
                    </button>
                  </div>
                </div>
              )}

              {view.ruleProviders.length === 0 ? (
                <p className="core-empty">还没有规则提供者。可以添加远程规则集（如 Clash Verge Rev 的 rule-providers），或指向本地 yaml / mrs / text 文件。</p>
              ) : (
                <ul className="core-list">
                  {view.ruleProviders.map((provider) => (
                    <li key={provider.id} className="core-list-item">
                      <div className="core-list-main">
                        <div className="core-list-title">
                          <strong>{provider.name}</strong>
                          <span className="mini-tag mini-tag-quiet">{provider.kind}</span>
                          <span className="mini-tag mini-tag-quiet">{provider.behavior}</span>
                          <span className="mini-tag mini-tag-quiet">{provider.format}</span>
                          <span className={`mini-tag ${provider.enabled ? "core-tag-ok" : "mini-tag-quiet"}`}>{provider.enabled ? "启用" : "禁用"}</span>
                        </div>
                        <p className="core-list-url" title={provider.url || provider.path}>{provider.url || provider.path || "未填写路径"}</p>
                        <div className="core-list-meta">
                          {provider.kind === "http" && <span>更新间隔：{provider.interval}s</span>}
                          <span>上次更新：{formatTime(provider.updatedAt)}</span>
                          {provider.proxy && <span>代理：{provider.proxy}</span>}
                          {provider.lastError && <span className="core-text-bad">最近错误：{provider.lastError}</span>}
                        </div>
                      </div>
                      <div className="route-actions">
                        {provider.kind === "http" && (
                          <button type="button" className="btn btn-secondary btn-xs" onClick={() => void updateProvider(provider)} disabled={Boolean(busy) || !provider.enabled}>
                            更新
                          </button>
                        )}
                        <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => setProviderForm({ ...provider })} title="编辑规则提供者" aria-label="编辑规则提供者">
                          <Pencil size={14} aria-hidden="true" />
                        </button>
                        <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => void deleteProvider(provider)} title="删除规则提供者" aria-label="删除规则提供者">
                          <Trash2 size={14} aria-hidden="true" />
                        </button>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </section>
    </>
  );
}

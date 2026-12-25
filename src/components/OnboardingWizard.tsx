import { Cpu, FolderCog, X } from "lucide-react";

interface OnboardingWizardProps {
  onClose: () => void;
  onChooseFolder: () => void;
  onOpenStandalone: () => void;
}

export default function OnboardingWizard({ onClose, onChooseFolder, onOpenStandalone }: OnboardingWizardProps) {
  return (
    <div className="modal-overlay onboarding-overlay" role="presentation">
      <div className="modal-panel onboarding-panel" role="dialog" aria-modal="true" aria-labelledby="onboarding-title">
        <div className="modal-head">
          <div className="modal-title-wrap">
            <p className="eyebrow">首次使用</p>
            <h2 className="modal-title" id="onboarding-title">
              选择启动方式
            </h2>
            <p className="modal-sub">之后可随时在顶栏切换。</p>
          </div>
          <div className="core-head-actions">
            <button type="button" className="btn btn-ghost btn-sm btn-icon" onClick={onClose} title="关闭" aria-label="关闭首启向导">
              <X size={18} aria-hidden="true" />
            </button>
          </div>
        </div>

        <div className="modal-body onboarding-body">
          <div className="onboarding-choices">
            <section className="core-card">
              <div className="route-list-head">
                <strong>v2rayN</strong>
              </div>
              <p className="core-empty">读取现有的 v2rayN 7.x 配置和节点。</p>
              <div className="core-actions">
                <button type="button" className="btn btn-primary btn-sm" onClick={onChooseFolder}>
                  <FolderCog size={15} aria-hidden="true" />
                  选择数据目录
                </button>
              </div>
            </section>

            <section className="core-card">
              <div className="route-list-head">
                <strong>独立内核</strong>
              </div>
              <p className="core-empty">由 GateDock 管理 sing-box、Mihomo 或 Xray。</p>
              <div className="core-actions">
                <button type="button" className="btn btn-primary btn-sm" onClick={onOpenStandalone}>
                  <Cpu size={15} aria-hidden="true" />
                  打开独立内核
                </button>
              </div>
            </section>
          </div>
        </div>

        <div className="modal-foot">
          <span className="foot-hint">GPL-3.0-only · 与 v2rayN 官方无关联</span>
          <button type="button" className="btn btn-secondary btn-sm" onClick={onClose}>
            稍后设置
          </button>
        </div>
      </div>
    </div>
  );
}
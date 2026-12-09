import { useState } from "react";
import { api, type Settings } from "../api";

interface Props {
  settings: Settings;
  onSave: (settings: Settings) => void;
  onClose: () => void;
  /** 切换文件夹前调用；返回 false 表示当前改动没写成功，不允许切。 */
  canChangeRoot?: () => Promise<boolean>;
}

export function SettingsModal({ settings, onSave, onClose, canChangeRoot }: Props) {
  const [root, setRoot] = useState(settings.root ?? "");
  const [template, setTemplate] = useState(settings.template);
  const [error, setError] = useState("");

  const save = async () => {
    try {
      let next = settings;
      if (root !== (settings.root ?? "")) {
        // 先确保当前改动写回旧目录：setRoot 会立刻落盘，之后再保存就会写进新目录。
        if (canChangeRoot && !(await canChangeRoot())) {
          setError("还有未保存的改动或未解决的冲突，先处理再切换文件夹。");
          return;
        }
        next = await api.setRoot(root);
      }
      if (template !== settings.template) {
        next = await api.setTemplate(template);
      }
      onSave(next);
      onClose();
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="overlay" onClick={onClose}>
      <div className="settings-panel" onClick={(e) => e.stopPropagation()}>
        <h2>设置</h2>

        <label className="field">
          <span>日记文件夹</span>
          <input
            className="text-input"
            value={root}
            onChange={(e) => setRoot(e.target.value)}
            placeholder="例如 D:\Jerry Li's Notes\journals"
          />
        </label>

        <label className="field">
          <span>每日模板（新建当天时自动填入，可留空）</span>
          <textarea
            className="text-input"
            rows={5}
            value={template}
            onChange={(e) => setTemplate(e.target.value)}
            placeholder="一行一条，保存时自动加 - 前缀"
          />
        </label>

        {error && <div className="error">{error}</div>}

        <div className="settings-actions">
          <button className="btn" onClick={onClose}>
            取消
          </button>
          <button className="btn primary" onClick={save}>
            保存
          </button>
        </div>
      </div>
    </div>
  );
}

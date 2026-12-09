interface Props {
  message: string;
  onReload: () => void;
  onOverwrite: () => void;
}

/** 非模态冲突条：磁盘上的文件在别处被改过，用户只能二选一。 */
export function ConflictBanner({ message, onReload, onOverwrite }: Props) {
  return (
    <div className="conflict-banner" role="alert">
      <div className="conflict-text">
        <strong>文件在别处被修改</strong>
        <span>{message}</span>
      </div>
      <div className="conflict-actions">
        <button className="btn" onClick={onReload}>
          重新加载（丢弃本地改动）
        </button>
        <button className="btn danger" onClick={onOverwrite}>
          覆盖磁盘
        </button>
      </div>
    </div>
  );
}

import { displayDate, isToday } from "../dates";

interface Props {
  date: string;
  onPrev: () => void;
  onNext: () => void;
  onToday: () => void;
  onPickDate: (date: string) => void;
  onSearch: () => void;
  onSettings: () => void;
}

export function DateBar({
  date,
  onPrev,
  onNext,
  onToday,
  onPickDate,
  onSearch,
  onSettings,
}: Props) {
  return (
    <header className="date-bar">
      <div className="nav-group">
        <button className="icon-btn" onClick={onPrev} title="前一天">
          ←
        </button>
        <button
          className="date-label"
          onClick={() => onPickDate(date)}
          title="选择日期"
        >
          {displayDate(date)}
        </button>
        <button className="icon-btn" onClick={onNext} title="后一天">
          →
        </button>
      </div>
      <div className="action-group">
        {!isToday(date) && (
          <button className="text-btn" onClick={onToday}>
            今天
          </button>
        )}
        <button className="icon-btn" onClick={onSearch} title="搜索">
          🔍
        </button>
        <button className="icon-btn" onClick={onSettings} title="设置">
          ⚙
        </button>
      </div>
    </header>
  );
}

import { useState } from "react";
import { monthGrid, parseKey, todayKey } from "../dates";

interface Props {
  selected: string;
  entries: Set<string>;
  onPick: (date: string) => void;
  onClose: () => void;
}

const MONTHS = ["1 月", "2 月", "3 月", "4 月", "5 月", "6 月", "7 月", "8 月", "9 月", "10 月", "11 月", "12 月"];

export function CalendarPopover({ selected, entries, onPick, onClose }: Props) {
  const initial = parseKey(selected);
  const [year, setYear] = useState(initial.getFullYear());
  const [month, setMonth] = useState(initial.getMonth());
  const grid = monthGrid(year, month);
  const today = todayKey();

  const shiftMonth = (delta: number) => {
    const d = new Date(year, month + delta, 1);
    setYear(d.getFullYear());
    setMonth(d.getMonth());
  };

  return (
    <div className="overlay" onClick={onClose}>
      <div className="calendar" onClick={(e) => e.stopPropagation()}>
        <div className="calendar-head">
          <button className="icon-btn" onClick={() => shiftMonth(-1)}>
            ←
          </button>
          <span>
            {year} 年 {MONTHS[month]}
          </span>
          <button className="icon-btn" onClick={() => shiftMonth(1)}>
            →
          </button>
        </div>
        <div className="calendar-grid">
          {["日", "一", "二", "三", "四", "五", "六"].map((w) => (
            <div key={w} className="calendar-weekday">
              {w}
            </div>
          ))}
          {grid.map((key, i) =>
            key === "" ? (
              <div key={`blank-${i}`} />
            ) : (
              <button
                key={key}
                className={[
                  "calendar-day",
                  key === today ? "is-today" : "",
                  key === selected ? "is-selected" : "",
                  entries.has(key) ? "has-entry" : "",
                ]
                  .filter(Boolean)
                  .join(" ")}
                onClick={() => onPick(key)}
              >
                {Number(key.slice(8))}
              </button>
            )
          )}
        </div>
      </div>
    </div>
  );
}

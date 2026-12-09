import { useEffect, useRef, useState } from "react";
import { api, type SearchHit } from "../api";
import { displayDate } from "../dates";

interface Props {
  onPick: (date: string) => void;
  onClose: () => void;
}

export function SearchModal({ onPick, onClose }: Props) {
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  useEffect(() => {
    if (!query.trim()) {
      setHits([]);
      return;
    }
    let cancelled = false;
    const timer = setTimeout(() => {
      api
        .search(query.trim())
        .then((r) => {
          if (!cancelled) {
            setHits(r);
            setActive(0);
          }
        })
        .catch(() => {
          // 搜索失败（目录被移走等）不应该抛未捕获的 rejection
          if (!cancelled) setHits([]);
        });
    }, 120);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [query]);

  const handleKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      onClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setActive((i) => Math.min(i + 1, hits.length - 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActive((i) => Math.max(i - 1, 0));
    } else if (e.key === "Enter" && hits[active]) {
      onPick(hits[active].date);
    }
  };

  return (
    <div className="overlay" onClick={onClose}>
      <div className="search-panel" onClick={(e) => e.stopPropagation()}>
        <input
          ref={inputRef}
          className="search-input"
          placeholder="搜索所有日记…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={handleKey}
        />
        <div className="search-results">
          {hits.length === 0 && query.trim() !== "" && (
            <div className="search-empty">没有找到</div>
          )}
          {hits.map((hit, i) => (
            <button
              key={`${hit.date}-${i}`}
              className={`search-hit${i === active ? " is-active" : ""}`}
              onClick={() => onPick(hit.date)}
              onMouseEnter={() => setActive(i)}
            >
              <div className="hit-date">{displayDate(hit.date)}</div>
              <div className="hit-text">{hit.text}</div>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}

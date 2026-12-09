import { useEffect, useState } from "react";
import { shiftDays, todayKey } from "./dates";
import { useSession } from "./hooks/useSession";
import { BlockEditor } from "./components/BlockEditor";
import { ConflictBanner } from "./components/ConflictBanner";
import { DateBar } from "./components/DateBar";
import { CalendarPopover } from "./components/CalendarPopover";
import { SearchModal } from "./components/SearchModal";
import { SettingsModal } from "./components/SettingsModal";

type Overlay = "calendar" | "search" | "settings" | null;

export default function App() {
  const session = useSession();
  const {
    settings,
    setSettings,
    date,
    setDate,
    blocks,
    setBlocks,
    dates,
    status,
    errorMessage,
    conflictMessage,
    resolveConflict,
    focusRequest,
    clearFocusRequest,
    refreshDates,
    canChangeRoot,
    discardAndClose,
  } = session;

  const [overlay, setOverlay] = useState<Overlay>(null);

  /* ---------- 键盘快捷键 ---------- */
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.ctrlKey) return;
      const key = e.key.toLowerCase();
      if (key === "k") {
        e.preventDefault();
        setOverlay("search");
      }
      if (key === "j") {
        e.preventDefault();
        setDate(todayKey());
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setDate]);

  if (!settings) return <div className="loading">加载中…</div>;

  /* ---------- 首次启动：选择文件夹 ---------- */
  if (!settings.root) {
    return (
      <div className="welcome">
        <h1>日记</h1>
        <p>选择存放日记的文件夹。它可以是 Logseq 的 journals 目录。</p>
        <button className="btn primary" onClick={() => setOverlay("settings")}>
          选择文件夹
        </button>
        {overlay === "settings" && (
          <SettingsModal
            settings={settings}
            canChangeRoot={canChangeRoot}
            onSave={(s) => setSettings(s)}
            onClose={() => setOverlay(null)}
          />
        )}
      </div>
    );
  }

  return (
    <div className="app">
      <DateBar
        date={date}
        onPrev={() => setDate(shiftDays(date, -1))}
        onNext={() => setDate(shiftDays(date, 1))}
        onToday={() => setDate(todayKey())}
        onPickDate={() => setOverlay("calendar")}
        onSearch={() => setOverlay("search")}
        onSettings={() => setOverlay("settings")}
      />

      {status === "conflict" && (
        <ConflictBanner
          message={conflictMessage}
          onReload={() => resolveConflict("reload")}
          onOverwrite={() => resolveConflict("overwrite")}
        />
      )}

      <main className="content">
        <BlockEditor
          blocks={blocks}
          onChange={setBlocks}
          focusRequest={focusRequest}
          onFocusHandled={clearFocusRequest}
        />
      </main>

      <footer className="status-bar">
        {status === "saving" && "保存中…"}
        {status === "saved" && "已保存"}
        {status === "conflict" && <span className="warning">未保存：有冲突</span>}
        {status === "error" && (
          <span className="error">
            {errorMessage}
            <button className="link-btn" onClick={() => void discardAndClose()}>
              放弃改动并关闭
            </button>
          </span>
        )}
        {status === "idle" && " "}
      </footer>

      {overlay === "calendar" && (
        <CalendarPopover
          selected={date}
          entries={dates}
          onPick={(d) => {
            setDate(d);
            setOverlay(null);
          }}
          onClose={() => setOverlay(null)}
        />
      )}

      {overlay === "search" && (
        <SearchModal
          onPick={(d) => {
            setDate(d);
            setOverlay(null);
          }}
          onClose={() => setOverlay(null)}
        />
      )}

      {overlay === "settings" && (
        <SettingsModal
          settings={settings}
          canChangeRoot={canChangeRoot}
          onSave={(s) => {
            setSettings(s);
            refreshDates();
          }}
          onClose={() => setOverlay(null)}
        />
      )}
    </div>
  );
}

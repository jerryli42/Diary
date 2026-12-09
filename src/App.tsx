import { useCallback, useEffect, useRef, useState } from "react";
import { api, type EditedBlock, type Settings } from "./api";
import { shiftDays, todayKey } from "./dates";
import { BlockEditor, type EditorBlock } from "./components/BlockEditor";
import { DateBar } from "./components/DateBar";
import { CalendarPopover } from "./components/CalendarPopover";
import { SearchModal } from "./components/SearchModal";
import { SettingsModal } from "./components/SettingsModal";

type Overlay = "calendar" | "search" | "settings" | null;

const SAVE_DELAY = 500;

export default function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [date, setDate] = useState(todayKey());
  const [blocks, setBlocks] = useState<EditorBlock[]>([]);
  const [dates, setDates] = useState<Set<string>>(new Set());
  const [overlay, setOverlay] = useState<Overlay>(null);
  const [focusKey, setFocusKey] = useState<number | null>(null);
  const [status, setStatus] = useState<"idle" | "saving" | "saved" | "error">("idle");
  const [errorMsg, setErrorMsg] = useState("");

  const saveTimer = useRef<number | null>(null);
  const dirty = useRef(false);
  const dateRef = useRef(date);
  dateRef.current = date;
  const blocksRef = useRef(blocks);
  blocksRef.current = blocks;
  const loadedMtime = useRef(0);

  /* ---------- 初始化 ---------- */
  useEffect(() => {
    api.getSettings().then(setSettings);
  }, []);

  const refreshDates = useCallback(() => {
    api.listEntries().then((list) => setDates(new Set(list.map((e) => e.date))));
  }, []);

  useEffect(() => {
    if (settings?.root) refreshDates();
  }, [settings?.root, refreshDates]);

  /* ---------- 载入某天 ---------- */
  const loadDate = useCallback(
    async (key: string) => {
      await flushSave();
      const payload = await api.readEntry(key);
      loadedMtime.current = payload.mtimeMs;
      let next: EditorBlock[] = payload.entry.blocks.map((b, i) => ({
        key: i,
        origIndex: b.origIndex,
        text: b.text,
        softLines: b.softLines,
        hasAttachments: b.hasAttachments,
      }));
      // 全新的一天：套用模板
      if (next.length === 0 && payload.mtimeMs === 0 && settings?.template.trim()) {
        next = settings.template
          .split("\n")
          .map((line) => line.trim())
          .filter(Boolean)
          .map((line, i) => ({
            key: i,
            text: line,
            softLines: [],
            hasAttachments: false,
          }));
      }
      setBlocks(next);
      dirty.current = false;
      setStatus("idle");
      setFocusKey(next.length ? next[next.length - 1].key : null);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [settings?.template]
  );

  useEffect(() => {
    if (settings?.root) loadDate(date);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [settings?.root, date]);

  /* ---------- 保存 ---------- */
  const doSave = useCallback(async () => {
    if (!dirty.current) return;
    const payload: EditedBlock[] = blocksRef.current.map((b) => ({
      origIndex: b.origIndex,
      text: b.text,
      softLines: b.softLines,
    }));
    // 全部为空且无原文时，不创建空文件
    const isEmpty = payload.every((b) => b.text.trim() === "" && b.softLines.length === 0);
    if (isEmpty && loadedMtime.current === 0) {
      dirty.current = false;
      return;
    }
    try {
      setStatus("saving");
      const mtime = await api.writeEntry(dateRef.current, payload);
      loadedMtime.current = mtime;
      dirty.current = false;
      setStatus("saved");
      refreshDates();
    } catch (e) {
      setStatus("error");
      setErrorMsg(String(e));
    }
  }, [refreshDates]);

  const flushSave = useCallback(async () => {
    if (saveTimer.current !== null) {
      window.clearTimeout(saveTimer.current);
      saveTimer.current = null;
    }
    await doSave();
  }, [doSave]);

  const scheduleSave = useCallback(() => {
    dirty.current = true;
    setStatus("idle");
    if (saveTimer.current !== null) window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      saveTimer.current = null;
      doSave();
    }, SAVE_DELAY);
  }, [doSave]);

  /* ---------- 窗口失焦 / 关闭时保存 ---------- */
  useEffect(() => {
    const onBlur = () => flushSave();
    window.addEventListener("blur", onBlur);
    return () => window.removeEventListener("blur", onBlur);
  }, [flushSave]);

  /* ---------- 键盘快捷键 ---------- */
  useEffect(() => {
    const onKey = (e: React.KeyboardEvent | KeyboardEvent) => {
      if ((e as KeyboardEvent).ctrlKey && (e as KeyboardEvent).key.toLowerCase() === "k") {
        e.preventDefault();
        setOverlay("search");
      }
      if ((e as KeyboardEvent).ctrlKey && (e as KeyboardEvent).key.toLowerCase() === "j") {
        e.preventDefault();
        setDate(todayKey());
      }
    };
    window.addEventListener("keydown", onKey as EventListener);
    return () => window.removeEventListener("keydown", onKey as EventListener);
  }, []);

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
        onPrev={() => setDate((d) => shiftDays(d, -1))}
        onNext={() => setDate((d) => shiftDays(d, 1))}
        onToday={() => setDate(todayKey())}
        onPickDate={() => setOverlay("calendar")}
        onSearch={() => setOverlay("search")}
        onSettings={() => setOverlay("settings")}
      />

      <main className="content">
        <BlockEditor
          blocks={blocks}
          onChange={(next) => {
            setBlocks(next);
            scheduleSave();
          }}
          focusKey={focusKey}
          onFocusHandled={() => setFocusKey(null)}
        />
      </main>

      <footer className="status-bar">
        {status === "saving" && "保存中…"}
        {status === "saved" && "已保存"}
        {status === "error" && <span className="error">{errorMsg}</span>}
        {status === "idle" && " "}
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

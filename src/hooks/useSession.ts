import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ApiError, api, type EditedBlock, type EntryPayload, type Settings, type WriteResult } from "../api";
import type { EditorBlock, EditorFocusRequest } from "../components/BlockEditor";
import { todayKey } from "../dates";

export type SessionStatus = "idle" | "saving" | "saved" | "error" | "conflict";

/** 冲突后用户只能二选一：丢弃本地改动重新加载，或强制覆盖磁盘。 */
export type ConflictChoice = "reload" | "overwrite";

export interface Session {
  settings: Settings | null;
  setSettings: (settings: Settings) => void;
  date: string;
  setDate: (date: string) => void;
  blocks: EditorBlock[];
  setBlocks: (blocks: EditorBlock[]) => void;
  dates: Set<string>;
  status: SessionStatus;
  errorMessage: string;
  conflictMessage: string;
  resolveConflict: (choice: ConflictChoice) => void;
  focusRequest: EditorFocusRequest | null;
  clearFocusRequest: () => void;
  refreshDates: () => void;
  /** 切换日记文件夹前调用；返回 false 表示有改动没写成功，不要切。 */
  canChangeRoot: () => Promise<boolean>;
  /** 放弃未保存的改动并关闭窗口（保存持续失败时的逃生口）。 */
  discardAndClose: () => Promise<void>;
}

const SAVE_DELAY = 500;

function toEditedBlocks(blocks: EditorBlock[]): EditedBlock[] {
  return blocks.map((b) => ({ origIndex: b.origIndex, text: b.text, softLines: b.softLines }));
}

function toEditorBlocks(blocks: EntryPayload["entry"]["blocks"]): EditorBlock[] {
  return blocks.map((b, i) => ({
    key: i,
    origIndex: b.origIndex,
    text: b.text,
    softLines: b.softLines,
    hasAttachments: b.hasAttachments,
  }));
}

function errorText(e: unknown): string {
  return e instanceof ApiError ? e.message : String(e);
}

/**
 * 一天的编辑会话：载入 / 自动保存 / 冲突处理 / 外部改动探测。
 * 所有保存都写到 `loadedDate`（blocks 所属的那一天），避免切日期时把旧内容写进新日期。
 */
export function useSession(): Session {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [date, setDate] = useState(todayKey());
  const [blocks, setBlocksState] = useState<EditorBlock[]>([]);
  const [dates, setDates] = useState<Set<string>>(new Set());
  const [status, setStatus] = useState<SessionStatus>("idle");
  const [errorMessage, setErrorMessage] = useState("");
  const [conflictMessage, setConflictMessage] = useState("");
  const [focusRequest, setFocusRequest] = useState<EditorFocusRequest | null>(null);

  /** 当前 blocks / rev / exists 对应的日期。 */
  const loadedDate = useRef(date);
  const rev = useRef("absent");
  const exists = useRef(false);
  const dirty = useRef(false);
  /** 每次编辑 +1；保存成功时只把自己覆盖到的编辑序号记为已保存，
   * 这样保存期间产生的新编辑不会被误判为「已保存」。 */
  const editSeq = useRef(0);
  const blocksRef = useRef(blocks);
  blocksRef.current = blocks;
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const saveTimer = useRef<number | null>(null);
  /** 串行化保存：后一次保存总是等前一次结束，避免同一 baseRev 并发写。 */
  const saveChain = useRef<Promise<void>>(Promise.resolve());
  /** 载入序号：快速连点日期时，只让最后一次载入生效。 */
  const loadSeq = useRef(0);

  const refreshDates = useCallback(() => {
    api
      .listEntries()
      .then((list) => setDates(new Set(list.map((e) => e.date))))
      .catch(() => {
        /* 日期列表刷新失败不影响编辑 */
      });
  }, []);

  /* ---------- 保存 ---------- */
  /**
   * 保存成功后收尾：更新 rev，并把前端的块序号重新对齐到磁盘顺序。
   *
   * 合并 / 删除块会改变块数量，磁盘上的块索引整体前移。若前端继续用旧索引，
   * 下一次保存会把属性行/子块挂到别的块上，甚至因越界而丢失（rev 校验拦不住，
   * 因为错位是前端自己造成的）。所以每次写盘成功都必须重新编号。
   * 用 `key` 而不是位置映射：保存期间发生的拆块/合块不会错配。
   */
  const adoptSaved = useCallback((result: WriteResult, keys: number[], seq: number) => {
    rev.current = result.rev;
    exists.current = true;
    const indexByKey = new Map(keys.map((key, index) => [key, index]));
    setBlocksState((prev) => {
      let changed = false;
      const next = prev.map((b) => {
        const index = indexByKey.get(b.key);
        if (index === undefined || b.origIndex === index) return b;
        changed = true;
        return { ...b, origIndex: index };
      });
      return changed ? next : prev;
    });
    // 保存期间可能又有编辑，dirty 保持 true，让后续定时器继续保存
    dirty.current = editSeq.current !== seq;
  }, []);

  /** 契约：`no_root` → 回到欢迎页。此时没有任何目录可写，必须清掉本地状态，
   * 否则用户重新选目录后，`loadDate → flushSave` 会把旧目录的块写进新目录。 */
  const handleNoRoot = useCallback((e: unknown): boolean => {
    if (!(e instanceof ApiError) || e.code !== "no_root") return false;
    dirty.current = false;
    setBlocksState([]);
    setSettings((s) => (s ? { ...s, root: null } : s));
    setStatus("idle");
    return true;
  }, []);

  const doSave = useCallback(async () => {
    if (!dirty.current) return;
    const key = loadedDate.current;
    // keys 必须与 payload 同时快照，await 之后再读 blocksRef 会错位
    const keys = blocksRef.current.map((b) => b.key);
    const payload = toEditedBlocks(blocksRef.current);
    // 全部为空且磁盘上还没有这一天：不创建空文件
    const isEmpty = payload.every((b) => b.text.trim() === "" && b.softLines.length === 0);
    if (isEmpty && !exists.current) {
      dirty.current = false;
      setStatus("idle");
      return;
    }

    const seq = editSeq.current;
    setStatus("saving");
    setErrorMessage("");
    try {
      const result = await api.writeEntry(key, payload, rev.current, false);
      adoptSaved(result, keys, seq);
      setStatus("saved");
      refreshDates();
    } catch (e) {
      if (e instanceof ApiError && e.code === "conflict") {
        // 保留 dirty 与本地内容，等用户选择
        setStatus("conflict");
        setConflictMessage(e.message || "文件在别处被修改");
        return;
      }
      if (handleNoRoot(e)) return;
      setStatus("error");
      setErrorMessage(errorText(e));
    }
  }, [adoptSaved, handleNoRoot, refreshDates]);

  const save = useCallback((): Promise<void> => {
    const next = saveChain.current.then(doSave);
    saveChain.current = next.catch(() => {
      /* doSave 自己处理错误，这里只保证链不中断 */
    });
    return saveChain.current;
  }, [doSave]);

  const flushSave = useCallback(async () => {
    if (saveTimer.current !== null) {
      window.clearTimeout(saveTimer.current);
      saveTimer.current = null;
    }
    await save();
  }, [save]);

  const scheduleSave = useCallback(() => {
    dirty.current = true;
    editSeq.current += 1;
    // 冲突未解决时继续打字，不能把冲突条藏起来
    setStatus((s) => (s === "conflict" ? "conflict" : "idle"));
    if (saveTimer.current !== null) window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      saveTimer.current = null;
      void save();
    }, SAVE_DELAY);
  }, [save]);

  const setBlocks = useCallback(
    (next: EditorBlock[]) => {
      setBlocksState(next);
      scheduleSave();
    },
    [scheduleSave],
  );

  /* ---------- 载入 ---------- */
  /** 把磁盘状态装进编辑器（不触发保存）。 */
  const adopt = useCallback((key: string, payload: EntryPayload, next: EditorBlock[]) => {
    setBlocksState(next);
    loadedDate.current = key;
    rev.current = payload.rev;
    exists.current = payload.exists;
    dirty.current = false;
  }, []);

  const loadDate = useCallback(
    async (key: string) => {
      const seq = ++loadSeq.current;
      await flushSave();
      if (seq !== loadSeq.current) return; // 已有更新的载入请求
      // 保存没成功（冲突/错误）：留在当前这一天，绝不静默丢弃本地改动
      if (dirty.current) {
        setDate(loadedDate.current);
        return;
      }
      try {
        const payload = await api.readEntry(key);
        if (seq !== loadSeq.current) return;
        let next = toEditorBlocks(payload.entry.blocks);
        const template = settingsRef.current?.template ?? "";
        // 模板只在文件不存在时套用
        if (!payload.exists && template.trim()) {
          next = template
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
        adopt(key, payload, next);
        setStatus("idle");
        setErrorMessage("");
        setConflictMessage("");
        // 只有全新的一天抢焦点（可以直接开写）；切换已有条目时不抢。
        setFocusRequest(
          !payload.exists && next.length > 0
            ? { key: next[next.length - 1].key, caret: "end" }
            : null,
        );
      } catch (e) {
        if (handleNoRoot(e)) return;
        setStatus("error");
        setErrorMessage(errorText(e));
      }
    },
    [adopt, flushSave, handleNoRoot, setDate],
  );

  /* ---------- 冲突 ---------- */
  const resolveConflict = useCallback(
    async (choice: ConflictChoice) => {
      const key = loadedDate.current;
      setConflictMessage("");

      if (choice === "reload") {
        // 先清 dirty，loadDate 的 flush 才不会把本地改动再写一遍
        dirty.current = false;
        await loadDate(key);
        return;
      }

      setStatus("saving");
      setErrorMessage("");
      const seq = editSeq.current;
      const keys = blocksRef.current.map((b) => b.key);
      const payload = toEditedBlocks(blocksRef.current);
      // 与 doSave 共用同一条保存链，避免并发写同一个文件
      const run = async () => {
        try {
          const result = await api.writeEntry(key, payload, rev.current, true);
          adoptSaved(result, keys, seq);
          setStatus("saved");
          refreshDates();
        } catch (e) {
          // 覆盖也可能失败（如索引仍与磁盘不同步）：回到冲突态，
          // 而不是给一个只能靠「放弃改动」脱身的死胡同。
          if (e instanceof ApiError && (e.code === "conflict" || e.code === "invalid")) {
            setStatus("conflict");
            setConflictMessage(errorText(e));
            return;
          }
          setStatus("error");
          setErrorMessage(errorText(e));
        }
      };
      const next = saveChain.current.then(run);
      saveChain.current = next.catch(() => {
        /* run 自己处理错误 */
      });
      await saveChain.current;
    },
    [adoptSaved, loadDate, refreshDates],
  );

  /* ---------- 外部改动探测 ---------- */
  const checkExternalChange = useCallback(async () => {
    if (dirty.current) return; // 有未保存改动：留给下一次保存去暴露冲突
    const key = loadedDate.current;
    const seq = loadSeq.current;
    try {
      const payload = await api.readEntry(key);
      // 期间已切到别的日期，或用户已经开始输入：不能覆盖
      if (seq !== loadSeq.current || dirty.current) return;
      if (payload.rev === rev.current) return;
      // rev 变了：静默采用磁盘版本
      adopt(key, payload, toEditorBlocks(payload.entry.blocks));
      setStatus("idle");
      setConflictMessage("");
    } catch {
      /* 探测失败不打扰用户 */
    }
  }, [adopt]);

  /* ---------- 初始化 ---------- */
  useEffect(() => {
    let cancelled = false;
    api
      .getSettings()
      .then((s) => {
        if (!cancelled) setSettings(s);
      })
      .catch((e) => {
        if (cancelled) return;
        setStatus("error");
        setErrorMessage(errorText(e));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!settings?.root) return;
    refreshDates();
  }, [settings?.root, refreshDates]);

  useEffect(() => {
    if (!settings?.root) return;
    void loadDate(date);
  }, [settings?.root, date, loadDate]);

  /* ---------- 失焦 / 可见性 / 窗口获得焦点 ---------- */
  useEffect(() => {
    const onBlur = () => {
      void flushSave();
    };
    const onFocus = () => {
      void checkExternalChange();
    };
    const onVisibility = () => {
      if (document.visibilityState === "hidden") void flushSave();
      else void checkExternalChange();
    };

    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [checkExternalChange, flushSave]);

  /* ---------- 关窗：尽力保存 ---------- */
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    let disposed = false;
    (async () => {
      try {
        const stop = await getCurrentWindow().onCloseRequested(async (event) => {
          if (!dirty.current) return;
          // 先拦住关闭，等保存落盘；保存失败（冲突/错误）就保持窗口打开，
          // 让用户看到冲突条，而不是把未保存的内容一起关掉。
          event.preventDefault();
          await flushSave();
          if (!dirty.current) await getCurrentWindow().destroy();
        });
        if (disposed) stop();
        else unlisten = stop;
      } catch {
        // 缺少窗口权限时退化为 blur / visibilitychange 保存
      }
    })();
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [flushSave]);

  const clearFocusRequest = useCallback(() => setFocusRequest(null), []);

  /** 切换日记文件夹前：先把改动写回旧目录；没写成功就不允许切。 */
  const canChangeRoot = useCallback(async () => {
    await flushSave();
    return !dirty.current;
  }, [flushSave]);

  /** 保存持续失败时用户唯一的逃生口：明确放弃改动再关窗。 */
  const discardAndClose = useCallback(async () => {
    if (!window.confirm("放弃未保存的改动并关闭？")) return;
    dirty.current = false;
    try {
      await getCurrentWindow().destroy();
    } catch {
      /* 关不掉就只能留在窗口里 */
    }
  }, []);

  return {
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
  };
}

import { useEffect, useLayoutEffect, useRef, useState } from "react";

export interface EditorBlock {
  /** 稳定 key；新增块用负数临时 key。 */
  key: number;
  /** 原文件中的块序号；新增块为 undefined。 */
  origIndex?: number;
  text: string;
  softLines: string[];
  hasAttachments: boolean;
}

interface Props {
  blocks: EditorBlock[];
  onChange: (blocks: EditorBlock[]) => void;
  focusKey: number | null;
  onFocusHandled: () => void;
}

/** 自动增高的 textarea：根据内容撑开高度。 */
function useAutoGrow(ref: React.RefObject<HTMLTextAreaElement>, value: string) {
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.height = "0px";
    el.style.height = `${el.scrollHeight}px`;
  }, [ref, value]);
}

function BlockRow({
  block,
  isFocused,
  onFocus,
  onChange,
  onEnter,
  onBackspaceAtStart,
  onArrowUp,
  onArrowDown,
}: {
  block: EditorBlock;
  isFocused: boolean;
  onFocus: () => void;
  onChange: (text: string, softLines: string[]) => void;
  onEnter: (caret: number) => void;
  onBackspaceAtStart: () => void;
  onArrowUp: () => void;
  onArrowDown: () => void;
}) {
  const ref = useRef<HTMLTextAreaElement>(null);
  // 编辑区展示：首行 + 软换行，用 \n 连接
  const value = [block.text, ...block.softLines].join("\n");
  useAutoGrow(ref, value);

  useEffect(() => {
    if (isFocused) {
      const el = ref.current;
      if (!el) return;
      el.focus();
      const len = el.value.length;
      el.setSelectionRange(len, len);
    }
  }, [isFocused]);

  const commit = (next: string) => {
    const lines = next.split("\n");
    onChange(lines[0] ?? "", lines.slice(1));
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    const el = e.currentTarget;
    const atStart = el.selectionStart === 0 && el.selectionEnd === 0;
    const atEnd =
      el.selectionStart === el.value.length && el.selectionEnd === el.value.length;

    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      onEnter(el.selectionStart);
      return;
    }
    if (e.key === "Backspace" && atStart && !e.shiftKey && !e.altKey) {
      e.preventDefault();
      onBackspaceAtStart();
      return;
    }
    if (e.key === "ArrowUp" && atStart) {
      e.preventDefault();
      onArrowUp();
      return;
    }
    if (e.key === "ArrowDown" && atEnd) {
      e.preventDefault();
      onArrowDown();
      return;
    }
  };

  return (
    <div className={`block${block.hasAttachments ? " has-hidden" : ""}`}>
      <span className="bullet" aria-hidden="true" />
      <textarea
        ref={ref}
        className="block-input"
        rows={1}
        value={value}
        spellCheck={false}
        onChange={(e) => commit(e.target.value)}
        onKeyDown={handleKeyDown}
        onFocus={onFocus}
      />
      {block.hasAttachments && (
        <span className="hidden-hint" title="该条包含属性、子块或引用，已原样保留，不在此处编辑">
          ⋯
        </span>
      )}
    </div>
  );
}

export function BlockEditor({ blocks, onChange, focusKey, onFocusHandled }: Props) {
  const [focusedKey, setFocusedKey] = useState<number | null>(null);
  const nextTempKey = useRef(-1);

  useEffect(() => {
    if (focusKey !== null) {
      setFocusedKey(focusKey);
      onFocusHandled();
    }
  }, [focusKey, onFocusHandled]);

  const update = (key: number, text: string, softLines: string[]) => {
    onChange(blocks.map((b) => (b.key === key ? { ...b, text, softLines } : b)));
  };

  /** Enter：在光标处拆块。 */
  const splitBlock = (key: number, caret: number) => {
    const idx = blocks.findIndex((b) => b.key === key);
    if (idx < 0) return;
    const block = blocks[idx];
    const full = [block.text, ...block.softLines].join("\n");
    const before = full.slice(0, caret);
    const after = full.slice(caret);

    const beforeLines = before.split("\n");
    const afterLines = after.split("\n");

    const updated: EditorBlock = {
      ...block,
      text: beforeLines[0],
      softLines: beforeLines.slice(1),
    };
    const created: EditorBlock = {
      key: nextTempKey.current--,
      text: afterLines[0],
      softLines: afterLines.slice(1),
      hasAttachments: false,
    };

    const next = [...blocks];
    next.splice(idx, 1, updated, created);
    onChange(next);
    setFocusedKey(created.key);
  };

  /** Backspace 在块首：把当前块并入上一块。 */
  const mergeWithPrevious = (key: number) => {
    const idx = blocks.findIndex((b) => b.key === key);
    if (idx <= 0) return;
    const prev = blocks[idx - 1];
    const cur = blocks[idx];
    const merged: EditorBlock = {
      ...prev,
      text: prev.text,
      softLines: [...prev.softLines, cur.text, ...cur.softLines],
      hasAttachments: prev.hasAttachments || cur.hasAttachments,
    };
    const next = [...blocks];
    next.splice(idx - 1, 2, merged);
    onChange(next);
    setFocusedKey(prev.key);
  };

  const moveFocus = (key: number, delta: number) => {
    const idx = blocks.findIndex((b) => b.key === key);
    const target = blocks[idx + delta];
    if (target) setFocusedKey(target.key);
  };

  if (blocks.length === 0) {
    return (
      <div className="empty-editor">
        <p>今天还没有记录。</p>
        <button
          className="btn"
          onClick={() => {
            const created: EditorBlock = {
              key: nextTempKey.current--,
              text: "",
              softLines: [],
              hasAttachments: false,
            };
            onChange([created]);
            setFocusedKey(created.key);
          }}
        >
          开始写
        </button>
      </div>
    );
  }

  return (
    <div className="block-list">
      {blocks.map((b) => (
        <BlockRow
          key={b.key}
          block={b}
          isFocused={focusedKey === b.key}
          onFocus={() => setFocusedKey(b.key)}
          onChange={(text, soft) => update(b.key, text, soft)}
          onEnter={(caret) => splitBlock(b.key, caret)}
          onBackspaceAtStart={() => mergeWithPrevious(b.key)}
          onArrowUp={() => moveFocus(b.key, -1)}
          onArrowDown={() => moveFocus(b.key, 1)}
        />
      ))}
      <button
        className="add-block"
        onClick={() => {
          const created: EditorBlock = {
            key: nextTempKey.current--,
            text: "",
            softLines: [],
            hasAttachments: false,
          };
          onChange([...blocks, created]);
          setFocusedKey(created.key);
        }}
      >
        + 新的一条
      </button>
    </div>
  );
}

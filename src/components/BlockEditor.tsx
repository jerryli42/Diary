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

/** 请求把光标放到某个块的「开头」或「末尾」。 */
export interface EditorFocusRequest {
  key: number;
  caret: "start" | "end";
}

type Caret = EditorFocusRequest["caret"];

/** 行内焦点请求：token 每次递增，保证同一块的连续请求也会重新落光标。 */
interface RowFocus {
  caret: Caret;
  token: number;
}

interface Props {
  blocks: EditorBlock[];
  onChange: (blocks: EditorBlock[]) => void;
  focusRequest: EditorFocusRequest | null;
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
  focus,
  onChange,
  onFocusApplied,
  onEnter,
  onBackspaceAtStart,
  onArrowUp,
  onArrowDown,
}: {
  block: EditorBlock;
  focus: RowFocus | null;
  onChange: (text: string, softLines: string[]) => void;
  onFocusApplied: () => void;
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
    if (!focus) return;
    const el = ref.current;
    if (!el) return;
    el.focus();
    const pos = focus.caret === "start" ? 0 : el.value.length;
    el.setSelectionRange(pos, pos);
    // 落完光标就清掉请求，避免切日期时新挂载的行用旧请求抢焦点
    onFocusApplied();
    // onFocusApplied 每次渲染都是新函数，只在焦点请求变化时生效。
  }, [focus]);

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
      />
      {block.hasAttachments && (
        <span className="hidden-hint" title="该条包含属性、子块或引用，已原样保留，不在此处编辑">
          ⋯
        </span>
      )}
    </div>
  );
}

export function BlockEditor({ blocks, onChange, focusRequest, onFocusHandled }: Props) {
  const [focus, setFocus] = useState<(RowFocus & { key: number }) | null>(null);
  const nextToken = useRef(0);
  const nextTempKey = useRef(-1);

  const requestFocus = (key: number, caret: Caret) => {
    nextToken.current += 1;
    setFocus({ key, caret, token: nextToken.current });
  };

  useEffect(() => {
    if (!focusRequest) return;
    requestFocus(focusRequest.key, focusRequest.caret);
    onFocusHandled();
    // requestFocus 每次渲染都是新函数，但只在外部请求变化时才需要转发。
  }, [focusRequest, onFocusHandled]);

  const update = (key: number, text: string, softLines: string[]) => {
    onChange(blocks.map((b) => (b.key === key ? { ...b, text, softLines } : b)));
  };

  /** Enter：在光标处拆块，光标落到新块开头。 */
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
    requestFocus(created.key, "start");
  };

  /** Backspace 在块首：并入上一块；当前块全空时直接删掉。 */
  const mergeWithPrevious = (key: number) => {
    const idx = blocks.findIndex((b) => b.key === key);
    if (idx <= 0) return;
    const prev = blocks[idx - 1];
    const cur = blocks[idx];
    const next = [...blocks];

    // 被合并的块带有属性行 / 子块 / 引用时，合并会把这些行从文件里彻底删掉
    // （render 把「未出现在提交列表里的块」当作删除）。本 app 的底线是不丢字节，
    // 所以宁可不合并，也不静默删掉它们。
    if (cur.hasAttachments) return;

    // 空块没有可合并的内容，删掉它并把光标放到上一块末尾。
    if (cur.text === "" && cur.softLines.length === 0) {
      next.splice(idx, 1);
      onChange(next);
      requestFocus(prev.key, "end");
      return;
    }

    const merged: EditorBlock = {
      ...prev,
      softLines: [...prev.softLines, cur.text, ...cur.softLines],
    };
    next.splice(idx - 1, 2, merged);
    onChange(next);
    requestFocus(prev.key, "end");
  };

  const moveFocus = (key: number, delta: number) => {
    const idx = blocks.findIndex((b) => b.key === key);
    const target = blocks[idx + delta];
    if (target) requestFocus(target.key, "end");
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
            requestFocus(created.key, "end");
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
          focus={focus && focus.key === b.key ? focus : null}
          onChange={(text, soft) => update(b.key, text, soft)}
          onFocusApplied={() => setFocus(null)}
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
          requestFocus(created.key, "end");
        }}
      >
        + 新的一条
      </button>
    </div>
  );
}

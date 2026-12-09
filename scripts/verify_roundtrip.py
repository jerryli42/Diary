"""对真实日记目录做只读的 round-trip 校验。

不修改任何文件：读取每篇日记 -> 解析 -> 原样渲染 -> 比对字节。
解析规则与 src-tauri/src/entry.rs 保持一致。
"""

import sys
from pathlib import Path


def is_block_start(line: str) -> bool:
    return line == "-" or line.startswith("- ")


def is_property_line(trimmed: str) -> bool:
    idx = trimmed.find("::")
    if idx <= 0:
        return False
    key = trimmed[:idx]
    # 与 entry.rs 的 is_ascii_alphanumeric 保持一致：非 ASCII 字母（如「备注」）
    # 在 Rust 侧不算属性行，这里也必须一样，否则脚本会误报通过。
    return all((c.isascii() and c.isalnum()) or c in "_-" for c in key)


def is_soft_line(line: str) -> bool:
    if not line.startswith("  "):
        return False
    trimmed = line.lstrip()
    if not trimmed:
        return False
    if trimmed.startswith("- ") or trimmed == "-" or trimmed.startswith(">"):
        return False
    return not is_property_line(trimmed)


def parse_and_render(content: str) -> str:
    trailing_newline = content.endswith("\n")
    body = content[:-1] if trailing_newline else content

    preamble: list[str] = []
    blocks: list[dict] = []
    soft_open = False

    for line in body.split("\n"):
        if is_block_start(line):
            blocks.append({"prefix": "- " if line.startswith("- ") else "-",
                           "text": line[2:] if line.startswith("- ") else "",
                           "soft": [], "attach": []})
            soft_open = True
        elif blocks:
            cur = blocks[-1]
            if soft_open and is_soft_line(line):
                cur["soft"].append(line[2:])
            else:
                if line.strip():
                    soft_open = False
                cur["attach"].append(line)
        else:
            preamble.append(line)

    out: list[str] = list(preamble)
    for b in blocks:
        if not b["text"] and not b["soft"] and b["prefix"] == "-":
            out.append("-")
        else:
            out.append(f"- {b['text']}")
            for s in b["soft"]:
                out.append(f"  {s}" if s else "  ")
        out.extend(b["attach"])

    result = "\n".join(out)
    if trailing_newline:
        result += "\n"
    return result


def main(root: Path) -> int:
    files = sorted(root.glob("*.md"))
    if not files:
        print(f"没有找到 .md 文件: {root}")
        return 1

    failures = []
    total_bytes = 0
    for path in files:
        raw = path.read_bytes()
        total_bytes += len(raw)
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError as e:
            failures.append((path.name, f"非 UTF-8: {e}"))
            continue
        rendered = parse_and_render(text)
        if rendered != text:
            failures.append((path.name, "round-trip 不一致"))

    print(f"检查文件数: {len(files)}")
    print(f"总字节数: {total_bytes}")
    if failures:
        print(f"\n失败 {len(failures)} 个:")
        for name, why in failures:
            print(f"  {name}: {why}")
        return 1
    print("\n全部通过：所有文件解析后逐字节一致。")
    return 0


if __name__ == "__main__":
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(r"D:\Jerry Li's Notes\journals")
    sys.exit(main(target))

# 0001 — 从零重写，不 fork Logseq

## 背景
用户希望把 Logseq 的日记功能抽成独立 app。实际数据是 `D:\Jerry Li's Notes\journals` 下的 66 个 Markdown 文件（`YYYY_MM_DD.md`，`- ` 开头，总计约 12KB 正文）。

## 决策
独立实现，行为对齐 Logseq 的日记，不复用 Logseq 代码。

## 理由
- Logseq 的 journal 实现是 ClojureScript + 前端框架 + 数据库/文件同步层深度耦合，剥离成本远高于重写。
- 用户的实际数据只是简单 Markdown，没有 query、双链、属性依赖。
- 真正需要保留的是行为规格（文件名格式、`- ` 块、Enter/Shift+Enter 语义），不是代码。

## 后果
- 不继承 Logseq 的功能和 bug。
- 数据格式保持兼容，用户随时能回 Logseq 打开。

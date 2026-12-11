# 2026-12-11 · 拼音搜索 P1

## 结果

设置页搜索支持：

- 全拼：`qianwen` → 千问
- 首字母：`qw` → 千问
- 汉字：`千问` → 千问（原字面搜索不回归）

## 实现

- `src/correct.rs` 新增 `hotword_py`：空格分隔首选拼音，如 `qian wen`。
- `src/main.rs` `push_cfg` 下发前填充每个热词的 `py`。
- `app/ui/index.html`：`pyForms` 派生全拼/首字母，`renderSearch` 在 ASCII 查询时按前缀匹配；热词表显示 `py`；导出带 `py` 列，导入兼容旧 3 列。
- 新增热词/导入后 `getConfig` 刷新 py，不用重启。

## 验证

- `node verify/pinyin-search-check.js`：ok=true，三次查询（qianwen / qw / 千问）都命中“千问”，均显示 `命中 1 条`。
- `cargo test --workspace --release`：108+3+6 全过（含 `hotword_py_has_full_and_initial_forms`）。
- `verify/run-all.ps1`：`RUN_ALL_PASS`。

## 部署

- 本机生产已重启 PID 23872，版本 v0.2.1-beta.2；未发布。

## 边界

- 拼音搜索只覆盖热词/候选，不建历史全文拼音索引。
- `py` 是首选读音；多音字的其他读音不在本轮搜索范围内。

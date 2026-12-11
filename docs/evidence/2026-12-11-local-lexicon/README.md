# 2026-12-11 · 本地词库对象化

## 结果

- 独立导航页“本地词库”，不再把词包拆进热词表。
- 内置 `base-chat` 16 条、`base-office` 20 条；`fuzzy=0`，只做 wrong 精确替换。
- 配置只存包元数据/开关；包内词条在 `.vpack`；手动热词优先。
- 任务：`项目跟踪.md` T68；决策：ADR-023（取代 ADR-022）。

## 验证

- `cargo test --workspace --release`：121 + 3 + 6 全过。
- `cargo test --release lexicon::tests`：7/7；内置包加载 16/20；`会义→会议` 精确替换；`会意` 不被 fuzzy 纠成 `会议`。
- `node verify/pack-page-check.js`：ok=true；计数“基础 2 · 自定义 1 · 已启用 2 · 共 5 词”，行数 3，基础包无删除按钮、查看词条正常。
- stage/生产启动日志：
  - `[packs] loaded id=base-chat count=16 enabled=true`
  - `[packs] loaded id=base-office count=20 enabled=true`
- `verify/run-all.ps1`：`RUN_ALL_PASS`。

## 部署

- 本机生产 PID 17016，版本 v0.2.1-beta.2；未发布。

## 边界

- 官方包下载通过“打开官方词包仓库”，下载后手动导入；应用内不联网更新。
- 缺文件/坏包不阻塞启动，显示 0 词并写日志。
- 旧平铺 `src^词包:` 不自动还原；P2 初版未发布，需重新导入。
- 通用词典/`suggest` 未实现，保持预留。

# 2026-12-11 · 词包 v1（初版，已被本地词库取代）

> 本目录只保留初版“平铺热词”的记录；现行实现见 `docs/evidence/2026-12-11-local-lexicon/`。

## 交付

- `packs/README.md`：UTF-8 TSV / `.vpack` 格式、字段、限制、安装方式。
- `packs/_template.vpack`：空白模板。
- `packs/example-ai.vpack`：AI/开发术语示例（13 条）。
- 设置页“热词与纠错”新增“导入词库/词包”，自动识别 `# voicelet-pack` 头；新增“导出词包”。

## 格式

```text
# voicelet-pack	v1
# name	AI / 开发术语（示例）
# version	1
# license	CC0-1.0
# mode	replace
# columns	word	wrong	py	ci	tags
千问			0	AI
```

- v1 只支持 `mode=replace`；`suggest` 会拒绝，留给后续通用词典/候选提示。
- 每包 ≤500 条；`word` 必填；`py` 由程序重算；`ci` 仅 ASCII；来源 `词包:<name>@<version>`。
- 导入前确认，提示会参与自动纠错；重复跳过，空 word 报错。

## 验证

- `node verify/pack-import-check.js`：ok=true；示例包新增 13 条、来源 `词包:AI / 开发术语（示例）@1`；`mode=suggest` 返回“暂不支持”。
- 现有热词导入格式（`word|wrong|src`）仍走旧路径。
- UI 从 `app/ui/index.html` 加载，生产重启后生效。

## 部署

- 本机生产已重启 PID 9636，版本 v0.2.1-beta.2；未发布。

## 边界

- 不做通用词典自动替换；不做词包在线下载/更新；不做整包启停。
- 大词包会拖慢 fuzzy 并增加误纠，500 条上限是当前保护。

# ADR-022：词包 v1 格式与通用词典边界

- 日期：2026-12-11
- 状态：superseded by [ADR-023](ADR-023-local-lexicon-packs.md)
- 相关：ADR-020/021、P2 计划、`packs/`

## 决策

- 先做“用户/领域词包”，不做无门槛通用词典自动替换。
- 词包为 UTF-8 TSV（建议 `.vpack`），带 `# voicelet-pack v1` 头和 `name/version/license/mode` 元信息；列 `word/wrong/py/ci/tags`，`word` 必填，其余可选。
- v1 只支持 `mode=replace`：导入后进入热词表，参与精确替换和拼音模糊纠错；`mode=suggest` 预留给后续通用词典/候选提示，v1 明确拒绝。
- 每包最多 500 条；重复 `word|wrong` 跳过；来源记为 `词包:<名称>@<版本>`；导入前弹确认并提示会参与自动纠错。
- 仓库 `packs/` 放格式说明、模板和示例；用户下载后手动导入，不上传、不训练模型。

## 后果

- 用户可以用表格软件编辑 TSV，自己造词包，也可用“导出词包”分享。
- 大词表仍可能拖慢 fuzzy 匹配并增加误纠；500 条上限和确认提示是当前保护。
- 通用词典/候选提示以后另立项，走 `suggest` 模式，不直接改本格式的 `replace` 语义。

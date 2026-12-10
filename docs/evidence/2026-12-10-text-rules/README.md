# 2026-12-10 · 文本规则重定：数字 / 单位 / 英文

## 拍板口径

- 数字：只转数字本身；日期/时间/百分比/电话/金额/普通数量继续转阿拉伯；固定词/成语保留。
- 单位：只转数字，保留单位词；不做单位符号替换，不做真实换算。
- 英文：句首/换行/句末标点后的第一个词大写；缩写白名单保持；混合大小写专名保持；不再每个词 Title Case。

## 关键结果

| 输入 | 输出 |
|---|---|
| 五两 | 5两 |
| 十两 | 10两 |
| 百公里 | 100公里 |
| 百米 | 100米 |
| 百克 | 100克 |
| 万公里 | 10000公里 |
| 千米 | 千米 |
| 千克 | 千克 |
| 千瓦 | 千瓦 |
| 两斤 | 两斤 |
| 两块 | 两块 |
| 三块五 | 3块5 |
| hello world | Hello world |
| hello. world | Hello. World |
| USE THE API AND PDF | Use the API and PDF |
| HELLO MAER ARE YOU | Hello maer are you |
| i am here | I am here |
| visit https://example.com or mail a@b.com | Visit https://example.com or mail a@b.com |
| 第一行内容（停顿 1.8s）第二行内容 | 第1行内容。第2行内容。（不换行） |

## 验证

- `cargo test --workspace --release`：108 + 3 + 6 全过。
- `voicelet.exe --textnorm-selftest`：全部 PASS（含 `liang-word`、`liang-num`、`liang-unit`、`unit-km`、`unit-kg`、`unit-km-word`、`unit-kg-word`）。
- 关键单测：`textnorm::tests::number_context`、`correct::tests::english_sentence_case*`。

## 换行

- 长停顿不再自动换行：停顿只补 `。`/`，`，换行只保留原文已有换行。
- 单测 `long_pause_adds_period_not_newline` 断言输出不含 `
`。

## 边界

- 单位只保留原词，不把“五公里”改成“5km”，也不把“一斤”换算成“500克”。
- 固定单位词（千米/千克/千瓦/千卡/千帕等）不拆成“1000+单位”；`千公里` 仍按数量转 `1000公里`。
- “一度”等既可作数量又可作副词的词仍按当前上下文处理，未做语义消歧。


# 第三方声明

本项目在实现中复用或参考了以下开源项目。各项目均以 MIT 许可发布。

## Pi

- 仓库：https://github.com/earendil-works/pi
- 许可：MIT，Copyright (c) 2026 Earendil Inc.
- 复用内容：system prompt 文本分段、工具 description 与参数 schema、工具输出截断常数（2000 行 / 50KB / grep 匹配行 500 字符）、缓存预热与缓存统计的决策口径、工具行为语义。
- 用途：`parity` 轨的请求体对齐基线。

## deepseek-harness

- 仓库：https://github.com/deepseek-ai/deepseek-harness
- 许可：MIT
- 参考内容：追加式会话事件日志与派生历史的架构范式、turn / step 语义划分、system prompt 分段组装、工具三段执行流水线。
- 用途：架构范式参考，不复制代码。

## FreeHand

- 仓库：https://github.com/microsoft/FreeHand
- 许可：MIT
- 参考内容：最小 harness 的减法边界，包括禁止自动压缩、单一 prompt 文件、扩展不进入模型决策的取舍判断。
- 用途：设计边界参考，不复制代码。

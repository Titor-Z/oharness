# Changelog

## 未发布

- 项目立项，建立规范文件体系与工程骨架。
- 确定以 Pi 为行为规格基座、用 Rust 重写的实现路线。
- 确立 `parity` / `gains` 双轨成本基线策略。
- 界面范围文档化（`docs/spec/ui-scope.md`）：dsh 的包按保留/简化/删除分类，
  并记录自动化任务、创造模式、PTC 三项的未来形态。
- 前端采用 Svelte 5 + Tailwind 按 dsh 的 CSS 数值与 DOM 结构复刻界面：三栏外壳、左栏、会话正文、composer、Markdown 渲染、原子组件陈列页、设置页（通用/模型/Agent 预设）。
- 配置体系立项：唯一来源为 `~/.oharness/config.json`（camelCase，向 pi 的 `models.json` 对齐）；三层解析（内置目录 → 用户配置 → 会话绑定）；凭证支持字面量 / `$NAME` / `!command`。
- 支持 `anthropic-messages` 通道，并用 `compat` 开关驱动请求体，使换厂商不改代码；`parity` 轨以 golden 测试锁住。
- 会话目录迁至 `~/.oharness/sessions/`（按工作区分列）；本地桥端口由 8787 改为 8788，避免与本地网关冲突。
- 会话存储与索引：事件日志（JSONL）为权威，`~/.oharness/sessions/oharness.nodb`（nodblite，git tag v0.7.2）只存可重建的索引；改名与归档落旁路标记文件。
- 会话内可随时切换模型与思考档（off/minimal/low/medium/high/max）：绑定存 `Arc<RwLock<..>>`，agent 每步读取，从下一次请求生效；切换事件写入日志，恢复时按最后一次变更还原。
- 本地桥新增会话接口：列表、新建、读取历史、改名、归档/取消归档、切模型、切思考档；`/api/turn` 带 `sessionId`。
- CLI 新增 `oharness sessions list|reindex|archive`。
- `Paths::sessions_dir()` 现按 `OHARNESS_HOME` 解析默认值，测试与多实例可直接隔离。
- 左栏接入真实会话：列表、新建、打开并回放历史、重命名、归档与取消归档；后端只返回有消息的会话，新建的空会话由前端 `pending` 行承接。
- 本地桥地址收敛到 `web/src/lib/api/bridge.ts`；修正前端默认端口 8787→8788，并为 `/api/turn` 补上 `sessionId`。
- 左栏对齐 dsh：行尾相对时间、悬停动作条、空会话不渲染时间与动作、选中洗色与归档置灰；会话菜单增「复制 Session ID」；新增 ⌘N / ⌥⌘G / ⌥⌘A 快捷键。
- 工作区行补上悬停动作：新建会话（带 `cwd` 建在对应工作区里）与 `…` 菜单（归档所有会话）。
- 新建会话与切模型不再因缺少 `apiKey` 失败（与「未配 key 也可切换」一致），错误延后到首次请求并带供应商 id；左栏错误提示从列表内移到列表下方。
- 权限改为会话级（存会话日志，重开仍在），配置里的策略只是新会话默认。
- 输入框下的权限 chip 接入真实策略（仅可查看 / 工作区内修改 / 完全权限，完全权限需二次确认），切换后下一轮生效。
- 删除单轮步数上限功能（字段、循环上限、设置项与错误文案一并移除，对齐 dsh 无上限）。
- `deepseek-flash` 档位补齐为 `none/low/high/max`；模型档位覆盖可用 `levels: null` 清除，回到内置声明。
- 配置改存嵌入式数据库 `~/.oharness/oharness.nodb`（旧 `config.json` 自动导入并留档，另导出脱敏镜像 `config.export.json`）。
- 思考档位重做：阶梯 `none/low/medium/high/xhigh/max`，档位由模型声明并可编辑；`none`＝关闭思考（省钱）是一等档位，切模型自动夹取到最近的可用档且不会替人关掉思考。
- 设置 → 模型页可改每个模型的上下文窗口与输出上限、可设新会话默认模型；每行显示推理档清单。修会话内切模型后左栏丢行的问题。
- 模型与推理等级可在对话框切换：chip 打开两级菜单（模型 / 推理等级），已有会话切会话本身，无会话时改新会话默认；设置页新增「新会话推理等级」与只读「上下文窗口」。请求体按模型的思考档映射处理，配置接口暴露每模型可选档位。
- 过程行接上 dsh 的出现动画（110ms 长高 + 淡入、50ms 延迟）、标题 shimmer 与 hover 换色；「已完成分析」分组头最后一轮默认展开。
- 会话正文接上工作过程：思考折叠行、工具过程行、可折叠的过程壳与分组头，按设置页「工作步骤展示 / 收起时机 / 收起后显示的回复」三档策略渲染；后端事件新增 `reasoningDelta`、`toolStart`、`toolEnd`，历史回放补上思考与工具调用。
- 删除会话的二次确认改为自有弹窗（`ConfirmDialog`，对齐 dsh 的 Modal 与按钮结构），不再用浏览器原生 `confirm`。
- 左栏会话可删除（`DELETE /api/sessions/{id}`，连带清理日志与标记文件），列表自动摘掉源日志已消失的幽灵行，切走时丢弃未发消息的空会话。
- 会话面三修：composer 改受控绑定（回车后清空）、流式增量按动画帧合并（逐字出现而非成批跳出）、转录区新增跟底滚动（阈值 25px，上滚即脱离）。
- 修模型与权限两个菜单点外部不关闭：补 `pointerdown` 与 `Escape` 监听，按各自根元素判定内外。
- 浮层统一玻璃拟态并加深通透度：材质收成单一来源（`--glass-surface` 菜单、`--glass-panel` 对话框、`--glass-border`、`--glass-blur`，各带亮暗两套），替掉近乎不透明的 `--dsw-specific-menu` 与实色 `bg-layer-2`；覆盖左栏工作区菜单、会话菜单、模型菜单、权限菜单、`Select` 菜单、`Modal` 与 `SettingsModal`。

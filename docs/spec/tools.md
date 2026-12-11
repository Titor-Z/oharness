# 工具层与审批规格（M4）

## 一、四个工具

| 工具 | 输入 | 行为 |
|---|---|---|
| `read` | `path`、`offset?`、`limit?` | 按行读取；`offset` 从 1 起；超出 2000 行或 50KB 时头部截断并提示用 offset 继续 |
| `bash` | `command`、`timeout?` | `bash -c` 执行；stdout 与 stderr 合并；尾部截断；非零退出码记为错误结果 |
| `edit` | `path`、`edits[{oldText,newText}]` | 每处 `oldText` 必须在原文中唯一出现，且各处不重叠；一处不满足则整体拒绝，不写入 |
| `write` | `path`、`content` | 自动创建父目录，整体覆盖 |

相对路径一律基于工作目录解析。

### 截断常数（与 Pi 一致）

- `DEFAULT_MAX_LINES = 2000`
- `DEFAULT_MAX_BYTES = 50KB`
- 超限时完整内容写入临时文件，结果里给出路径。

### edit 的拒绝条件

1. `oldText` 为空。
2. `oldText` 在原文中不存在。
3. `oldText` 出现多次（不唯一）。
4. 多处改动区间重叠。

拒绝时返回明确原因，由模型修正后重试；不写入任何内容。

## 二、审批

策略文件（TOML）：

```toml
default_allow = false

[[rule]]
tool = "read"
allow = true

[[rule]]
tool = "bash"
command = "git *"
allow = true
```

- 规则按书写顺序匹配，首个命中生效；`command` 仅对 bash 生效，支持 `*` 通配。
- 都不命中时用 `default_allow`。
- 默认策略 `Policy::read_only()`：只读自动放行，其余需显式授权。
- 拒绝原因作为工具结果回给模型，模型会据此改换方案，而不是崩溃。
- `--allow-all` 仅用于成本对照实验。

## 三、已知差异

1. 图片读取未实现，二进制文件按文本读取会得到空内容或乱码。
2. `bash` 使用 `bash -c`（非登录 shell）。Pi 的行为未逐字核对；`bash -lc` 会加载用户 profile 并把报错混入输出，已排除。
3. 审批的交互式确认尚未实现，CLI 阶段只有「策略允许 / 拒绝」两种结果；交互确认随桌面端引入。
4. 工具结果文本的措辞与 Pi 不完全相同，会带来少量 token 差异（实测约 5%）。

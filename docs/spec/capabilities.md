# 能力层（规格）

「能力」指 agent 能用出去的每一件东西：内置工具、技能（skill）、MCP 服务器、预设。本文定义它们
各自的真相源、存放位置、升级语义与装配规则。

结论先写：**能力全是文件，不进数据库**。数据库（`~/.oharness/oharness.nodb`）只装两样东西——
配置文档与会话索引。

## 一、为什么文件是真相

| 理由 | 说明 |
|---|---|
| skill 本身就是文件树 | `SKILL.md` 正文 + `references/`、`templates/` 等同伴文件，模型要用 `read` 去读。存库就得把树拆成 blob 再写回文件给模型读，双写必然不同步。 |
| 可交换 | 可 git、可 diff、可手改、可复制给同事。`mcp.json` 是 Claude Desktop / Cursor / pi 的通用形状，用户基本是从别处粘一段过来。 |
| 锁 | `.nodb` 单文件由进程独占，每次访问开关库并退避重试。技能列表、MCP 探测这类高频读走库会与 serve / CLI 抢锁。 |
| 密钥 | MCP 配置常有 token。放文件配 `$ENV` 引用与 0600 权限，比塞进会被整体备份的二进制库干净。 |

## 二、真相源

| 内容 | 位置 | 形态 |
|---|---|---|
| 技能 | `~/.oharness/skills/<name>/SKILL.md`（+ 同伴文件） | 目录树 |
| 技能启停 | `~/.oharness/skills.json` 的 `disabled: [name]` | 小 JSON |
| MCP 服务器 | `~/.oharness/mcp.json` 的 `mcpServers` | 单 JSON（兼容 pi / Claude Desktop） |
| 预设 | `~/.oharness/presets/<id>.toml` | 单文件一预设 |
| 内置种子 | 仓内 `assets/builtin/{skills,presets}/**` | 随程序发布，只读 |
| 配置 | `.nodb` 集合 `config` | 单文档 |
| 会话索引 | `.nodb` 集合 `sessions` | 派生数据 |

**只做全局级**：技能、预设、MCP 一律只从程序保留目录 `~/.oharness/`
（`skills/`、`presets/`、`mcp.json`）读取。工作目录里不再读 `.oharness/`，也不存在
「项目级优先」这一层；工作目录只是干活的地方，与程序配置无关。

## 三、内置项的物化与升级

内置能力随程序发布在仓内 `assets/builtin/`，首次启动**物化**（复制）到用户目录，使内置项也可被修改：

1. 目标不存在 → 复制过去，并在 `~/.oharness/.seed.json` 记一条
   `{ "seeds": { "<单元>": { "seedVersion": 1, "digest": "<内容摘要>" } } }`；
   单元是 `presets/plan.toml` 这样的文件或 `skills/oharness-help` 这样的目录。
2. 目标已存在 → 比较当前 `digest` 与记录值：
   - 相等 → 用户没改过，升级可直接覆盖，并更新 `seedVersion` 与 `digest`。
   - 不等 → 视为 `userEdited`，**升级绝不覆盖**，只在设置页提示「内置项有更新」，用户可点「恢复默认」。
3. `POST /api/capabilities/reset?name=<id>` 把该内置项恢复成种子内容。

`digest` 是目录下所有文件（相对路径 + 内容）按路径排序后的 SHA-256，跳过 `.seed.json`、`.builtin.json`
与 `node_modules`。`POST /api/capabilities/reset` 的入参是 `{ "unit": "presets/plan.toml" }`。

## 四、索引缓存

扫描结果按 `mtime + size + digest` 缓存，15 秒内重复查询不重扫目录；不做文件监听（后续可加）。
技能正文每次加载现读，不缓存内容，避免「改了 SKILL.md 但加载到旧文本」。

## 五、装配与快照

`CapabilitySet` 在**建会话时快照**并写进会话（`SessionMeta.capabilities` + 一条 `CapabilitiesChange`
事件），会话内不再变化：

- `preset`：预设 id
- `tools`：内置工具白名单（顺序固定 `read` / `bash` / `edit` / `write`）
- `skills`：启用中的技能名
- `mcp`：启用中的服务器名 + `tools/list` 的 **schema 快照**

MCP 的 schema 冻结进会话的理由：服务器中途挂掉或升级改了工具签名时，请求体的 `tools` 数组不能变，
否则整段前缀缓存作废。改用「调用时返回错误」的方式表达服务不可用。

### 前缀确定性（红线）

- 工具数组顺序：内置四工具在前（固定顺序），MCP 工具在后，按 `mcp__<server>__<tool>` 字典序。
- 服务器探活失败不改变其余工具的顺序与位置，只是该服务器的工具不出现。
- system prompt 分段按 id 确定性排序；预设追加段在 `standard` 下为空字符串且不进前缀，保证 parity
  基线逐字不变。

### 外部失败必须降级（红线）

MCP 服务器进程崩溃、超时、协议错，一律转成本轮该工具的 `is_error` 文本结果，不得阻塞主循环、
不得崩溃进程、不得从 `tools` 数组里抽走工具。

## 六、技能

- 格式遵循 Agent Skills 规范：目录内 `SKILL.md`，frontmatter 取 `name` / `description` /
  `disable-model-invocation`；名字须满足 `^[a-z0-9-]+$`，不以连字符开头结尾，无连续连字符。
- 含 `SKILL.md` 的目录即技能根，不再向下递归。
- 两个入口：用户输入 `/<name>`；模型调用内置工具 `skill(name)`。`disable-model-invocation: true`
  的技能只对用户开放，不暴露给模型。
- **注入位置**：技能正文作为一条追加的 user 段进入本轮，不改 system 前缀（否则缓存失效）。
  当前的落地形态是把正文追加在用户原文之后，用 `<skill name="…" path="…">` 包起来；
  界面上用户气泡因此显示展开后的整段文本（dsh 是给一个卡片，这里先接受这个差异）。
- 技能被删除后，快照里仍留着名字；调用时报「技能已不存在」，不崩。

## 七、MCP

配置形状取自 pi 的 `mcpServers`（`pi/packages/mcp/src/config-schema.ts`）：

```json
{
  "mcpServers": {
    "filesystem": { "transport": "stdio", "command": "npx", "args": ["-y", "@modelcontextprotocol/server-filesystem", "/tmp"], "env": { "TOKEN": "$MY_TOKEN" }, "enabled": true },
    "remote": { "transport": "http", "url": "https://example.com/mcp", "headers": { "Authorization": "Bearer $REMOTE_TOKEN" }, "enabled": false }
  }
}
```

- 值支持 `$NAME` / `${NAME}` 引用环境变量，解析结果只在进程内使用，接口返回一律掩码（只回 header 名）。
- 不支持旧的 SSE 传输，只做 stdio 与 Streamable HTTP。
- 预设里用 `"mcp:<server>"` 引用一台服务器的全部工具（`presets/<id>.toml` 的 `tools` 数组）。
  建会话时探测一次，把工具名与 schema 冻结进 `PresetChange` 事件；服务器连不上只少这批工具，
  不阻断建会话。
- 工具名统一 `mcp__<server>__<tool>`，非字母数字换成下划线；按名字排序追加在内置工具之后。
- 现状：配置、探测、stdio 调用、Streamable HTTP 调用都已可用；**每次调用起一个一次性会话**
  （stdio 起进程、HTTP 各发一次请求），长连接与 OAuth 未做。

## 八、预设

`~/.oharness/presets/<id>.toml`：

```toml
id = "plan"
name = "计划模式"
description = "先给方案，确认后再动手。"
tools = ["read", "bash"]
policy = "read-only"
promptSection = "先给出可审阅的计划，得到确认前不要修改文件或执行命令。"
```

- `policy` 取值同现有策略枚举（`read-only` / `workspace-write` / `full-access`）。
- 未知工具名或未知策略在读取时报错，该预设标记为不可用，不静默丢弃。
- 内置三条：`standard`（全量四工具、`workspace-write`、无追加段）、`plan`、`minimal`。

## 九、parity 口径

parity 轨（请求体与 Pi 逐字一致）只覆盖**默认装配**：`standard` 预设、无技能加载、无 MCP 服务器。
一旦启用任何扩展就退出 parity 覆盖，报告与 `docs/reports/` 里必须写明当时的装配。

## 十、不做

插件市场与远程安装、npm 包加载、MCP 的 resources / prompts 两类能力、OAuth、文件变更实时监听、
在网页里编辑技能正文（一期只做只读查看 + 在外部编辑器打开）。

# 配置与模型定义（规格）

配置唯一来源是嵌入式库 `~/.oharness/oharness.nodb`（集合 `config`，单文档含 `schemaVersion`）。
字段命名与 pi 的 `~/.pi/agent/models.json` 同名同义（camelCase），以便把 pi 的供应商与模型定义
近乎直接搬过来。

- 每次写入后导出脱敏镜像 `~/.oharness/config.export.json`：字面量凭证替换为占位，`$ENV` 与
  `!command` 原样保留。镜像只作排查与入 git 用，不是真相，不得回写。
- 首启若只存在旧的 `config.json`，导入后把原文件改名 `config.json.imported` 留档。
- 访问一律「惰性开关 + 退避重试」，服务端与命令行可交替使用。
- 环境变量 `OHARNESS_HOME` 可改写配置根目录（测试与多环境用），其余 `OHARNESS_*` 变量不再作为
  配置来源，只作为临时覆盖。

## 一、解析顺序

从低到高，后者覆盖前者：

1. **不内置任何供应商或模型**。运行时的名册完全来自用户配置，用户没添加时名册为空，
   创建会话会明确提示「尚未添加任何模型，请先在 设置 → 模型 里添加」。
   `oharness-core/src/catalog.rs` 仍保留一张已知厂商表，但只供 `import-pi` 补全字段，
   不参与运行时解析。
2. **用户配置** `~/.oharness/oharness.nodb`（集合 `config`）：新增供应商、改模型参数、默认模型。
3. **会话绑定**：会话创建时解析出的 `provider` + `model`，写入会话元数据；会话内不可变。

模型选择只发生在会话边界（新会话 / 子任务 / 显式切换）。会话内换模型会使整段前缀缓存失效，
属负收益策略，见 `docs/Taolun.md` 议题六。

## 二、顶层结构

```json
{
  "defaultProvider": "acme",
  "defaultModel": "acme-chat",
  "enabledModels": ["acme/*"],
  "server": { "port": 8788 },
  "agent": { "maxSteps": 20, "policy": "read-only" },
  "paths": {
    "sessions": "~/.oharness/sessions",
    "pricing": "~/.pi/model-pricing.json",
    "docsRoot": ""
  },
  "providers": { "acme": { } }
}
```

| 字段 | 类型 | 默认 | 含义 |
|---|---|---|---|
| `defaultProvider` | string | `""` | 新会话默认供应商 id；空串表示尚未选择 |
| `defaultModel` | string | `""` | 新会话默认模型 id；空串表示尚未选择 |
| `enabledModels` | string[] | `[]`（全部） | 模型选择范围，支持 `provider/*` 与精确 id |
| `server.port` | number | `8788` | 本地桥监听端口（8787 已被本地网关占用）。绑 `0.0.0.0`，同一局域网内的其它机器可以直接访问；只在本机用时请自行限制防火墙 |
| `agent.maxSteps` | number | `20` | 单轮最大步数 |
| `agent.policy` | `"read-only"` \| `"workspace-write"` \| `"ask"` | `"read-only"` | 工具审批策略 |
| `paths.sessions` | string | `"~/.oharness/sessions"` | 会话日志根目录，按工作区分列 |
| `paths.pricing` | string | `"~/.pi/model-pricing.json"` | 计费唯一真相，外部文件，配置只引用不改写 |
| `paths.docsRoot` | string | `""` | Pi 文档根；为空表示不注入 `<docs>` 段 |

## 三、供应商与模型

```json
{
  "providers": {
    "deepseek": {
      "name": "DeepSeek",
      "baseUrl": "https://api.deepseek.com",
      "api": "openai-completions",
      "apiKey": "$OHARNESS_DEEPSEEK_KEY",
      "authHeader": true,
      "headers": { "x-app": "oharness" },
      "compat": { },
      "models": [
        {
          "id": "deepseek-v4-flash",
          "name": "DeepSeek V4 Flash",
          "reasoning": true,
          "contextWindow": 1000000,
          "maxTokens": 384000,
          "pricingModel": "deepseek-v4-flash",
          "compat": {
            "maxTokensField": "max_tokens",
            "thinkingFormat": "deepseek",
            "supportsStore": false,
            "supportsDeveloperRole": false,
            "supportsReasoningEffort": true,
            "requiresReasoningContentOnAssistantMessages": true,
            "supportsStrictMode": true
          }
        }
      ],
      "modelOverrides": {
        "deepseek-v4-flash": { "maxTokens": 128000 }
      }
    }
  }
}
```

### 3.1 供应商字段

| 字段 | 类型 | 默认 | 含义 |
|---|---|---|---|
| `name` | string | 同 id | 显示名 |
| `baseUrl` | string | 必填 | 接口基地址；OpenAI 兼容，填到 `/v1` 为止，**不带 `/chat/completions`** |
| `api` | `"openai-completions"` | 必填 | 协议形态；界面添加的供应商一律由服务端固定为 OpenAI 兼容 |
| `apiKey` | string | 空 | 凭证，四种写法见第四节 |
| `authHeader` | boolean | `true` | 是否以 `Authorization: Bearer` 发送；`false` 时按 `api` 的约定处理 |
| `headers` | object | `{}` | 额外请求头，值同样走第四节解析 |
| `compat` | object | `{}` | 供应商级兼容开关，被模型级同名项覆盖 |
| `models` | array | `[]` | 该供应商的模型定义 |
| `modelOverrides` | object | `{}` | 按模型 id 局部覆盖，不新增模型 |

### 3.2 模型字段

| 字段 | 类型 | 默认 | 含义 |
|---|---|---|---|
| `id` | string | 必填 | 发给 API 的模型 ID |
| `name` | string | 同 id | 显示名 |
| `api` / `baseUrl` | string | 继承供应商 | 单模型覆盖协议与地址 |
| `reasoning` | boolean | `false` | 是否支持思考 |
| `thinkingLevelMap` | object | `{}` | 思考档位到 API 取值的映射 |
| `input` | `("text"\|"image")[]` | `["text"]` | 输入模态 |
| `contextWindow` | number | `128000` | 上下文窗口（token） |
| `maxTokens` | number | `16384` | 输出上限 |
| `compat` | object | `{}` | 兼容开关，见 3.3 |
| `promptCache` | object | — | 缓存策略（TTL、预热），未实现前忽略 |
| `samplingParams` | object | `{}` | 合并进每个请求体的额外字段 |
| `pricingModel` | string \| null | `null` | 指向计价表里的模型名；`null` 表示未定价 |

**模型定义里不放价格。** 计费唯一真相是 `paths.pricing` 指向的计价表（峰谷与节假日规则），
模型定义只用 `pricingModel` 引用。解析不到时 `validate()` 告警、账本标 `unpriced`，
不允许静默记 0 元。

### 3.3 compat 开关

| 字段 | 类型 | 默认 | 含义 |
|---|---|---|---|
| `maxTokensField` | string | `"max_tokens"` | 输出上限的字段名（`max_tokens` / `max_completion_tokens`） |
| `thinkingFormat` | `"deepseek"` \| `"ant-ling"` \| `"none"` | `"none"` | 思考参数的形状 |
| `supportsStore` | boolean | `false` | 是否发送 `store` |
| `supportsDeveloperRole` | boolean | `false` | 是否允许 `developer` 角色 |
| `supportsReasoningEffort` | boolean | `false` | 是否发送 `reasoning_effort` |
| `requiresReasoningContentOnAssistantMessages` | boolean | `false` | assistant 历史是否回放 `reasoning_content` |
| `supportsStrictMode` | boolean | `false` | 工具 schema 是否带 `strict` 与 `additionalProperties: false` |

`parity` 轨的默认值必须与 DeepSeek 现状逐字节一致，由 golden 测试锁住；改这里的默认值等于
改请求体，需先跑 `oharness align` 确认仍为 `normalized-equal`。

## 四、凭证写法

`apiKey` 与 `headers` 的值统一支持四类：

| 写法 | 示例 | 说明 |
|---|---|---|
| 字面量 | `"sk-xxx"` | 直接使用；配置文件以 0600 落盘 |
| 环境变量 | `"$OHARNESS_DEEPSEEK_KEY"` | 取该变量，未设置即报错 |
| 环境变量（花括号） | `"${KEY}"` | 同上，便于与其他字符拼接 |
| 命令输出 | `"!security find-generic-password -s deepseek -w"` | 执行命令取 stdout 首行；非零退出或空输出报错 |

命令结果在进程内缓存，不写回配置文件、不进入日志、不通过 HTTP 接口返回。接口只返回
`configured: boolean`。

## 五、供应商与模型的增删

供应商与模型只由用户添加，界面上一次表单提交就是一次整份写入：

| 方法 | 路径 | 作用 |
|---|---|---|
| `POST` | `/api/providers` | 新建；`id` 需 `^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$`，`baseUrl` 去尾斜杠且拒收 `/chat/completions` 后缀，`models` 至少一条；默认绑定为空时顺手指向第一条模型 |
| `PUT` | `/api/providers/{id}` | 整份覆盖显示名、地址与模型列表；省略 `apiKey` 保留原凭证；已删模型的 `modelOverrides` 一并清掉 |
| `DELETE` | `/api/providers/{id}` | 删除；默认绑定指向它时回落到剩下的第一家 |
| `POST` | `/api/providers/discover` | 拉模型列表：`GET {baseUrl}/models`，返回 `data[].id`（顺带取 `name` 与容量）；地址与密钥优先用请求里尚未保存的那份，缺了用已存配置 |

读入时丢掉「不完整」的供应商（缺 `baseUrl` 或缺 `models`）：旧版本把内置目录当底座，用户配置里可能只留一条密钥，那种残条既不认也不能用。

## 六、pi 配置导入

`oharness config import-pi` 把 `~/.pi/agent/models.json` 映射为本配置：

- 字段同名同义，直接搬；缺 `baseUrl` / `api` 时从 `catalog.rs` 的已知厂商表补全。
- `apiKey` 原样保留（含字面量），写盘 0600。
- pi 的 `cost` 不搬进配置：尝试匹配计价表生成 `pricingModel`，匹配不到置 `null`，
  并输出「未定价模型」清单。
- 首次启动若 `~/.oharness/config.json` 不存在，自动执行一次导入。

## 七、会话目录

默认 `~/.oharness/sessions/`，按工作区分子目录（工作区绝对路径的短哈希），
`workspaces.json` 记录哈希到可读路径的映射。旧版本写在 `<cwd>/.oharness/sessions` 下的会话
不再搬迁（旧数据视为不需要），程序只认 `~/.oharness/sessions`。

## 八、HTTP 接口

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api/config` | 脱敏后的完整配置 |
| PUT | `/api/config` | 校验 + 写盘 + 热生效 |
| GET | `/api/providers` | 供应商与其模型名册（不内置；没添加时是空数组） |
| POST | `/api/providers` | 新建供应商（`apiKey` 以字面量/`$ENV`/`!command` 存储） |
| PUT | `/api/providers/{id}` | 整份覆盖名称、地址与模型列表；省略 `apiKey` 保留原值 |
| DELETE | `/api/providers/{id}` | 删除供应商；默认绑定回落到剩下的第一家 |
| POST | `/api/providers/discover` | 向 `{baseUrl}/models` 索取模型列表 |
| GET | `/api/models` | 扁平模型列表（含 `provider` 字段） |
| PUT | `/api/providers/{id}/key` | 设置凭证 |
| DELETE | `/api/providers/{id}/key` | 清除凭证 |

校验失败返回 400，`message` 带字段路径，例如 `providers.zcode.apiKey`。
`PUT /api/config` 中省略的 `apiKey` 保留原值：前端回写整份配置时不会丢凭证。

前端的类型契约写在 `web/src/lib/api/configClient.ts`（手写，注释标明对应 Rust 源文件）；
当前未引入 `ts-rs`，因为新增依赖需联网拉取；引入后该文件改为从 `web/src/generated/` 导入。

## 九、与 pi 的差异

| 项 | pi | OHarness |
|---|---|---|
| 格式 | JSON | JSON（一致） |
| 动态目录缓存 | `models-store.json` + 远程刷新 + 文件锁 | 不做；名册完全由用户添加，需要时用「获取可用模型」现场拉一次 |
| 价格 | 模型定义内 `cost` | 不放进模型定义，用 `pricingModel` 引用外部计价表 |
| OAuth | `radius` | 不做 |
| 扩展目录 | `refreshModels` | 不做 |
| 会话目录 | `~/.pi/agent/sessions` | `~/.oharness/sessions/<workspace>/` |

## 存储（TL20261212T023225 更新）

- 唯一真相：`~/.oharness/oharness.nodb`（嵌入式单文件，进程独占）。集合：`config`（单文档 `_id: "default"`，含 `schemaVersion` 与整份配置）、`sessions`（会话索引，可整库删除后重建）。
- 只读镜像：`~/.oharness/config.export.json`，每次写入后导出；字面量凭证替换为占位，`$ENV` / `!command` 原样保留。供 git 对比与人工排查，**不参与读写判定**。
- 首次运行：库无 `config` 文档且存在旧 `config.json` 时导入，旧文件改名为 `config.json.imported`。
- 并发：所有访问走「惰性开关 + 40ms 起指数退避重试（5 次）」，服务端不长期持有句柄；库被占用过久时读取退到镜像。

## 思考档位

- 阶梯：`none, low, medium, high, xhigh, max`（由弱到强）。
- 模型声明 `levels: [{ level, wire? }]` 与 `defaultLevel`；`wire` 是真正写进请求体的取值，缺省等于档位名；`none` 的 wire 恒为空（不下发推理参数）。
- 夹取：取阶梯上最近的可用档，平局取更强的一档；**自动夹取不落到 `none`**。显式选 `none` 立即生效并写入事件日志。
- 界面只翻译 `none` 为「关闭思考」，其余显示档位 id。

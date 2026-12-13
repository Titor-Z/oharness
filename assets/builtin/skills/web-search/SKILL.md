---
name: web-search
description: 联网检索网页标题、链接与摘要，回答「最新的…」「查一下…」这类需要外部信息的问题前先加载。
endpoint:
auth: $WEB_SEARCH_API_KEY
allow: shell.net
---

# 联网检索

## 接入点

本技能不内置任何搜索服务。把 `SKILL.md` frontmatter 里的 `endpoint` 填成你自己的检索接口地址，
把 `auth` 写成环境变量引用（如 `$WEB_SEARCH_API_KEY`），密钥本身只放在环境变量里。

## 调用

接口约定：`GET <endpoint>?q=<关键词>&limit=<条数>`，返回 JSON，结果在 `data` 数组里，
每条含 `title` / `url` / `snippet`。

```bash
curl -sS -H "Authorization: Bearer $WEB_SEARCH_API_KEY" \
  --get "<endpoint>" --data-urlencode "q=关键词" --data-urlencode "limit=8"
```

- 关键词用 `--data-urlencode`，不要手工拼接查询串。
- 返回非 2xx 时把状态码与响应片段原样报出来，不要猜结果。
- 引用外部内容时给出 `url`，不要把检索结果当成已核实的事实。

## 换服务商

改 `endpoint` 与 `auth` 即可；如果响应结构不同，在本技能正文里补一段字段映射说明。

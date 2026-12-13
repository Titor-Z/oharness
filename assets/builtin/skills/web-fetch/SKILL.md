---
name: web-fetch
description: 抓取指定网页或文档地址的正文，回答「看下这个链接」「这篇文档怎么说」这类问题前先加载。
endpoint:
auth: $WEB_FETCH_API_KEY
allow: shell.net
---

# 抓取网页正文

## 接入点

本技能不内置抓取服务。把 `endpoint` 填成你自己的正文抽取接口地址，
`auth` 写成环境变量引用（如 `$WEB_FETCH_API_KEY`）；也可以留空 `endpoint`，直接用下面的兜底方式取原始 HTML。

## 调用

抽取服务约定：`GET <endpoint>?url=<目标地址>`，返回 JSON，正文在 `content` 字段。

```bash
curl -sS -H "Authorization: Bearer $WEB_FETCH_API_KEY" \
  --get "<endpoint>" --data-urlencode "url=https://example.com/doc"
```

没有抽取服务时的兜底（只拿原始 HTML，需自行截取正文）：

```bash
curl -sSL --max-time 20 "https://example.com/doc" | head -c 200000
```

- 抓取前先确认目标地址在 `http` / `https` 协议内，拒绝 `file://` 与内网地址。
- 单次结果超过 200 KB 时只保留开头，并说明已截断。
- 引用页面内容时附上原始地址与抓取时间。

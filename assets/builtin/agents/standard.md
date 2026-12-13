---
name: standard
description: 读写工作区、执行命令，适合大多数任务。
mode: primary
model: default
permissions:
  - action: read
    resource: "*"
    effect: allow
  - action: edit
    resource: "*"
    effect: allow
  - action: shell
    resource: "*"
    effect: allow
  - action: skill
    resource: "*"
    effect: allow
---

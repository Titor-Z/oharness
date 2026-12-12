#!/usr/bin/env bash
# 把本仓库发布成公开仓库，并打标签触发 Release 流水线。
#
# 用法：
#   scripts/publish.sh              # 建仓（若无 origin）+ 推送 + 打 v0.1.0-beta 标签
#   scripts/publish.sh v0.2.0-beta  # 指定标签；仓库已存在时只推送并打标签
set -euo pipefail

REPO_NAME="oharness"
TAG="${1:-v0.1.0-beta}"
OWNER="${OWNER:-$(gh api user -q .login)}"

cd "$(dirname "$0")/.."

# 凭证与私有文件绝不能进公开仓库。
for forbidden in AGENTS.md .oharness; do
  if git ls-files --error-unmatch "$forbidden" >/dev/null 2>&1; then
    echo "拒绝发布：$forbidden 已被跟踪，请先 git rm --cached $forbidden" >&2
    exit 1
  fi
done

# 提交当前改动，保证标签指向的内容就是工作区内容。
if [ -n "$(git status --porcelain)" ]; then
  git add -A
  git commit -m "chore: 发布 $TAG 前的收尾"
fi

if git remote get-url origin >/dev/null 2>&1; then
  git push -u origin main
else
  gh repo create "$OWNER/$REPO_NAME" --public --source=. --remote=origin --push
fi

git tag -a "$TAG" -m "oharness ${TAG#v}"
git push origin "$TAG"

echo "已推送标签 ${TAG}，流水线：https://github.com/$OWNER/$REPO_NAME/actions"

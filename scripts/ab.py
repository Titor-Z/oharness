#!/usr/bin/env python3
"""成本对照实验 v2。

同一任务分别用 Pi 与 OHarness 跑，两边 token 都按**自有计价表**折算费用
（`~/.pi/model-pricing.json`），因此账面可比。

用法：
    python3 scripts/ab.py [--repeat 5] [--gains no-docs] [--out 路径]

判据：完成率不下降的前提下，中位数费用与 Pi 的差在 ±1% 内。
"""

import argparse
import glob
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
from datetime import datetime, timezone

PI_BIN = shutil.which("pi") or "/Users/titor/.bun/bin/pi"
OHARNESS_BIN = os.path.abspath("target/debug/oharness")
PI_DOCS_ROOT = "/Users/titor/.bun/install/global/node_modules/@earendil-works/pi-coding-agent"
MODEL = "deepseek-flash"
MODEL_SPEC = f"deepseek/{MODEL}"

PI_FLAGS = [
    "--no-context-files", "--no-skills", "--no-extensions",
    "--no-prompt-templates", "--no-themes", "--no-mcp", "--approve",
]

GAINS_FLAGS = {
    "none": [],
    "no-docs": ["--no-docs-section"],
}


def check_numbers(workdir: str) -> bool:
    """T1：numbers.txt 两行都改成 2。"""
    try:
        with open(os.path.join(workdir, "numbers.txt"), encoding="utf-8") as handle:
            return handle.read().strip() == "a 2\nb 2"
    except OSError:
        return False


def check_notes(workdir: str) -> bool:
    """T2：notes.md 含标题与条目，且为三行。"""
    try:
        with open(os.path.join(workdir, "notes.md"), encoding="utf-8") as handle:
            text = handle.read()
    except OSError:
        return False
    lines = text.splitlines()
    return len(lines) == 3 and lines[0].strip() == "# 笔记" and lines[2].strip() == "- 第一条"


def check_port(workdir: str) -> bool:
    """T3：config.txt 端口改为 9090。"""
    try:
        with open(os.path.join(workdir, "config.txt"), encoding="utf-8") as handle:
            return "port=9090" in handle.read()
    except OSError:
        return False


def check_summary(workdir: str) -> bool:
    """T4：summary.txt 写明条目数 3。"""
    try:
        with open(os.path.join(workdir, "summary.txt"), encoding="utf-8") as handle:
            return "3" in handle.read()
    except OSError:
        return False


TASKS = [
    {
        "name": "T1-替换数字",
        "prompt": "把 numbers.txt 里的 1 都改成 2，然后用 bash 打印文件内容确认。",
        "files": {"numbers.txt": "a 1\nb 1\n"},
        "check": check_numbers,
    },
    {
        "name": "T2-新建文档",
        "prompt": "创建 notes.md，写入三行：第一行 '# 笔记'，第二行空行，第三行 '- 第一条'。然后用 bash 打印行数确认。",
        "files": {},
        "check": check_notes,
    },
    {
        "name": "T3-改端口",
        "prompt": "读取 config.txt，把 port=8080 改成 port=9090，然后用 bash 打印文件确认。",
        "files": {"config.txt": "host=localhost\nport=8080\n"},
        "check": check_port,
    },
    {
        "name": "T4-统计条目",
        "prompt": "读取 data.json，统计 items 数组的长度，把数字写入 summary.txt，然后用 bash 确认。",
        "files": {"data.json": '{"items":[{"n":1},{"n":2},{"n":3}]}\n'},
        "check": check_summary,
    },
]


def pi_tokens(session_dir: str) -> dict:
    """从 Pi 会话提取 token 用量。费用不取 Pi 的账面值，改按自有计价表折算。"""
    totals = {"input": 0, "hit": 0, "output": 0, "steps": 0}
    for path in glob.glob(os.path.join(session_dir, "**", "*.jsonl"), recursive=True):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                line = line.strip()
                if not line:
                    continue
                try:
                    entry = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if entry.get("type") != "message":
                    continue
                message = entry.get("message") or {}
                if message.get("role") != "assistant":
                    continue
                usage = message.get("usage") or {}
                totals["steps"] += 1
                totals["input"] += usage.get("input", 0)
                totals["hit"] += usage.get("cacheRead", 0)
                totals["output"] += usage.get("output", 0)
    return totals


def oharness_tokens(session_dir: str) -> dict:
    """从 OHarness 账本提取 token 用量。"""
    totals = {"input": 0, "hit": 0, "output": 0, "steps": 0}
    for path in glob.glob(os.path.join(session_dir, "ledger-*.jsonl")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                line = line.strip()
                if not line:
                    continue
                record = json.loads(line)
                totals["steps"] += 1
                totals["input"] += record.get("input_miss", 0)
                totals["hit"] += record.get("input_hit", 0)
                totals["output"] += record.get("output", 0)
    return totals


def price(tokens: dict, at_ms: int) -> dict:
    """调用 OHarness 自带计价器折算费用（自有计费为唯一真相）。"""
    command = [
        OHARNESS_BIN, "price",
        "--provider", "deepseek", "--model", MODEL,
        "--miss", str(tokens["input"]),
        "--hit", str(tokens["hit"]),
        "--out", str(tokens["output"]),
        "--at", str(at_ms),
    ]
    result = subprocess.run(command, capture_output=True, text=True, check=True)
    return json.loads(result.stdout)


def run_pi(workdir: str, session_dir: str, prompt: str) -> None:
    command = [
        PI_BIN, "-p", "--model", MODEL_SPEC, *PI_FLAGS,
        "--session-dir", session_dir, prompt,
    ]
    subprocess.run(command, cwd=workdir, capture_output=True, timeout=900)


def run_oharness(workdir: str, session_dir: str, prompt: str, api_key: str, gains: list) -> None:
    command = [
        OHARNESS_BIN, "run", prompt, "--allow-all",
        "--session-dir", session_dir, "--cwd", workdir,
        "--docs-root", PI_DOCS_ROOT, "--model", MODEL, *gains,
    ]
    env = dict(os.environ, OHARNESS_API_KEY=api_key)
    subprocess.run(command, cwd=workdir, capture_output=True, timeout=900, env=env)


def prepare(root: str, files: dict) -> str:
    workdir = tempfile.mkdtemp(prefix="ab-", dir=root)
    for name, content in files.items():
        path = os.path.join(workdir, name)
        parent = os.path.dirname(path)
        if parent:
            os.makedirs(parent, exist_ok=True)
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(content)
    return workdir


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repeat", type=int, default=5)
    parser.add_argument("--gains", default="none", choices=sorted(GAINS_FLAGS))
    parser.add_argument("--out", default=None)
    args = parser.parse_args()

    api_key = subprocess.run(
        [PI_BIN, "auth", "print-api-key", "--provider", "deepseek"],
        capture_output=True, text=True, check=True,
    ).stdout.strip()
    if not api_key:
        print("无法取得 API Key", file=sys.stderr)
        return 1

    gains_label = "oharness" + ("" if args.gains == "none" else f"+{args.gains}")
    arms = ("pi", gains_label)
    root = tempfile.mkdtemp(prefix="oharness-ab-")
    rows = []

    for task in TASKS:
        for _ in range(args.repeat):
            for arm in arms:
                workdir = prepare(root, task["files"])
                session_dir = os.path.join(workdir, "sessions")
                os.makedirs(session_dir, exist_ok=True)
                if arm == "pi":
                    run_pi(workdir, session_dir, task["prompt"])
                    tokens = pi_tokens(session_dir)
                else:
                    run_oharness(workdir, session_dir, task["prompt"], api_key, GAINS_FLAGS[args.gains])
                    tokens = oharness_tokens(session_dir)
                passed = task["check"](workdir)
                at_ms = int(datetime.now(timezone.utc).timestamp() * 1000)
                priced = price(tokens, at_ms)
                rows.append({
                    "task": task["name"], "arm": arm, "passed": passed,
                    "cost": priced["cost"], "rule": priced["rule"],
                    "fallback": priced["fallback"], **tokens,
                })

    report = render(rows, args.repeat, root, arms, args.gains)
    stamp = datetime.now().strftime("%Y%m%d-%H%M")
    target = args.out or f"docs/reports/cost-ab-{stamp}.md"
    os.makedirs(os.path.dirname(target), exist_ok=True)
    with open(target, "w", encoding="utf-8") as handle:
        handle.write(report)
    print(report)
    print(f"\n报告已写入：{target}")
    return 0


def median(values: list) -> float:
    return statistics.median(values) if values else 0.0


def render(rows: list, repeat: int, root: str, arms: tuple, gains: str) -> str:
    now = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    lines = [
        "# 成本对照报告（v2）",
        "",
        f"- 生成时间：{now}",
        f"- 模型：{MODEL}",
        f"- 每任务重复次数：{repeat}",
        "- 计费：**统一使用自有计价表** `~/.pi/model-pricing.json`，两边 token 都经 `oharness price` 折算",
        "- Pi 侧开关：" + " ".join(PI_FLAGS),
        f"- OHarness 增益开关：{gains}",
        f"- 运行目录：{root}",
        "",
        "## 逐任务中位数",
        "",
        "| 任务 | 臂 | 中位费用(¥) | 中位步数 | 完成率 | 未命中 | 命中 | 输出 |",
        "|---|---|---|---|---|---|---|---|",
    ]

    per_task = {}
    for task in TASKS:
        name = task["name"]
        for arm in arms:
            subset = [row for row in rows if row["task"] == name and row["arm"] == arm]
            if not subset:
                continue
            passed = sum(1 for row in subset if row["passed"])
            per_task[(name, arm)] = {
                "cost": median([row["cost"] for row in subset]),
                "steps": median([row["steps"] for row in subset]),
                "rate": passed / len(subset) * 100,
                "input": int(median([row["input"] for row in subset])),
                "hit": int(median([row["hit"] for row in subset])),
                "output": int(median([row["output"] for row in subset])),
            }

    for (name, arm), value in per_task.items():
        lines.append(
            f"| {name} | {arm} | {value['cost']:.6f} | {value['steps']:.0f} | "
            f"{value['rate']:.0f}% | {value['input']} | {value['hit']} | {value['output']} |"
        )

    lines += ["", "## 汇总", "", "| 指标 | pi | " + arms[1] + " |", "|---|---|---|"]
    pi_total = sum(value["cost"] for (name, arm), value in per_task.items() if arm == "pi")
    oh_total = sum(value["cost"] for (name, arm), value in per_task.items() if arm == arms[1])
    pi_rate = statistics.mean(
        [value["rate"] for (name, arm), value in per_task.items() if arm == "pi"]
    ) if per_task else 0.0
    oh_rate = statistics.mean(
        [value["rate"] for (name, arm), value in per_task.items() if arm == arms[1]]
    ) if per_task else 0.0
    delta = 0.0 if pi_total == 0 else (oh_total - pi_total) / pi_total * 100

    lines += [
        f"| 任务中位费用之和(¥) | {pi_total:.6f} | {oh_total:.6f} |",
        f"| 平均完成率 | {pi_rate:.0f}% | {oh_rate:.0f}% |",
        "",
        f"费用差：{delta:+.1f}%（判据 ±1%）",
        "",
        "## 判据",
        "",
        "1. 完成率不得低于 Pi。",
        "2. 任务中位费用之和与 Pi 的差在 ±1% 内。",
        "3. 单次运行不参与判定，只用中位数：同一任务步数在 2 到 5 之间波动，均值会被离群拉偏。",
        "",
    ]
    return "\n".join(lines)


if __name__ == "__main__":
    raise SystemExit(main())

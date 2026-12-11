// @ts-nocheck -- 本文件由 Pi（Bun）直接执行，不纳入项目 TS 工程，仓库内未安装 @types/node。
// Pi 扩展：把 provider 最终请求体落盘，供 OHarness 的请求体对齐使用。
//
// 用法（不修改 Pi 配置，不改 ~/.pi）：
//   pi -e /Users/titor/harness/oharness/tools/pi-capture/dump-payload.ts
//
// 产物：$OUT_DIR/pi-payload-<时间戳>-<序号>.json
// 默认 $OUT_DIR 为 /tmp/oharness-payload。可用环境变量 OHARNESS_PAYLOAD_DIR 覆盖。

import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** 输出目录：默认 /tmp/oharness-payload */
const outDir = process.env.OHARNESS_PAYLOAD_DIR ?? "/tmp/oharness-payload";

/** 同一进程内的请求序号，用于区分同一毫秒内的多次请求 */
let sequence = 0;

export default function (pi: { on: (name: string, handler: (event: any) => void) => void }) {
  mkdirSync(outDir, { recursive: true });

  pi.on("before_provider_request", (event: any) => {
    sequence += 1;
    const stamp = new Date().toISOString().replace(/[:.]/g, "-");
    const name = `pi-payload-${stamp}-${sequence}.json`;
    writeFileSync(join(outDir, name), JSON.stringify(event.payload, null, 2), "utf8");
    // 返回 undefined 表示不修改请求体。
  });
}

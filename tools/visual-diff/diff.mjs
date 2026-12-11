/**
 * 比对两次抓图，输出像素差与版面差报告。
 *
 * 用法：bun diff.mjs <baselineDir> <currentDir> <reportPath>
 *
 * 判定：区域像素差 < 1% 且外框位移 0px 视为通过。
 */
import { readFile, writeFile, readdir } from "node:fs/promises";
import { PNG } from "pngjs";
import pixelmatch from "pixelmatch";

const [, , baseDir, curDir, reportPath] = process.argv;
if (baseDir === undefined || curDir === undefined || reportPath === undefined) {
  console.error("用法: bun diff.mjs <baselineDir> <currentDir> <reportPath>");
  process.exit(1);
}

/** 阈值。 */
const PIXEL_LIMIT = 0.01;

/** 读取并解码一张 png。 */
async function load(path) {
  return PNG.sync.read(await readFile(path));
}

/** 比对一对同尺寸图；尺寸不同直接判定为位移。 */
function compare(a, b) {
  if (a.width !== b.width || a.height !== b.height) {
    return { ratio: 1, mismatch: a.width * a.height, shifted: true, reason: `尺寸不同 ${a.width}x${a.height} vs ${b.width}x${b.height}` };
  }
  const out = new PNG({ width: a.width, height: a.height });
  const mismatch = pixelmatch(a.data, b.data, out.data, a.width, a.height, { threshold: 0.1 });
  return { ratio: mismatch / (a.width * a.height), mismatch, shifted: false, reason: "" };
}

const baseFiles = (await readdir(baseDir)).filter((name) => name.endsWith(".png"));
const rows = [];

for (const name of baseFiles.sort()) {
  try {
    await readFile(`${curDir}/${name}`);
  } catch {
    rows.push({ name, ratio: 1, shifted: true, reason: "缺少对应截图" });
    continue;
  }
  const result = compare(await load(`${baseDir}/${name}`), await load(`${curDir}/${name}`));
  rows.push({ name, ...result });
}

const failing = rows.filter((row) => row.shifted || row.ratio >= PIXEL_LIMIT);
const lines = [
  "# 界面视觉差异报告",
  "",
  `- 基线：\`${baseDir}\``,
  `- 当前：\`${curDir}\``,
  `- 判据：区域像素差 < ${PIXEL_LIMIT * 100}% 且无位移`,
  "",
  "| 截图 | 像素差 | 位移 | 结论 |",
  "|---|---|---|---|",
  ...rows.map((row) => {
    const verdict = row.shifted || row.ratio >= PIXEL_LIMIT ? "不通过" : "通过";
    const note = row.reason === "" ? "" : `（${row.reason}）`;
    return `| ${row.name} | ${(row.ratio * 100).toFixed(2)}% | ${row.shifted ? "有" : "无"} | ${verdict}${note} |`;
  }),
  "",
  `合计 ${rows.length} 张，不通过 ${failing.length} 张。`,
  "",
];

await writeFile(reportPath, lines.join("\n"));
console.log(lines.slice(0, 8).join("\n"));
console.log(`\n不通过 ${failing.length}/${rows.length}，报告：${reportPath}`);

/**
 * 抓基线截图：同一组状态分别对 dsh 与我们的构建拍摄。
 *
 * 用法：
 *   bun capture.mjs <dsh|ours> <url> <outDir>
 *
 * 每个区域优先用元素选择器定位（两侧都带同样的 data 属性时口径最准），
 * 找不到就退回几何裁切，保证任何一侧都能出图。
 */
import { chromium } from "playwright";
import { mkdir } from "node:fs/promises";

const [, , target, url, outDir] = process.argv;
if (target === undefined || url === undefined || outDir === undefined) {
  console.error("用法: bun capture.mjs <dsh|ours> <url> <outDir>");
  process.exit(1);
}

const VIEWPORT = { width: 1440, height: 900 };

/** 区域定义：选择器优先，几何兜底。 */
const REGIONS = {
  sidebar: { selector: "[data-sidebar-root]", fallback: { x: 0, y: 0, width: 280, height: 900 } },
  header: { selector: "[data-conversation-tabs]", fallback: { x: 280, y: 0, width: 1160, height: 96 } },
  composer: { selector: "[data-composer-card]", fallback: { x: 280, y: 736, width: 1160, height: 164 } },
  rightbar: { selector: "[data-sidebar-right-panel]", fallback: { x: 1140, y: 0, width: 300, height: 900 } },
};

/** 打开页面并关掉首启弹窗。 */
async function open(browser) {
  const page = await browser.newPage({ viewport: VIEWPORT });
  await page.goto(url, { waitUntil: "load", timeout: 30000 });
  await page.waitForTimeout(2500);
  for (const label of ["Close", "关闭"]) {
    const button = page.getByRole("button", { name: label, exact: true });
    if ((await button.count()) > 0) {
      await button.first().click({ timeout: 2000 }).catch(() => {});
      await page.waitForTimeout(400);
    }
  }
  return page;
}

/** 解析一个区域的实际裁切盒。 */
async function resolveClip(page, region) {
  const box = await page.locator(region.selector).first().boundingBox().catch(() => null);
  if (box !== null && box.width > 0 && box.height > 0) {
    return { clip: box, source: "selector" };
  }
  return { clip: region.fallback, source: "fallback" };
}

/** 拍一个状态：整图 + 各区域。 */
async function shoot(page, state) {
  await page.screenshot({ path: `${outDir}/${state}-full.png` });
  const sources = [];
  for (const [name, region] of Object.entries(REGIONS)) {
    const { clip, source } = await resolveClip(page, region);
    const fitted = {
      x: Math.max(0, Math.round(clip.x)),
      y: Math.max(0, Math.round(clip.y)),
      width: Math.max(1, Math.round(clip.width)),
      height: Math.max(1, Math.round(clip.height)),
    };
    await page.screenshot({ path: `${outDir}/${state}-${name}.png`, clip: fitted });
    sources.push(`${name}:${source}@${fitted.width}x${fitted.height}`);
  }
  console.log(`  ${state}: ${sources.join(" ")}`);
}

await mkdir(outDir, { recursive: true });
const browser = await chromium.launch({ channel: "chrome", headless: true });
const page = await open(browser);

await shoot(page, "hero");

// 收起左栏。
const collapse = page.getByRole("button", { name: /收起侧边栏|收起左栏/ });
if ((await collapse.count()) > 0) {
  await collapse.first().click();
  await page.waitForTimeout(700);
  await shoot(page, "collapsed");
}

// 打开右栏。
const rightbar = page.getByRole("button", { name: /打开右侧边栏|右栏/ });
if ((await rightbar.count()) > 0) {
  await rightbar.first().click();
  await page.waitForTimeout(1200);
  await shoot(page, "rightbar");
}

await browser.close();
console.log(`完成：${target} → ${outDir}`);

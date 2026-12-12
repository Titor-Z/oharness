/**
 * 模糊匹配：`/` 指令菜单与 `@` 文件菜单共用同一套档位。
 *
 * 档位：0 前缀命中、1 子序列命中、2 不命中。调用方只保留 < 2 的行。
 */

/**
 * 是否是有序子序列匹配（大小写不敏感）。
 * @param haystack 被搜索的文本。
 * @param needle 查询串。
 */
export function subsequence(haystack: string, needle: string): boolean {
  let index = 0;
  const target = needle.toLowerCase();
  for (const item of haystack.toLowerCase()) {
    if (item === target[index]) index += 1;
    if (index === target.length) return true;
  }
  return target.length === 0;
}

/**
 * 一行的匹配档位。
 * @param text 参与匹配的文本。
 * @param query 查询串。
 */
export function rank(text: string, query: string): number {
  if (query === "") return 0;
  const lowered = text.toLowerCase();
  if (lowered.startsWith(query.toLowerCase())) return 0;
  return subsequence(text, query) ? 1 : 2;
}

/**
 * 路径的匹配档位：文件名命中优先于全路径命中，全路径命中优先于子序列。
 * @param path 相对路径（`/` 分隔）。
 * @param query 查询串。
 */
export function rankPath(path: string, query: string): number {
  if (query === "") return 0;
  const lowered = query.toLowerCase();
  const name = path.slice(path.lastIndexOf("/") + 1).toLowerCase();
  if (name.startsWith(lowered)) return 0;
  if (path.toLowerCase().includes(lowered)) return 1;
  return subsequence(path, query) ? 2 : 3;
}

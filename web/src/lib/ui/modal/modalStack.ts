/**
 * 弹窗栈。
 *
 * 每个弹窗都监听 window 的 `Escape`；弹窗嵌套时（例如设置在先用目录浏览器）
 * 一次按键会把两层一起关掉。所以统一登记到这里，只让栈顶那层响应 `Escape`。
 */

/** 已打开弹窗的标记，按打开顺序排列。 */
const open: symbol[] = [];

/** 登记一层弹窗，返回它的标记。 */
export function pushModal(): symbol {
  const token = Symbol("modal");
  open.push(token);
  return token;
}

/**
 * 注销一层弹窗。
 * @param token 登记时拿到的标记。
 */
export function popModal(token: symbol): void {
  const at = open.indexOf(token);
  if (at >= 0) open.splice(at, 1);
}

/**
 * 该层是否为最上层弹窗；只有最上层响应 `Escape`。
 * @param token 登记时拿到的标记。
 */
export function isTopModal(token: symbol): boolean {
  return open.at(-1) === token;
}

/**
 * 该层是否在栈底（弹窗链的第一层）。
 * 玻璃分层用：垫底的一层更实，叠上去的越透，两层面板才不会糊成一片。
 * @param token 登记时拿到的标记。
 */
export function isBottomModal(token: symbol): boolean {
  return open[0] === token;
}

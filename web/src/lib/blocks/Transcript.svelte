<script lang="ts">
  import Markdown from "@/lib/markdown/Markdown.svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import MessageActions from "@/lib/blocks/MessageActions.svelte";
  import TurnStatusRow from "@/lib/blocks/TurnStatusRow.svelte";
  import RunningStatus from "@/lib/blocks/RunningStatus.svelte";
  import ReasoningRow from "@/lib/blocks/ReasoningRow.svelte";
  import ProcessRow from "@/lib/blocks/ProcessRow.svelte";
  import DisclosureRow from "@/lib/ui/disclosure/DisclosureRow.svelte";
  import { policyFor } from "@/lib/conversation/presentation";
  import { categories, kindOfTool, processTitle, thinkingTitle } from "@/lib/conversation/processGroup";
  import type { ProcessKind } from "@/lib/conversation/processGroup";
  import { settings } from "@/lib/settings/settings.svelte.ts";
  import { reveal } from "@/lib/ui/motion/reveal.ts";
  import type { TurnMessage } from "@/lib/conversation/conversation.svelte.ts";
  import { conversation } from "@/lib/conversation/conversation.svelte.ts";
  import { ScrollFollow } from "@/lib/conversation/scrollFollow";
  import TurnRail from "@/lib/blocks/TurnRail.svelte";
  import CompactionRow from "@/lib/blocks/CompactionRow.svelte";
  import { formatMessageClock } from "@/lib/conversation/clock";
  import { formatTokens } from "@/lib/conversation/tokens";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { references } from "@/lib/conversation/references.svelte.ts";
  import { commands } from "@/lib/conversation/commands.svelte.ts";
  import { parseMentions } from "@/lib/composer/mentions";
  import ChipNode from "@/lib/composer/ChipNode.svelte";

  /**
   * 转录区：滚动容器 + 消息列 + 错误行。
   *
   * 几何取自 dsh：
   * - 消息列 `--dsh-chat-content-width` = `clamp(680px, 64%, 880px)`（ConversationRoot），居中；
   * - 行间距按 `--dsh-chat-flow-gap` 分档：process 行 4px、response 行 12px（ChatView）；
   * - 用户消息右对齐、气泡 `--dsw-specific-bubble`、`radius-xl`、`padding 10 16`、
   *   `14/22`、`pre-wrap`、`max-width: min(列宽*0.702, 82%)`（UserMessageBubble + MessageItem）；
   * - 助手消息无气泡、无标签、全宽左对齐，`14/24`、块间距 16（AssistantMarkdown）。
   *
   * 助手正文由 `Markdown` 渲染（markdown.css 拷自 dsh）。
   *
   * 一轮的组织照 dsh：过程壳（「已完成，用时 …」）在上，过程行（思考 / 工具）在中间，
   * 助手回复在下。收起后只留回复；保留哪些回复由设置的「收起后显示的回复」决定。
   */

  /** 一轮：用户输入 + 该轮的若干步。 */
  interface Turn {
    /** 用户消息；历史不以用户消息开头时为 null。 */
    user: TurnMessage | null;
    /** 该轮的助手步骤。 */
    steps: TurnMessage[];
  }

  /** 转录区的一块：一轮对话，或一次压缩留痕。 */
  type Block =
    | { kind: "turn"; index: number; turn: Turn }
    | { kind: "compaction"; message: TurnMessage };

  /** 滚动容器，供跟底逻辑绑定。 */
  let scroller = $state<HTMLDivElement | null>(null);

  /** 读者手工折叠/展开的轮，键是轮序号；设置一变就清空，交回默认策略。 */
  let manual = $state<Record<number, boolean>>({});

  /** 分组头的展开态；键是轮序号。 */
  let groupOpen = $state<Record<number, boolean>>({});

  /** 当前展示策略。 */
  const policy = $derived(policyFor(settings.transcript));

  /** 当前会话的工作目录，供引用 chip 的确认判断。 */
  const cwd = $derived(
    (sessions.pending ??
      sessions.active.find((row) => row.id === sessions.currentId) ??
      sessions.archived.find((row) => row.id === sessions.currentId))?.workspacePath ?? null,
  );

  /** 当前技能名，供气泡里认技能 chip。 */
  const skillNames = $derived(commands.skills.filter((row) => !row.disabled).map((row) => row.name));

  /**
   * 把一条用户消息切成片段；只有本页选过的引用与已知技能会变成 chip。
   * @param text 消息原文。
   */
  function segmentsOf(text: string): ReturnType<typeof parseMentions> {
    return parseMentions(text, {
      cwd,
      isConfirmed: (base, path) => references.isConfirmed(base, path),
      skillNames,
    });
  }

  /**
   * 默认展开态：跑着的一轮恒展开；策略不折叠时也展开；「下次有新消息时」把最后一轮留开。
   * @param foldable 本轮是否有过程行。
   * @param deferred 是否属于「等下次输入再收起」的那一轮。
   */
  function defaultOpen(foldable: boolean, deferred: boolean): boolean {
    if (!policy.foldCompletedTurns || !foldable) return true;
    return deferred;
  }

  /** 把扁平消息按轮切开；压缩留痕落在它发生的位置，不占轮序号。 */
  const blocks = $derived.by(() => {
    const out: Block[] = [];
    let current: Turn | null = null;
    let index = 0;
    const close = (): void => {
      if (current === null) return;
      out.push({ kind: "turn", index: index++, turn: current });
      current = null;
    };
    for (const message of conversation.messages) {
      switch (message.role) {
        case "compaction":
          close();
          out.push({ kind: "compaction", message });
          break;
        case "user":
          close();
          current = { user: message, steps: [] };
          break;
        default:
          current ??= { user: null, steps: [] };
          current.steps.push(message);
          break;
      }
    }
    close();
    return out;
  });

  /** 只看轮次，供书签栏与「最后一轮」判断。 */
  const turns = $derived(blocks.flatMap((block) => (block.kind === "turn" ? [block.turn] : [])));

  // 设置一变，手工状态作废，避免旧偏好压着新策略。
  $effect(() => {
    void settings.transcript;
    void settings.collapse;
    manual = {};
  });

  /** 本轮的耗时：末步记的耗时优先，回放时用时间戳差并钳到 1 秒。 */
  function durationOf(turn: Turn): number | null {
    const last = turn.steps.at(-1);
    if (last === undefined) return null;
    if (last.durationMs !== null) return last.durationMs;
    if (turn.user === null) return null;
    return Math.max(1000, last.time - turn.user.time);
  }

  /** 本轮的过程类别，按首次出现排序；不显示思考时它不算一类。 */
  function kindsOf(turn: Turn): ProcessKind[] {
    const kinds: ProcessKind[] = [];
    for (const step of turn.steps) {
      for (const block of step.blocks) {
        if (block.kind === "thinking") {
          if (settings.showThinking) kinds.push("thinking");
        } else if (block.kind === "toolCall") {
          kinds.push(kindOfTool(block.call.name));
        }
      }
    }
    return categories(kinds);
  }

  /** 分组头默认态：最后一轮常开，历史轮收起（同 dsh 的分组默认收起）。 */
  function isLatest(index: number): boolean {
    return index === turns.length - 1;
  }

  /** 过程行是否可折叠：有可显示的工具调用，或开着的思考。 */
  function hasProcess(turn: Turn): boolean {
    return turn.steps.some((step) =>
      step.blocks.some(
        (block) =>
          (block.kind === "thinking" && settings.showThinking) || block.kind === "toolCall",
      ),
    );
  }

  /**
   * 本轮是否有正文。
   * @param step 一步。
   */
  function hasText(step: TurnMessage): boolean {
    return step.blocks.some((block) => block.kind === "text" && block.text.trim() !== "");
  }

  /**
   * 最终回答：只看最后一步，且这一步没有工具调用、有正文。
   * 与 dsh `turn-process.ts` 的 `latestAnswer` 一致；否则这一轮没有独立回答。
   * 它只用于**分组外**的正文区，中间步骤的正文一律留在分组内。
   * @param turn 一轮。
   */
  function answerOf(turn: Turn): TurnMessage | undefined {
    const last = turn.steps.at(-1);
    if (last === undefined || last.toolCalls.length > 0) return undefined;
    return hasText(last) ? last : undefined;
  }

  /** 折叠后要显示的回复：`all` 是每步正文，`final` 只留最终回答。 */
  function repliesOf(turn: Turn): TurnMessage[] {
    const speaking = turn.steps.filter(hasText);
    if (settings.foldedReplies === "final") {
      const answer = answerOf(turn);
      return answer === undefined ? [] : [answer];
    }
    return speaking;
  }

  /**
   * 依次渲染一步的正文块。
   * @param step 一步。
   */
  function textsOf(step: TurnMessage): string[] {
    return step.blocks.flatMap((block) =>
      block.kind === "text" && block.text !== "" ? [block.text] : [],
    );
  }

  /** 跟底意图；阈值与规则见 `scrollFollow.ts`。 */
  const follow = new ScrollFollow();

  /** 当前所在轮：书签栏的高亮目标。 */
  let activeTurn = $state<number | null>(null);

  /** 已排队的重算帧，滚动事件按帧合并。 */
  let activeFrame = 0;

  /** 折叠空白并截断，避免超长消息整段进书签卡。 */
  function previewText(text: string): string {
    const flat = text.replace(/\s+/g, " ").trim();
    return flat.length > 200 ? `${flat.slice(0, 200)}…` : flat;
  }

  /** 书签栏数据：每轮取用户原话与该轮最后一段非空回复。 */
  const railItems = $derived(
    turns.map((turn, index) => ({
      turn: index,
      prompt: previewText(turn.user?.text ?? `第 ${index + 1} 轮`),
      response: previewText(turn.steps.filter((step) => step.text.trim() !== "").at(-1)?.text ?? ""),
    })),
  );

  /** 按滚动位置重算当前轮：视口上沿往下 8px 处，最后一个越过的轮。 */
  function updateActive(): void {
    if (activeFrame !== 0) return;
    activeFrame = requestAnimationFrame(() => {
      activeFrame = 0;
      const element = scroller;
      if (element === null) return;
      const edge = element.getBoundingClientRect().top + 8;
      let current: number | null = null;
      for (const node of element.querySelectorAll<HTMLElement>("[data-turn]")) {
        if (node.getBoundingClientRect().top <= edge) current = Number(node.dataset.turn);
      }
      activeTurn = current;
    });
  }

  /** 跳到某一轮：该轮顶部对齐视口上沿 16px。 */
  function jumpToTurn(turn: number): void {
    const element = scroller;
    if (element === null) return;
    const target = element.querySelector<HTMLElement>(`[data-turn="${turn}"]`);
    if (target === null) return;
    const box = element.getBoundingClientRect();
    const offset = element.scrollTop + target.getBoundingClientRect().top - box.top - 16;
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    follow.release();
    element.scrollTo({ top: Math.max(0, offset), behavior: reduce ? "auto" : "smooth" });
  }

  $effect(() => () => cancelAnimationFrame(activeFrame));

  $effect(() => {
    if (scroller === null) return;
    follow.bind(scroller);
  });

  // 消息条数或末条正文变长时贴底：依赖显式取用，避免整段文本进依赖图。
  $effect(() => {
    void conversation.messages.length;
    void (conversation.messages.at(-1)?.text.length ?? 0);
    void conversation.compacting;
    follow.follow();
  });

  // 换会话（打开旧会话 / 新建 / 回放）一律跳到底；延一帧确保新内容已布局。
  $effect(() => {
    void conversation.sessionId;
    const frame = requestAnimationFrame(() => follow.jumpToBottom());
    return () => cancelAnimationFrame(frame);
  });

  // 一轮结束时收尾：尾部状态行、折叠与字体布局都在此时定型，
  // 再补一次贴底，避免滚动条停在最后一句话上方。
  $effect(() => {
    if (conversation.streaming) return;
    const frame = requestAnimationFrame(() => {
      if (follow.isFollowing()) follow.jumpToBottom();
    });
    return () => cancelAnimationFrame(frame);
  });

  $effect(() => {
    void conversation.messages.length;
    updateActive();
  });

  // 列宽变化、composer 增高、窗口缩放都会改变容器高度，跟底时重新贴底。
  $effect(() => {
    const inner = scroller?.firstElementChild;
    if (!(inner instanceof HTMLElement)) return;
    const observer = new ResizeObserver(() => follow.follow());
    observer.observe(inner);
    return () => observer.disconnect();
  });
</script>

<div class="transcript">
  <TurnRail items={railItems} activeTurn={activeTurn} onJump={jumpToTurn} />

  <div class="scroll" bind:this={scroller} onscroll={() => { follow.notifyScroll(); updateActive(); }}>
  {#snippet stepRows(step: TurnMessage, streaming: boolean, answer: TurnMessage | undefined)}
    {#each step.blocks as block, index (index)}
      {#if block.kind === "thinking" && settings.showThinking}
        <ReasoningRow
          text={block.text}
          running={streaming && step.toolCalls.length === 0}
          previewSettled={policy.settledReasoningPreview}
        />
      {:else if block.kind === "toolCall"}
        <ProcessRow call={block.call} />
      {:else if block.kind === "text" && step !== answer && block.text.trim() !== ""}
        <Markdown text={block.text} />
      {/if}
    {/each}
  {/snippet}

  <div class="column">
    {#each blocks as block (block.kind === "turn" ? `turn-${block.index}` : `compaction-${block.message.time}`)}
      {#if block.kind === "compaction"}
        <CompactionRow message={block.message} />
      {:else}
      {@const turn = block.turn}
      {@const index = block.index}
      {@const running = conversation.streaming && index === turns.length - 1}
      {@const duration = durationOf(turn)}
      {@const foldable = hasProcess(turn)}
      {@const kinds = kindsOf(turn)}
      {@const deferred = settings.collapse === "next-input" && index === turns.length - 1}
      {@const open = running || (manual[index] ?? defaultOpen(foldable, deferred))}
      {@const answer = running ? undefined : answerOf(turn)}
      {#if turn.user !== null}
        <div class="user-row" data-turn={index}>
          <div class="bubble">
            {#each segmentsOf(turn.user.text) as segment}
              {#if segment.type === "text"}{segment.value}{:else}<ChipNode chip={segment.chip} />{/if}
            {/each}
          </div>
          <MessageActions text={turn.user.text} time={turn.user.time} clock="start" />
        </div>
      {/if}
      <div class="assistant" data-turn={index}>
        {#if !running && duration !== null}
          <TurnStatusRow
            durationMs={duration}
            cancelled={turn.steps.at(-1)?.cancelled ?? false}
            {foldable}
            {open}
            onToggle={() => (manual[index] = !open)}
          />
        {/if}
        {#if open}
          {#if kinds.length > 0}
            <div use:reveal>
              <DisclosureRow
                icon="plan-outline"
                title={running ? thinkingTitle(kinds) : processTitle(kinds)}
                open={running || (groupOpen[index] ?? isLatest(index))}
                expandable={!running}
                {running}
                onToggle={() => (groupOpen[index] = !(groupOpen[index] ?? isLatest(index)))}
              >
                {#snippet children()}
                  <div class="group-rows">
                    {#each turn.steps as step}
                      {@render stepRows(step, running, answer)}
                    {/each}
                  </div>
                {/snippet}
              </DisclosureRow>
            </div>
          {:else}
            {#each turn.steps as step}
              {#each textsOf(step) as text}
                <Markdown {text} />
              {/each}
            {/each}
          {/if}
          {#if answer !== undefined}
            {#each textsOf(answer) as text}
              <Markdown {text} />
            {/each}
          {/if}
          {#if running}
            <RunningStatus startTime={turn.user?.time ?? null} />
          {/if}
        {:else}
          {#each repliesOf(turn) as reply}
            {#each textsOf(reply) as text}
              <Markdown {text} />
            {/each}
          {/each}
          {#if repliesOf(turn).every((reply) => textsOf(reply).length === 0)}
            <p class="no-body">本轮没有正文</p>
          {/if}
        {/if}
        {#if !running}
          {@const last = turn.steps.at(-1)}
          {#if last !== undefined && last.text !== ""}
            <MessageActions text={last.text} time={last.time} clock="end" feedback>
              {#if last.usage !== null}
                <span class="usage">
                  <Icon glyph="database-outline" size={15} />用量 {formatTokens(
                    last.usage.input + last.usage.output,
                  )} tok
                </span>
              {/if}
              <span class="clock">{formatMessageClock(last.time)}</span>
            </MessageActions>
          {/if}
        {/if}
      </div>
      {/if}
    {/each}
    {#if conversation.compacting}
      <CompactionRow running />
    {/if}
    {#if conversation.lastError !== null}
      <p class="error">{conversation.lastError}</p>
    {/if}
  </div>
</div>
</div>

<style>
  /* 转录区：包住滚动区与右侧书签栏，并作为书签栏的容器查询单位。 */
  .transcript {
    position: relative;
    display: flex;
    flex: 1 1 auto;
    min-height: 0;
    container-type: inline-size;
  }

  /* 滚动区：宽的时候正文列靠自身 `margin: 0 auto` 居中，两侧留白由剩余空间自然给出；
     窄的时候（如右侧栏打开后）列宽被压到 `clamp` 下限以下，这里 16px 的横向内边距
     就是正文与面板边缘的最后一道留白，避免文字硬贴边。
     2px 是产品统一的滚动条偏移（同 dsh `ConversationRoot` 的 `.scrollBody`），
     让滚动条离开列边缘一点点而不是硬贴。 */
  .scroll {
    min-height: 0;
    flex: 1 1 auto;
    margin-right: 2px;
    overflow-y: auto;
    /* 顶部留出顶栏高度、底部留出悬浮输入区高度：正文滚过时从两块玻璃背后穿过，
       静止时首尾消息都不会被压住。 */
    padding: calc(16px + var(--header-reserve, 0px)) 16px
      calc(16px + var(--composer-reserve, 0px));
  }

  /* 消息列：与 composer 同轴居中，宽度是 dsh 的共享内容轴。 */
  .column {
    --dsh-chat-content-width: clamp(680px, 64%, 880px);
    display: flex;
    flex-direction: column;
    width: 100%;
    max-width: var(--dsh-chat-content-width);
    margin: 0 auto;
  }

  /*
   * 行间距按 dsh 的流槽分档：每个行自己声明「上方要多少间隙」，默认 4px
   * （process 行），response 行 12px（ChatView.module.css `--dsh-chat-flow-gap`）。
   */
  .column > :where(:not(:first-child)) {
    margin-top: var(--dsh-chat-flow-gap, 4px);
  }

  .user-row,
  /* 分组内的过程行按 dsh 的流槽间距紧排，与回答正文的 16 拉开层次。 */
  .group-rows {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .assistant {
    --dsh-chat-flow-gap: 12px;
  }

  .user-row {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 6px;
  }

  .bubble {
    max-width: min(calc(var(--dsh-chat-content-width) * 0.702), 82%);
    padding: 10px 16px;
    border-radius: var(--dsw-radius-xl);
    background: var(--dsw-specific-bubble);
    color: var(--dsw-alias-label-primary);
    font-size: var(--dsh-content-font-size, 14px);
    line-height: calc(22px + var(--dsh-content-font-delta, 0px));
    white-space: pre-wrap;
    word-break: break-word;
  }

  .assistant {
    display: flex;
    flex-direction: column;
    gap: 16px;
    font-size: var(--dsh-content-font-size, 14px);
    line-height: calc(24px + var(--dsh-content-font-delta, 0px));
    color: var(--dsw-alias-label-primary);
  }

  /* 折叠态没有可显示的正文时（例如模型把回答全写进思考、而思考视图被关掉）给一句说明。 */
  .no-body {
    margin: 0;
    color: var(--dsw-alias-label-tertiary);
    font-size: var(--dsh-content-font-size, 14px);
    line-height: calc(24px + var(--dsh-content-font-delta, 0px));
  }

  /* footer 尾部的时间：与 dsh `timeEnd` 同档，比次要字号再小 1px。 */
  .clock {
    font-size: calc(var(--dsh-content-font-size-secondary, 13px) - 1px);
    line-height: calc(24px + var(--dsh-content-font-delta, 0px));
  }

  /* 用量触发器：dsh `TurnUsagePanel` 的触发按钮，图标与文字间距 4、内边距 6 8。 */
  .usage {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: calc(28px + var(--dsh-content-font-delta, 0px));
    padding: 6px 8px;
    border-radius: var(--dsw-radius-sm);
    font-size: calc(var(--dsh-content-font-size-secondary, 13px) - 1px);
    font-variant-numeric: tabular-nums;
    line-height: calc(24px + var(--dsh-content-font-delta, 0px));
    white-space: nowrap;
  }

  .error {
    margin: 0;
    font-size: var(--dsh-content-font-size, 14px);
    line-height: calc(20px + var(--dsh-content-font-delta, 0px));
    color: var(--dsw-alias-state-error-primary);
  }
</style>

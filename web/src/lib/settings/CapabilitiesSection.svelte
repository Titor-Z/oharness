<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import Switch from "@/lib/ui/switch/Switch.svelte";
  import Tag from "@/lib/ui/tag/Tag.svelte";
  import Modal from "@/lib/ui/modal/Modal.svelte";
  import {
    capabilities,
    type Capabilities,
    type CapabilityServer,
    type CapabilitySkill,
  } from "@/lib/api/capabilitiesClient";

  /**
   * 内置插件页：能力清单与开关。
   *
   * 结构沿用 `AgentPresetSection` 的分组与卡片几何（section gap 24 / max-width 720、
   * 分组标题 12/500 tertiary、卡片 0.5px 描边 + radius-xl）。
   * 技能、MCP 与预设都是文件，这里只做清单、启停、探测与「恢复默认」。
   */
  let data = $state<Capabilities | null>(null);
  let error = $state<string | null>(null);
  /** 正在查看正文的技能。 */
  let viewing = $state<{ name: string; body: string } | null>(null);
  /** 探测结果，键是服务器名。 */
  let probes = $state<Record<string, string>>({});
  /** 正在探测的服务器。 */
  let probing = $state<string | null>(null);

  /** 加载清单。 */
  async function load(): Promise<void> {
    try {
      data = await capabilities.load();
      error = null;
    } catch (problem) {
      error = problem instanceof Error ? problem.message : String(problem);
    }
  }

  $effect(() => {
    void load();
  });

  /** 来源标签。 */
  function sourceLabel(source: string): string {
    return source === "builtin" ? "内置" : source === "project" ? "项目" : "用户";
  }

  /** 切换技能启停：整体覆盖停用列表。 */
  async function toggleSkill(skill: CapabilitySkill, enabled: boolean): Promise<void> {
    if (data === null) return;
    const disabled = data.skills
      .filter((item) => (item.name === skill.name ? !enabled : item.disabled))
      .map((item) => item.name);
    try {
      await capabilities.setDisabled(disabled);
      await load();
    } catch (problem) {
      error = problem instanceof Error ? problem.message : String(problem);
    }
  }

  /** 打开技能正文。 */
  async function openSkill(name: string): Promise<void> {
    try {
      const detail = await capabilities.skillBody(name);
      viewing = { name: detail.name, body: detail.body };
    } catch (problem) {
      error = problem instanceof Error ? problem.message : String(problem);
    }
  }

  /** 探测一个 MCP 服务器。 */
  async function probe(server: CapabilityServer): Promise<void> {
    probing = server.name;
    try {
      const result = await capabilities.probe(server.name);
      probes = {
        ...probes,
        [server.name]: result.ok
          ? `已连通：${result.tools.length} 个工具${result.serverName === "" ? "" : `（${result.serverName}）`}`
          : `未连通：${result.error ?? "未知原因"}`,
      };
    } catch (problem) {
      probes = {
        ...probes,
        [server.name]: `未连通：${problem instanceof Error ? problem.message : String(problem)}`,
      };
    } finally {
      probing = null;
    }
  }

  /** 恢复某个内置项的默认内容。 */
  async function reset(unit: string): Promise<void> {
    try {
      await capabilities.reset(unit);
      await load();
    } catch (problem) {
      error = problem instanceof Error ? problem.message : String(problem);
    }
  }
</script>

<div class="section">
  <div class="header">
    <h2 class="title">内置插件</h2>
    <p class="intro">
      能力都是文件，只在全局级（工作目录里不再读）：技能在
      <code>{data?.paths.skills ?? "~/.oharness/skills"}</code>，MCP 在
      <code>{data?.mcp.file ?? "~/.oharness/mcp.json"}</code>，预设在
      <code>presets/</code>。内置项已复制到用户目录，可以直接改；改过的项升级时不会被覆盖。
    </p>
  </div>

  {#if error !== null}
    <p class="error">{error}</p>
  {/if}

  <section class="group">
    <h3 class="group-head">技能</h3>
    {#if data === null}
      <p class="empty">正在读取…</p>
    {:else if data.skills.length === 0}
      <p class="empty">还没有技能。把一个含 SKILL.md 的目录放进 skills 目录即可。</p>
    {:else}
      <ul class="rows">
        {#each data.skills as skill (skill.name)}
          <li class="row">
            <span class="row-main">
              <span class="row-identity">
                <span class="row-name">{skill.name}</span>
                <Tag tone="outline">{sourceLabel(skill.source)}</Tag>
                {#if skill.disabled}
                  <Tag tone="outline">已停用</Tag>
                {/if}
                {#if skill.userEdited}
                  <Tag tone="outline">已自定义</Tag>
                {/if}
              </span>
              <span class="row-desc">{skill.description || "（没有描述）"}</span>
            </span>
            <span class="row-actions">
              <button type="button" class="link" onclick={() => openSkill(skill.name)}>查看</button>
              {#if skill.userEdited}
                <button
                  type="button"
                  class="link"
                  onclick={() => reset(`skills/${skill.name}`)}
                >
                  恢复默认
                </button>
              {/if}
              <Switch
                checked={!skill.disabled}
                label="启用 {skill.name}"
                onChange={(next) => void toggleSkill(skill, next)}
              />
            </span>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section class="group">
    <h3 class="group-head">MCP 服务器</h3>
    {#if data === null}
      <p class="empty">正在读取…</p>
    {:else if data.mcp.servers.length === 0}
      <p class="empty">
        还没有 MCP 服务器。在 <code>{data.mcp.file}</code> 里按 <code>mcpServers</code> 写一条即可。
      </p>
    {:else}
      <ul class="rows">
        {#each data.mcp.servers as server (server.name)}
          <li class="row">
            <span class="row-main">
              <span class="row-identity">
                <span class="row-name">{server.name}</span>
                <Tag tone="outline">{server.transport}</Tag>
                {#if !server.enabled}
                  <Tag tone="outline">已停用</Tag>
                {/if}
              </span>
              <span class="row-desc">
                {server.transport === "stdio"
                  ? [server.command, ...server.args].filter(Boolean).join(" ")
                  : (server.url ?? "")}
              </span>
              {#if probes[server.name] !== undefined}
                <span class="row-note">{probes[server.name]}</span>
              {/if}
            </span>
            <span class="row-actions">
              <button
                type="button"
                class="link"
                disabled={probing === server.name}
                onclick={() => void probe(server)}
              >
                {probing === server.name ? "探测中…" : "探测"}
              </button>
              <Icon glyph="data-outline" size={14} />
            </span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if data !== null && data.mcp.diagnostics.length > 0}
      {#each data.mcp.diagnostics as line (line)}
        <p class="note">{line}</p>
      {/each}
    {/if}
  </section>

  <section class="group">
    <h3 class="group-head">预设</h3>
    {#if data === null}
      <p class="empty">正在读取…</p>
    {:else}
      <ul class="rows">
        {#each data.presets as preset (preset.id)}
          <li class="row">
            <span class="row-main">
              <span class="row-identity">
                <span class="row-name">{preset.name}</span>
                <Tag tone="outline">{sourceLabel(preset.source)}</Tag>
                {#if preset.userEdited}
                  <Tag tone="outline">已自定义</Tag>
                {/if}
                {#if preset.error !== null}
                  <Tag tone="outline">不可用</Tag>
                {/if}
              </span>
              <span class="row-desc">
                {preset.description || "（没有描述）"}
              </span>
              <span class="row-note">
                工具 {preset.tools.length === 0 ? "四个内置" : preset.tools.join(" / ")}
                · 策略 {preset.policy}
                {#if preset.error !== null}· {preset.error}{/if}
              </span>
            </span>
            <span class="row-actions">
              {#if preset.userEdited}
                <button type="button" class="link" onclick={() => reset(`presets/${preset.id}.toml`)}>
                  恢复默认
                </button>
              {/if}
            </span>
          </li>
        {/each}
      </ul>
      <p class="note">预设的内容在 Agent 预设页里查看与修改。</p>
    {/if}
  </section>
</div>

{#snippet skillTitle()}
  <span id="skill-body-title">{viewing?.name ?? ""}</span>
{/snippet}

{#if viewing !== null}
  <Modal labelledBy="skill-body-title" title={skillTitle} onClose={() => (viewing = null)}>
    <pre class="body">{viewing.body}</pre>
  </Modal>
{/if}

<style>
  .section {
    display: flex;
    flex-direction: column;
    gap: 24px;
    max-width: 720px;
    padding-top: 8px;
    color: var(--dsw-alias-label-primary);
  }

  .header {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .title {
    margin: 0;
    font-size: 16px;
    font-weight: 500;
    line-height: 24px;
  }

  .intro {
    margin: 0;
    font-size: 14px;
    line-height: 22px;
    color: var(--dsw-alias-label-tertiary);
  }

  .intro code,
  .empty code {
    font-family: var(--dsh-font-family-code);
    font-size: 12px;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .group-head {
    margin: 0;
    font-size: 12px;
    font-weight: 500;
    color: var(--dsw-alias-label-tertiary);
  }

  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border: 0.5px solid var(--dsw-alias-settings-card-stroke);
    border-radius: var(--dsw-radius-xl);
    background: var(--dsw-alias-settings-card-fill);
  }

  .row-main {
    display: flex;
    flex: 1;
    min-width: 0;
    flex-direction: column;
    gap: 4px;
  }

  .row-identity {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .row-name {
    overflow: hidden;
    font-size: 14px;
    font-weight: 600;
    line-height: 1.4;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row-desc {
    color: var(--dsw-alias-label-secondary);
    font-size: 13px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .row-note {
    color: var(--dsw-alias-label-tertiary);
    font-size: 12px;
    line-height: 1.5;
  }

  .row-actions {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    gap: 10px;
    color: var(--dsw-alias-label-tertiary);
  }

  .link {
    padding: 4px 6px;
    border: 0;
    border-radius: var(--dsw-radius-sm);
    background: none;
    font: inherit;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  .link:disabled {
    cursor: default;
    opacity: 0.6;
  }

  @media (hover: hover) {
    .link:hover:not(:disabled) {
      color: var(--dsw-alias-label-primary);
    }
  }

  .empty,
  .note {
    margin: 0;
    color: var(--dsw-alias-label-tertiary);
    font-size: 13px;
    line-height: 20px;
  }

  .error {
    margin: 0;
    color: var(--dsw-alias-label-primary);
    font-size: 13px;
    line-height: 20px;
  }

  .body {
    margin: 0;
    max-height: 60vh;
    overflow: auto;
    font-family: var(--dsh-font-family-code);
    font-size: 12px;
    line-height: 1.6;
    white-space: pre-wrap;
  }
</style>

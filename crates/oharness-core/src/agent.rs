//! agent 循环。
//!
//! 一轮 = 一次用户输入；一步 = 一次模型请求加它触发的工具调用。
//! 每产生一条消息立即追加到事件日志，崩溃后可从日志恢复。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::RwLock;

use serde_json::Value;

use crate::compaction;
use crate::event::CompactionDetails;
use crate::event::ContentBlock;
use crate::event::Message;
use crate::event::NewSession;
use crate::event::SessionEntry;
use crate::event::SessionLog;
use crate::event::StepTiming;
use crate::event::Usage;
use crate::event::now_millis;
use crate::llm::{self, ProviderConfig};
use crate::model::Binding;
use crate::policy::Policy;
use crate::prompt::{PromptConfig, build_sections, render_sections};
use crate::sessions;
use crate::tool::ToolRegistry;
use crate::tools::assemble_tools;
use crate::tools::render_tools;
use crate::turn_event::TurnEvent;

/// agent 运行配置。
pub struct AgentConfig {
    /// 初始 provider 连接配置。
    pub provider: ProviderConfig,
    /// 初始思考档。
    pub thinking_level: String,
    /// 工作目录，工具在此目录执行。
    pub cwd: PathBuf,
    /// 会话日志目录。
    pub session_dir: PathBuf,
    /// 系统提示词配置。
    pub prompt: PromptConfig,
    /// 工具审批规则。
    pub policy: Policy,
    /// 规则对应的策略名；会话内切换以它为准。
    pub policy_name: String,
    /// 预设 id。
    pub preset: String,
    /// 预设允许的工具名；空表示只挂四个内置工具。
    pub tools: Vec<String>,
    /// 预设追加的系统提示词段；空表示不追加。
    pub preset_section: String,
    /// 预设挂的 MCP 工具（建会话时探测并冻结）。
    pub mcp_tools: Vec<crate::capabilities::mcp::ToolSchema>,
    /// 用户根目录（`~/.oharness`），技能与预设从这里读。
    pub home: PathBuf,
    /// 上下文压缩参数。
    pub compaction: crate::config::Compaction,
}

/// 会话当前使用的 provider 与思考档；切换只改这里，从下一次请求生效。
#[derive(Clone)]
pub struct Runtime {
    /// 当前模型连接配置（含 provider_id 与模型 id）。
    pub provider: ProviderConfig,
    /// 当前思考档。
    pub thinking_level: String,
    /// 当前审批规则；工具调用按它逐次判定，不缓存注册表。
    pub policy: Policy,
    /// 规则对应的策略名，用于事件与接口；命令行自定义规则为 `custom`。
    pub policy_name: String,
    /// 预设 id。
    pub preset: String,
    /// 预设允许的工具名；空表示四个内置工具。
    pub tools: Vec<String>,
    /// 预设追加的提示词段。
    pub preset_section: String,
}

impl Runtime {
    /// 对外暴露的绑定三元组。
    pub fn binding(&self) -> Binding {
        Binding {
            provider: self.provider.provider_id.clone(),
            model: self.provider.model.clone(),
            thinking_level: self.thinking_level.clone(),
        }
    }
}

/// 单步用量。
pub struct StepUsage {
    /// 发生时间，epoch 毫秒。
    pub ts_millis: u64,
    /// 未命中 token。
    pub input_miss: u64,
    /// 命中 token。
    pub input_hit: u64,
    /// 输出 token。
    pub output: u64,
    /// 该步使用的模型。
    pub model: String,
    /// 各部分的字符数：system、tools、history、tool_outputs、user。
    pub composition_chars: [usize; 5],
}

/// 一轮的统计。
pub struct TurnSummary {
    /// 步数。
    pub steps: usize,
    /// 本轮累计用量。
    pub usage: Usage,
    /// 最终回复文本。仅在没有工具调用时产生。
    pub reply: String,
    /// 逐步用量，用于逐轮记账。
    pub step_details: Vec<StepUsage>,
    /// 本轮各步「发起请求 → 流结束」的墙钟时间之和（ms）。
    pub llm_millis: u64,
    /// 本轮工具执行时间之和（ms）。
    pub tool_millis: u64,
    /// 本轮各步首 token 延迟之和（ms）。
    pub ttft_millis: u64,
    /// 记录了首 token 延迟的步数。
    pub ttft_steps: usize,
    /// 解码耗时之和（ms，只在有首 token 的步上累计）。
    pub decode_millis: u64,
    /// 同一批步的提供方输出 token。
    pub decode_tokens: u64,
}

/// agent 实例。
pub struct Agent {
    config: AgentConfig,
    log: SessionLog,
    entries: Vec<SessionEntry>,
    /// 当前绑定，与 HTTP 切换接口共享。
    runtime: Arc<RwLock<Runtime>>,
}

impl Agent {
    /// 新建会话。
    pub fn create(config: AgentConfig) -> Result<Self, String> {
        let header = NewSession {
            cwd: config.cwd.to_string_lossy().to_string(),
            workspace: sessions::workspace_key(&config.cwd),
            provider: config.provider.provider_id.clone(),
            model: config.provider.model.clone(),
            reasoning_effort: config.thinking_level.clone(),
        };
        let (log, header) = SessionLog::create(&config.session_dir, &header)?;
        let runtime = Arc::new(RwLock::new(Runtime {
            provider: config.provider.clone(),
            thinking_level: config.thinking_level.clone(),
            policy: config.policy.clone(),
            policy_name: config.policy_name.clone(),
            preset: config.preset.clone(),
            tools: config.tools.clone(),
            preset_section: config.preset_section.clone(),
        }));
        Ok(Self {
            config,
            log,
            entries: vec![header],
            runtime,
        })
    }

    /// 从已有日志恢复会话。
    pub fn resume(config: AgentConfig, path: &Path) -> Result<Self, String> {
        let entries = SessionLog::read(path)?;
        let log = SessionLog::open(path);
        let runtime = Arc::new(RwLock::new(Runtime {
            provider: config.provider.clone(),
            thinking_level: config.thinking_level.clone(),
            policy: config.policy.clone(),
            policy_name: config.policy_name.clone(),
            preset: config.preset.clone(),
            tools: config.tools.clone(),
            preset_section: config.preset_section.clone(),
        }));
        Ok(Self {
            config,
            log,
            entries,
            runtime,
        })
    }

    /// 把当前绑定与切换接口共享。
    pub fn runtime(&self) -> Arc<RwLock<Runtime>> {
        Arc::clone(&self.runtime)
    }

    /// 当前绑定的快照。
    pub fn snapshot(&self) -> Runtime {
        match self.runtime.read() {
            Ok(runtime) => runtime.clone(),
            Err(error) => error.into_inner().clone(),
        }
    }

    /// 当前配置（工作目录、会话目录等只读快照）。
    pub fn config(&self) -> &AgentConfig {
        &self.config
    }

    /// 当前绑定三元组。
    pub fn binding(&self) -> Binding {
        self.snapshot().binding()
    }

    /// 切换审批策略；与当前相同时不写事件。
    pub fn set_policy(&self, choice: crate::config::Policy) -> Result<String, String> {
        let mut runtime = self
            .runtime
            .write()
            .map_err(|_| "会话绑定锁不可用".to_string())?;
        if runtime.policy_name == choice.name() {
            return Ok(runtime.policy_name.clone());
        }
        self.log.append(&SessionEntry::PolicyChange {
            timestamp: now_millis(),
            policy: choice.name().to_string(),
        })?;
        runtime.policy = Policy::for_choice(&choice);
        runtime.policy_name = choice.name().to_string();
        Ok(runtime.policy_name.clone())
    }

    /// 切换预设；与当前相同时不写事件。
    ///
    /// 快照（工具名与提示词段）一并写进事件，之后改预设文件不会影响已开的会话。
    /// @param preset 预设 id。
    /// @param tools 该预设允许的工具名。
    /// @param section 该预设追加的提示词段。
    pub fn set_preset(
        &self,
        preset: &str,
        tools: &[String],
        section: &str,
    ) -> Result<String, String> {
        let mut runtime = self
            .runtime
            .write()
            .map_err(|_| "会话绑定锁不可用".to_string())?;
        if runtime.preset == preset {
            return Ok(runtime.preset.clone());
        }
        self.log.append(&SessionEntry::PresetChange {
            timestamp: now_millis(),
            preset: preset.to_string(),
            tools: tools.to_vec(),
            prompt_section: section.to_string(),
            mcp_tools: Vec::new(),
        })?;
        runtime.preset = preset.to_string();
        runtime.tools = tools.to_vec();
        runtime.preset_section = section.to_string();
        Ok(runtime.preset.clone())
    }

    /// 切换模型；同模型重复调用不写事件。
    pub fn set_model(&self, provider: ProviderConfig) -> Result<Binding, String> {
        let mut runtime = self
            .runtime
            .write()
            .map_err(|_| "会话绑定锁不可用".to_string())?;
        let changed = runtime.provider.provider_id != provider.provider_id
            || runtime.provider.model != provider.model;
        if changed {
            self.log.append(&SessionEntry::ModelChange {
                timestamp: now_millis(),
                provider: provider.provider_id.clone(),
                model_id: provider.model.clone(),
            })?;
        }
        runtime.provider = provider;
        Ok(runtime.binding())
    }

    /// 切换思考档；同档重复调用不写事件。
    pub fn set_thinking_level(&self, provider: ProviderConfig) -> Result<Binding, String> {
        let mut runtime = self
            .runtime
            .write()
            .map_err(|_| "会话绑定锁不可用".to_string())?;
        let level = provider.reasoning_effort.clone();
        if runtime.thinking_level != level {
            self.log.append(&SessionEntry::ThinkingLevelChange {
                timestamp: now_millis(),
                level: level.clone(),
            })?;
        }
        runtime.provider = provider;
        runtime.thinking_level = level;
        Ok(runtime.binding())
    }

    /// 日志路径。
    pub fn log_path(&self) -> &Path {
        self.log.path()
    }

    /// 当前历史消息条数。
    pub fn message_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| matches!(entry, SessionEntry::Message { .. }))
            .count()
    }

    /// 执行一轮对话。`on_event` 收到正文、思考与工具执行的增量；
    /// `cancelled` 为真时在步边界与工具执行前立即返回 `llm::CANCELLED`。
    pub fn run_turn(
        &mut self,
        input: &str,
        cancelled: &dyn Fn() -> bool,
        on_event: &mut dyn FnMut(TurnEvent<'_>),
    ) -> Result<TurnSummary, String> {
        self.push(Message::User {
            content: vec![ContentBlock::Text {
                text: input.to_string(),
            }],
        })?;

        let mut total = Usage::default();
        let mut step_details: Vec<StepUsage> = Vec::new();
        // 耗时五项：模型请求墙钟、工具执行、首 token 延迟及其步数、解码耗时与 token，
        // 定义与 dsh `session-stats` 的 `sessionStats` 投影逐字对齐。
        let mut llm_millis = 0u64;
        let mut tool_millis = 0u64;
        let mut ttft_millis = 0u64;
        let mut ttft_steps = 0usize;
        let mut decode_millis = 0u64;
        let mut decode_tokens = 0u64;

        // 阈值预检：只在开关打开时按估算量主动压缩，默认关闭。
        if self.config.compaction.enabled {
            let window = self.snapshot().provider.context_window;
            if compaction::context_tokens(&self.entries) > self.config.compaction.threshold(window)
            {
                let _ = self.compact(None, cancelled);
            }
        }

        // 不设步数上限：交互式会话由人随时打断，循环开销按请求计费。
        #[allow(clippy::infinite_loop)]
        let mut step = 0usize;
        // 溢出兜底只做一次：压缩无效就如实报错，不反复烧钱。
        let mut overflow_retried = false;
        loop {
            if cancelled() {
                return Err(llm::CANCELLED.to_string());
            }
            step += 1;
            // 每一步都重新读绑定：中途切模型 / 改思考档从下一步生效。
            let runtime = self.snapshot();
            let provider = &runtime.provider;
            let system_prompt = render_sections(&system_sections(&self.config, &runtime));
            let tool_names = tool_names_for(&runtime.tools);
            let messages = llm::build_messages_for(&self.entries, &system_prompt, &provider.compat);
            let extra = mcp_definitions(&self.config.mcp_tools);
            let tools = render_tools(
                &assemble_tools(&tool_names, &extra),
                provider.compat.supports_strict_mode(),
            );
            let step_start = now_millis().parse::<u64>().unwrap_or(0);
            // 首个过程事件即首个非空增量到达时刻。
            let mut first_token: Option<u64> = None;
            let mut sink = |event: TurnEvent<'_>| {
                if first_token.is_none() {
                    first_token = now_millis().parse::<u64>().ok();
                }
                on_event(event);
            };
            let completion =
                match llm::stream_completion(provider, &messages, &tools, cancelled, &mut sink) {
                    Ok(value) => value,
                    // 供应商报上下文溢出：无论开关如何都兜底压一次，再重试同一步。
                    Err(error)
                        if compaction::is_overflow(&error) && !overflow_retried && !cancelled() =>
                    {
                        overflow_retried = true;
                        self.compact(None, cancelled)?;
                        step -= 1;
                        continue;
                    }
                    Err(error) => return Err(error),
                };
            let completed = now_millis().parse::<u64>().unwrap_or(step_start);
            llm_millis += completed.saturating_sub(step_start);
            if let Some(first) = first_token {
                ttft_millis += first.saturating_sub(step_start);
                ttft_steps += 1;
                decode_millis += completed.saturating_sub(first);
                decode_tokens += completion.usage.output;
            }
            accumulate(&mut total, &completion.usage);
            let composition_chars = self.breakdown(&system_prompt, &tools);
            step_details.push(StepUsage {
                ts_millis: now_millis().parse().unwrap_or(0),
                input_miss: completion.usage.input,
                input_hit: completion.usage.cache_read,
                output: completion.usage.output,
                model: provider.model.clone(),
                composition_chars,
            });

            self.push(Message::Assistant {
                content: completion.content.clone(),
                provider: provider.provider_id.clone(),
                model: provider.model.clone(),
                usage: completion.usage.clone(),
                stop_reason: completion.stop_reason.clone(),
                thinking_level: Some(runtime.thinking_level.clone()),
                timing: Some(StepTiming {
                    start: step_start,
                    completed,
                    first_token,
                }),
                composition: Some(composition_chars),
            })?;

            let calls = tool_calls(&completion.content);
            if calls.is_empty() {
                return Ok(TurnSummary {
                    steps: step,
                    usage: total,
                    reply: text_of(&completion.content),
                    step_details,
                    llm_millis,
                    tool_millis,
                    ttft_millis,
                    ttft_steps,
                    decode_millis,
                    decode_tokens,
                });
            }

            for (id, name, arguments) in calls {
                // 中断后不再执行新工具：避免用户已点停止、沙箱还在改文件。
                if cancelled() {
                    return Err(llm::CANCELLED.to_string());
                }
                // 参数是 JSON 值，事件里给原始文本，前端按工具名自行取字段。
                let arguments_text = arguments.to_string();
                let call_time = now_millis().parse::<u64>().ok();
                on_event(TurnEvent::ToolStart {
                    id: &id,
                    name: &name,
                    arguments: &arguments_text,
                });
                let outcome = ToolRegistry::for_preset(
                    runtime.policy.clone(),
                    &tool_names,
                    &self.config.home,
                    &self.config.mcp_tools,
                )
                .execute(&name, &arguments, &self.config.cwd);
                let tool_end = now_millis().parse::<u64>().ok();
                if let (Some(start), Some(end)) = (call_time, tool_end) {
                    tool_millis += end.saturating_sub(start);
                }
                on_event(TurnEvent::ToolEnd {
                    id: &id,
                    name: &name,
                    is_error: outcome.is_error,
                    output: &outcome.content,
                });
                self.push(Message::ToolResult {
                    tool_call_id: id,
                    tool_name: name,
                    content: vec![ContentBlock::Text {
                        text: outcome.content,
                    }],
                    is_error: outcome.is_error,
                    call_time,
                })?;
            }
        }
    }

    /// 执行一次压缩并把结果写成事件。
    ///
    /// 失败时不写事件（宁可不压缩，也不留一条坏记录）。
    /// @param focus 用户希望重点保留的内容；没有时按默认格式。
    pub fn compact(
        &mut self,
        focus: Option<&str>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<compaction::Outcome, String> {
        let runtime = self.snapshot();
        let provider = runtime.provider.clone();
        let system_prompt = render_sections(&system_sections(&self.config, &runtime));
        let tool_names = tool_names_for(&runtime.tools);
        let extra = mcp_definitions(&self.config.mcp_tools);
        let tools = render_tools(
            &assemble_tools(&tool_names, &extra),
            provider.compat.supports_strict_mode(),
        );
        let outcome = compaction::compact(
            &self.entries,
            &self.config.compaction,
            &provider,
            &system_prompt,
            &tools,
            focus,
            cancelled,
        )
        .map_err(|failure| failure.message().to_string())?;
        let entry = SessionEntry::Compaction {
            timestamp: now_millis(),
            summary: outcome.summary.clone(),
            keep_from: outcome.plan.keep_from,
            shadowed: crate::event::ShadowedRange {
                from: outcome.plan.shadowed.0,
                to: outcome.plan.shadowed.1,
            },
            tokens_before: outcome.plan.tokens_before,
            tokens_after: outcome.plan.tokens_after,
            provider: provider.provider_id.clone(),
            model: provider.model.clone(),
            usage: outcome.usage.clone(),
            cache: outcome.cache.as_str().to_string(),
            details: CompactionDetails {
                read_files: outcome.details.read_files.clone(),
                modified_files: outcome.details.modified_files.clone(),
            },
        };
        self.log.append(&entry)?;
        self.entries.push(entry);
        Ok(outcome)
    }

    /// 追加一条指令结果事件。只进日志与回放，不进模型请求。
    pub fn record_command(
        &self,
        name: &str,
        input: &str,
        status: &str,
        text: &str,
    ) -> Result<(), String> {
        self.log.append(&SessionEntry::Command {
            timestamp: now_millis(),
            name: name.to_string(),
            input: input.to_string(),
            status: status.to_string(),
            text: text.to_string(),
        })
    }

    /// 统计各部分字符数，供 token 分摊使用。
    fn breakdown(&self, system_prompt: &str, tools: &Value) -> [usize; 5] {
        let tools_chars = serde_json::to_string(tools)
            .map(|text| text.len())
            .unwrap_or(0);
        let mut history = 0usize;
        let mut tool_outputs = 0usize;
        let mut user = 0usize;
        for entry in &self.entries {
            let SessionEntry::Message { message, .. } = entry else {
                continue;
            };
            match message {
                Message::User { content } => user += text_len(content),
                Message::Assistant { content, .. } => history += text_len(content),
                Message::ToolResult { content, .. } => tool_outputs += text_len(content),
            }
        }
        [
            system_prompt.len(),
            tools_chars,
            history,
            tool_outputs,
            user,
        ]
    }

    /// 追加一条消息事件。
    fn push(&mut self, message: Message) -> Result<(), String> {
        let entry = SessionEntry::Message {
            timestamp: now_millis(),
            message,
        };
        self.log.append(&entry)?;
        self.entries.push(entry);
        Ok(())
    }
}

/// 内容块文本总长度。
fn text_len(content: &[ContentBlock]) -> usize {
    content
        .iter()
        .map(|block| match block {
            ContentBlock::Text { text } => text.len(),
            ContentBlock::Thinking { thinking } => thinking.len(),
            ContentBlock::ToolCall { arguments, .. } => arguments.to_string().len(),
        })
        .sum()
}

/// 累加用量。
fn accumulate(total: &mut Usage, usage: &Usage) {
    total.input += usage.input;
    total.output += usage.output;
    total.cache_read += usage.cache_read;
    total.cache_write += usage.cache_write;
}

/// 提取工具调用三元组。
fn tool_calls(content: &[ContentBlock]) -> Vec<(String, String, Value)> {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolCall {
                id,
                name,
                arguments,
            } => Some((id.clone(), name.clone(), arguments.clone())),
            _ => None,
        })
        .collect()
}

/// 拼接文本块。
fn text_of(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<&str>>()
        .join("")
}

/// 从日志推导当前绑定：最后一次 `model_change` / `thinking_level_change` 优先，
/// 其次会话头，都没有时返回 `None`。
/// 从日志里取最后一条审批策略变更。
pub fn policy_from(entries: &[SessionEntry]) -> Option<crate::config::Policy> {
    entries.iter().rev().find_map(|entry| match entry {
        SessionEntry::PolicyChange { policy, .. } => crate::config::Policy::by_name(policy),
        _ => None,
    })
}

/// 本次请求的系统提示词分段：预设段非空时追加在规则之后。
fn system_sections(config: &AgentConfig, runtime: &Runtime) -> crate::prompt::PromptSections {
    let mut sections = build_sections(&config.prompt);
    if !runtime.preset_section.is_empty() {
        sections.push((
            crate::prompt::sections::PRESET.to_string(),
            runtime.preset_section.clone(),
        ));
    }
    sections
}

/// 把冻结的 MCP 工具快照转成请求体里的工具定义，按名字排序保证前缀稳定。
fn mcp_definitions(
    schemas: &[crate::capabilities::mcp::ToolSchema],
) -> Vec<crate::tools::ToolDefinition> {
    let mut tools: Vec<crate::tools::ToolDefinition> = schemas
        .iter()
        .map(|item| crate::tools::ToolDefinition {
            name: item.name.clone(),
            description: item.description.clone(),
            parameters: item.schema.clone(),
        })
        .collect();
    tools.sort_by(|left, right| left.name.cmp(&right.name));
    tools
}

/// 本次请求要挂的工具名。快照为空时退回四个内置工具，保证 parity 基线不变。
fn tool_names_for(tools: &[String]) -> Vec<&'static str> {
    match tools.is_empty() {
        true => vec!["read", "bash", "edit", "write"],
        false => crate::tools::ORDER
            .into_iter()
            .filter(|name| tools.iter().any(|item| item == name))
            .collect(),
    }
}

/// 最近的预设事件。
pub fn preset_from(
    entries: &[SessionEntry],
) -> Option<(
    String,
    Vec<String>,
    String,
    Vec<crate::capabilities::mcp::ToolSchema>,
)> {
    entries.iter().rev().find_map(|entry| match entry {
        SessionEntry::PresetChange {
            preset,
            tools,
            prompt_section,
            mcp_tools,
            ..
        } => Some((
            preset.clone(),
            tools.clone(),
            prompt_section.clone(),
            mcp_tools.clone(),
        )),
        _ => None,
    })
}

pub fn binding_from(entries: &[SessionEntry]) -> Option<Binding> {
    let mut binding: Option<Binding> = None;
    for entry in entries {
        match entry {
            SessionEntry::Session {
                provider,
                model,
                reasoning_effort,
                ..
            } if !provider.is_empty() && !model.is_empty() => {
                let level = match reasoning_effort.trim().is_empty() {
                    true => crate::model::default_thinking_level(),
                    false => reasoning_effort.clone(),
                };
                binding = Some(Binding {
                    provider: provider.clone(),
                    model: model.clone(),
                    thinking_level: level,
                });
            }
            SessionEntry::ModelChange {
                provider, model_id, ..
            } => {
                let level = binding
                    .as_ref()
                    .map(|current| current.thinking_level.clone())
                    .unwrap_or_else(crate::model::default_thinking_level);
                binding = Some(Binding {
                    provider: provider.clone(),
                    model: model_id.clone(),
                    thinking_level: level,
                });
            }
            SessionEntry::PresetChange { .. } => {}
            SessionEntry::ThinkingLevelChange { level, .. } => {
                if let Some(current) = binding.as_mut() {
                    current.thinking_level = level.clone();
                }
            }
            SessionEntry::Message { .. } => {}
            SessionEntry::PolicyChange { .. } => {}
            SessionEntry::Command { .. } => {}
            SessionEntry::Compaction { .. } => {}
            SessionEntry::Session { .. } => {}
        }
    }
    binding
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 工具调用提取必须保持顺序。
    #[test]
    fn tool_calls_are_extracted() {
        let content = vec![
            ContentBlock::Text {
                text: "先看看".to_string(),
            },
            ContentBlock::ToolCall {
                id: "c1".to_string(),
                name: "bash".to_string(),
                arguments: json!({"command":"ls"}),
            },
        ];
        let calls = tool_calls(&content);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "bash");
    }

    /// 文本拼接不插入分隔符。
    #[test]
    fn text_is_concatenated() {
        let content = vec![
            ContentBlock::Text {
                text: "a".to_string(),
            },
            ContentBlock::Text {
                text: "b".to_string(),
            },
        ];
        assert_eq!(text_of(&content), "ab");
    }
}

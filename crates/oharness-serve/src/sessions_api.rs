//! 会话管理：多会话运行时、模型/思考档切换、列表与历史。
//!
//! 会话正文是 JSONL 事件日志；索引是派生数据，抢不到 `.nodb` 锁时降级为目录扫描。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use serde_json::{Value, json};

use oharness_core::agent::{Agent, AgentConfig, Runtime, binding_from, preset_from};
use oharness_core::capabilities::presets;
use oharness_core::config::Config;
use oharness_core::config::Policy as PolicyChoice;
use oharness_core::event::{ContentBlock, Message, SessionEntry, SessionLog, StepTiming};
use oharness_core::llm::ProviderConfig;
use oharness_core::model::{self, Binding, ModelBinding};
use oharness_core::policy::Policy;
use oharness_core::prompt::{DocsPaths, PromptConfig};
use oharness_core::session_index::{self, Index};
use oharness_core::session_meta::{self, SessionMeta};
use oharness_core::sessions;
use oharness_core::turn_event::TurnEvent;
use oharness_cost::ledger::attribute;
use oharness_cost::price::PricingTable;
use oharness_cost::quote::{TurnQuote, default_pricing_path, quote_turn};

/// 一轮对外的汇总。
/// 一轮对外的汇总。
pub struct TurnOutcome {
    /// 步数。
    pub steps: usize,
    /// 本轮费用（元）。
    pub turn_total: f64,
    /// 会话累计费用（元）。
    pub session_total: f64,
    /// 本轮缓存命中率，0~1。
    pub cache_hit_rate: f64,
    /// 本轮输入 token 总数（未命中 + 命中）。
    pub input_tokens: u64,
    /// 本轮命中缓存的输入 token。
    pub cached_tokens: u64,
    /// 本轮输出 token。
    pub output_tokens: u64,
    /// 本轮模型请求墙钟时间（ms）。
    pub llm_millis: u64,
    /// 本轮工具执行时间（ms）。
    pub tool_millis: u64,
    /// 本轮首 token 延迟之和（ms）。
    pub ttft_millis: u64,
    /// 记录了首 token 延迟的步数。
    pub ttft_steps: usize,
    /// 本轮解码耗时之和（ms）。
    pub decode_millis: u64,
    /// 同一批步的提供方输出 token。
    pub decode_tokens: u64,
    /// 最后一步的上下文构成；没有用量时为 None。
    pub context: Option<ContextUsage>,
}

/// 上下文的构成读数：总量取最后一步的提示词 token（provider 给的准确值），
/// 三段按该步的字符占比分摊（`ledger::attribute` 的同一套规则）。
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextUsage {
    /// 已用上下文（提示词 token）。
    pub used: u64,
    /// 系统提示词。
    pub system: u64,
    /// 工具定义。
    pub tools: u64,
    /// 对话消息（历史 + 工具结果 + 用户输入）。
    pub messages: u64,
}

impl ContextUsage {
    /// 从一步的用量与字符构成算出三段读数。
    /// @param prompt_tokens 该步的提示词 token（未命中 + 命中）。
    /// @param composition 该步的字符构成：system、tools、history、tool_outputs、user。
    pub fn split(prompt_tokens: u64, composition: [usize; 5]) -> Self {
        let parts = attribute(
            prompt_tokens,
            composition[0],
            composition[1],
            composition[2],
            composition[3],
            composition[4],
        );
        ContextUsage {
            used: prompt_tokens,
            system: parts.system,
            tools: parts.tools,
            messages: parts.history + parts.tool_outputs + parts.user,
        }
    }
}

/// 一个已在内存里的会话。
struct State {
    /// 当前绑定，供切换接口直接读写（不阻塞正在跑的轮次）。
    runtime: Arc<RwLock<Runtime>>,
    /// 日志句柄，用于追加切换事件。
    log: SessionLog,
    /// agent 本体，同一会话的轮次在此串行。
    turn: Mutex<Agent>,
    /// 本进程内累计费用。
    total: Mutex<f64>,
}

/// 会话注册表。
pub struct Sessions {
    /// 会话根目录。
    root: PathBuf,
    /// 索引；打开失败时为 `None`（降级为目录扫描）。
    index: Mutex<Option<Index>>,
    /// 已加载的会话。
    states: Mutex<HashMap<String, Arc<State>>>,
}

/// 进程内唯一的注册表。
static SESSIONS: OnceLock<Sessions> = OnceLock::new();

/// 中断纪数：每轮开始时记下当时的值，用户点停止就自增；
/// 正在跑的轮次发现值变了就停。用纪数而不是布尔量，是为了避免上一轮遗留的中断
/// 误伤下一轮，也不需要为每个会话维护一份状态。
static CANCEL_EPOCH: AtomicU64 = AtomicU64::new(0);

/// 是否已有一次压缩在跑；重复请求直接拒，而不是排队再压一次。
static COMPACTING: AtomicBool = AtomicBool::new(false);

/// 压缩锁的释放守卫，出入路径都靠它复位。
struct CompactingGuard;

impl Drop for CompactingGuard {
    fn drop(&mut self) {
        COMPACTING.store(false, Ordering::SeqCst);
    }
}

/// 请求中断当前正在跑的轮次；它会在下一个步边界或下一段流停下。
pub fn cancel_turn() {
    CANCEL_EPOCH.fetch_add(1, Ordering::SeqCst);
}

/// 取全局注册表；首次调用时准备目录、索引并做一次增量对齐。
pub fn global() -> Result<&'static Sessions, String> {
    if let Some(existing) = SESSIONS.get() {
        return Ok(existing);
    }
    let config = Config::load()?;
    let root = config.paths.sessions_dir();
    let cwd = std::env::current_dir().map_err(|error| format!("取当前目录失败：{error}"))?;
    sessions::prepare(&root, &cwd)?;
    let index = match Index::open(&root) {
        Ok(index) => {
            if let Err(error) = index.reconcile(&root) {
                eprintln!("会话索引对齐失败：{error}");
            }
            Some(index)
        }
        Err(error) => {
            eprintln!("会话索引不可用，降级为目录扫描：{error}");
            None
        }
    };
    Ok(SESSIONS.get_or_init(|| Sessions {
        root,
        index: Mutex::new(index),
        states: Mutex::new(HashMap::new()),
    }))
}

/// 会话的预设快照：工具白名单 + 提示词段。
struct PresetSetup {
    /// 智能体 id。
    id: String,
    /// 智能体指定的模型：`provider/model` 或 `provider/model#level`；`None` 跟随会话。
    model: Option<String>,
    /// 允许的工具名。
    tools: Vec<String>,
    /// 追加的提示词段。
    section: String,
    /// 冻结的 MCP 工具。
    mcp_tools: Vec<oharness_core::capabilities::mcp::ToolSchema>,
}

impl Sessions {
    /// 会话根目录。
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 新建会话，返回摘要。
    pub fn create(
        &self,
        provider: Option<&str>,
        model: Option<&str>,
        cwd: Option<&str>,
        thinking_level: Option<&str>,
        preset: Option<&str>,
    ) -> Result<Value, String> {
        let config = Config::load()?;
        // 目录权限是全局的：会话不再单独持有策略。
        let choice = config.agent.policy;
        let cwd = match cwd {
            Some(value) if !value.trim().is_empty() => PathBuf::from(value),
            _ => std::env::current_dir().map_err(|error| format!("取当前目录失败：{error}"))?,
        };
        if !cwd.is_dir() {
            return Err(format!("工作目录不存在：{}", cwd.display()));
        }
        // 界面给了思考档就用它（在阶梯内即可，具体模型不支持时由 `fit_level` 夹取），
        // 否则用环境变量 / 内置默认。
        let level = match thinking_level {
            Some(level) if model::is_effort_level(level) => level.trim().to_string(),
            _ => default_level(),
        };
        let mut binding = match (provider, model) {
            (Some(provider), Some(model)) => Binding {
                provider: provider.to_string(),
                model: model.to_string(),
                thinking_level: level.clone(),
            },
            (Some(provider), None) => {
                let table = model::provider_table(&config)?;
                let provider_entry = table
                    .get(provider)
                    .ok_or_else(|| format!("未知供应商 {provider}"))?;
                let first = provider_entry
                    .models
                    .first()
                    .ok_or_else(|| format!("供应商 {provider} 没有模型"))?;
                Binding {
                    provider: provider.to_string(),
                    model: first.id.clone(),
                    thinking_level: level.clone(),
                }
            }
            _ => default_binding(&config)?,
        };
        // 供应商 / 模型走默认路径时也要带上界面选的思考档。
        binding.thinking_level = level;

        let session_dir = sessions::prepare(&self.root, &cwd)?;
        let preset = self.preset_setup(preset, &cwd)?;
        // 智能体指定了 model 就覆盖会话绑定；`default` 与缺省都跟随用户选择。
        if let Some(model) = &preset.model {
            binding = self.binding_for_preset(&config, model, &binding)?;
        }
        let agent_config =
            self.agent_config(&config, &binding, choice, &preset, &cwd, &session_dir)?;
        let agent = Agent::create(agent_config)?;
        // 预设快照落进日志：之后改预设文件不影响已开的会话。
        let path = agent.log_path().to_path_buf();
        let log = SessionLog::open(&path);
        log.append(&SessionEntry::PresetChange {
            timestamp: oharness_core::event::now_millis(),
            preset: preset.id.clone(),
            tools: preset.tools.clone(),
            prompt_section: preset.section.clone(),
            mcp_tools: preset.mcp_tools.clone(),
            model: preset.model.clone().unwrap_or_default(),
        })?;
        self.register(agent, &path);
        self.refresh(&path);
        self.describe(&path)
    }

    /// 列出会话摘要，按 `updatedAt` 倒序。
    pub fn list(&self, workspace: Option<&str>, include_archived: bool) -> Result<Value, String> {
        let items = match self.index.lock() {
            Ok(guard) => match guard.as_ref() {
                Some(index) => index.list(workspace, include_archived)?,
                None => fallback_list(&self.root, workspace, include_archived)?,
            },
            Err(_) => return Err("索引锁不可用".to_string()),
        };
        // 空会话（还没跑过任何一轮）不进列表；按 id 仍可打开。
        let mut kept = Vec::new();
        for item in items {
            if item.message_count == 0 {
                continue;
            }
            // 日志被外部删除后索引会留下幽灵行：这里顺手摘掉。
            if sessions::find_log(&self.root, &item.id)?.is_none() {
                if let Ok(guard) = self.index.lock()
                    && let Some(index) = guard.as_ref()
                {
                    let _ = index.remove(&item.id);
                }
                continue;
            }
            kept.push(item);
        }
        Ok(json!(kept))
    }

    /// 删除一个会话：日志、标题与归档标记一并清掉，索引同步移除。
    pub fn delete(&self, id: &str) -> Result<Value, String> {
        let Some((path, _key, _workspace)) = sessions::find_log(&self.root, id)? else {
            return Err(format!("会话不存在：{id}"));
        };
        if let Ok(guard) = self.index.lock()
            && let Some(index) = guard.as_ref()
        {
            let _ = index.remove(id);
        }
        for path in [
            path.clone(),
            session_meta::title_marker(&path),
            session_meta::archive_marker(&path),
            session_meta::order_marker(&path),
        ] {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(format!("删除 {} 失败：{error}", path.display())),
            }
        }
        Ok(json!({ "deleted": id }))
    }

    /// 增量对齐索引（外部写入日志后调用）。
    pub fn reconcile(&self) -> Result<usize, String> {
        match self.index.lock() {
            Ok(guard) => match guard.as_ref() {
                Some(index) => index.reconcile(&self.root),
                None => Ok(0),
            },
            Err(_) => Err("索引锁不可用".to_string()),
        }
    }

    /// 读取单个会话：摘要 + 历史消息。
    pub fn get(&self, id: &str) -> Result<Value, String> {
        let Some((path, key, workspace_path)) = sessions::find_log(&self.root, id)? else {
            return Err(format!("会话不存在：{id}"));
        };
        let meta = match self.index.lock() {
            Ok(guard) => match guard
                .as_ref()
                .and_then(|index| index.get(id).ok().flatten())
            {
                Some(meta) => meta,
                None => session_meta::scan(&path, &key, &workspace_path)?,
            },
            Err(_) => session_meta::scan(&path, &key, &workspace_path)?,
        };
        let entries = SessionLog::read(&path)?;
        Ok(json!({ "meta": meta, "messages": history(&entries) }))
    }

    /// 改名。
    pub fn rename(&self, id: &str, title: &str) -> Result<Value, String> {
        let meta = match self.index.lock() {
            Ok(guard) => match guard.as_ref() {
                Some(index) => index.rename(id, title)?,
                None => fallback_rename(&self.root, id, title)?,
            },
            Err(_) => return Err("索引锁不可用".to_string()),
        };
        meta.map(|meta| json!(meta))
            .ok_or_else(|| format!("会话不存在：{id}"))
    }

    /// 归档或取消归档。
    pub fn archive(&self, id: &str, archived: bool) -> Result<Value, String> {
        let meta = match self.index.lock() {
            Ok(guard) => match guard.as_ref() {
                Some(index) => index.set_archived(id, archived)?,
                None => fallback_archive(&self.root, id, archived)?,
            },
            Err(_) => return Err("索引锁不可用".to_string()),
        };
        meta.map(|meta| json!(meta))
            .ok_or_else(|| format!("会话不存在：{id}"))
    }

    /// 置顶或取消置顶。
    pub fn set_pin(&self, id: &str, pinned: bool) -> Result<Value, String> {
        let meta = match self.index.lock() {
            Ok(guard) => match guard.as_ref() {
                Some(index) => index.set_pinned(id, pinned)?,
                None => fallback_pin(&self.root, id, pinned)?,
            },
            Err(_) => return Err("索引锁不可用".to_string()),
        };
        meta.map(|meta| json!(meta))
            .ok_or_else(|| format!("会话不存在：{id}"))
    }

    /// 手动排序：按传入的 id 顺序重写序号。
    pub fn reorder(&self, ids: &[String]) -> Result<Value, String> {
        let metas = match self.index.lock() {
            Ok(guard) => match guard.as_ref() {
                Some(index) => index.reorder(ids)?,
                None => fallback_reorder(&self.root, ids)?,
            },
            Err(_) => return Err("索引锁不可用".to_string()),
        };
        Ok(json!(metas))
    }

    /// 手动压缩上下文。
    ///
    /// 结果无论成败都写一条指令事件进日志，回放时能看到压缩发生过。
    /// @param id 会话 id。
    /// @param focus 希望重点保留的内容。
    pub fn compact(&self, id: &str, focus: Option<&str>) -> Result<Value, String> {
        if COMPACTING.swap(true, Ordering::SeqCst) {
            return Err("正在压缩，请稍候".to_string());
        }
        let _guard = CompactingGuard;
        let state = self.ensure(id)?;
        let mut agent = state.turn.lock().map_err(|_| "会话锁不可用".to_string())?;
        let epoch = CANCEL_EPOCH.load(Ordering::SeqCst);
        let cancelled = || CANCEL_EPOCH.load(Ordering::SeqCst) != epoch;
        let outcome = match agent.compact(focus, &cancelled) {
            Ok(outcome) => outcome,
            Err(error) => {
                agent.record_command("compact", focus.unwrap_or_default(), "error", &error)?;
                let path = agent.log_path().to_path_buf();
                drop(agent);
                self.refresh(&path);
                return Err(error);
            }
        };
        let text = format!(
            "上下文已压缩：{} → {} token（缓存 {}）",
            outcome.plan.tokens_before,
            outcome.plan.tokens_after,
            outcome.cache.as_str()
        );
        agent.record_command("compact", focus.unwrap_or_default(), "ok", &text)?;
        let path = agent.log_path().to_path_buf();
        drop(agent);
        self.refresh(&path);
        Ok(json!({
            "text": text,
            "tokensBefore": outcome.plan.tokens_before,
            "tokensAfter": outcome.plan.tokens_after,
            "cache": outcome.cache.as_str(),
            "cacheReason": outcome.cache_reason,
        }))
    }

    /// 切换智能体（预设）；从下一轮生效，工具与提示词段快照写进日志。
    /// @param id 会话 id。
    /// @param preset 目标预设 id。
    pub fn switch_preset(&self, id: &str, preset: &str) -> Result<Value, String> {
        let state = self.ensure(id)?;
        let setup = self.preset_setup(Some(preset), Path::new(""))?;
        if let Some(model) = &setup.model {
            let config = Config::load()?;
            let current = state
                .runtime
                .read()
                .map(|runtime| runtime.binding())
                .unwrap_or_else(|_| Binding {
                    provider: String::new(),
                    model: String::new(),
                    thinking_level: default_level(),
                });
            let binding = self.binding_for_preset(&config, model, &current)?;
            let provider_config = self.provider_config(&config, &binding)?;
            self.apply_model(&state, provider_config)?;
        }
        let agent = state.turn.lock().map_err(|_| "会话锁不可用".to_string())?;
        agent.set_preset(
            &setup.id,
            &setup.tools,
            &setup.section,
            setup.model.as_deref().unwrap_or_default(),
        )?;
        drop(agent);
        let path = state.log.path().to_path_buf();
        self.refresh(&path);
        self.describe(&path)
    }

    /// 切换模型；从下一次请求生效。
    pub fn switch_model(&self, id: &str, provider: &str, model_id: &str) -> Result<Value, String> {
        let state = self.ensure(id)?;
        let config = Config::load()?;
        let level = state
            .runtime
            .read()
            .map(|runtime| runtime.thinking_level.clone())
            .unwrap_or_else(|_| default_level());
        let provider_config = self.provider_config(
            &config,
            &Binding {
                provider: provider.to_string(),
                model: model_id.to_string(),
                thinking_level: level,
            },
        )?;
        // 新模型可能不接受旧档位：把夹取结果写回会话，界面才不会显示成旧档。
        let fitted = provider_config.reasoning_effort.clone();
        let current = state
            .runtime
            .read()
            .map(|runtime| runtime.thinking_level.clone())
            .unwrap_or_default();
        if fitted != current {
            state.log.append(&SessionEntry::ThinkingLevelChange {
                timestamp: oharness_core::event::now_millis(),
                level: fitted.clone(),
            })?;
        }
        self.apply_model(&state, provider_config)
    }

    /// 切换思考档；从下一次请求生效。
    pub fn switch_thinking(&self, id: &str, level: &str) -> Result<Value, String> {
        if !model::is_effort_level(level) {
            return Err(format!(
                "未知思考档 {level}，可选：{}",
                model::EFFORTS.join("、")
            ));
        }
        let state = self.ensure(id)?;
        let config = Config::load()?;
        let binding = state
            .runtime
            .read()
            .map(|runtime| runtime.binding())
            .unwrap_or_else(|_| Binding {
                provider: String::new(),
                model: String::new(),
                thinking_level: level.to_string(),
            });
        let provider_config = self.provider_config(
            &config,
            &Binding {
                thinking_level: level.to_string(),
                ..binding
            },
        )?;
        // 落到模型真正支持的档上，并把夹取结果写进会话，避免界面显示与实际不符。
        let level = provider_config.reasoning_effort.clone();
        let result = self.apply_thinking(&state, provider_config, &level)?;
        let path = state.log.path().to_path_buf();
        self.refresh(&path);
        Ok(result)
    }

    /// 把全局目录权限推到所有已打开的会话（不写会话事件）。
    /// @param choice 新的策略档位。
    pub fn apply_policy(&self, choice: PolicyChoice) -> Result<(), String> {
        let states: Vec<Arc<State>> = match self.states.lock() {
            Ok(guard) => guard.values().map(Arc::clone).collect(),
            Err(_) => return Err("会话注册表不可用".to_string()),
        };
        for state in states {
            let mut runtime = state
                .runtime
                .write()
                .map_err(|_| "会话绑定锁不可用".to_string())?;
            runtime.policy = Policy::for_choice(&choice);
        }
        Ok(())
    }

    /// 跑一轮。`id` 为空时新建一个会话再跑。
    pub fn run(
        &self,
        id: Option<&str>,
        text: &str,
        sink: &mut dyn FnMut(TurnEvent<'_>),
    ) -> Result<TurnOutcome, String> {
        let id = match id {
            Some(value) if !value.trim().is_empty() => value.to_string(),
            _ => {
                let created = self.create(None, None, None, None, None)?;
                created
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            }
        };
        let state = self.ensure(&id)?;
        // 纪数在本轮开始处锁定；之后只要有人点停止，检查就会失败。
        let epoch = CANCEL_EPOCH.load(Ordering::SeqCst);
        let cancelled = || CANCEL_EPOCH.load(Ordering::SeqCst) != epoch;
        let mut agent = state.turn.lock().map_err(|_| "会话锁不可用".to_string())?;
        let expanded = expand_skill(&agent.config().cwd, text);
        let summary = agent.run_turn(&expanded, &cancelled, sink)?;
        let provider = state
            .runtime
            .read()
            .map(|runtime| runtime.provider.provider_id.clone())
            .unwrap_or_else(|_| "deepseek".to_string());
        let quote = price(&provider, &summary.step_details);
        let mut total = state.total.lock().map_err(|_| "费用锁不可用".to_string())?;
        *total += quote.turn_total;
        let session_total = *total;
        let path = state.log.path().to_path_buf();
        drop(agent);
        drop(total);
        self.refresh(&path);

        Ok(TurnOutcome {
            steps: summary.steps,
            turn_total: quote.turn_total,
            session_total,
            cache_hit_rate: quote.cache_hit_rate,
            input_tokens: summary
                .step_details
                .iter()
                .map(|step| step.input_miss + step.input_hit)
                .sum(),
            cached_tokens: summary.step_details.iter().map(|step| step.input_hit).sum(),
            output_tokens: summary.step_details.iter().map(|step| step.output).sum(),
            llm_millis: summary.llm_millis,
            tool_millis: summary.tool_millis,
            ttft_millis: summary.ttft_millis,
            ttft_steps: summary.ttft_steps,
            decode_millis: summary.decode_millis,
            decode_tokens: summary.decode_tokens,
            context: summary.step_details.last().map(|step| {
                ContextUsage::split(step.input_miss + step.input_hit, step.composition_chars)
            }),
        })
    }

    /// 取（或恢复）一个会话。
    fn ensure(&self, id: &str) -> Result<Arc<State>, String> {
        if let Ok(guard) = self.states.lock()
            && let Some(state) = guard.get(id)
        {
            return Ok(Arc::clone(state));
        }
        let Some((path, key, workspace_path)) = sessions::find_log(&self.root, id)? else {
            return Err(format!("会话不存在：{id}"));
        };
        let config = Config::load()?;
        let entries = SessionLog::read(&path)?;
        let binding = binding_from(&entries).unwrap_or(default_binding(&config)?);
        let cwd = session_cwd(&entries, &self.root).unwrap_or_else(|| {
            if workspace_path.is_empty() {
                std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
            } else {
                PathBuf::from(&workspace_path)
            }
        });
        let session_dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| {
            self.root
                .join(if key.is_empty() { "default" } else { &key })
        });
        let choice = config.agent.policy;
        let preset = match preset_from(&entries) {
            Some(snapshot) => PresetSetup {
                id: snapshot.preset,
                model: Some(snapshot.model).filter(|value| !value.is_empty()),
                tools: snapshot.tools,
                section: snapshot.section,
                mcp_tools: snapshot.mcp_tools,
            },
            None => PresetSetup {
                id: String::new(),
                model: None,
                tools: Vec::new(),
                section: String::new(),
                mcp_tools: Vec::new(),
            },
        };
        let agent_config =
            self.agent_config(&config, &binding, choice, &preset, &cwd, &session_dir)?;
        let agent = Agent::resume(agent_config, &path)?;
        Ok(self.register(agent, &path))
    }

    /// 把 agent 放进注册表，返回共享状态。
    fn register(&self, agent: Agent, path: &Path) -> Arc<State> {
        let state = Arc::new(State {
            runtime: agent.runtime(),
            log: SessionLog::open(path),
            turn: Mutex::new(agent),
            total: Mutex::new(0.0),
        });
        if let Some(id) = path.file_stem().and_then(|value| value.to_str())
            && let Ok(mut guard) = self.states.lock()
        {
            guard.insert(id.to_string(), Arc::clone(&state));
        }
        state
    }

    /// 写绑定 + 追加事件（不取轮次锁）。
    fn apply_model(&self, state: &State, provider: ProviderConfig) -> Result<Value, String> {
        let mut runtime = state
            .runtime
            .write()
            .map_err(|_| "会话绑定锁不可用".to_string())?;
        let changed = runtime.provider.provider_id != provider.provider_id
            || runtime.provider.model != provider.model;
        if changed {
            state.log.append(&SessionEntry::ModelChange {
                timestamp: oharness_core::event::now_millis(),
                provider: provider.provider_id.clone(),
                model_id: provider.model.clone(),
            })?;
        }
        runtime.provider = provider;
        let binding = runtime.binding();
        drop(runtime);
        let path = state.log.path().to_path_buf();
        self.refresh(&path);
        Ok(json!(binding))
    }

    /// 写思考档 + 追加事件。
    fn apply_thinking(
        &self,
        state: &State,
        provider: ProviderConfig,
        level: &str,
    ) -> Result<Value, String> {
        let mut runtime = state
            .runtime
            .write()
            .map_err(|_| "会话绑定锁不可用".to_string())?;
        if runtime.thinking_level != level {
            state.log.append(&SessionEntry::ThinkingLevelChange {
                timestamp: oharness_core::event::now_millis(),
                level: level.to_string(),
            })?;
        }
        runtime.provider = provider;
        runtime.thinking_level = level.to_string();
        Ok(json!(runtime.binding()))
    }

    /// 组装 provider 连接配置。
    fn provider_config(
        &self,
        config: &Config,
        binding: &Binding,
    ) -> Result<ProviderConfig, String> {
        let mut resolved = model::resolve(
            config,
            &ModelBinding {
                provider: binding.provider.clone(),
                model: binding.model.clone(),
            },
        )?;
        if resolved.provider.api_key.trim().is_empty()
            && let Ok(key) = std::env::var("OHARNESS_API_KEY")
        {
            resolved.provider.api_key = key;
        }
        let mut provider = ProviderConfig::from_resolved(&resolved, &binding.thinking_level)?;
        // 档位必须落在模型声明的集合里：切模型后旧档可能不被新模型接受。
        provider.reasoning_effort = provider.fit_level(&binding.thinking_level);
        provider.thinking = resolved.model.reasoning && provider.reasoning_effort != "none";
        Ok(provider)
    }

    /// 组装 agent 配置。
    fn agent_config(
        &self,
        config: &Config,
        binding: &Binding,
        choice: PolicyChoice,
        preset: &PresetSetup,
        cwd: &Path,
        session_dir: &Path,
    ) -> Result<AgentConfig, String> {
        let provider = self.provider_config(config, binding)?;
        let policy = Policy::for_choice(&choice);
        let docs_root = config.paths.docs_root.clone();
        Ok(AgentConfig {
            provider,
            thinking_level: binding.thinking_level.clone(),
            cwd: cwd.to_path_buf(),
            session_dir: session_dir.to_path_buf(),
            prompt: PromptConfig {
                cwd: cwd.to_string_lossy().to_string(),
                docs: DocsPaths {
                    readme: join(&docs_root, "README.md"),
                    docs: join(&docs_root, "docs"),
                    examples: join(&docs_root, "examples"),
                },
                model: None,
                include_docs: !docs_root.is_empty(),
            },
            policy,
            preset: preset.id.clone(),
            tools: preset.tools.clone(),
            preset_section: preset.section.clone(),
            mcp_tools: preset.mcp_tools.clone(),
            home: oharness_core::config::home(),
            compaction: config.agent.compaction.clone(),
        })
    }

    /// 解析新建会话要用的预设；未指定时用 `standard`。
    ///
    /// 未知或不可用的预设直接报错，不静默退回——静默会让界面显示与实际不符。
    fn preset_setup(&self, id: Option<&str>, _cwd: &Path) -> Result<PresetSetup, String> {
        let home = oharness_core::config::home();
        // 首次运行（或测试环境的临时根目录）没有预设文件时先物化种子。
        oharness_core::capabilities::builtin::materialize(&home)?;
        let table = presets::load(&home);
        let wanted = match id {
            Some(value) if !value.trim().is_empty() => value.trim().to_string(),
            _ => "standard".to_string(),
        };
        let entry = table
            .get(&wanted)
            .ok_or_else(|| format!("未知预设：{wanted}"))?;
        if let Some(error) = &entry.error {
            return Err(format!("预设不可用（{wanted}）：{error}"));
        }
        let mcp_config = oharness_core::capabilities::mcp::load(&home);
        let mut tools: Vec<String> = Vec::new();
        let mut mcp_tools: Vec<oharness_core::capabilities::mcp::ToolSchema> = Vec::new();
        for name in &entry.tools {
            match name.strip_prefix("mcp:") {
                Some(server) => {
                    let configured = mcp_config.servers.iter().find(|item| item.name == server);
                    let Some(configured) = configured else {
                        return Err(format!("预设 {wanted} 引用了未配置的 MCP 服务器：{server}"));
                    };
                    if !configured.enabled {
                        continue;
                    }
                    let result = oharness_core::capabilities::mcp_client::probe(configured, &home);
                    if !result.ok {
                        // 服务器连不上不阻断建会话：只少这批工具，快照留空。
                        eprintln!("MCP 服务器 {server} 探测失败：{:?}", result.error);
                        continue;
                    }
                    for tool in result.tools {
                        mcp_tools.push(oharness_core::capabilities::mcp::ToolSchema {
                            server: server.to_string(),
                            name: oharness_core::capabilities::mcp::tool_name(server, &tool.name),
                            tool: tool.name,
                            description: tool.description,
                            schema: tool.schema,
                        });
                    }
                }
                None => tools.push(name.clone()),
            }
        }
        mcp_tools.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(PresetSetup {
            id: entry.id.clone(),
            model: entry.model.clone(),
            tools,
            section: entry.prompt_section.clone(),
            mcp_tools,
        })
    }

    /// 重新扫描一份日志并写索引；失败只告警。
    fn refresh(&self, path: &Path) {
        let Some(id) = path.file_stem().and_then(|value| value.to_str()) else {
            return;
        };
        let Ok(Some((_, key, workspace_path))) = sessions::find_log(&self.root, id) else {
            return;
        };
        let Ok(meta) = session_meta::scan(path, &key, &workspace_path) else {
            return;
        };
        if let Ok(guard) = self.index.lock()
            && let Some(index) = guard.as_ref()
            && let Err(error) = index.upsert(&meta)
        {
            eprintln!("会话索引更新失败：{error}");
        }
    }

    /// 把智能体的 `provider/model[#level]` 解析成绑定；`default` 或空表示跟随当前。
    /// @param config 当前配置。
    /// @param model 智能体声明的模型串。
    /// @param current 当前绑定，作为思考档与缺省项的来源。
    fn binding_for_preset(
        &self,
        config: &Config,
        model: &str,
        current: &Binding,
    ) -> Result<Binding, String> {
        let wanted = model.trim();
        if wanted.is_empty() || wanted == "default" {
            return Ok(current.clone());
        }
        let (target, level) = match wanted.rsplit_once('#') {
            Some((target, level)) if !level.is_empty() => {
                (target.to_string(), Some(level.to_string()))
            }
            _ => (wanted.to_string(), None),
        };
        let (provider, model_id) = target
            .split_once('/')
            .ok_or_else(|| format!("智能体 model 必须写成 provider/model：{wanted}"))?;
        let table = model::provider_table(config)?;
        let provider_entry = table
            .get(provider)
            .ok_or_else(|| format!("智能体引用了未配置的供应商：{provider}"))?;
        if !provider_entry.models.iter().any(|item| item.id == model_id) {
            return Err(format!("智能体引用了未知模型：{provider}/{model_id}"));
        }
        Ok(Binding {
            provider: provider.to_string(),
            model: model_id.to_string(),
            thinking_level: level.unwrap_or_else(|| current.thinking_level.clone()),
        })
    }

    /// 从一份日志生成摘要。
    fn describe(&self, path: &Path) -> Result<Value, String> {
        let Some(id) = path.file_stem().and_then(|value| value.to_str()) else {
            return Err("会话路径异常".to_string());
        };
        let Some((_, key, workspace_path)) = sessions::find_log(&self.root, id)? else {
            return Err(format!("会话不存在：{id}"));
        };
        Ok(json!(session_meta::scan(path, &key, &workspace_path)?))
    }
}

/// 用自有计价表给本轮各步估价；价表缺失时费用记为 0。
fn price(provider: &str, steps: &[oharness_core::agent::StepUsage]) -> TurnQuote {
    let table = default_pricing_path()
        .as_deref()
        .and_then(|path| PricingTable::load(path).ok());
    quote_turn(table.as_ref(), provider, steps)
}

/// 默认思考档：环境变量优先，其次内置默认。
fn default_level() -> String {
    std::env::var("OHARNESS_REASONING_EFFORT").unwrap_or_else(|_| model::default_thinking_level())
}

/// 配置里的默认绑定。
fn default_binding(config: &Config) -> Result<Binding, String> {
    let resolved = model::resolve_default(config)?;
    Ok(Binding {
        provider: resolved.provider_id,
        model: resolved.model.id,
        thinking_level: default_level(),
    })
}

/// 把草稿开头的 `/技能名` 展开成「原文本 + 技能正文」。
///
/// 只认整段草稿的第一个 token；未命中或已停用时原样返回，不会把普通文本当技能。
/// @param cwd 工作目录（项目级技能从这里找）。
/// @param text 用户输入的整段文本。
fn expand_skill(_cwd: &Path, text: &str) -> String {
    let trimmed = text.trim_start();
    let rest = match trimmed.strip_prefix('/') {
        Some(value) => value,
        None => return text.to_string(),
    };
    let name = rest
        .split(|item: char| item.is_whitespace())
        .next()
        .unwrap_or_default();
    if name.is_empty() {
        return text.to_string();
    }
    let home = oharness_core::config::home();
    let entry = match oharness_core::capabilities::skills::find(&home, name) {
        Some(value) if !value.disabled => value,
        _ => return text.to_string(),
    };
    match oharness_core::capabilities::skills::body(&home, &entry.name) {
        Ok(body) => format!(
            "{text}\n\n<skill name=\"{}\" path=\"{}\">\n{body}\n</skill>",
            entry.name, entry.path
        ),
        Err(_) => text.to_string(),
    }
}

/// 会话头里的工作目录；无效时返回 `None`。
fn session_cwd(entries: &[SessionEntry], root: &Path) -> Option<PathBuf> {
    entries.iter().find_map(|entry| match entry {
        // 老文件把头里的 cwd 误写成会话目录，落在会话根目录下的一律视为无效。
        SessionEntry::Session { cwd, .. }
            if Path::new(cwd).is_dir() && !Path::new(cwd).starts_with(root) =>
        {
            Some(PathBuf::from(cwd))
        }
        _ => None,
    })
}

/// 事件日志转前端可渲染的历史消息。
///
/// 助手消息除正文外还带思考文本与该步的工具调用（结果按 `toolCallId` 挂回），
/// 工具结果不再单列：它们只作为过程行的一部分出现。
fn history(entries: &[SessionEntry]) -> Value {
    let results = tool_results(entries);
    let mut messages = Vec::new();
    // 上一条消息的时刻；旧日志没有 `timing` 时用它当作该步的发起时刻。
    let mut previous = 0u64;
    for entry in entries {
        // 指令与压缩不进模型请求，但要在对话里留痕。
        match entry {
            SessionEntry::Command {
                timestamp,
                name,
                text,
                status,
                input,
            } => {
                messages.push(json!({
                    "role": "command",
                    "name": name,
                    "text": text,
                    "input": input,
                    "status": status,
                    "time": timestamp.parse::<u64>().unwrap_or(0),
                }));
                continue;
            }
            SessionEntry::Compaction {
                timestamp,
                summary,
                tokens_before,
                tokens_after,
                cache,
                ..
            } => {
                messages.push(json!({
                    "role": "compaction",
                    "text": summary,
                    "time": timestamp.parse::<u64>().unwrap_or(0),
                    "tokensBefore": tokens_before,
                    "tokensAfter": tokens_after,
                    "cache": cache,
                }));
                continue;
            }
            _ => {}
        }
        let SessionEntry::Message { timestamp, message } = entry else {
            continue;
        };
        let time = timestamp.parse::<u64>().unwrap_or(0);
        match message {
            Message::User { content } => messages.push(json!({
                "role": "user",
                "text": collect_text(content),
                "time": time,
            })),
            Message::Assistant {
                content,
                usage,
                timing,
                composition,
                ..
            } => messages.push(json!({
                "role": "assistant",
                "text": collect_text(content),
                "time": time,
                "thinking": collect_thinking(content),
                "toolCalls": tool_calls_of(content, &results, time),
                "blocks": blocks_of(content, &results, time),
                "usage": {
                    "input": usage.input + usage.cache_read,
                    "cached": usage.cache_read,
                    "output": usage.output,
                },
                "timing": timing.clone().unwrap_or(StepTiming {
                    start: if previous == 0 || previous > time { time } else { previous },
                    completed: time,
                    first_token: None,
                }),
                "context": composition.map(|chars| {
                    ContextUsage::split(usage.input + usage.cache_read, chars)
                }),
            })),
            Message::ToolResult { .. } => {}
        }
        previous = time;
    }
    Value::Array(messages)
}

/// 工具结果表：调用 id → （结果正文，是否错误，分派时刻，结果时刻）。
fn tool_results(entries: &[SessionEntry]) -> HashMap<String, (String, bool, Option<u64>, u64)> {
    let mut results = HashMap::new();
    for entry in entries {
        let SessionEntry::Message {
            timestamp,
            message:
                Message::ToolResult {
                    tool_call_id,
                    content,
                    is_error,
                    call_time,
                    ..
                },
        } = entry
        else {
            continue;
        };
        results.insert(
            tool_call_id.clone(),
            (
                collect_text(content),
                *is_error,
                *call_time,
                timestamp.parse::<u64>().unwrap_or(0),
            ),
        );
    }
    results
}

/// 一条助手消息里的工具调用，带上各自的结果。
fn tool_calls_of(
    content: &[ContentBlock],
    results: &HashMap<String, (String, bool, Option<u64>, u64)>,
    dispatched_at: u64,
) -> Vec<Value> {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolCall {
                id,
                name,
                arguments,
            } => Some(tool_call_json(id, name, arguments, results, dispatched_at)),
            _ => None,
        })
        .collect()
}

/// 一次工具调用的 JSON，结果按 id 挂回。
fn tool_call_json(
    id: &str,
    name: &str,
    arguments: &Value,
    results: &HashMap<String, (String, bool, Option<u64>, u64)>,
    dispatched_at: u64,
) -> Value {
    let (output, is_error, call_time, result_time) = results
        .get(id)
        .map(|(text, error, call_time, result_time)| {
            (text.clone(), *error, *call_time, Some(*result_time))
        })
        .unwrap_or_default();
    // 旧日志没有落分派时刻，用承载这次调用的助手消息时刻代替。
    let call_time = call_time.or(Some(dispatched_at));
    json!({
        "id": id,
        "name": name,
        "arguments": arguments.to_string(),
        "output": output,
        "isError": is_error,
        "callTime": call_time,
        "resultTime": result_time,
    })
}

/// 助手消息的内容块，保持模型产出的原始顺序。
fn blocks_of(
    content: &[ContentBlock],
    results: &HashMap<String, (String, bool, Option<u64>, u64)>,
    dispatched_at: u64,
) -> Vec<Value> {
    content
        .iter()
        .map(|block| match block {
            ContentBlock::Thinking { thinking } => json!({ "type": "thinking", "text": thinking }),
            ContentBlock::Text { text } => json!({ "type": "text", "text": text }),
            ContentBlock::ToolCall {
                id,
                name,
                arguments,
            } => {
                let mut call = tool_call_json(id, name, arguments, results, dispatched_at);
                call["type"] = json!("toolCall");
                call
            }
        })
        .collect()
}

/// 拼接思考块；没有思考时为空串。
fn collect_thinking(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Thinking { thinking } => Some(thinking.as_str()),
            _ => None,
        })
        .collect::<Vec<&str>>()
        .join("\n\n")
}

/// 拼接文本块。
fn collect_text(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<&str>>()
        .join("")
}

/// 路径拼接，空根直接返回空串。
fn join(root: &str, name: &str) -> String {
    match root.trim().is_empty() {
        true => String::new(),
        false => Path::new(root).join(name).to_string_lossy().to_string(),
    }
}

/// 索引不可用时按目录扫描。
fn fallback_list(
    root: &Path,
    workspace: Option<&str>,
    include_archived: bool,
) -> Result<Vec<SessionMeta>, String> {
    let mut items = session_index::scan_root(root)?;
    if let Some(key) = workspace {
        items.retain(|item| item.workspace_key == key);
    }
    if !include_archived {
        items.retain(|item| !item.archived);
    }
    items.sort_by_key(|item| std::cmp::Reverse(item.updated_at));
    Ok(items)
}

/// 索引不可用时的改名。
fn fallback_rename(root: &Path, id: &str, title: &str) -> Result<Option<SessionMeta>, String> {
    let Some((path, key, workspace_path)) = sessions::find_log(root, id)? else {
        return Ok(None);
    };
    let trimmed = title.trim();
    session_meta::set_user_title(
        &path,
        match trimmed.is_empty() {
            true => None,
            false => Some(trimmed),
        },
    )?;
    Ok(Some(session_meta::scan(&path, &key, &workspace_path)?))
}

/// 索引不可用时的置顶。
fn fallback_pin(root: &Path, id: &str, pinned: bool) -> Result<Option<SessionMeta>, String> {
    let Some((path, key, workspace_path)) = sessions::find_log(root, id)? else {
        return Ok(None);
    };
    session_meta::set_pinned(&path, pinned)?;
    Ok(Some(session_meta::scan(&path, &key, &workspace_path)?))
}

/// 索引不可用时的手动排序。
fn fallback_reorder(root: &Path, ids: &[String]) -> Result<Vec<SessionMeta>, String> {
    let mut updated = Vec::new();
    let mut next = 1;
    for id in ids {
        let Some((path, key, workspace_path)) = sessions::find_log(root, id)? else {
            continue;
        };
        session_meta::set_order(&path, next)?;
        next += 1;
        updated.push(session_meta::scan(&path, &key, &workspace_path)?);
    }
    Ok(updated)
}

/// 索引不可用时的归档。
fn fallback_archive(root: &Path, id: &str, archived: bool) -> Result<Option<SessionMeta>, String> {
    let Some((path, key, workspace_path)) = sessions::find_log(root, id)? else {
        return Ok(None);
    };
    session_meta::set_archived(&path, archived)?;
    Ok(Some(session_meta::scan(&path, &key, &workspace_path)?))
}

//! OHarness 命令行入口。
//!
//! 子命令：
//! - `emit`：把一条 Pi 会话转换成请求体并输出。
//! - `align`：比较两份请求体，按规范化 JSON 判定是否等价。
//! - `run`：跑一轮真实对话。
//! - `price`：单轮估价。
//! - `config`：配置维护（`import-pi` 从 Pi 导入供应商与模型）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use oharness_core::agent::{Agent, AgentConfig};
use oharness_core::config;
use oharness_core::config::Config;
use oharness_core::import_pi;
use oharness_core::json_norm;
use oharness_core::llm::ProviderConfig;
use oharness_core::model;
use oharness_core::payload::{PayloadConfig, build};
use oharness_core::pi_session::PiSession;
use oharness_core::policy::Policy;
use oharness_core::prompt::{DocsPaths, PromptConfig};
use oharness_core::session_index::Index;
use oharness_core::sessions;
use oharness_core::tools::builtin_tools;
use oharness_core::turn_event::TurnEvent;
use oharness_cost::ledger::{Ledger, LedgerRecord, TurnCause, attribute};
use oharness_cost::price::PricingTable;
use oharness_cost::quote::{default_pricing_path, quote_turn};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        print_usage();
        return ExitCode::from(2);
    };

    let flags = parse_flags(&args[1..]);
    match command.as_str() {
        "emit" => run_emit(&flags),
        "align" => run_align(&flags),
        "run" => run_agent(&args[1..], &flags),
        "price" => run_price(&flags),
        "config" => run_config(&args[1..], &flags),
        "sessions" => run_sessions(&args[1..], &flags),
        "help" | "--help" | "-h" => {
            print_usage();
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("未知子命令：{other}");
            print_usage();
            ExitCode::from(2)
        }
    }
}

/// 打印用法说明。
fn print_usage() {
    println!(
        "oharness {}\n\n\
         用法：\n  \
         oharness emit  --session <会话.jsonl> --cwd <工作目录> [--model <模型>] [--docs-root <Pi 安装目录>] [--out <文件>] [--max-tokens N] [--reasoning-effort L] [--no-thinking] [--upto N]\n  \
         oharness align --left <请求体.json> --right <请求体.json>\n  \
         oharness price --provider <p> --model <m> --miss <N> --hit <N> --out <N> [--at <epoch_ms>] [--pricing <文件>]\n  \
         oharness config import-pi [--pi <文件>] [--pricing <文件>] [--out <文件>]\n  \
         oharness sessions list [--workspace <目录>] [--all] | reindex | archive <id>\n  \
         oharness run   [提示词] [--model <模型>] [--base-url <URL>] [--session-dir <目录>] [--policy <策略.toml>] [--allow-all] [--no-docs-section]\n\n\
         说明：\n  \
         emit 依据 Pi 会话存档组装请求体；align 按规范化 JSON 比较两份请求体；\n  \
         config import-pi 把 ~/.pi/agent/models.json 写入 ~/.oharness/config.json；\n  \
         sessions 管理会话列表与索引（list 默认只列当前工作区）。\n  \
         --docs-root 需指向 Pi 的安装目录（含 README.md、docs/、examples/），\n  \
         否则系统提示词中的 docs 分段会与 Pi 不一致。",
        env!("CARGO_PKG_VERSION")
    );
}

/// 无取值的开关参数。
const BOOLEAN_FLAGS: [&str; 4] = ["allow-all", "no-thinking", "no-docs-section", "help"];

/// 解析 `--key value` 形式的参数。非参数位置的值忽略。
fn parse_flags(args: &[String]) -> HashMap<String, String> {
    let mut flags = HashMap::new();
    let mut index = 0;
    while index < args.len() {
        let token = &args[index];
        if let Some(key) = token.strip_prefix("--") {
            if BOOLEAN_FLAGS.contains(&key) {
                flags.insert(key.to_string(), "true".to_string());
                index += 1;
                continue;
            }
            if let Some(value) = args.get(index + 1) {
                flags.insert(key.to_string(), value.clone());
                index += 2;
                continue;
            }
        }
        index += 1;
    }
    flags
}

/// 取第一个位置参数（跳过 `--key value` 对）。
fn first_positional(args: &[String]) -> Option<String> {
    let mut index = 0;
    while index < args.len() {
        let token = &args[index];
        if token.starts_with("--") {
            index += 2;
            continue;
        }
        return Some(token.clone());
    }
    None
}

/// 执行 emit 子命令。
fn run_emit(flags: &HashMap<String, String>) -> ExitCode {
    let Some(session_path) = flags.get("session") else {
        eprintln!("缺少 --session");
        return ExitCode::from(2);
    };
    let session = match PiSession::load(Path::new(session_path)) {
        Ok(session) => session,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };

    let cwd = flags
        .get("cwd")
        .cloned()
        .or_else(|| {
            session
                .header
                .get("cwd")
                .and_then(|value| value.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| ".".to_string());
    let docs_root = flags
        .get("docs-root")
        .cloned()
        .unwrap_or_else(|| ".".to_string());

    let config = PayloadConfig {
        model: flags.get("model").cloned(),
        prompt: PromptConfig {
            cwd,
            docs: DocsPaths {
                readme: join(&docs_root, "README.md"),
                docs: join(&docs_root, "docs"),
                examples: join(&docs_root, "examples"),
            },
            model: None,
            include_docs: flags.get("no-docs-section").is_none(),
        },
        stream: true,
        max_tokens: flags
            .get("max-tokens")
            .and_then(|value| value.parse().ok())
            .unwrap_or(384_000),
        reasoning_effort: flags
            .get("reasoning-effort")
            .cloned()
            .unwrap_or_else(|| "low".to_string()),
        thinking: !flags.contains_key("no-thinking"),
        limit: flags.get("upto").and_then(|value| value.parse().ok()),
    };

    let built = build(&session, &config);
    let text = serde_json::to_string_pretty(&built.payload).unwrap_or_else(|_| "{}".to_string());

    match flags.get("out") {
        Some(path) => match std::fs::write(path, &text) {
            Ok(()) => println!("已写出：{path}"),
            Err(error) => {
                eprintln!("写出失败：{error}");
                return ExitCode::from(1);
            }
        },
        None => println!("{text}"),
    }

    eprintln!("--- 摘要 ---");
    eprintln!("会话消息：{} 条", built.message_count - 1);
    eprintln!("跳过消息：{} 条", built.skipped_messages);
    eprintln!("系统提示词：{} 字符", built.system_chars);
    eprintln!("压缩事件：{} 次", session.compaction_count());
    eprintln!("工具数量：{} 个", builtin_tools().len());
    eprintln!("提示词分段：{}", built.section_names.join(" / "));
    ExitCode::SUCCESS
}

/// 执行 run 子命令：跑一轮真实对话。
fn run_agent(args: &[String], flags: &HashMap<String, String>) -> ExitCode {
    let file = match Config::load() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };

    let prompt_text = flags
        .get("prompt")
        .cloned()
        .or_else(|| first_positional(args))
        .unwrap_or_else(|| "你好".to_string());
    let cwd = flags
        .get("cwd")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let session_dir = match flags.get("session-dir") {
        Some(value) => PathBuf::from(value),
        None => match sessions::prepare(&file.paths.sessions_dir(), &cwd) {
            Ok(directory) => directory,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::from(1);
            }
        },
    };
    let docs_root = flags
        .get("docs-root")
        .cloned()
        .unwrap_or_else(|| file.paths.docs_root.clone());

    let reference = flags
        .get("model")
        .cloned()
        .unwrap_or_else(|| format!("{}/{}", file.default_provider, file.default_model));
    let mut resolved = match model::resolve_reference(&file, &reference) {
        Ok(resolved) => resolved,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };
    if let Some(base_url) = flags.get("base-url") {
        resolved.provider.base_url = base_url.clone();
    }
    if resolved.provider.api_key.trim().is_empty()
        && let Ok(key) = std::env::var("OHARNESS_API_KEY")
    {
        resolved.provider.api_key = key;
    }
    let effort = std::env::var("OHARNESS_REASONING_EFFORT")
        .unwrap_or_else(|_| oharness_core::model::default_thinking_level());
    let provider = match ProviderConfig::from_resolved(&resolved, &effort) {
        Ok(provider) => provider,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };

    let config = AgentConfig {
        provider,
        thinking_level: effort,
        cwd: cwd.clone(),
        session_dir: session_dir.clone(),
        prompt: PromptConfig {
            cwd: cwd.to_string_lossy().to_string(),
            docs: DocsPaths {
                readme: join(&docs_root, "README.md"),
                docs: join(&docs_root, "docs"),
                examples: join(&docs_root, "examples"),
            },
            model: None,
            include_docs: !docs_root.is_empty() && flags.get("no-docs-section").is_none(),
        },
        policy: load_policy(flags),
        preset: String::new(),
        tools: Vec::new(),
        preset_section: String::new(),
        mcp_tools: Vec::new(),
        home: oharness_core::config::home(),
        compaction: load_compaction(),
        // 命令行规则来自 TOML 或 `--allow-all`，不属于三档策略。
        policy_name: match flags.contains_key("allow-all") {
            true => "full-access".to_string(),
            false => "custom".to_string(),
        },
    };

    let mut agent = match Agent::create(config) {
        Ok(agent) => agent,
        Err(error) => {
            eprintln!("创建会话失败：{error}");
            return ExitCode::from(1);
        }
    };
    // 命令行只关心正文与思考；工具过程留给服务端与界面。
    let mut sink = |event: TurnEvent<'_>| {
        let text = match event {
            TurnEvent::Text(text) | TurnEvent::Reasoning(text) => text,
            TurnEvent::ToolStart { .. } | TurnEvent::ToolEnd { .. } => "",
        };
        print!("{text}");
        use std::io::Write;
        let _ = std::io::stdout().flush();
    };

    // 命令行没有中断入口，取消检查恒为假。
    let never_cancel = || false;
    match agent.run_turn(&prompt_text, &never_cancel, &mut sink) {
        Ok(summary) => {
            println!();
            eprintln!("--- 本轮 ---");
            eprintln!("步数：{}", summary.steps);
            eprintln!(
                "用量：输入未命中 {}，命中 {}，输出 {}",
                summary.usage.input, summary.usage.cache_read, summary.usage.output
            );
            eprintln!("会话日志：{}", agent.log_path().display());
            record_ledger(flags, &summary.step_details, &session_dir);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("\n运行失败：{error}");
            ExitCode::from(1)
        }
    }
}

/// 按自有计价表计算一次调用的费用，输出 JSON。
fn run_price(flags: &HashMap<String, String>) -> ExitCode {
    let provider = flags
        .get("provider")
        .cloned()
        .unwrap_or_else(|| "deepseek".to_string());
    let model = flags
        .get("model")
        .cloned()
        .unwrap_or_else(|| "deepseek-flash".to_string());
    let miss = flags
        .get("miss")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let hit = flags
        .get("hit")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let output = flags
        .get("out")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let at = flags
        .get("at")
        .and_then(|value| value.parse::<i64>().ok())
        .and_then(chrono::DateTime::from_timestamp_millis)
        .unwrap_or_else(chrono::Utc::now);

    let pricing_path = flags
        .get("pricing")
        .map(PathBuf::from)
        .or_else(default_pricing_path);
    let Some(pricing_path) = pricing_path else {
        eprintln!("找不到计价表，请用 --pricing 指定");
        return ExitCode::from(1);
    };
    let table = match PricingTable::load(&pricing_path) {
        Ok(table) => table,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };
    let resolved = table.resolve(&provider, &model, at);
    let cost = resolved
        .as_ref()
        .map(|item| PricingTable::cost(&item.rate, miss, hit, output))
        .unwrap_or(0.0);
    let payload = serde_json::json!({
        "cost": cost,
        "rule": resolved.as_ref().map(|item| item.rule_name.clone()),
        "fallback": resolved.as_ref().map(|item| item.fallback).unwrap_or(false),
        "rates": resolved.as_ref().map(|item| serde_json::json!({
            "miss": item.rate.input_miss,
            "hit": item.rate.input_hit,
            "out": item.rate.output
        }))
    });
    println!("{}", payload);
    ExitCode::SUCCESS
}

/// 配置维护：`config import-pi` 把 Pi 的供应商与模型写入本配置。
fn run_config(args: &[String], flags: &HashMap<String, String>) -> ExitCode {
    let Some(action) = first_positional(args) else {
        eprintln!("缺少动作，用法：oharness config import-pi");
        return ExitCode::from(2);
    };

    match action.as_str() {
        "import-pi" => run_config_import_pi(flags),
        other => {
            eprintln!("未知配置动作：{other}");
            ExitCode::from(2)
        }
    }
}

/// `config import-pi`：导入 pi 配置并写盘。
fn run_config_import_pi(flags: &HashMap<String, String>) -> ExitCode {
    let pi_path = flags
        .get("pi")
        .map(PathBuf::from)
        .unwrap_or_else(import_pi::pi_models_path);
    let pricing_path = flags
        .get("pricing")
        .map(PathBuf::from)
        .or_else(default_pricing_path);
    let Some(pricing_path) = pricing_path else {
        eprintln!("找不到计价表，请用 --pricing 指定");
        return ExitCode::from(1);
    };

    let config_path = flags
        .get("out")
        .map(PathBuf::from)
        .unwrap_or_else(config::path);

    let mut config = match Config::load_from(&config_path) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };

    let report = match import_pi::import_from(&pi_path, &pricing_path, &mut config) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };

    if let Err(error) = Config::save_to(&config_path, &config) {
        eprintln!("{error}");
        return ExitCode::from(1);
    }

    println!(
        "已导入 {}：供应商 {}，模型 {}",
        config_path.display(),
        report.providers.join("、"),
        report.models
    );
    if !report.unpriced.is_empty() {
        println!("未定价模型（计价表里没有对应项）：");
        for item in &report.unpriced {
            println!("  {item}");
        }
    }
    ExitCode::SUCCESS
}

/// 加载审批策略：--allow-all 全放行，--policy 读文件，否则只读自动。
/// 读取配置里的压缩参数；配置读不到时用默认值（默认关闭）。
fn load_compaction() -> oharness_core::config::Compaction {
    match oharness_core::config::Config::load() {
        Ok(config) => config.agent.compaction,
        Err(_) => oharness_core::config::Compaction::default(),
    }
}

fn load_policy(flags: &HashMap<String, String>) -> Policy {
    if flags.contains_key("allow-all") {
        return Policy::permissive();
    }
    let Some(path) = flags.get("policy") else {
        return Policy::read_only();
    };
    match std::fs::read_to_string(path) {
        Ok(text) => Policy::parse(&text).unwrap_or_else(|error| {
            eprintln!("{error}");
            Policy::read_only()
        }),
        Err(error) => {
            eprintln!("读取策略失败：{error}");
            Policy::read_only()
        }
    }
}

/// 把本轮各步写入账本，并在终端打印逐轮费用。
fn record_ledger(
    flags: &HashMap<String, String>,
    steps: &[oharness_core::agent::StepUsage],
    session_dir: &Path,
) {
    let pricing_path = flags
        .get("pricing")
        .map(PathBuf::from)
        .or_else(default_pricing_path);
    let table = pricing_path
        .as_deref()
        .and_then(|path| PricingTable::load(path).ok());
    let ledger = match Ledger::create(session_dir) {
        Ok(ledger) => ledger,
        Err(error) => {
            eprintln!("账本创建失败：{error}");
            return;
        }
    };

    let quote = quote_turn(table.as_ref(), "deepseek", steps);
    for (index, step) in steps.iter().enumerate() {
        let at = chrono::DateTime::from_timestamp_millis(step.ts_millis as i64)
            .unwrap_or_else(chrono::Utc::now);
        let step_quote = &quote.steps[index];
        let prompt = step.input_miss + step.input_hit;
        let record = LedgerRecord {
            turn_no: index as u64 + 1,
            ts: at.to_rfc3339(),
            provider: "deepseek".to_string(),
            model: step.model.clone(),
            price_rule: step_quote.rule_name.clone(),
            input_miss: step.input_miss,
            input_hit: step.input_hit,
            output: step.output,
            cost: step_quote.cost,
            composition: attribute(
                prompt,
                step.composition_chars[0],
                step.composition_chars[1],
                step.composition_chars[2],
                step.composition_chars[3],
                step.composition_chars[4],
            ),
            cache_hit_rate: step_quote.cache_hit_rate,
            idle_ms: 0,
            turn_cause: match index {
                0 => TurnCause::First,
                _ => TurnCause::ToolResult,
            },
        };
        if let Err(error) = ledger.append(&record) {
            eprintln!("账本写入失败：{error}");
        }
        eprintln!(
            "第 {} 步：未命中 {}，命中 {}，输出 {}，费用 ¥{:.6}（{}）",
            record.turn_no,
            step.input_miss,
            step.input_hit,
            step.output,
            step_quote.cost,
            match &step_quote.rule_name {
                Some(name) if step_quote.fallback => format!("{name}（兜底）"),
                Some(name) => name.clone(),
                None => "无价格规则".to_string(),
            }
        );
    }
    eprintln!("本轮合计：¥{:.6}", quote.turn_total);
    eprintln!("账本：{}", ledger.path().display());
}

/// 执行 align 子命令。
fn run_align(flags: &HashMap<String, String>) -> ExitCode {
    let (Some(left_path), Some(right_path)) = (flags.get("left"), flags.get("right")) else {
        eprintln!("缺少 --left 或 --right");
        return ExitCode::from(2);
    };

    let left = match read_json(left_path) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };
    let right = match read_json(right_path) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
    };

    let differences = json_norm::compare(&left, &right);
    let left_bytes = serde_json::to_vec(&json_norm::normalize(&left)).map(|bytes| bytes.len());
    let right_bytes = serde_json::to_vec(&json_norm::normalize(&right)).map(|bytes| bytes.len());

    println!("左侧规范化字节：{:?}", left_bytes);
    println!("右侧规范化字节：{:?}", right_bytes);
    println!("差异条数：{}", differences.len());

    for difference in differences.iter().take(20) {
        println!(
            "  {}\n    左：{}\n    右：{}",
            difference.path, difference.left, difference.right
        );
    }
    if differences.len() > 20 {
        println!("  ……其余 {} 条已省略", differences.len() - 20);
    }

    match differences.is_empty() {
        true => {
            println!("结论：normalized-equal");
            ExitCode::SUCCESS
        }
        false => {
            println!("结论：different");
            ExitCode::from(1)
        }
    }
}

/// 读取 JSON 文件。
fn read_json(path: &str) -> Result<serde_json::Value, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("读取失败 {path}：{error}"))?;
    serde_json::from_str(&text).map_err(|error| format!("解析失败 {path}：{error}"))
}

/// 拼接路径。
fn join(root: &str, segment: &str) -> String {
    PathBuf::from(root)
        .join(segment)
        .to_string_lossy()
        .to_string()
}

/// 执行 sessions 子命令：列出、重建索引、归档。
fn run_sessions(args: &[String], flags: &HashMap<String, String>) -> ExitCode {
    let Some(action) = first_positional(args) else {
        eprintln!("用法：oharness sessions list|reindex|archive <id>");
        return ExitCode::from(2);
    };
    let config = match Config::load() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("配置加载失败：{error}");
            return ExitCode::from(1);
        }
    };
    let root = config.paths.sessions_dir();
    let index = match Index::open(&root) {
        Ok(index) => index,
        Err(error) => {
            eprintln!("索引打开失败（若桌面端正在运行，请先退出）：{error}");
            return ExitCode::from(1);
        }
    };

    match action.as_str() {
        "list" => {
            if let Err(error) = index.reconcile(&root) {
                eprintln!("索引对齐失败：{error}");
                return ExitCode::from(1);
            }
            let workspace = match flags.get("workspace") {
                Some(path) => Some(sessions::workspace_key(Path::new(path))),
                None if flags.get("all").is_none() => Some(sessions::workspace_key(
                    &std::env::current_dir().unwrap_or_default(),
                )),
                None => None,
            };
            match index.list(workspace.as_deref(), flags.get("all").is_some()) {
                Ok(items) => {
                    for item in items.iter().filter(|item| item.message_count > 0) {
                        println!(
                            "{}\t{}\t{}\t{}/{}\t{} 轮",
                            item.id,
                            item.title,
                            item.updated_at,
                            item.provider,
                            item.model,
                            item.turns
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("列表读取失败：{error}");
                    ExitCode::from(1)
                }
            }
        }
        "reindex" => match index.rebuild(&root) {
            Ok(count) => {
                println!("已重建索引：{count} 个会话");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("索引重建失败：{error}");
                ExitCode::from(1)
            }
        },
        "archive" => {
            let Some(id) = args.iter().skip(1).find(|token| !token.starts_with("--")) else {
                eprintln!("缺少会话 id");
                return ExitCode::from(2);
            };
            match index.set_archived(id, true) {
                Ok(Some(meta)) => {
                    println!("已归档：{} {}", meta.id, meta.title);
                    ExitCode::SUCCESS
                }
                Ok(None) => {
                    eprintln!("会话不存在：{id}");
                    ExitCode::from(1)
                }
                Err(error) => {
                    eprintln!("归档失败：{error}");
                    ExitCode::from(1)
                }
            }
        }
        other => {
            eprintln!("未知 sessions 动作：{other}");
            ExitCode::from(2)
        }
    }
}

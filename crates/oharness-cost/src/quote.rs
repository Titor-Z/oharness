//! 一轮各步的报价。
//!
//! 价表解析、计费、命中的规则名与缓存命中率集中在此，CLI 与 HTTP 桥都调用
//! 这里，避免两处各算一遍钱。

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use oharness_core::agent::StepUsage;

use crate::price::PricingTable;

/// 一步的报价。
#[derive(Debug, Clone, Default)]
pub struct StepQuote {
    /// 费用（元）。
    pub cost: f64,
    /// 命中的规则名；无规则时为 None。
    pub rule_name: Option<String>,
    /// 是否为兜底结果。
    pub fallback: bool,
    /// 该步缓存命中率，0~1。
    pub cache_hit_rate: f64,
}

/// 一轮的报价。
#[derive(Debug, Clone, Default)]
pub struct TurnQuote {
    /// 各步报价，顺序与输入一致。
    pub steps: Vec<StepQuote>,
    /// 本轮合计费用（元）。
    pub turn_total: f64,
    /// 本轮整体缓存命中率，0~1。
    pub cache_hit_rate: f64,
}

/// 默认计价表路径：`~/.pi/model-pricing.json`，文件不存在时返回 None。
pub fn default_pricing_path() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".pi").join("model-pricing.json"))
        .filter(|path| path.exists())
}

/// 给一轮各步报价。`table` 为 None 时费用全部记为 0。
pub fn quote_turn(table: Option<&PricingTable>, provider: &str, steps: &[StepUsage]) -> TurnQuote {
    let mut quotes = Vec::with_capacity(steps.len());
    let mut turn_total = 0.0;

    for step in steps {
        let at = DateTime::from_timestamp_millis(step.ts_millis as i64).unwrap_or_else(Utc::now);
        let resolved = table.and_then(|table| table.resolve(provider, &step.model, at));
        let cost = match &resolved {
            Some(item) => {
                PricingTable::cost(&item.rate, step.input_miss, step.input_hit, step.output)
            }
            None => 0.0,
        };
        turn_total += cost;

        let prompt = step.input_miss + step.input_hit;
        quotes.push(StepQuote {
            cost,
            rule_name: resolved.as_ref().map(|item| item.rule_name.clone()),
            fallback: resolved.as_ref().is_some_and(|item| item.fallback),
            cache_hit_rate: match prompt {
                0 => 0.0,
                _ => step.input_hit as f64 / prompt as f64,
            },
        });
    }

    let prompt: u64 = steps
        .iter()
        .map(|step| step.input_miss + step.input_hit)
        .sum();
    let hit: u64 = steps.iter().map(|step| step.input_hit).sum();
    TurnQuote {
        steps: quotes,
        turn_total,
        cache_hit_rate: match prompt {
            0 => 0.0,
            _ => hit as f64 / prompt as f64,
        },
    }
}

//! 缓存命中统计与预热决策。
//!
//! 口径与 Pi 一致：一次未命中指「上一轮在提示词里、这一轮却没有从缓存读到」
//! 的 token。预热决策比较「预热成本」与「未命中成本 × 续用概率」，
//! 只有期望节省超过阈值时才建议预热。

/// 单轮缓存快照。
#[derive(Debug, Clone)]
pub struct TurnSnapshot {
    /// 本轮提示词总量（未命中 + 命中）。
    pub prompt_tokens: u64,
    /// 本轮从缓存读到的 token。
    pub cache_read: u64,
    /// 本轮使用的模型。
    pub model: String,
    /// 与上一轮的间隔，毫秒。
    pub idle_ms: u64,
}

/// 一次未命中的量化结果。
#[derive(Debug, Clone, PartialEq)]
pub struct CacheMiss {
    /// 本该命中却按未命中计费的 token。
    pub missed_tokens: u64,
    /// 相比全命中多花的钱（元）。
    pub missed_cost: f64,
    /// 与上一轮的间隔，毫秒。
    pub idle_ms: u64,
    /// 是否因为换了模型。
    pub model_changed: bool,
}

/// 检测未命中。上一轮提示词大于本轮缓存读取量时判为未命中。
pub fn detect_miss(
    previous: &TurnSnapshot,
    current: &TurnSnapshot,
    miss_price: f64,
    hit_price: f64,
) -> Option<CacheMiss> {
    let missed_tokens = previous.prompt_tokens.saturating_sub(current.cache_read);
    if missed_tokens == 0 {
        return None;
    }
    let extra_per_million = (miss_price - hit_price).max(0.0);
    Some(CacheMiss {
        missed_tokens,
        missed_cost: missed_tokens as f64 * extra_per_million / 1_000_000.0,
        idle_ms: current.idle_ms,
        model_changed: previous.model != current.model,
    })
}

/// 预热决策。
#[derive(Debug, Clone, PartialEq)]
pub struct WarmDecision {
    /// 是否建议预热。
    pub should_warm: bool,
    /// 预热成本（元）。
    pub warm_cost: f64,
    /// 不预热时的期望未命中成本（元）。
    pub expected_miss_cost: f64,
    /// 期望节省（元）。
    pub expected_saving: f64,
}

/// 计算预热决策。
///
/// - 缓存仍有效（`idle_ms < ttl_ms`）时，预热只按命中价重新读一遍前缀。
/// - 缓存已过期时，预热本身就是一次全量未命中，只有续用概率很高才划算。
pub fn decide_warm(
    prompt_tokens: u64,
    idle_ms: u64,
    ttl_ms: u64,
    continuation_probability: f64,
    miss_price: f64,
    hit_price: f64,
    minimum_saving: f64,
) -> WarmDecision {
    let million = 1_000_000f64;
    let cache_alive = idle_ms < ttl_ms;
    let unit_price = match cache_alive {
        true => hit_price,
        false => miss_price,
    };
    let warm_cost = prompt_tokens as f64 * unit_price / million;
    let expected_miss_cost =
        prompt_tokens as f64 * miss_price / million * continuation_probability.clamp(0.0, 1.0);
    let expected_saving = expected_miss_cost - warm_cost;

    WarmDecision {
        should_warm: expected_saving > minimum_saving,
        warm_cost,
        expected_miss_cost,
        expected_saving,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 完整命中时不应报告未命中。
    #[test]
    fn full_hit_has_no_miss() {
        let previous = TurnSnapshot {
            prompt_tokens: 1000,
            cache_read: 1000,
            model: "m".to_string(),
            idle_ms: 0,
        };
        let current = TurnSnapshot {
            prompt_tokens: 1200,
            cache_read: 1100,
            model: "m".to_string(),
            idle_ms: 5000,
        };
        assert!(detect_miss(&previous, &current, 1.0, 0.02).is_none());
    }

    /// 未命中必须量化出多花的钱。
    #[test]
    fn miss_is_priced() {
        let previous = TurnSnapshot {
            prompt_tokens: 1_000_000,
            cache_read: 1_000_000,
            model: "m".to_string(),
            idle_ms: 0,
        };
        let current = TurnSnapshot {
            prompt_tokens: 1_000_000,
            cache_read: 0,
            model: "m".to_string(),
            idle_ms: 400_000,
        };
        let miss = detect_miss(&previous, &current, 1.0, 0.02).expect("存在未命中");
        assert_eq!(miss.missed_tokens, 1_000_000);
        assert!((miss.missed_cost - 0.98).abs() < 1e-9);
        assert!(!miss.model_changed);
    }

    /// 缓存仍有效且续用概率高时应建议预热。
    #[test]
    fn warm_when_cache_alive() {
        let decision = decide_warm(1_000_000, 60_000, 300_000, 0.9, 1.0, 0.02, 0.001);
        assert!(decision.should_warm);
        assert!(decision.expected_saving > 0.0);
    }

    /// 续用概率极低时不预热。
    #[test]
    fn skip_when_continuation_unlikely() {
        let decision = decide_warm(1_000_000, 60_000, 300_000, 0.01, 1.0, 0.02, 0.001);
        assert!(!decision.should_warm);
    }
}

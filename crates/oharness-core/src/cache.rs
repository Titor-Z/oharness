//! 前缀缓存温度判定。
//!
//! 只读本地事件日志里最后一条 assistant 消息的时刻与用量，不发任何额外请求。
//! 判定结果用于决定压缩前那次摘要调用走不走「复用上次请求前缀」的路径：
//! 只有缓存还热时，复用前缀才真的按命中价计费。

use crate::event::{Message, SessionEntry};

/// 供应商未声明缓存时长时使用的默认 TTL：5 分钟。
pub const DEFAULT_CACHE_TTL_MILLIS: u64 = 300_000;

/// 判定缓存还有效时采用的裕度分子（4/5，即 TTL 的 80%）。
const WARM_MARGIN_NUM: u64 = 4;
/// 裕度分母。
const WARM_MARGIN_DEN: u64 = 5;

/// 缓存温度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheTemperature {
    /// 缓存仍热，前缀复用可省下摘要调用的输入费。
    Warm,
    /// 缓存已冷或本次会话从未命中。
    Cold,
    /// 证据不足（没有上次请求、时钟回拨）；调用方按冷处理。
    Unknown,
}

impl CacheTemperature {
    /// 落事件与报表用的短名。
    pub fn as_str(&self) -> &'static str {
        match self {
            CacheTemperature::Warm => "warm",
            CacheTemperature::Cold => "cold",
            CacheTemperature::Unknown => "unknown",
        }
    }
}

/// 判定所需的全部证据。
pub struct CacheProbe {
    /// 上一次请求结束的时刻（epoch 毫秒）；没有 assistant 消息时为 None。
    pub last_request_at: Option<u64>,
    /// 该供应商的缓存 TTL（毫秒）；0 表示不缓存，恒判冷。
    pub ttl_millis: u64,
    /// 上一次请求的用量里是否有缓存读写（命中或写入都算「缓存热起来了」）。
    pub saw_cache: bool,
}

impl CacheProbe {
    /// 按证据构造；0 TTL 视为供应商不缓存。
    pub fn new(last_request_at: Option<u64>, ttl_millis: u64, saw_cache: bool) -> CacheProbe {
        CacheProbe {
            last_request_at,
            ttl_millis,
            saw_cache,
        }
    }

    /// 从事件日志直接取证据。
    pub fn from_entries(entries: &[SessionEntry], ttl_millis: u64) -> CacheProbe {
        match last_assistant(entries) {
            Some((timestamp, usage)) => CacheProbe::new(
                Some(timestamp),
                ttl_millis,
                usage.cache_read > 0 || usage.cache_write > 0,
            ),
            None => CacheProbe::new(None, ttl_millis, false),
        }
    }
}

/// 判定缓存温度。
///
/// 有效窗口取 TTL 的 80%，避免请求在途时缓存已过期却判成热。
/// 时钟回拨（`now` 早于上次请求）判未知，避免一次回拨把状态永久钉成热。
pub fn temperature(now_millis: u64, probe: &CacheProbe) -> CacheTemperature {
    let Some(last) = probe.last_request_at else {
        return CacheTemperature::Unknown;
    };
    if probe.ttl_millis == 0 {
        return CacheTemperature::Cold;
    }
    if now_millis < last {
        return CacheTemperature::Unknown;
    }
    let elapsed = now_millis - last;
    let window = probe.ttl_millis / WARM_MARGIN_DEN * WARM_MARGIN_NUM;
    match elapsed < window && probe.saw_cache {
        true => CacheTemperature::Warm,
        false => CacheTemperature::Cold,
    }
}

/// 判定理由，写进事件与报表供事后归因。
pub fn reason(now_millis: u64, probe: &CacheProbe) -> String {
    let Some(last) = probe.last_request_at else {
        return "unknown(没有上次请求)".to_string();
    };
    if probe.ttl_millis == 0 {
        return "cold(供应商未声明缓存)".to_string();
    }
    if now_millis < last {
        return "unknown(时间戳在未来，时钟回拨)".to_string();
    }
    let elapsed = now_millis - last;
    let window = probe.ttl_millis / WARM_MARGIN_DEN * WARM_MARGIN_NUM;
    match (elapsed < window, probe.saw_cache) {
        (true, true) => format!("warm(空闲 {elapsed}ms < {window}ms)"),
        (true, false) => format!("cold(空闲 {elapsed}ms < {window}ms，但上次请求无缓存命中)"),
        (false, _) => format!("cold(空闲 {elapsed}ms >= {window}ms)"),
    }
}

/// 一次判定：温度与理由一起给，调用方不必重复计算。
pub fn judge(now_millis: u64, probe: &CacheProbe) -> (CacheTemperature, String) {
    (temperature(now_millis, probe), reason(now_millis, probe))
}

/// 取最后一条 assistant 消息的时刻与用量。
///
/// 时间戳解析失败的消息跳过：宁可少一条证据，也不把时钟算错。
fn last_assistant(entries: &[SessionEntry]) -> Option<(u64, &crate::event::Usage)> {
    entries.iter().rev().find_map(|entry| {
        let SessionEntry::Message {
            timestamp,
            message: Message::Assistant { usage, .. },
        } = entry
        else {
            return None;
        };
        timestamp.parse::<u64>().ok().map(|at| (at, usage))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{ContentBlock, Usage};

    /// 一条带时间与用量的 assistant 消息事件。
    fn assistant_entry(timestamp: &str, cache_read: u64, cache_write: u64) -> SessionEntry {
        SessionEntry::Message {
            timestamp: timestamp.to_string(),
            message: Message::Assistant {
                content: vec![ContentBlock::Text {
                    text: "ok".to_string(),
                }],
                provider: "deepseek".to_string(),
                model: "deepseek-v4-flash".to_string(),
                usage: Usage {
                    input: 10,
                    output: 5,
                    cache_read,
                    cache_write,
                },
                stop_reason: None,
                thinking_level: None,
                timing: None,
                composition: None,
            },
        }
    }

    /// 空闲在裕度窗口内且有过缓存命中，判热。
    #[test]
    fn fresh_with_cache_is_warm() {
        let probe = CacheProbe::new(Some(1_000), 300_000, true);
        assert_eq!(temperature(61_000, &probe), CacheTemperature::Warm);
    }

    /// 空闲恰好等于裕度窗口时已经算冷。
    #[test]
    fn exactly_at_window_is_cold() {
        let probe = CacheProbe::new(Some(1_000), 300_000, true);
        assert_eq!(temperature(241_000, &probe), CacheTemperature::Cold);
        assert_eq!(temperature(240_999, &probe), CacheTemperature::Warm);
    }

    /// 超过 TTL 判冷。
    #[test]
    fn past_ttl_is_cold() {
        let probe = CacheProbe::new(Some(0), 300_000, true);
        assert_eq!(temperature(239_999, &probe), CacheTemperature::Warm);
        assert_eq!(temperature(300_000, &probe), CacheTemperature::Cold);
        assert_eq!(temperature(300_001, &probe), CacheTemperature::Cold);
    }

    /// 没有上次请求时判未知。
    #[test]
    fn no_request_is_unknown() {
        let probe = CacheProbe::new(None, 300_000, false);
        assert_eq!(temperature(u64::MAX, &probe), CacheTemperature::Unknown);
        assert!(reason(u64::MAX, &probe).starts_with("unknown"));
    }

    /// 供应商不缓存时恒判冷。
    #[test]
    fn zero_ttl_is_cold() {
        let probe = CacheProbe::new(Some(1_000), 0, true);
        assert_eq!(temperature(1_001, &probe), CacheTemperature::Cold);
    }

    /// 空闲很短但上次请求没有缓存命中，判冷。
    #[test]
    fn fresh_without_cache_hit_is_cold() {
        let probe = CacheProbe::new(Some(1_000), 300_000, false);
        assert_eq!(temperature(2_000, &probe), CacheTemperature::Cold);
        assert!(reason(2_000, &probe).contains("无缓存命中"));
    }

    /// 时钟回拨判未知，不判热。
    #[test]
    fn clock_skew_is_unknown() {
        let probe = CacheProbe::new(Some(10_000), 300_000, true);
        assert_eq!(temperature(1_000, &probe), CacheTemperature::Unknown);
    }

    /// 从事件日志取证据：最后一条 assistant 决定时刻与缓存痕迹。
    #[test]
    fn probe_reads_last_assistant() {
        let entries = vec![
            assistant_entry("1000", 0, 4_000),
            assistant_entry("2000", 9_000, 0),
        ];
        let probe = CacheProbe::from_entries(&entries, 300_000);
        assert_eq!(probe.last_request_at, Some(2_000));
        assert!(probe.saw_cache);
    }

    /// 没有 assistant 消息时证据为空。
    #[test]
    fn probe_without_assistant() {
        let probe = CacheProbe::from_entries(&[], 300_000);
        assert_eq!(probe.last_request_at, None);
        assert!(!probe.saw_cache);
    }

    /// 时间戳解析失败的 assistant 不进入证据。
    #[test]
    fn unparsable_timestamp_is_skipped() {
        let entries = vec![assistant_entry("bad", 9_000, 0)];
        assert_eq!(
            CacheProbe::from_entries(&entries, 300_000).last_request_at,
            None
        );
    }
}

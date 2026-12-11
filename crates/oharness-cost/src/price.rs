//! 分时计价表。
//!
//! 数据结构与 `~/.pi/model-pricing.json` 的语义一致：价格（rate）分
//! 输入未命中 / 输入命中 / 输出三档；规则（rule）用星期、时段、日历、
//! 具体日期与有效期把价格绑定到时间上；方案（plan）聚合一串规则；
//! 模型再绑定到方案。

use chrono::{DateTime, Datelike, NaiveDate, Timelike, Utc};
use chrono_tz::Tz;
use serde::Deserialize;

/// 一档价格，单位为元 / 百万 token。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rate {
    /// 显示名。
    pub name: String,
    /// 输入未命中价。
    pub input_miss: f64,
    /// 输入命中价。
    pub input_hit: f64,
    /// 输出价。
    pub output: f64,
    /// 内部 ID。
    #[serde(rename = "_id", default)]
    pub id: String,
}

/// 日历：一组日期，支持 `YYYY-MM-DD` 与每年循环的 `MM-DD`。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calendar {
    /// 显示名。
    pub name: String,
    /// 日期列表。
    pub dates: Vec<String>,
    /// 内部 ID。
    #[serde(rename = "_id", default)]
    pub id: String,
}

/// 时间段规则。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    /// 显示名。
    pub name: String,
    /// 引用的价格 ID。
    #[serde(rename = "rateId", default)]
    pub rate_id: String,
    /// 时区。
    #[serde(default = "default_timezone")]
    pub timezone: String,
    /// 星期，1 为周一，7 为周日。空表示任意。
    #[serde(default)]
    pub weekdays: Vec<u32>,
    /// 时段，半开区间 `["HH:MM","HH:MM")`。空表示全天。
    #[serde(default)]
    pub ranges: Vec<[String; 2]>,
    /// 必须落在这些日历内。
    #[serde(default)]
    pub include_calendars: Vec<String>,
    /// 落在这些日历内则不匹配。
    #[serde(default)]
    pub exclude_calendars: Vec<String>,
    /// 必须命中的日期。
    #[serde(default)]
    pub include_dates: Vec<String>,
    /// 命中则不匹配的日期。
    #[serde(default)]
    pub exclude_dates: Vec<String>,
    /// 有效期截止日（含）。
    #[serde(default)]
    pub valid_until: Option<String>,
    /// 内部 ID。
    #[serde(rename = "_id", default)]
    pub id: String,
}

/// 方案：规则的有序集合。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// 显示名。
    pub name: String,
    /// 短名。
    #[serde(default)]
    pub alias: Option<String>,
    /// 引用的规则 ID。
    #[serde(rename = "ruleIds", default)]
    pub rule_ids: Vec<String>,
    /// 内部 ID。
    #[serde(rename = "_id", default)]
    pub id: String,
}

/// 模型与方案的绑定。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelBinding {
    /// provider 名。
    pub provider: String,
    /// 模型 ID。
    pub model: String,
    /// 引用的方案 ID。
    #[serde(rename = "planId", default)]
    pub plan_id: String,
    /// 是否启用。
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

/// 计价表整体。
#[derive(Debug, Clone, Deserialize, Default)]
pub struct PricingTable {
    /// 价格。
    #[serde(default)]
    pub rates: Vec<Rate>,
    /// 日历。
    #[serde(default)]
    pub calendars: Vec<Calendar>,
    /// 规则。
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// 方案。
    #[serde(default)]
    pub plans: Vec<Plan>,
    /// 模型绑定。
    #[serde(default)]
    pub models: Vec<ModelBinding>,
}

/// 解析命中的价格及来源规则名。
#[derive(Debug, Clone)]
pub struct ResolvedRate {
    /// 命中的规则名。
    pub rule_name: String,
    /// 命中的价格。
    pub rate: Rate,
    /// 是否为兜底结果：没有任何规则的时间窗命中，取方案内首条规则。
    pub fallback: bool,
}

impl PricingTable {
    /// 从 JSON 文本解析。
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| format!("解析计价表失败：{error}"))
    }

    /// 从文件读取。
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let text =
            std::fs::read_to_string(path).map_err(|error| format!("读取计价表失败：{error}"))?;
        Self::parse(&text)
    }

    /// 按模型与时刻解析价格。规则按方案内顺序匹配，首个命中者生效。
    pub fn resolve(&self, provider: &str, model: &str, at: DateTime<Utc>) -> Option<ResolvedRate> {
        let binding = self.find_binding(provider, model)?;
        let plan = self.plans.iter().find(|plan| plan.id == binding.plan_id)?;
        for rule_id in &plan.rule_ids {
            let Some(rule) = self.rules.iter().find(|rule| &rule.id == rule_id) else {
                continue;
            };
            if !self.rule_matches(rule, at) {
                continue;
            }
            let Some(rate) = self.rates.iter().find(|rate| rate.id == rule.rate_id) else {
                continue;
            };
            return Some(ResolvedRate {
                rule_name: rule.name.clone(),
                rate: rate.clone(),
                fallback: false,
            });
        }
        self.fallback(plan)
    }

    /// 兜底：时间落在所有规则窗口之外时，取方案内首条有效规则。
    ///
    /// 计价表允许存在未覆盖的时间窗（例如只定义了工作日高峰与法定假日）。
    /// 此时按方案首条规则估值，并在结果上标记，避免账本静默丢费用。
    fn fallback(&self, plan: &Plan) -> Option<ResolvedRate> {
        for rule_id in &plan.rule_ids {
            let Some(rule) = self.rules.iter().find(|rule| &rule.id == rule_id) else {
                continue;
            };
            let Some(rate) = self.rates.iter().find(|rate| rate.id == rule.rate_id) else {
                continue;
            };
            return Some(ResolvedRate {
                rule_name: rule.name.clone(),
                rate: rate.clone(),
                fallback: true,
            });
        }
        None
    }

    /// 计算一次调用的费用。参数单位为 token。
    pub fn cost(rate: &Rate, input_miss: u64, input_hit: u64, output: u64) -> f64 {
        let million = 1_000_000f64;
        (input_miss as f64 * rate.input_miss
            + input_hit as f64 * rate.input_hit
            + output as f64 * rate.output)
            / million
    }

    /// 查找模型绑定。
    fn find_binding(&self, provider: &str, model: &str) -> Option<&ModelBinding> {
        self.models
            .iter()
            .find(|item| item.enabled && item.provider == provider && item.model == model)
    }

    /// 判断规则是否命中指定时刻。
    fn rule_matches(&self, rule: &Rule, at: DateTime<Utc>) -> bool {
        let timezone: Tz = rule.timezone.parse().unwrap_or(chrono_tz::Asia::Shanghai);
        let local = at.with_timezone(&timezone);
        let date = local.date_naive();

        if !self.within_validity(rule, date) {
            return false;
        }
        if !self.matches_dates(&rule.include_dates, date) && !rule.include_dates.is_empty() {
            return false;
        }
        if self.matches_dates(&rule.exclude_dates, date) {
            return false;
        }
        if !rule.include_calendars.is_empty()
            && !self.matches_calendars(&rule.include_calendars, date)
        {
            return false;
        }
        if self.matches_calendars(&rule.exclude_calendars, date) {
            return false;
        }
        if !rule.weekdays.is_empty()
            && !rule
                .weekdays
                .contains(&local.weekday().number_from_monday())
        {
            return false;
        }
        if !rule.ranges.is_empty() && !self.matches_ranges(rule, local.hour(), local.minute()) {
            return false;
        }
        true
    }

    /// 有效期判断。
    fn within_validity(&self, rule: &Rule, date: NaiveDate) -> bool {
        let Some(valid_until) = &rule.valid_until else {
            return true;
        };
        match NaiveDate::parse_from_str(valid_until, "%Y-%m-%d") {
            Ok(limit) => date <= limit,
            Err(_) => true,
        }
    }

    /// 日期列表匹配，支持每年循环的 `MM-DD`。
    fn matches_dates(&self, dates: &[String], date: NaiveDate) -> bool {
        dates.iter().any(|item| {
            let exact = NaiveDate::parse_from_str(item, "%Y-%m-%d");
            match exact {
                Ok(parsed) => parsed == date,
                Err(_) => {
                    match NaiveDate::parse_from_str(&format!("{}-{item}", date.year()), "%Y-%m-%d")
                    {
                        Ok(parsed) => parsed == date,
                        Err(_) => false,
                    }
                }
            }
        })
    }

    /// 日历匹配：任一日历包含该日期即命中。
    fn matches_calendars(&self, calendar_ids: &[String], date: NaiveDate) -> bool {
        calendar_ids.iter().any(|calendar_id| {
            self.calendars
                .iter()
                .filter(|calendar| &calendar.id == calendar_id)
                .any(|calendar| self.matches_dates(&calendar.dates, date))
        })
    }

    /// 时段匹配。区间为半开 `[start, end)`。
    fn matches_ranges(&self, rule: &Rule, hour: u32, minute: u32) -> bool {
        let current = hour * 60 + minute;
        rule.ranges.iter().any(|[start, end]| {
            let Some(start_minutes) = parse_minutes(start) else {
                return false;
            };
            let Some(end_minutes) = parse_minutes(end) else {
                return false;
            };
            current >= start_minutes && current < end_minutes
        })
    }
}

/// `HH:MM` 转分钟数。
fn parse_minutes(value: &str) -> Option<u32> {
    let (hour, minute) = value.split_once(':')?;
    Some(hour.parse::<u32>().ok()? * 60 + minute.parse::<u32>().ok()?)
}

/// 默认时区。
fn default_timezone() -> String {
    "Asia/Shanghai".to_string()
}

/// 默认启用。
fn default_enabled() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    /// 测试用计价表：工作日高峰与全时谷价两条规则。
    fn table() -> PricingTable {
        PricingTable::parse(
            r#"{
              "rates": [
                {"_id":"r1","name":"峰价","inputMiss":2,"inputHit":0.04,"output":8},
                {"_id":"r2","name":"谷价","inputMiss":1,"inputHit":0.02,"output":4}
              ],
              "calendars": [{"_id":"c1","name":"假期","dates":["12-25"]}],
              "rules": [
                {"_id":"u1","name":"工作日高峰","rateId":"r1","timezone":"Asia/Shanghai",
                 "weekdays":[1,2,3,4,5],"ranges":[["09:00","12:00"],["14:00","18:00"]]},
                {"_id":"u2","name":"其余时段谷价","rateId":"r2","timezone":"Asia/Shanghai"}
              ],
              "plans": [{"_id":"p1","name":"默认","ruleIds":["u1","u2"]}],
              "models": [{"provider":"deepseek","model":"flash","planId":"p1","enabled":true}]
            }"#,
        )
        .expect("解析计价表")
    }

    /// 工作日高峰时段命中峰价。
    #[test]
    fn peak_window_matches_peak_rate() {
        // 2026-12-11 为周五，10:00 上海。
        let at = Utc.with_ymd_and_hms(2026, 12, 11, 2, 0, 0).unwrap();
        let resolved = table().resolve("deepseek", "flash", at).expect("命中规则");
        assert_eq!(resolved.rule_name, "工作日高峰");
        assert_eq!(resolved.rate.input_miss, 2.0);
        assert!(!resolved.fallback);
    }

    /// 午休时段落到兜底规则。
    #[test]
    fn lunch_break_falls_back() {
        let at = Utc.with_ymd_and_hms(2026, 12, 11, 4, 0, 0).unwrap();
        let resolved = table().resolve("deepseek", "flash", at).expect("命中规则");
        assert_eq!(resolved.rule_name, "其余时段谷价");
    }

    /// 未绑定模型不返回价格。
    #[test]
    fn unbound_model_has_no_rate() {
        let at = Utc.with_ymd_and_hms(2026, 12, 11, 2, 0, 0).unwrap();
        assert!(table().resolve("deepseek", "pro", at).is_none());
    }

    /// 费用按三档分别计算。
    #[test]
    fn cost_splits_cache_tiers() {
        let table = table();
        let rate = &table.rates[1];
        let cost = PricingTable::cost(rate, 1_000_000, 1_000_000, 1_000_000);
        assert!((cost - (1.0 + 0.02 + 4.0)).abs() < 1e-9);
    }

    /// 时段解析必须拒绝非法输入。
    #[test]
    fn invalid_time_is_rejected() {
        assert!(parse_minutes("9:00").is_some());
        assert!(parse_minutes("nine").is_none());
    }
}

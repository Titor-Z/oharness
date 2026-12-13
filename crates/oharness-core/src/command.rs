//! 输入框的 `/` 指令：语法、目录与匹配。
//!
//! 指令分两族：本表里的客户端指令（选中后不产生模型消息），以及技能
//! （`/技能名` 会被服务端展开成提示词，产生模型消息）。同名时指令优先。
//!
//! 语法规则与 dsh `interaction/commands` 一致：`/` 必须在文本起点，
//! 名字为小写字母、数字、`-`、`_` 或中文，名字后必须是结尾或空白；
//! 其余输入原样作为 `raw_input` 交给指令自己解析。路径（`/Users/...`）
//! 含大写字母或 `/`，因此天然不会被当成指令。

use serde::Serialize;

/// 指令被选中后的界面动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CommandKind {
    /// 弹出模型面板。
    Model,
    /// 弹出思考档面板。
    Thinking,
    /// 弹出权限三档菜单。
    Permission,
    /// 新建会话。
    New,
    /// 列出全部指令。
    Help,
    /// 压缩上下文。
    Compact,
    /// 选本地文件作为附件。
    Attach,
    /// 切换智能体预设（如 `/plan`）。
    Preset,
}

/// 一条指令的目录项。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandDescriptor {
    /// 注册名（不含斜杠）。
    pub name: String,
    /// 中文别名，输入时等值命中。
    pub aliases: Vec<String>,
    /// 显示标题。
    pub title: String,
    /// 一句话说明。
    pub description: String,
    /// 图标名，前端按名取字形。
    pub icon: String,
    /// 界面动作。
    pub kind: CommandKind,
    /// 参数提示；无参数时为 `None`。
    pub input_hint: Option<String>,
}

/// 解析后的指令行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLine {
    /// 指令名（不含斜杠）。
    pub name: String,
    /// 名字之后的原始输入，保留分隔空白。
    pub raw_input: String,
}

/// 内置指令目录。
pub fn commands() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            name: "model".to_string(),
            aliases: vec!["模型".to_string()],
            title: "切换模型".to_string(),
            description: "在卡片里选模型".to_string(),
            icon: "sparkle".to_string(),
            kind: CommandKind::Model,
            input_hint: Some("<供应商/模型>".to_string()),
        },
        CommandDescriptor {
            name: "thinking".to_string(),
            aliases: vec![
                "思考".to_string(),
                "推理".to_string(),
                "think".to_string(),
                "thinklevel".to_string(),
            ],
            title: "切换思考档".to_string(),
            description: "在卡片里选思考深度".to_string(),
            icon: "think-outline".to_string(),
            kind: CommandKind::Thinking,
            input_hint: Some("<档位>".to_string()),
        },
        CommandDescriptor {
            name: "permission".to_string(),
            aliases: vec!["权限".to_string()],
            title: "切换权限".to_string(),
            description: "只读 / 工作区写入 / 完全权限".to_string(),
            icon: "shield-outline".to_string(),
            kind: CommandKind::Permission,
            input_hint: Some("<策略>".to_string()),
        },
        CommandDescriptor {
            name: "compact".to_string(),
            aliases: vec!["压缩".to_string()],
            title: "压缩上下文".to_string(),
            description: "把早期对话压成检查点，保留最近内容".to_string(),
            icon: "archive-outline".to_string(),
            kind: CommandKind::Compact,
            input_hint: Some("<侧重>".to_string()),
        },
        CommandDescriptor {
            name: "new".to_string(),
            aliases: vec!["新建".to_string()],
            title: "新建会话".to_string(),
            description: "开一个干净的会话".to_string(),
            icon: "plus-outline".to_string(),
            kind: CommandKind::New,
            input_hint: None,
        },
        CommandDescriptor {
            name: "file".to_string(),
            aliases: vec!["文件".to_string()],
            title: "文件".to_string(),
            description: "选本地文件作为附件".to_string(),
            icon: "paperclip-outline".to_string(),
            kind: CommandKind::Attach,
            input_hint: None,
        },
        CommandDescriptor {
            name: "plan".to_string(),
            aliases: vec!["计划".to_string()],
            title: "计划模式".to_string(),
            description: "切换智能体：/plan 进入计划模式，/plan off 退出".to_string(),
            icon: "agent-preset-outline".to_string(),
            kind: CommandKind::Preset,
            input_hint: Some("off".to_string()),
        },
        CommandDescriptor {
            name: "help".to_string(),
            aliases: vec!["帮助".to_string()],
            title: "查看指令".to_string(),
            description: "列出全部指令与技能".to_string(),
            icon: "question-outline".to_string(),
            kind: CommandKind::Help,
            input_hint: None,
        },
    ]
}

/// 名字是否合法：小写字母、数字、`-`、`_` 或中文。
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|item| {
            item.is_ascii_lowercase()
                || item.is_ascii_digit()
                || item == '-'
                || item == '_'
                || (!item.is_ascii() && !item.is_whitespace() && !item.is_control())
        })
}

/// 解析一整段输入。
///
/// 语法不成立时返回 `None`，调用方应当把它当普通文本发送，
/// 这样路径与 URL 不会被误当成指令。
pub fn parse(line: &str) -> Option<CommandLine> {
    let rest = line.strip_prefix('/')?;
    let name_len = rest
        .find(|item: char| item.is_whitespace())
        .unwrap_or(rest.len());
    let (name, tail) = rest.split_at(name_len);
    match valid_name(name) {
        true => Some(CommandLine {
            name: name.to_string(),
            raw_input: tail.to_string(),
        }),
        false => None,
    }
}

/// 按名字或别名查找：精确名优先，其次别名。
pub fn resolve<'a>(name: &str, rows: &'a [CommandDescriptor]) -> Option<&'a CommandDescriptor> {
    rows.iter().find(|row| row.name == name).or_else(|| {
        rows.iter()
            .find(|row| row.aliases.iter().any(|alias| alias == name))
    })
}

/// 是否是「有序子序列」匹配（大小写不敏感）。
fn subsequence(haystack: &str, needle: &str) -> bool {
    let mut rest = haystack.chars().flat_map(char::to_lowercase);
    needle
        .chars()
        .flat_map(char::to_lowercase)
        .all(|want| rest.any(|have| have == want))
}

/// 模糊匹配：名字、标题、别名三者任一命中即可；前缀命中的排前面。
pub fn match_query(rows: &[CommandDescriptor], query: &str) -> Vec<CommandDescriptor> {
    let query = query.trim();
    if query.is_empty() {
        return rows.to_vec();
    }
    let mut hits: Vec<(usize, CommandDescriptor)> = rows
        .iter()
        .filter_map(|row| {
            let haystacks = std::iter::once(&row.name)
                .chain(std::iter::once(&row.title))
                .chain(row.aliases.iter());
            let best = haystacks
                .map(|text| {
                    let lowered = text.to_lowercase();
                    if lowered.starts_with(&query.to_lowercase()) {
                        0
                    } else if subsequence(text, query) {
                        1
                    } else {
                        2
                    }
                })
                .min()
                .unwrap_or(2);
            (best < 2).then(|| (best, row.clone()))
        })
        .collect();
    hits.sort_by_key(|left| left.0);
    hits.into_iter().map(|(_, row)| row).collect()
}

/// 输入框里正在输入的触发片段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerHit {
    /// `/` 在文本里的字节位置。
    pub start: usize,
    /// `/` 到光标之间的查询串。
    pub query: String,
    /// 是否位于文本开头（决定是否按「整段是指令」处理）。
    pub leading: bool,
}

/// 字符边界规则：只有文本开头、空白之后、标点之后才允许开指令。
/// `//` 与 URL 里的 `:/` 两种豁免保证路径与链接不弹菜单。
fn boundary_ok(draft: &str, index: usize) -> bool {
    if index == 0 {
        return true;
    }
    let previous = draft[..index].chars().next_back().unwrap_or(' ');
    if previous.is_whitespace() {
        return true;
    }
    if previous.is_alphanumeric() || previous == '_' {
        return false;
    }
    if previous == '/' {
        return false;
    }
    if previous == ':' {
        let before = draft[..index - 1].chars().next_back();
        return before.map(|item| item.is_whitespace()).unwrap_or(true);
    }
    true
}

/// 在光标处识别指令触发。
///
/// 从光标向左扫到最近的空白；途中遇到的 `/` 若过不了边界规则，继续向左找，
/// 这样 `https://example.com/a` 里的斜杠不会弹菜单。
pub fn trigger(draft: &str, caret: usize) -> Option<TriggerHit> {
    let caret = caret.min(draft.len());
    let head = &draft[..caret];
    let start_of_token = head
        .rfind(|item: char| item.is_whitespace())
        .map(|index| index + 1)
        .unwrap_or(0);
    let token = &head[start_of_token..];
    let offset = token.rfind('/')?;
    let index = start_of_token + offset;
    if !boundary_ok(draft, index) {
        return None;
    }
    Some(TriggerHit {
        start: index,
        query: draft[index + 1..caret].to_string(),
        leading: draft.trim_start().starts_with('/') && draft[..index].trim().is_empty(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 正常指令带参数。
    #[test]
    fn parses_name_and_input() {
        let parsed = parse("/compact 只看工具层").expect("应当解析成功");
        assert_eq!(parsed.name, "compact");
        assert_eq!(parsed.raw_input, " 只看工具层");
    }

    /// 中文名合法。
    #[test]
    fn chinese_name_is_valid() {
        let parsed = parse("/压缩").expect("应当解析成功");
        assert_eq!(parsed.name, "压缩");
        assert_eq!(parsed.raw_input, "");
    }

    /// 路径不是指令：含大写与斜杠。
    #[test]
    fn path_is_not_a_command() {
        assert!(parse("/Users/titor/a.rs").is_none());
        assert!(parse("/tmp").is_some(), "小写单词仍是合法名字");
    }

    /// 开头不是斜杠就不是指令。
    #[test]
    fn non_slash_text_is_not_a_command() {
        assert!(parse("看看 /compact").is_none());
    }

    /// 内联参数原样保留，名字在第一个空白处终止。
    #[test]
    fn inline_arguments_are_kept() {
        let thinking = parse("/thinking high").expect("应当解析成功");
        assert_eq!(thinking.name, "thinking");
        assert_eq!(thinking.raw_input, " high");
        let model = parse("/model deepseek/deepseek-chat").expect("应当解析成功");
        assert_eq!(model.name, "model");
        assert_eq!(model.raw_input, " deepseek/deepseek-chat");
        let bare = parse("/thinking").expect("应当解析成功");
        assert_eq!(bare.raw_input, "");
    }

    /// 思考档的别名与参数提示进目录。
    #[test]
    fn thinking_command_is_listed() {
        let rows = commands();
        let row = resolve("thinklevel", &rows).expect("别名应当命中");
        assert_eq!(row.name, "thinking");
        assert_eq!(row.kind, CommandKind::Thinking);
        assert_eq!(row.input_hint.as_deref(), Some("<档位>"));
    }

    /// 文件指令用中文别名可解析，动作是选文件。
    #[test]
    fn file_command_resolves_by_alias() {
        let rows = commands();
        let row = resolve("文件", &rows).expect("别名应当命中");
        assert_eq!(row.name, "file");
        assert_eq!(row.kind, CommandKind::Attach);
    }

    /// 空名字不是指令。
    #[test]
    fn empty_name_is_not_a_command() {
        assert!(parse("/ 说明").is_none());
        assert!(parse("/").is_none());
    }

    /// 别名与精确名都能解析，精确名优先。
    #[test]
    fn aliases_resolve() {
        let rows = commands();
        assert_eq!(
            resolve("模型", &rows).map(|row| row.name.clone()),
            Some("model".to_string())
        );
        assert_eq!(
            resolve("permission", &rows).map(|row| row.kind),
            Some(CommandKind::Permission)
        );
        assert!(resolve("nope", &rows).is_none());
    }

    /// 前缀命中排在子序列命中之前。
    #[test]
    fn prefix_ranks_before_subsequence() {
        let rows = commands();
        let hits = match_query(&rows, "co");
        assert_eq!(
            hits.first().map(|row| row.name.clone()),
            Some("compact".to_string())
        );
        let fuzzy = match_query(&rows, "cpt");
        assert_eq!(
            fuzzy.first().map(|row| row.name.clone()),
            Some("compact".to_string())
        );
    }

    /// 空查询返回全部行。
    #[test]
    fn empty_query_returns_all() {
        let rows = commands();
        assert_eq!(match_query(&rows, "").len(), rows.len());
    }

    /// 中文标题参与匹配。
    #[test]
    fn chinese_title_matches() {
        let rows = commands();
        let hits = match_query(&rows, "权限");
        assert_eq!(
            hits.first().map(|row| row.name.clone()),
            Some("permission".to_string())
        );
    }

    /// 文本开头的斜杠触发。
    #[test]
    fn trigger_at_start() {
        let hit = trigger("/com", 4).expect("应当触发");
        assert_eq!(hit.start, 0);
        assert_eq!(hit.query, "com");
        assert!(hit.leading);
    }

    /// URL 里的斜杠不触发。
    #[test]
    fn trigger_ignores_urls() {
        assert!(trigger("看 https:/", 8).is_none());
        assert!(trigger("http://a/b", 10).is_none());
    }

    /// 双斜杠不触发。
    #[test]
    fn trigger_ignores_double_slash() {
        assert!(trigger("//x", 3).is_none());
    }

    /// 空白之后的斜杠触发，且不算开头。
    #[test]
    fn trigger_after_space_is_inline() {
        let hit = trigger("看看 /mo", 10).expect("应当触发");
        assert_eq!(hit.query, "mo");
        assert!(!hit.leading);
    }

    /// 光标左侧有空白时不再触发。
    #[test]
    fn trigger_stops_at_whitespace() {
        assert!(trigger("/compact ", 9).is_none());
    }

    /// 词中斜杠不触发。
    #[test]
    fn trigger_ignores_word_slash() {
        assert!(trigger("a/b", 3).is_none());
    }
}

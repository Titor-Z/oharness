//! 配置值解析：字面量、环境变量与命令输出。
//!
//! 支持四种写法，与 pi 的 `resolve-config-value` 对齐：
//! - 字面量：`sk-xxx`
//! - 环境变量：`$NAME`
//! - 环境变量（花括号）：`${NAME}`，便于与后续字符拼接
//! - 命令输出：`!command`，取 stdout 并去掉首尾空白
//!
//! 结果只在进程内缓存，不写回配置文件，也不进入日志。

use std::collections::HashMap;
use std::process::Command;
use std::sync::Mutex;
use std::sync::OnceLock;

/// 命令输出缓存，避免同一个 `!command` 被反复执行。
static COMMAND_CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

/// 取缓存实例。
fn cache() -> &'static Mutex<HashMap<String, String>> {
    COMMAND_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 解析一个配置值。
pub fn resolve(value: &str) -> Result<String, String> {
    let value = value.trim();
    match value.strip_prefix('!') {
        Some(command) => run_command(command.trim()),
        None => resolve_template(value),
    }
}

/// 判断一个值是否需要解析：不含 `$` 且不以 `!` 开头时可直接使用。
pub fn is_literal(value: &str) -> bool {
    !value.starts_with('!') && !value.contains('$')
}

/// 解析模板里的环境变量引用。
fn resolve_template(input: &str) -> Result<String, String> {
    let mut output = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(dollar) = rest.find('$') {
        output.push_str(&rest[..dollar]);
        let after = &rest[dollar + 1..];

        // `$$` 与 `$!` 是转义，输出对应字符本身。
        match after.chars().next() {
            Some('$') => {
                output.push('$');
                rest = &after[1..];
                continue;
            }
            Some('!') => {
                output.push('!');
                rest = &after[1..];
                continue;
            }
            Some('{') => {
                let Some(end) = after.find('}') else {
                    return Err(format!("环境变量缺少右花括号：{input}"));
                };
                output.push_str(&read_env(&after[1..end])?);
                rest = &after[end + 1..];
                continue;
            }
            Some(character) if is_name_start(character) => {
                let length = name_length(after);
                output.push_str(&read_env(&after[..length])?);
                rest = &after[length..];
                continue;
            }
            _ => {
                output.push('$');
                rest = after;
            }
        }
    }

    output.push_str(rest);
    Ok(output)
}

/// 取环境变量的值，未设置即报错。
fn read_env(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|_| format!("环境变量 {name} 未设置"))
}

/// 变量名首字符的合法集合。
fn is_name_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

/// 变量名后续字符的合法集合。
fn is_name_continue(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// 取连续变量名的长度。
fn name_length(input: &str) -> usize {
    let mut length = 0;
    for character in input.chars() {
        if length == 0 && !is_name_start(character) {
            break;
        }
        if !is_name_continue(character) {
            break;
        }
        length += character.len_utf8();
    }
    length
}

/// 执行 `!command`，取 stdout。
fn run_command(command: &str) -> Result<String, String> {
    if command.is_empty() {
        return Err("命令为空：配置值只有 `!`".to_string());
    }

    if let Some(cached) = cache()
        .lock()
        .map_err(|_| "命令缓存不可用".to_string())?
        .get(command)
    {
        return Ok(cached.clone());
    }

    let output = Command::new("sh")
        .arg("-c")
        .arg(command)
        .output()
        .map_err(|error| format!("命令启动失败（{command}）：{error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("命令执行失败（{command}）：{}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if stdout.is_empty() {
        return Err(format!("命令没有输出（{command}）"));
    }

    cache()
        .lock()
        .map_err(|_| "命令缓存不可用".to_string())?
        .insert(command.to_string(), stdout.clone());
    Ok(stdout)
}

#[cfg(test)]
mod tests {
    use super::resolve;

    #[test]
    fn literal_passes_through() {
        assert_eq!(resolve("sk-abc").expect("字面量应原样返回"), "sk-abc");
    }

    #[test]
    fn env_variable_is_expanded() {
        // 用 PATH 做样本，避免测试设置全局状态。
        let expected = std::env::var("PATH").expect("PATH 必然存在");
        assert_eq!(resolve("$PATH").expect("环境变量应解析"), expected);
        assert_eq!(resolve("${PATH}").expect("花括号形式应解析"), expected);
    }

    #[test]
    fn escaped_dollar_stays() {
        assert_eq!(resolve("$$HOME").expect("转义应保留"), "$HOME");
    }

    #[test]
    fn missing_env_reports_error() {
        let error = resolve("$OHARNESS_MISSING_FOR_TEST").expect_err("未设置应报错");
        assert!(error.contains("OHARNESS_MISSING_FOR_TEST"));
    }

    #[test]
    fn command_output_is_trimmed() {
        assert_eq!(resolve("!printf 'value\\n'").expect("命令应成功"), "value");
    }

    #[test]
    fn failing_command_reports_error() {
        let error = resolve("!exit 3").expect_err("非零退出应报错");
        assert!(error.contains("命令执行失败"));
    }

    #[test]
    fn empty_command_output_reports_error() {
        let error = resolve("!true").expect_err("空输出应报错");
        assert!(error.contains("没有输出"));
    }
}

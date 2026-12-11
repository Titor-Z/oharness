//! Server-Sent Events 读取。
//!
//! 只实现 provider 用到的部分：`data:` 行累积，空行派发一个事件，
//! 其余字段（`event:`、`id:`、注释）忽略。

use std::io::{BufRead, Read};

/// 逐条读取 SSE 事件，每条事件的负载交给 `handler`。
///
/// `handler` 返回 `Err` 时立即中止读取，错误向上传递。
pub fn for_each_event<R, F>(mut reader: R, mut handler: F) -> Result<(), String>
where
    R: Read,
    F: FnMut(&str) -> Result<(), String>,
{
    let mut buffered = std::io::BufReader::new(&mut reader);
    let mut payload = String::new();
    let mut line = String::new();

    loop {
        line.clear();
        let read = buffered
            .read_line(&mut line)
            .map_err(|error| format!("读取流失败：{error}"))?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            if !payload.is_empty() {
                handler(&payload)?;
                payload.clear();
            }
            continue;
        }
        if let Some(data) = trimmed.strip_prefix("data:") {
            if !payload.is_empty() {
                payload.push('\n');
            }
            payload.push_str(data.trim_start());
        }
    }

    // 流结束时若仍有未派发的负载，补发一次。
    if !payload.is_empty() {
        handler(&payload)?;
    }
    Ok(())
}

/// 判断是否为流结束标记。
pub fn is_done(payload: &str) -> bool {
    payload.trim() == "[DONE]"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 两条事件必须分别派发。
    #[test]
    fn events_are_dispatched_separately() {
        let input = "data: one\n\ndata: two\n\n";
        let mut collected: Vec<String> = Vec::new();
        for_each_event(input.as_bytes(), |payload| {
            collected.push(payload.to_string());
            Ok(())
        })
        .expect("读取");
        assert_eq!(collected, ["one", "two"]);
    }

    /// 流结束标记必须可识别。
    #[test]
    fn done_marker_is_recognized() {
        assert!(is_done("[DONE]"));
        assert!(is_done(" [DONE] "));
        assert!(!is_done("{}"));
    }

    /// handler 报错必须中止。
    #[test]
    fn handler_error_stops_reading() {
        let input = "data: one\n\ndata: two\n\n";
        let result = for_each_event(input.as_bytes(), |_| Err("中断".to_string()));
        assert!(result.is_err());
    }
}

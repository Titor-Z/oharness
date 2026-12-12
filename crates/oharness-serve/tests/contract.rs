//! 事件契约的形状测试。
//!
//! 断言的是序列化后的字面 JSON：前端照着这些字符串解析，形状一变这里就红。

use oharness_serve::contract::OharnessEvent;

#[test]
fn text_delta_serializes_to_agreed_shape() {
    let event = OharnessEvent::TextDelta {
        text: "你好".to_string(),
    };
    assert_eq!(
        serde_json::to_string(&event).unwrap(),
        r#"{"kind":"textDelta","text":"你好"}"#
    );
}

#[test]
fn done_serializes_to_agreed_shape() {
    let event = OharnessEvent::Done {
        steps: 2,
        turn_total: 0.0123,
        session_total: 0.0456,
        cache_hit_rate: 0.82,
        input_tokens: 10_600,
        cached_tokens: 8_800,
        output_tokens: 500,
        llm_ms: 2680,
        tool_ms: 410,
        ttft_ms: 1700,
        ttft_steps: 2,
        decode_ms: 980,
        decode_tokens: 500,
        context: Some(oharness_serve::sessions_api::ContextUsage {
            used: 11_100,
            system: 1_500,
            tools: 7_700,
            messages: 1_900,
        }),
    };
    assert_eq!(
        serde_json::to_string(&event).unwrap(),
        r#"{"kind":"done","steps":2,"turnTotal":0.0123,"sessionTotal":0.0456,"cacheHitRate":0.82,"inputTokens":10600,"cachedTokens":8800,"outputTokens":500,"llmMs":2680,"toolMs":410,"ttftMs":1700,"ttftSteps":2,"decodeMs":980,"decodeTokens":500,"context":{"used":11100,"system":1500,"tools":7700,"messages":1900}}"#
    );
}

#[test]
fn error_serializes_to_agreed_shape() {
    let event = OharnessEvent::Error {
        message: "缺少 OHARNESS_API_KEY".to_string(),
    };
    assert_eq!(
        serde_json::to_string(&event).unwrap(),
        r#"{"kind":"error","message":"缺少 OHARNESS_API_KEY"}"#
    );
}

#[test]
fn reasoning_delta_serializes_to_agreed_shape() {
    let event = OharnessEvent::ReasoningDelta {
        text: "先看目录".to_string(),
    };
    assert_eq!(
        serde_json::to_string(&event).unwrap(),
        r#"{"kind":"reasoningDelta","text":"先看目录"}"#
    );
}

#[test]
fn tool_start_serializes_to_agreed_shape() {
    let event = OharnessEvent::ToolStart {
        id: "c1".to_string(),
        name: "bash".to_string(),
        arguments: r#"{"command":"ls"}"#.to_string(),
    };
    assert_eq!(
        serde_json::to_string(&event).unwrap(),
        r#"{"kind":"toolStart","id":"c1","name":"bash","arguments":"{\"command\":\"ls\"}"}"#
    );
}

#[test]
fn tool_end_serializes_to_agreed_shape() {
    let event = OharnessEvent::ToolEnd {
        id: "c1".to_string(),
        name: "bash".to_string(),
        is_error: false,
        output: "a.txt".to_string(),
    };
    assert_eq!(
        serde_json::to_string(&event).unwrap(),
        r#"{"kind":"toolEnd","id":"c1","name":"bash","isError":false,"output":"a.txt"}"#
    );
}

#[test]
fn commands_list_has_stable_shape() {
    let value = oharness_serve::commands_api::list().expect("目录应可读");
    let commands = value["commands"].as_array().expect("commands 应为数组");
    let model = commands
        .iter()
        .find(|row| row["name"] == "model")
        .expect("应内置 model 指令");
    assert_eq!(model["kind"], "model");
    assert_eq!(model["aliases"][0], "模型");
    assert!(model["title"].is_string());
    assert!(model["description"].is_string());
    assert!(commands.iter().any(|row| row["name"] == "compact"));
    assert!(value["skills"].is_array());
}

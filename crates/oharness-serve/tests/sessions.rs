//! 会话接口的端到端测试：建、列、切模型、切思考档、归档、改名。
//!
//! 独立测试进程，`OHARNESS_HOME` 与 `OHARNESS_API_KEY` 只在本进程内生效。

use oharness_core::event::ContentBlock;
use oharness_core::event::Message;
use oharness_core::event::SessionEntry;
use oharness_core::event::SessionLog;
use oharness_core::event::Usage;
use oharness_core::event::now_millis;
use oharness_serve::sessions_api;

/// 在会话日志里补一条用户消息和一条助手消息。
fn append_turn(log: &SessionLog) {
    log.append(&SessionEntry::Message {
        timestamp: now_millis(),
        message: Message::User {
            content: vec![ContentBlock::Text {
                text: "你好".to_string(),
            }],
        },
    })
    .expect("写用户消息");
    log.append(&SessionEntry::Message {
        timestamp: now_millis(),
        message: Message::Assistant {
            content: vec![ContentBlock::Text {
                text: "在".to_string(),
            }],
            provider: "deepseek".to_string(),
            model: "deepseek-flash".to_string(),
            usage: Usage {
                input: 10,
                output: 2,
                cache_read: 30,
                cache_write: 0,
            },
            stop_reason: None,
            thinking_level: Some("low".to_string()),
            timing: None,
            composition: None,
        },
    })
    .expect("写助手消息");
}

#[test]
fn session_lifecycle() {
    let home = std::env::temp_dir().join(format!("oharness-serve-sessions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("建临时目录");
    // SAFETY: 本测试二进制只有这一个测试，进程内独占设置环境变量。
    unsafe {
        std::env::set_var("OHARNESS_HOME", &home);
        std::env::set_var("OHARNESS_API_KEY", "test-key");
    }

    let cwd = home.join("project");
    std::fs::create_dir_all(&cwd).expect("建工作目录");
    // 名册不再内置：先把本用例要用的两个模型写进配置。
    // 推理档也必须由模型声明，否则切 `high` 会被夹到 `none`。
    let levels = || {
        Some(
            ["none", "low", "medium", "high", "xhigh", "max"]
                .into_iter()
                .map(oharness_core::model::Effort::level)
                .collect::<Vec<oharness_core::model::Effort>>(),
        )
    };
    let mut config = oharness_core::config::Config::default();
    config.providers.insert(
        "deepseek".to_string(),
        oharness_core::model::ProviderPatch {
            base_url: Some("https://api.deepseek.com".to_string()),
            models: Some(vec![
                oharness_core::model::ModelPatch {
                    id: Some("deepseek-flash".to_string()),
                    reasoning: Some(true),
                    levels: levels(),
                    ..Default::default()
                },
                oharness_core::model::ModelPatch {
                    id: Some("deepseek-v4-pro".to_string()),
                    reasoning: Some(true),
                    levels: levels(),
                    ..Default::default()
                },
            ]),
            ..Default::default()
        },
    );
    config.default_provider = "deepseek".to_string();
    config.default_model = "deepseek-flash".to_string();
    config.save().expect("写测试配置");

    let sessions = sessions_api::global().expect("初始化");
    let created = sessions
        .create(None, None, Some(&cwd.to_string_lossy()), None, None, None)
        .expect("新建会话");
    let id = created["id"].as_str().expect("会话 id").to_string();
    assert_eq!(created["messageCount"], 0);

    // 空会话不进列表。
    let listed = sessions.list(None, false).expect("列表");
    eprintln!("listed={listed}");
    assert_eq!(listed.as_array().map(Vec::len), Some(0));

    // 外部补一轮，随后对齐索引即可见。
    let (path, _, _) = oharness_core::sessions::find_log(sessions.root(), &id)
        .expect("查找日志")
        .expect("日志应存在");
    append_turn(&SessionLog::open(&path));
    sessions.reconcile().expect("对齐索引");
    let listed = sessions.list(None, false).expect("列表");
    assert_eq!(listed.as_array().map(Vec::len), Some(1));
    assert_eq!(listed[0]["title"], "你好");

    // 切模型与思考档。
    let binding = sessions
        .switch_model(&id, "deepseek", "deepseek-v4-pro")
        .expect("切模型");
    assert_eq!(binding["model"], "deepseek-v4-pro");
    let binding = sessions.switch_thinking(&id, "high").expect("切思考档");
    assert_eq!(binding["thinkingLevel"], "high");
    assert!(sessions.switch_thinking(&id, "turbo").is_err());

    // 摘要与历史。
    let detail = sessions.get(&id).expect("读取会话");
    assert_eq!(detail["meta"]["provider"], "deepseek");
    assert_eq!(detail["meta"]["model"], "deepseek-v4-pro");
    assert_eq!(detail["meta"]["thinkingLevel"], "high");
    assert_eq!(detail["meta"]["messageCount"], 2);
    assert_eq!(detail["meta"]["usage"]["cacheRead"], 30);
    assert_eq!(detail["messages"].as_array().map(Vec::len), Some(2));

    // 事件确实落到日志里。
    let entries = SessionLog::read(&path).expect("读日志");
    assert!(
        entries
            .iter()
            .any(|entry| matches!(entry, SessionEntry::ModelChange { .. }))
    );
    assert!(
        entries
            .iter()
            .any(|entry| matches!(entry, SessionEntry::ThinkingLevelChange { .. }))
    );

    // 改名与归档。
    let renamed = sessions.rename(&id, "我的会话").expect("改名");
    assert_eq!(renamed["title"], "我的会话");
    assert_eq!(renamed["titleSource"], "user");
    sessions.archive(&id, true).expect("归档");
    let listed = sessions.list(None, false).expect("列表");
    assert_eq!(listed.as_array().map(Vec::len), Some(0));
    let all = sessions.list(None, true).expect("含归档");
    assert_eq!(all.as_array().map(Vec::len), Some(1));
    sessions.archive(&id, false).expect("取消归档");
    let listed = sessions.list(None, false).expect("列表");
    assert_eq!(listed.as_array().map(Vec::len), Some(1));
}

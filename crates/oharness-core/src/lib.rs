//! OHarness 运行时核心。
//!
//! 承载会话事件模型、派生历史、agent 循环、流式解析与成本记账。
//! 本 crate 不依赖 Tauri，可独立测试。

pub mod agent;
pub mod cache;
pub mod capabilities;
pub mod catalog;
pub mod command;
pub mod compaction;
pub mod config;
pub mod config_value;
pub mod db;
pub mod discover;
pub mod event;
pub mod history;
pub mod import_pi;
pub mod json_norm;
pub mod llm;
pub mod llm_anthropic;
pub mod model;
pub mod payload;
pub mod pi_session;
pub mod policy;
pub mod prompt;
pub mod session_index;
pub mod session_meta;
pub mod sessions;
pub mod sse;
pub mod tool;
pub mod tools;
pub mod turn_event;

//! 全局配置：`~/.oharness/config.json`。
//!
//! 字段与 pi 的 `~/.pi/agent/models.json` 同名同义（camelCase），便于直接导入。
//! 解析顺序见 `docs/spec/config.md`：内置目录 < 用户配置 < 会话绑定。

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use serde::Deserialize;
use serde::Serialize;

use crate::model::ProviderPatch;

/// 当前用户的主目录。
///
/// 顺序按平台定：
/// * Windows：`USERPROFILE` → `HOMEDRIVE` + `HOMEPATH` → `HOME`。Windows 原生没有 `HOME`，
///   而从 Git Bash / MSYS 起的进程会把它设成 `/c/Users/x` 这种 POSIX 形态，`std::fs` 解不了，
///   所以 `HOME` 排在最后。
/// * 其它：`HOME` → `USERPROFILE`。
///
/// 每个候选都要求是绝对路径且真实存在，全不合格时返回 `None`，由调用方决定回落。
pub fn home_directory() -> Option<PathBuf> {
    let mut candidates: Vec<Option<PathBuf>> = Vec::new();
    let env_path = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    match cfg!(windows) {
        true => {
            candidates.push(env_path("USERPROFILE"));
            let drive = std::env::var_os("HOMEDRIVE").filter(|value| !value.is_empty());
            let rest = std::env::var_os("HOMEPATH").filter(|value| !value.is_empty());
            candidates.push(match (drive, rest) {
                (Some(drive), Some(rest)) => {
                    let mut path = PathBuf::from(drive);
                    path.push(rest);
                    Some(path)
                }
                _ => None,
            });
            candidates.push(env_path("HOME"));
        }
        false => {
            candidates.push(env_path("HOME"));
            candidates.push(env_path("USERPROFILE"));
        }
    }
    pick_home(candidates)
}

/// 取第一个「绝对路径且存在」的候选。
pub fn pick_home(candidates: Vec<Option<PathBuf>>) -> Option<PathBuf> {
    candidates
        .into_iter()
        .flatten()
        .find(|path| path.is_absolute() && path.is_dir())
}

/// 配置根目录：`OHARNESS_HOME` 优先，否则 `~/.oharness`。
pub fn home() -> PathBuf {
    if let Some(value) = std::env::var_os("OHARNESS_HOME") {
        return PathBuf::from(value);
    }
    // 拿不到主目录时落在进程目录，不用相对路径：相对路径会把配置写进未知的 CWD。
    let base = home_directory()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    base.join(".oharness")
}

/// 配置文件路径。
pub fn path() -> PathBuf {
    home().join("config.json")
}

/// 工具审批策略。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Policy {
    /// 只读工具自动执行，写操作拒绝。
    #[default]
    #[serde(rename = "read-only")]
    ReadOnly,
    /// 工作区内写操作自动执行。
    #[serde(rename = "workspace-write")]
    WorkspaceWrite,
    /// 全部放行（无沙箱），界面上需二次确认。
    #[serde(rename = "full-access")]
    FullAccess,
}

impl Policy {
    /// 策略的序列化名，用于事件与接口。
    pub fn name(&self) -> &'static str {
        match self {
            Policy::ReadOnly => "read-only",
            Policy::WorkspaceWrite => "workspace-write",
            Policy::FullAccess => "full-access",
        }
    }

    /// 从序列化名解析；未知名返回 None。
    pub fn by_name(name: &str) -> Option<Policy> {
        match name {
            "read-only" => Some(Policy::ReadOnly),
            "workspace-write" => Some(Policy::WorkspaceWrite),
            "full-access" => Some(Policy::FullAccess),
            _ => None,
        }
    }
}

/// 本地桥配置。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Server {
    /// 监听端口。8787 已被本地网关占用，默认 8788。
    #[serde(default = "default_port")]
    pub port: u16,
}

impl Default for Server {
    fn default() -> Server {
        Server {
            port: default_port(),
        }
    }
}

/// 默认端口。
fn default_port() -> u16 {
    8788
}

/// agent 运行参数。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Agent {
    /// 工具审批策略。
    #[serde(default)]
    pub policy: Policy,
    /// 上下文压缩。
    #[serde(default)]
    pub compaction: Compaction,
}

/// 上下文压缩参数。
///
/// 默认关闭：日常会话靠缓存命中，压缩只在接近上下文窗口或供应商报溢出时才值得付。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Compaction {
    /// 是否启用。默认关闭，溢出时仍会兜底压一次。
    #[serde(default)]
    pub enabled: bool,
    /// 预留量：估算 token 超过「窗口 - 预留」时触发。
    #[serde(default = "default_reserve_tokens")]
    pub reserve_tokens: u64,
    /// 保留的最近 token 量：压缩后这段时间的原文逐字保留。
    #[serde(default = "default_keep_recent_tokens")]
    pub keep_recent_tokens: u64,
}

/// 默认预留量。
fn default_reserve_tokens() -> u64 {
    16_384
}

/// 默认保留量。
fn default_keep_recent_tokens() -> u64 {
    20_000
}

impl Default for Compaction {
    fn default() -> Compaction {
        Compaction {
            enabled: false,
            reserve_tokens: default_reserve_tokens(),
            keep_recent_tokens: default_keep_recent_tokens(),
        }
    }
}

impl Compaction {
    /// 触发阈值：窗口减去预留，至少留一成窗口。
    /// @param context_window 模型上下文窗口。
    pub fn threshold(&self, context_window: u64) -> u64 {
        let reserve = self.reserve_tokens.min(context_window / 2);
        context_window.saturating_sub(reserve)
    }
}

/// 目录配置。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Paths {
    /// 会话日志根目录，按工作区分列。
    #[serde(default = "default_sessions")]
    pub sessions: String,
    /// 计价表路径（计费唯一真相）。
    #[serde(default = "default_pricing")]
    pub pricing: String,
    /// Pi 文档根，用于注入 `<docs>` 段；为空表示不注入。
    #[serde(default)]
    pub docs_root: String,
}

impl Default for Paths {
    fn default() -> Paths {
        Paths {
            sessions: default_sessions(),
            pricing: default_pricing(),
            docs_root: String::new(),
        }
    }
}

impl Paths {
    /// 会话根目录（已展开 `~`）。
    ///
    /// 默认值落在 `OHARNESS_HOME` 下，这样测试与多实例隔离不用改配置。
    pub fn sessions_dir(&self) -> PathBuf {
        match self.sessions.trim().strip_prefix("~/.oharness") {
            Some(rest) => home().join(rest.trim_start_matches('/')),
            None => expand_tilde(&self.sessions),
        }
    }

    /// 计价表路径（已展开 `~`）。
    pub fn pricing_path(&self) -> PathBuf {
        expand_tilde(&self.pricing)
    }
}

/// 会话目录默认值。
fn default_sessions() -> String {
    "~/.oharness/sessions".to_string()
}

/// 计价表默认值。
fn default_pricing() -> String {
    "~/.pi/model-pricing.json".to_string()
}

/// 工作区登记项。
///
/// 只登记用户希望在左栏看到的工作目录；移除登记不删除磁盘目录，也不删除会话，
/// 那些会话会掉进左栏的「未分组」。
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceEntry {
    /// 绝对路径。
    pub path: String,
    /// 显示名；省略时取目录名。
    #[serde(default)]
    pub name: Option<String>,
}

/// 全局配置。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    /// 新会话默认供应商。
    #[serde(default = "default_provider_id")]
    pub default_provider: String,
    /// 新会话默认模型。
    #[serde(default = "default_model_id")]
    pub default_model: String,
    /// 模型选择范围；空表示不限制。
    #[serde(default)]
    pub enabled_models: Vec<String>,
    /// 本地桥。
    #[serde(default)]
    pub server: Server,
    /// agent 参数。
    #[serde(default)]
    pub agent: Agent,
    /// 目录。
    #[serde(default)]
    pub paths: Paths,
    /// 供应商覆盖与新增。
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderPatch>,
    /// 左栏登记的工作区。
    #[serde(default)]
    pub workspaces: Vec<WorkspaceEntry>,
}

/// 默认供应商：空串表示尚未选择（首次添加提供商时写入）。
fn default_provider_id() -> String {
    String::new()
}

/// 默认模型：空串表示尚未选择。
fn default_model_id() -> String {
    String::new()
}

impl Default for Config {
    fn default() -> Config {
        Config {
            default_provider: default_provider_id(),
            default_model: default_model_id(),
            enabled_models: Vec::new(),
            server: Server::default(),
            agent: Agent::default(),
            paths: Paths::default(),
            providers: BTreeMap::new(),
            workspaces: Vec::new(),
        }
    }
}

impl Config {
    /// 读取配置。
    ///
    /// 唯一真相是 `~/.oharness/oharness.nodb` 里的 `config` 文档；首次运行时若只有旧的
    /// `config.json`，导入后把旧文件改名留档。库打不开时退到只读镜像。
    pub fn load() -> Result<Config, String> {
        match crate::db::with(load_document) {
            Ok(Some(config)) => Ok(config),
            Ok(None) => bootstrap(),
            // 库被别的进程长时间占用：镜像文件是上次写入的副本，够读不够写。
            Err(error) => match Config::load_from(&mirror_path()) {
                Ok(config) => Ok(config),
                Err(_) => Err(error),
            },
        }
    }

    /// 写入配置：先落库，再导出只读镜像。
    pub fn save(&self) -> Result<(), String> {
        self.validate()?;
        crate::db::with(|db| save_document(db, self))?;
        Config::save_to(&mirror_path(), &self.masked())
    }

    /// 供镜像导出的副本：字面量凭证换成占位，`$ENV` / `!command` 原样保留。
    fn masked(&self) -> Config {
        let mut clone = self.clone();
        for provider in clone.providers.values_mut() {
            let literal = provider.api_key.as_deref().is_some_and(|key| {
                let key = key.trim();
                !key.is_empty() && !key.starts_with('$') && !key.starts_with('!')
            });
            if literal {
                provider.api_key = Some("已配置（镜像不写明文）".to_string());
            }
        }
        clone
    }

    /// 读取指定路径的配置；文件不存在时返回默认（没有任何供应商）。
    pub fn load_from(path: &Path) -> Result<Config, String> {
        match fs::read_to_string(path) {
            Ok(text) => {
                let mut config: Config = serde_json::from_str(&text)
                    .map_err(|error| format!("配置解析失败（{}）：{error}", path.display()))?;
                config.drop_incomplete();
                Ok(config)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(error) => Err(format!("配置读取失败（{}）：{error}", path.display())),
        }
    }

    /// 丢掉「不完整」的供应商：缺地址或缺模型的条目不能服务任何请求。
    ///
    /// 旧版本把内置目录当底座，用户配置里可能只留了一条密钥；没有内置模型后
    /// 这类残条既不可用也不可在界面上补全，直接在读入时移除。
    pub fn drop_incomplete(&mut self) {
        self.providers.retain(|_id, patch| {
            let has_base = patch
                .base_url
                .as_deref()
                .is_some_and(|value| !value.trim().is_empty());
            let has_models = patch
                .models
                .as_deref()
                .is_some_and(|models| !models.is_empty());
            has_base && has_models
        });
        self.repair_default();
    }

    /// 默认绑定失效时重新指向第一家的第一条模型；一家都不剩时清空。
    pub fn repair_default(&mut self) {
        let keeps = self
            .providers
            .get(&self.default_provider)
            .and_then(|patch| patch.models.as_deref())
            .is_some_and(|models| {
                models
                    .iter()
                    .any(|model| model.id.as_deref() == Some(self.default_model.as_str()))
            });
        if keeps {
            return;
        }
        let Some((id, patch)) = self.providers.iter().next() else {
            self.default_provider.clear();
            self.default_model.clear();
            return;
        };
        self.default_provider = id.clone();
        self.default_model = patch
            .models
            .as_deref()
            .and_then(|models| models.first())
            .and_then(|model| model.id.clone())
            .unwrap_or_default();
    }

    /// 写入指定路径：先写临时文件再改名，权限 0600。
    pub fn save_to(path: &Path, config: &Config) -> Result<(), String> {
        let Some(parent) = path.parent() else {
            return Err(format!("配置路径没有父目录：{}", path.display()));
        };
        fs::create_dir_all(parent)
            .map_err(|error| format!("配置目录创建失败（{}）：{error}", parent.display()))?;

        let text = serde_json::to_string_pretty(config)
            .map_err(|error| format!("配置序列化失败：{error}"))?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, text)
            .map_err(|error| format!("配置写入失败（{}）：{error}", temporary.display()))?;
        restrict_permissions(&temporary)?;
        fs::rename(&temporary, path)
            .map_err(|error| format!("配置落盘失败（{}）：{error}", path.display()))
    }

    /// 结构校验：供应商完整、模型 id 唯一、默认模型可解析。
    ///
    /// 名册为空（用户还没添加任何模型）是合法状态，此时不要求默认绑定。
    pub fn validate(&self) -> Result<(), String> {
        let table = crate::model::provider_table(self)?;
        for provider in table.values() {
            if provider.base_url.trim().is_empty() {
                return Err(format!("供应商 {} 缺少 baseUrl", provider.id));
            }
            if provider.models.is_empty() {
                return Err(format!("供应商 {} 没有任何模型", provider.id));
            }
            let mut seen = Vec::new();
            for model in &provider.models {
                if seen.contains(&model.id) {
                    return Err(format!("供应商 {} 的模型 {} 重复", provider.id, model.id));
                }
                seen.push(model.id.clone());
            }
        }
        if table.is_empty() {
            return Ok(());
        }
        crate::model::resolve_default(self)?;
        Ok(())
    }
}

/// 配置在库里的集合名。
const DOCUMENT_COLLECTION: &str = "config";

/// 配置文档的主键。
const DOCUMENT_ID: &str = "default";

/// 配置文档版本；结构变更时递增并在读取时迁移。
pub const SCHEMA_VERSION: u64 = 2;

/// 只读镜像路径：给人看、给 git 对比，不参与读写判定。
pub fn mirror_path() -> PathBuf {
    home().join("config.export.json")
}

/// 从库里读 `config` 文档。
fn load_document(db: &nodblite::Database) -> Result<Option<Config>, String> {
    let Some(document) = db
        .get_by_id(DOCUMENT_COLLECTION, DOCUMENT_ID)
        .map_err(|error| format!("配置读取失败：{error}"))?
    else {
        return Ok(None);
    };
    let value = serde_json::Value::Object(document);
    let mut body = value.get("body").cloned().unwrap_or(value);
    // 旧配置里有已废弃的 `agent.maxSteps`：读入时丢掉，否则 `deny_unknown_fields` 会拒绝。
    if let Some(agent) = body
        .get_mut("agent")
        .and_then(serde_json::Value::as_object_mut)
    {
        agent.remove("maxSteps");
    }
    let mut config: Config =
        serde_json::from_value(body).map_err(|error| format!("配置文档解析失败：{error}"))?;
    // 旧版本的残条（只有密钥、没有地址与模型）在读取时丢弃，並清掉失效的默认绑定。
    config.drop_incomplete();
    Ok(Some(config))
}

/// 把整份配置写成一个文档（配置很小，整份覆盖比逐字段合并更好维护）。
fn save_document(db: &nodblite::Database, config: &Config) -> Result<(), String> {
    let body = serde_json::to_value(config).map_err(|error| format!("配置序列化失败：{error}"))?;
    let document = serde_json::json!({
        "_id": DOCUMENT_ID,
        "schemaVersion": SCHEMA_VERSION,
        "body": body,
    });
    // 主键不可改，更新时只提交其余字段。
    let fields = serde_json::json!({
        "schemaVersion": SCHEMA_VERSION,
        "body": body,
    });
    let update = nodblite::query::Update::from_value(&serde_json::json!({ "$set": fields }))
        .map_err(|error| format!("配置更新构造失败：{error}"))?;
    match db
        .get_by_id(DOCUMENT_COLLECTION, DOCUMENT_ID)
        .map_err(|error| format!("配置读取失败：{error}"))?
    {
        Some(_) => {
            db.update_by_id(DOCUMENT_COLLECTION, DOCUMENT_ID, &update)
                .map_err(|error| format!("配置写入失败：{error}"))?;
        }
        None => {
            let mut document = nodblite::Document::from_json(&document.to_string())
                .map_err(|error| format!("配置文档构造失败：{error}"))?;
            db.insert(DOCUMENT_COLLECTION, &mut document)
                .map_err(|error| format!("配置写入失败：{error}"))?;
        }
    }
    Ok(())
}

/// 首次运行：从旧 `config.json` 导入；没有旧文件就用内置默认并落库。
fn bootstrap() -> Result<Config, String> {
    let legacy = path();
    let config = match legacy.exists() {
        true => {
            let config = Config::load_from(&legacy)?;
            let archived = legacy.with_extension("json.imported");
            std::fs::rename(&legacy, &archived)
                .map_err(|error| format!("旧配置归档失败（{}）：{error}", archived.display()))?;
            println!(
                "已把 {} 导入数据库，旧文件保留为 {}",
                legacy.display(),
                archived.display()
            );
            config
        }
        false => Config::default(),
    };
    config.save()?;
    Ok(config)
}

/// 展开路径开头的 `~`。
pub fn expand_tilde(value: &str) -> PathBuf {
    let Some(rest) = value.strip_prefix("~/") else {
        return PathBuf::from(value);
    };
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(rest)
}

/// 收紧文件权限（仅 Unix）。
fn restrict_permissions(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = fs::Permissions::from_mode(0o600);
        fs::set_permissions(path, permissions)
            .map_err(|error| format!("权限设置失败（{}）：{error}", path.display()))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Config;
    use super::Policy;
    use super::expand_tilde;

    /// 库往返：写进去的配置能原样读回，镜像里不出现字面量凭证。
    #[test]
    fn store_round_trips_and_masks_mirror() {
        let dir = std::env::temp_dir().join(format!("oharness-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("建目录");
        // SAFETY: 该测试独占本进程的环境变量设置。
        unsafe { std::env::set_var("OHARNESS_HOME", &dir) };

        let mut config = Config::default();
        config.providers.insert(
            "demo".to_string(),
            crate::model::ProviderPatch {
                base_url: Some("https://example.com".to_string()),
                api_key: Some("sk-literal-secret".to_string()),
                models: Some(vec![crate::model::ModelPatch {
                    id: Some("m1".to_string()),
                    ..crate::model::ModelPatch::default()
                }]),
                ..crate::model::ProviderPatch::default()
            },
        );
        config.default_provider = "demo".to_string();
        config.default_model = "m1".to_string();
        config.save().expect("写入");

        let loaded = Config::load().expect("读取");
        assert_eq!(loaded.default_model, "m1");
        assert_eq!(
            loaded.providers["demo"].api_key.as_deref(),
            Some("sk-literal-secret")
        );

        let mirror = std::fs::read_to_string(super::mirror_path()).expect("镜像");
        assert!(!mirror.contains("sk-literal-secret"), "镜像不得写明文凭证");

        let _ = std::fs::remove_dir_all(&dir);
        unsafe { std::env::remove_var("OHARNESS_HOME") };
    }

    #[test]
    fn defaults_are_empty() {
        let config = Config::default();
        // 不内置任何供应商与模型：默认绑定两个字段都是空串。
        assert_eq!(config.default_provider, "");
        assert_eq!(config.default_model, "");
        assert!(config.providers.is_empty());
        assert!(config.validate().is_ok(), "空名册是合法状态");
        assert_eq!(config.server.port, 8788);
        assert_eq!(config.agent.policy, Policy::ReadOnly);
        assert_eq!(config.paths.sessions, "~/.oharness/sessions");
    }

    #[test]
    fn incomplete_provider_is_dropped() {
        let mut config = Config::default();
        config.providers.insert(
            "deepseek".to_string(),
            crate::model::ProviderPatch {
                api_key: Some("sk-old".to_string()),
                ..crate::model::ProviderPatch::default()
            },
        );
        config.default_provider = "deepseek".to_string();
        config.default_model = "deepseek-flash".to_string();

        config.drop_incomplete();

        assert!(config.providers.is_empty(), "缺地址与模型的残条应被丢弃");
        assert_eq!(config.default_provider, "");
        assert_eq!(config.default_model, "");
    }

    #[test]
    fn missing_file_returns_defaults() {
        let config = Config::load_from(std::path::Path::new("/tmp/oharness-missing-config.json"))
            .expect("缺失文件不应报错");
        assert_eq!(config.default_model, "");
        assert!(config.providers.is_empty());
    }

    #[test]
    fn roundtrip_preserves_fields() {
        let config = Config {
            default_model: "deepseek-v4-pro".to_string(),
            enabled_models: vec!["deepseek/*".to_string()],
            ..Config::default()
        };
        let text = serde_json::to_string(&config).expect("序列化应成功");
        let parsed: Config = serde_json::from_str(&text).expect("反序列化应成功");
        assert_eq!(parsed.default_model, "deepseek-v4-pro");
        assert_eq!(parsed.enabled_models, ["deepseek/*"]);
    }

    #[test]
    fn unknown_field_is_rejected() {
        let error =
            serde_json::from_str::<Config>(r#"{"unknown": 1}"#).expect_err("未知字段应报错");
        assert!(error.to_string().contains("unknown"));
    }

    #[test]
    fn camel_case_fields_are_accepted() {
        let config: Config =
            serde_json::from_str(r#"{"defaultProvider":"zai","defaultModel":"glm-5.3-flash"}"#)
                .expect("应接受 camelCase");
        assert_eq!(config.default_provider, "zai");
        assert_eq!(config.default_model, "glm-5.3-flash");
    }

    #[test]
    fn tilde_is_expanded() {
        let home = std::env::var("HOME").expect("HOME 必然存在");
        assert_eq!(expand_tilde("~/x").to_string_lossy(), format!("{home}/x"));
        assert_eq!(expand_tilde("/abs").to_string_lossy(), "/abs");
    }

    #[test]
    fn validate_rejects_unknown_override() {
        let mut config = Config::default();
        config.providers.insert(
            "demo".to_string(),
            crate::model::ProviderPatch {
                model_overrides: Some(std::collections::BTreeMap::from([(
                    "missing".to_string(),
                    crate::model::ModelPatch::default(),
                )])),
                ..crate::model::ProviderPatch::default()
            },
        );
        assert!(config.validate().is_err());
    }
}

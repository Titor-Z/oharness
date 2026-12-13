//! 内置能力的种子文件与物化。
//!
//! 种子随程序编译进二进制（`assets/builtin/`），首次启动物化到 `~/.oharness/`，之后用户可以随便改。
//! `~/.oharness/.seed.json` 记录每个单元的 `seedVersion` 与当时的 `digest`：
//! 摘要相等说明没改过，升级可以覆盖；不等说明用户改过，升级绝不覆盖。

use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;

use serde::Deserialize;
use serde::Serialize;

use super::paths;

/// 当前种子版本。
pub const SEED_VERSION: u32 = 1;

/// 一个种子文件。
pub struct SeedFile {
    /// 所属单元（预设为单文件，技能为目录）。
    pub unit: &'static str,
    /// 相对 `~/.oharness` 的路径。
    pub rel: &'static str,
    /// 内容。
    pub body: &'static str,
}

/// 全部种子文件。
pub const FILES: &[SeedFile] = &[
    SeedFile {
        unit: "agents/standard.md",
        rel: "agents/standard.md",
        body: include_str!("../../../../assets/builtin/agents/standard.md"),
    },
    SeedFile {
        unit: "agents/plan.md",
        rel: "agents/plan.md",
        body: include_str!("../../../../assets/builtin/agents/plan.md"),
    },
    SeedFile {
        unit: "skills/todo",
        rel: "skills/todo/SKILL.md",
        body: include_str!("../../../../assets/builtin/skills/todo/SKILL.md"),
    },
    SeedFile {
        unit: "skills/oharness-help",
        rel: "skills/oharness-help/SKILL.md",
        body: include_str!("../../../../assets/builtin/skills/oharness-help/SKILL.md"),
    },
    SeedFile {
        unit: "skills/web-search",
        rel: "skills/web-search/SKILL.md",
        body: include_str!("../../../../assets/builtin/skills/web-search/SKILL.md"),
    },
    SeedFile {
        unit: "skills/web-fetch",
        rel: "skills/web-fetch/SKILL.md",
        body: include_str!("../../../../assets/builtin/skills/web-fetch/SKILL.md"),
    },
];

/// 一个单元的种子记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    /// 种子版本。
    seed_version: u32,
    /// 物化当时的摘要。
    digest: String,
}

/// 记录文件。
#[derive(Debug, Default, Serialize, Deserialize)]
struct Record {
    /// 单元 → 记录。
    #[serde(default)]
    seeds: BTreeMap<String, Entry>,
}

/// 物化结果。
pub struct Materialized {
    /// 新建的单元。
    pub created: Vec<String>,
    /// 覆盖的单元（用户没改过）。
    pub updated: Vec<String>,
    /// 保留的单元（用户改过）。
    pub kept: Vec<String>,
}

/// 把种子文件物化到用户目录。
/// @param home 用户根目录。
/// @returns 每个单元的处理结果。
pub fn materialize(home: &Path) -> Result<Materialized, String> {
    let mut record = read_record(home);
    let mut out = Materialized {
        created: Vec::new(),
        updated: Vec::new(),
        kept: Vec::new(),
    };
    let units = units();
    for (unit, files) in &units {
        let target = home.join(unit);
        let exists = match unit.starts_with("skills/") {
            true => target.is_dir(),
            false => target.is_file(),
        };
        match exists {
            false => {
                write_unit(home, files)?;
                let digest = super::digest_of(&target).unwrap_or_default();
                record.seeds.insert(
                    unit.clone(),
                    Entry {
                        seed_version: SEED_VERSION,
                        digest,
                    },
                );
                out.created.push(unit.clone());
            }
            true => {
                let current = super::digest_of(&target).unwrap_or_default();
                let editable = record
                    .seeds
                    .get(unit)
                    .map(|entry| entry.digest == current)
                    .unwrap_or(false);
                match editable {
                    true => {
                        write_unit(home, files)?;
                        let digest = super::digest_of(&target).unwrap_or_default();
                        record.seeds.insert(
                            unit.clone(),
                            Entry {
                                seed_version: SEED_VERSION,
                                digest,
                            },
                        );
                        out.updated.push(unit.clone());
                    }
                    false => out.kept.push(unit.clone()),
                }
            }
        }
    }
    retire_stale(home, &mut record);
    write_record(home, &record)?;
    super::skills::invalidate();
    Ok(out)
}

/// 退掉已经不再是种子的旧单元：文件未被用户改过就删掉，改过的保留。
/// @param home 用户根目录。
/// @param record 种子记录（会就地移除已退掉的条目）。
fn retire_stale(home: &Path, record: &mut Record) {
    let live: Vec<&str> = FILES.iter().map(|file| file.unit).collect();
    let stale: Vec<String> = record
        .seeds
        .keys()
        .filter(|unit| !live.contains(&unit.as_str()))
        .cloned()
        .collect();
    for unit in stale {
        let path = home.join(&unit);
        // 文件已经不在了（例如单元被改名搬迁）也算「没改过」，只摘记录。
        let untouched = !path.exists()
            || record
                .seeds
                .get(&unit)
                .map(|entry| entry.digest == super::digest_of(&path).unwrap_or_default())
                .unwrap_or(false);
        if untouched {
            match path.is_dir() {
                true => drop(std::fs::remove_dir_all(&path)),
                false => drop(std::fs::remove_file(&path)),
            }
        }
        record.seeds.remove(&unit);
    }
}

/// 按单元归并种子文件。
fn units() -> BTreeMap<String, Vec<&'static SeedFile>> {
    let mut map: BTreeMap<String, Vec<&'static SeedFile>> = BTreeMap::new();
    for file in FILES {
        map.entry(file.unit.to_string()).or_default().push(file);
    }
    map
}

/// 写一个单元的全部文件。
fn write_unit(home: &Path, files: &[&SeedFile]) -> Result<(), String> {
    for file in files {
        let path = home.join(file.rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("目录创建失败（{}）：{error}", parent.display()))?;
        }
        std::fs::write(&path, file.body)
            .map_err(|error| format!("写失败（{}）：{error}", path.display()))?;
    }
    Ok(())
}

/// 读记录；坏文件按空记录处理。
fn read_record(home: &Path) -> Record {
    std::fs::read_to_string(paths::seed_record(home))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// 写记录。
fn write_record(home: &Path, record: &Record) -> Result<(), String> {
    let path = paths::seed_record(home);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("目录创建失败（{}）：{error}", parent.display()))?;
    }
    let text =
        serde_json::to_string_pretty(record).map_err(|error| format!("序列化失败：{error}"))?;
    std::fs::write(&path, format!("{text}\n"))
        .map_err(|error| format!("写失败（{}）：{error}", path.display()))
}

/// 记录里某个前缀下的单元名（去掉前缀与扩展名）。
/// @param home 用户根目录。
/// @param scope `presets` 或 `skills`。
pub fn seed_record_ids(home: &Path, scope: &str) -> Vec<String> {
    let record = read_record(home);
    let prefix = format!("{scope}/");
    let mut out: Vec<String> = Vec::new();
    for key in record.seeds.keys() {
        let rest = match key.strip_prefix(&prefix) {
            Some(value) => value,
            None => continue,
        };
        let name = match rest.strip_suffix(".toml") {
            Some(value) => value.to_string(),
            None => match rest.strip_suffix(".md") {
                Some(value) => value.to_string(),
                None => rest.to_string(),
            },
        };
        out.push(name);
    }
    out
}

/// 该单元是否被用户改过：有记录且摘要不等。
/// @param home 用户根目录。
/// @param unit 单元名，如 `presets/plan.toml`。
pub fn user_edited(home: &Path, unit: &str) -> bool {
    let record = read_record(home);
    let entry = match record.seeds.get(unit) {
        Some(value) => value,
        None => return false,
    };
    let current = super::digest_of(&home.join(unit)).unwrap_or_default();
    entry.digest != current
}

/// 单元对应的路径。
/// @param home 用户根目录。
/// @param unit 单元名。
pub fn unit_path(home: &Path, unit: &str) -> PathBuf {
    home.join(unit)
}

/// 把某个单元恢复成种子内容（用户显式点「恢复默认」时用）。
/// @param home 用户根目录。
/// @param unit 单元名，如 `presets/plan.toml` 或 `skills/oharness-help`。
pub fn reset(home: &Path, unit: &str) -> Result<(), String> {
    let files: Vec<&SeedFile> = FILES.iter().filter(|file| file.unit == unit).collect();
    if files.is_empty() {
        return Err(format!("不是内置项：{unit}"));
    }
    write_unit(home, &files)?;
    let target = home.join(unit);
    let digest = super::digest_of(&target).unwrap_or_default();
    let mut record = read_record(home);
    record.seeds.insert(
        unit.to_string(),
        Entry {
            seed_version: SEED_VERSION,
            digest,
        },
    );
    write_record(home, &record)?;
    super::skills::invalidate();
    Ok(())
}

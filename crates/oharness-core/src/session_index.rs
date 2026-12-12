//! 会话索引：`.nodb` 里的派生数据，可整库删除后由日志重建。
//!
//! 只由 serve 写；CLI 不打开这个库（单文件进程独占）。

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;

use nodblite::Database;
use nodblite::Document;
use nodblite::query::Filter;
use nodblite::query::FindOptions;
use nodblite::query::SortSpec;
use nodblite::query::Update;
use serde_json::Value;
use serde_json::json;

use crate::session_meta::SessionMeta;
use crate::session_meta::scan;

/// 索引库文件名。
pub const INDEX_FILE: &str = "oharness.nodb";

/// 集合名。
const COLLECTION: &str = "sessions";

/// 会话索引。
pub struct Index {
    db: Database,
    path: PathBuf,
    /// 会话根目录，用于回查日志。
    root: PathBuf,
}

impl Index {
    /// 打开（不存在则创建）会话根目录下的索引库。
    pub fn open(root: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(root)
            .map_err(|error| format!("会话根目录创建失败（{}）：{error}", root.display()))?;
        let path = root.join(INDEX_FILE);
        let db = match path.exists() {
            true => Database::open(&path),
            false => Database::create(&path),
        }
        .map_err(|error| format!("索引库打开失败（{}）：{error}", path.display()))?;
        let index = Self {
            db,
            path,
            root: root.to_path_buf(),
        };
        index.ensure_indexes()?;
        Ok(index)
    }

    /// 索引库路径。
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 建立查询索引；已存在时跳过。
    fn ensure_indexes(&self) -> Result<(), String> {
        let existing: Vec<String> = self
            .db
            .list_indexes(COLLECTION)
            .map_err(|error| format!("索引列表读取失败：{error}"))?
            .into_iter()
            .map(|item| item.name)
            .collect();
        if !existing.iter().any(|name| name == "workspace_updated") {
            self.db
                .create_index_with_directions(
                    COLLECTION,
                    "workspace_updated",
                    &["workspaceKey", "updatedAt"],
                    &[1, -1],
                    false,
                    false,
                )
                .map_err(|error| format!("索引创建失败：{error}"))?;
        }
        if !existing.iter().any(|name| name == "updated") {
            self.db
                .create_index_with_directions(
                    COLLECTION,
                    "updated",
                    &["updatedAt"],
                    &[-1],
                    false,
                    false,
                )
                .map_err(|error| format!("索引创建失败：{error}"))?;
        }
        Ok(())
    }

    /// 写入或更新一份摘要；用户改过的标题与归档状态不会被扫描结果覆盖。
    pub fn upsert(&self, meta: &SessionMeta) -> Result<(), String> {
        let mut meta = meta.clone();
        if let Some(existing) = self.get(&meta.id)?
            && existing.title_source == "user"
            && meta.title_source != "user"
        {
            meta.title = existing.title;
            meta.title_source = "user".to_string();
        }
        let document = self.document(&meta)?;
        match self
            .db
            .get_by_id(COLLECTION, &meta.id)
            .map_err(|error| format!("索引读取失败：{error}"))?
        {
            Some(_) => {
                let update = Update::from_value(&json!({ "$set": document }))
                    .map_err(|error| format!("索引更新构造失败：{error}"))?;
                self.db
                    .update_by_id(COLLECTION, &meta.id, &update)
                    .map_err(|error| format!("索引更新失败：{error}"))?;
            }
            None => {
                let mut doc = Document::from_value(json!({ "_id": meta.id, "id": meta.id }))
                    .map_err(|error| format!("索引文档构造失败：{error}"))?;
                for (key, value) in document {
                    doc.insert(key, value);
                }
                self.db
                    .insert(COLLECTION, &mut doc)
                    .map_err(|error| format!("索引写入失败：{error}"))?;
            }
        }
        Ok(())
    }

    /// 读取一份摘要。
    pub fn get(&self, id: &str) -> Result<Option<SessionMeta>, String> {
        let map = self
            .db
            .get_by_id(COLLECTION, id)
            .map_err(|error| format!("索引读取失败：{error}"))?;
        match map {
            Some(map) => Ok(Some(from_map(map)?)),
            None => Ok(None),
        }
    }

    /// 列出摘要，按 `updatedAt` 倒序。
    pub fn list(
        &self,
        workspace: Option<&str>,
        include_archived: bool,
    ) -> Result<Vec<SessionMeta>, String> {
        let filter = match workspace {
            Some(key) => json!({ "workspaceKey": key }),
            None => json!({}),
        };
        let filter =
            Filter::from_value(&filter).map_err(|error| format!("索引查询构造失败：{error}"))?;
        let sort = SortSpec::from_value(&json!({ "updatedAt": -1 }))
            .map_err(|error| format!("索引排序构造失败：{error}"))?;
        let options = FindOptions {
            sort: Some(sort),
            ..FindOptions::default()
        };
        let docs = self
            .db
            .find_with_options(COLLECTION, &filter, &options)
            .map_err(|error| format!("索引查询失败：{error}"))?;
        let mut items = Vec::new();
        for doc in docs {
            let meta = from_map(doc)?;
            if meta.archived && !include_archived {
                continue;
            }
            items.push(meta);
        }
        Ok(items)
    }

    /// 改名；空串表示回落派生标题。标题写进 `<id>.title` 旁边的标记文件，重建后可恢复。
    pub fn rename(&self, id: &str, title: &str) -> Result<Option<SessionMeta>, String> {
        let Some((path, key, workspace_path)) = self.find_log(id)? else {
            return Ok(None);
        };
        let trimmed = title.trim();
        let value = match trimmed.is_empty() {
            true => None,
            false => Some(trimmed),
        };
        crate::session_meta::set_user_title(&path, value)?;
        let meta = scan(&path, &key, &workspace_path)?;
        self.upsert(&meta)?;
        Ok(Some(meta))
    }

    /// 归档或取消归档；文件保留，列表默认隐藏。标记落文件，重建后可恢复。
    pub fn set_archived(&self, id: &str, archived: bool) -> Result<Option<SessionMeta>, String> {
        let Some((path, key, workspace_path)) = self.find_log(id)? else {
            return Ok(None);
        };
        crate::session_meta::set_archived(&path, archived)?;
        let meta = scan(&path, &key, &workspace_path)?;
        self.upsert(&meta)?;
        Ok(Some(meta))
    }

    /// 置顶或取消置顶。
    pub fn set_pinned(&self, id: &str, pinned: bool) -> Result<Option<SessionMeta>, String> {
        let Some((path, key, workspace_path)) = self.find_log(id)? else {
            return Ok(None);
        };
        crate::session_meta::set_pinned(&path, pinned)?;
        let meta = scan(&path, &key, &workspace_path)?;
        self.upsert(&meta)?;
        Ok(Some(meta))
    }

    /// 按传入顺序写手动排序序号。
    ///
    /// 序号从 1 起，只在同一分组内比较，跨组重复不冲突。找不到的 id 跳过，
    /// 计数不空跳，保证剩余的序号仍然连续。
    pub fn reorder(&self, ids: &[String]) -> Result<Vec<SessionMeta>, String> {
        let mut updated = Vec::new();
        let mut next = 1;
        for id in ids {
            let Some((path, key, workspace_path)) = self.find_log(id)? else {
                continue;
            };
            crate::session_meta::set_order(&path, next)?;
            next += 1;
            let meta = scan(&path, &key, &workspace_path)?;
            self.upsert(&meta)?;
            updated.push(meta);
        }
        Ok(updated)
    }

    /// 删除一份索引文档。
    pub fn remove(&self, id: &str) -> Result<bool, String> {
        self.db
            .delete_by_id(COLLECTION, id)
            .map_err(|error| format!("索引删除失败：{error}"))
    }

    /// 整库重建：清空集合，再扫描全部日志。
    pub fn rebuild(&self, root: &Path) -> Result<usize, String> {
        self.db
            .drop_collection(COLLECTION)
            .map_err(|error| format!("索引清空失败：{error}"))?;
        let mut count = 0;
        for meta in self.scan_root(root)? {
            self.upsert(&meta)?;
            count += 1;
        }
        Ok(count)
    }

    /// 增量对齐：补上漏掉的日志、摘掉已消失的文件。
    pub fn reconcile(&self, root: &Path) -> Result<usize, String> {
        let scanned = self.scan_root(root)?;
        let on_disk: BTreeSet<String> = scanned.iter().map(|meta| meta.id.clone()).collect();
        let indexed = self.list(None, true)?;
        let mut changed = 0;
        for meta in &scanned {
            // 已存在也重扫：日志可能在别的进程里追加过。
            self.upsert(meta)?;
            if !indexed.iter().any(|item| item.id == meta.id) {
                changed += 1;
            }
        }
        for meta in indexed {
            if !on_disk.contains(&meta.id) {
                self.remove(&meta.id)?;
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// 扫描会话根目录下的全部日志。
    fn scan_root(&self, root: &Path) -> Result<Vec<SessionMeta>, String> {
        scan_root(root)
    }

    /// 按会话 id 在所有工作区目录里找日志。
    fn find_log(&self, id: &str) -> Result<Option<(PathBuf, String, String)>, String> {
        crate::sessions::find_log(&self.root, id)
    }

    /// 摘要转文档字段（不含 `_id`）。
    fn document(&self, meta: &SessionMeta) -> Result<BTreeMap<String, Value>, String> {
        let value =
            serde_json::to_value(meta).map_err(|error| format!("索引序列化失败：{error}"))?;
        let Value::Object(map) = value else {
            return Err("索引序列化结果不是对象".to_string());
        };
        Ok(map.into_iter().filter(|(key, _)| key != "_id").collect())
    }
}

/// 扫描会话根目录下的全部日志（索引不可用时的降级路径）。
pub fn scan_root(root: &Path) -> Result<Vec<SessionMeta>, String> {
    let workspaces = crate::sessions::read_workspaces(root)?;
    let mut items = Vec::new();
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(items),
        Err(error) => return Err(format!("读取会话根目录失败：{error}")),
    };
    for entry in entries {
        let entry = entry.map_err(|error| format!("遍历会话根目录失败：{error}"))?;
        let directory = entry.path();
        if !directory.is_dir() {
            continue;
        }
        let key = directory
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_string();
        let workspace_path = workspaces.get(&key).cloned().unwrap_or_default();
        for file in
            std::fs::read_dir(&directory).map_err(|error| format!("读取工作区目录失败：{error}"))?
        {
            let file = file.map_err(|error| format!("遍历工作区目录失败：{error}"))?;
            let path = file.path();
            if path.extension().and_then(|value| value.to_str()) != Some("jsonl") {
                continue;
            }
            items.push(scan(&path, &key, &workspace_path)?);
        }
    }
    Ok(items)
}

/// 文档转摘要。
fn from_map(map: serde_json::Map<String, Value>) -> Result<SessionMeta, String> {
    serde_json::from_value(Value::Object(map)).map_err(|error| format!("索引文档解析失败：{error}"))
}

#[cfg(test)]
mod tests {
    use super::Index;
    use std::path::Path;
    use std::path::PathBuf;

    /// 建一个临时会话根目录，写入两个会话日志。
    fn fixture(name: &str) -> (PathBuf, String) {
        let root =
            std::env::temp_dir().join(format!("oharness-index-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let workspace = root.join("ab12");
        std::fs::create_dir_all(&workspace).expect("建工作区目录");
        std::fs::write(root.join("workspaces.json"), r#"{"ab12":"/tmp/project"}"#)
            .expect("写工作区映射");
        write(&workspace, "oh-1", "第一条", 1000);
        write(&workspace, "oh-2", "第二条", 2000);
        (root, "ab12".to_string())
    }

    /// 写一份最小日志。
    fn write(directory: &Path, id: &str, text: &str, stamp: u64) {
        let body = [
            format!(
                r#"{{"type":"session","id":"{id}","timestamp":"{stamp}","cwd":"/tmp/project","provider":"deepseek","model":"deepseek-flash","reasoningEffort":"low"}}"#
            ),
            format!(
                r#"{{"type":"message","timestamp":"{stamp}","message":{{"role":"user","content":[{{"type":"text","text":"{text}"}}]}}}}"#
            ),
        ]
        .join("\n");
        std::fs::write(directory.join(format!("{id}.jsonl")), body).expect("写日志");
    }

    #[test]
    fn rebuild_lists_newest_first() {
        let (root, key) = fixture("list");
        let index = Index::open(&root).expect("打开索引");
        assert_eq!(index.rebuild(&root).expect("重建"), 2);
        let items = index.list(Some(&key), false).expect("列表");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "oh-2");
        assert_eq!(items[1].title, "第一条");
        assert_eq!(items[0].workspace_path, "/tmp/project");
    }

    #[test]
    fn user_title_survives_rescan() {
        let (root, key) = fixture("rename");
        let index = Index::open(&root).expect("打开索引");
        index.rebuild(&root).expect("重建");
        let renamed = index
            .rename("oh-1", "我的名字")
            .expect("改名")
            .expect("存在");
        assert_eq!(renamed.title, "我的名字");
        assert_eq!(renamed.title_source, "user");
        index.rebuild(&root).expect("再次重建");
        let items = index.list(Some(&key), false).expect("列表");
        let item = items.iter().find(|item| item.id == "oh-1").expect("应存在");
        assert_eq!(item.title, "我的名字");
    }

    #[test]
    fn archived_hidden_by_default() {
        let (root, key) = fixture("archive");
        let index = Index::open(&root).expect("打开索引");
        index.rebuild(&root).expect("重建");
        index.set_archived("oh-1", true).expect("归档");
        let visible = index.list(Some(&key), false).expect("列表");
        assert_eq!(visible.len(), 1);
        let all = index.list(Some(&key), true).expect("含归档");
        assert_eq!(all.len(), 2);
        index.rebuild(&root).expect("重建");
        let all = index.list(Some(&key), true).expect("含归档");
        let item = all.iter().find(|item| item.id == "oh-1").expect("应存在");
        assert!(item.archived, "归档状态应在重建后保留");
        index.set_archived("oh-1", false).expect("取消归档");
        let visible = index.list(Some(&key), false).expect("列表");
        assert_eq!(visible.len(), 2);
    }

    #[test]
    fn reorder_survives_rebuild() {
        let (root, _key) = fixture("reorder");
        let index = Index::open(&root).expect("打开索引");
        index.rebuild(&root).expect("重建");
        let updated = index
            .reorder(&["oh-1".to_string(), "oh-2".to_string()])
            .expect("排序");
        assert_eq!(updated.len(), 2);
        assert_eq!(updated[0].order, 1);
        assert_eq!(updated[1].order, 2);
        index.rebuild(&root).expect("再次重建");
        let items = index.list(None, true).expect("列表");
        let first = items.iter().find(|item| item.id == "oh-1").expect("应存在");
        assert_eq!(first.order, 1);
        index.reorder(&["oh-1".to_string()]).expect("清除其它行");
        index.reorder(&["oh-2".to_string()]).expect("重新排序");
        let items = index.list(None, true).expect("列表");
        let second = items.iter().find(|item| item.id == "oh-2").expect("应存在");
        assert_eq!(second.order, 1);
    }

    #[test]
    fn reconcile_picks_up_new_and_drops_missing() {
        let (root, key) = fixture("reconcile");
        let index = Index::open(&root).expect("打开索引");
        index.rebuild(&root).expect("重建");
        let workspace = root.join("ab12");
        write(&workspace, "oh-3", "第三条", 3000);
        assert_eq!(index.reconcile(&root).expect("对齐"), 1);
        let items = index.list(Some(&key), false).expect("列表");
        assert_eq!(items[0].id, "oh-3");
        std::fs::remove_file(workspace.join("oh-3.jsonl")).expect("删日志");
        assert_eq!(index.reconcile(&root).expect("对齐"), 1);
        let items = index.list(Some(&key), false).expect("列表");
        assert_eq!(items.len(), 2);
    }
}

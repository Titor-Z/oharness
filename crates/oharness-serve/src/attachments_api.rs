//! 附件存储：内容寻址落在 `~/.oharness/attachments/v1`。
//!
//! 相同字节只存一份对象，展示名以硬链接挂在对象旁边，模型拿到的是这个只读路径。

use std::fs;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;

use serde_json::Value;
use serde_json::json;
use sha2::Digest;
use sha2::Sha256;

/// 单次上传的大小上限。
pub const MAX_BYTES: usize = 50 * 1024 * 1024;

/// 存储一份附件字节。
/// @param name 原始文件名。
/// @param data 文件字节。
pub fn save(name: &str, data: &[u8]) -> Result<Value, String> {
    save_in(&root(), name, data)
}

/// 附件根目录。
fn root() -> PathBuf {
    oharness_core::config::home().join("attachments").join("v1")
}

/// 读取一条已存附件，供预览下载。
/// @param id 内容摘要。
/// @param name 文件名，用于猜 MIME。
pub fn load(id: &str, name: &str) -> Result<(Vec<u8>, String), String> {
    let path = object_path(&root(), id)?;
    let bytes = fs::read(&path).map_err(|error| format!("附件不存在或读取失败：{error}"))?;
    Ok((bytes, mime_of(name)))
}

/// 删除一条已存附件：先摘展示名，名字都摘光了再删对象。
/// @param id 内容摘要。
/// @param name 文件名（与上传时同名）。
pub fn delete(id: &str, name: &str) -> Result<Value, String> {
    delete_in(&root(), id, name)
}

/// 在指定根下删除，便于测试隔离。
fn delete_in(root: &Path, id: &str, name: &str) -> Result<Value, String> {
    let object = object_path(root, id)?;
    let named = root.join("files").join(id).join(safe_name(name));
    // 名字不存在也算删过（重复点 × 不报错）。
    let removed = match fs::remove_file(&named) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(format!("删除附件失败：{error}")),
    };
    // 同一份字节可能被多个名字共用：名字全摘完了才连对象一起删。
    let hold = root.join("files").join(id);
    if fs::read_dir(&hold).map(|rows| rows.count()).unwrap_or(0) == 0 {
        let _ = fs::remove_dir(&hold);
        let _ = fs::remove_file(&object);
        if let Some(parent) = object.parent() {
            let _ = fs::remove_dir(parent);
        }
    }
    Ok(json!({ "id": id, "name": safe_name(name), "removed": removed }))
}

/// 内容寻址的对象路径；id 必须是 64 位十六进制。
fn object_path(root: &Path, id: &str) -> Result<PathBuf, String> {
    if id.len() != 64 || !id.chars().all(|character| character.is_ascii_hexdigit()) {
        return Err("附件 id 非法".to_string());
    }
    Ok(root
        .join("file-objects")
        .join(id.get(..2).unwrap_or("00"))
        .join(id))
}

/// 按扩展名猜 MIME；未知类型交给浏览器当二进制。
fn mime_of(name: &str) -> String {
    let extension = Path::new(name)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mime = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "txt" | "log" | "md" | "csv" | "json" | "yaml" | "yml" | "toml" => {
            "text/plain; charset=utf-8"
        }
        _ => "application/octet-stream",
    };
    mime.to_string()
}

/// 在指定根下落盘，便于测试隔离。
fn save_in(root: &Path, name: &str, data: &[u8]) -> Result<Value, String> {
    if data.is_empty() {
        return Err("附件为空".to_string());
    }
    if data.len() > MAX_BYTES {
        return Err(format!("附件超过 {} MiB 上限", MAX_BYTES / 1024 / 1024));
    }
    let name = safe_name(name);
    let id = digest(data);
    let object = root
        .join("file-objects")
        .join(id.get(..2).unwrap_or("00"))
        .join(&id);
    write_once(&object, data)?;
    let named = root.join("files").join(&id).join(&name);
    link_once(&object, &named)?;
    Ok(json!({
        "id": id,
        "name": name,
        "bytes": data.len(),
        "path": named.to_string_lossy(),
    }))
}

/// 文件名去路径与非法字符，空名回落 `file`。
fn safe_name(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    let cleaned: String = base
        .trim()
        .chars()
        .map(
            |character| match character.is_control() || "<>:\"/\\|?*".contains(character) {
                true => '_',
                false => character,
            },
        )
        .take(120)
        .collect();
    match cleaned.is_empty() {
        true => "file".to_string(),
        false => cleaned,
    }
}

/// SHA-256 十六进制摘要。
fn digest(data: &[u8]) -> String {
    let hash = Sha256::digest(data);
    hash.iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
}

/// 对象已存在就跳过；写入先落临时文件再改名。
fn write_once(path: &Path, data: &[u8]) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    let parent = path.parent().ok_or("附件目录非法")?;
    fs::create_dir_all(parent).map_err(|error| format!("创建附件目录失败：{error}"))?;
    let temp = parent.join(format!(
        ".upload-{}-{}",
        std::process::id(),
        oharness_core::event::now_millis()
    ));
    let mut file = fs::File::create(&temp).map_err(|error| format!("写附件失败：{error}"))?;
    file.write_all(data)
        .map_err(|error| format!("写附件失败：{error}"))?;
    match fs::rename(&temp, path) {
        Ok(()) => Ok(()),
        // 并发上传同一份字节时目标可能已就位，忽略即可。
        Err(_) if path.exists() => {
            let _ = fs::remove_file(&temp);
            Ok(())
        }
        Err(error) => Err(format!("落盘附件失败：{error}")),
    }
}

/// 展示名不存在就以硬链接挂到对象上；不支持硬链接时退化为复制。
fn link_once(object: &Path, named: &Path) -> Result<(), String> {
    if named.exists() {
        return Ok(());
    }
    let parent = named.parent().ok_or("附件目录非法")?;
    fs::create_dir_all(parent).map_err(|error| format!("创建附件目录失败：{error}"))?;
    match fs::hard_link(object, named) {
        Ok(()) => Ok(()),
        Err(_) => fs::copy(object, named)
            .map(|_| ())
            .map_err(|error| format!("建立附件路径失败：{error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 同一份字节只落一个对象，两次返回同一路径。
    #[test]
    fn same_bytes_share_one_object() {
        let root = std::env::temp_dir().join(format!("oharness-attachment-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let first = save_in(&root, "笔记.txt", "hello".as_bytes()).expect("第一次");
        let second = save_in(&root, "其它.txt", "hello".as_bytes()).expect("第二次");
        assert_eq!(first["id"], second["id"]);
        let first_path = first["path"].as_str().unwrap_or_default();
        let second_path = second["path"].as_str().unwrap_or_default();
        assert_ne!(first_path, second_path);
        assert!(Path::new(first_path).is_file());
        assert!(Path::new(second_path).is_file());
        let _ = fs::remove_dir_all(&root);
    }

    /// 读取只认 64 位十六进制 id；MIME 按扩展名猜。
    #[test]
    fn load_rejects_bad_ids() {
        assert!(load("../../etc/passwd", "x").is_err());
        assert_eq!(mime_of("a.PNG"), "image/png");
        assert_eq!(mime_of("a.unknown"), "application/octet-stream");
    }

    /// 删除只摘自己那个名字，名字摘完才删对象；重复删除不报错。
    #[test]
    fn delete_drops_name_then_object() {
        let root = std::env::temp_dir().join(format!("oharness-attach-del-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let first = save_in(&root, "a.txt", "same".as_bytes()).expect("第一份");
        let second = save_in(&root, "b.txt", "same".as_bytes()).expect("第二份");
        let id = first["id"].as_str().unwrap_or_default().to_string();
        let object = object_path(&root, &id).expect("对象路径");
        let first_path = first["path"].as_str().unwrap_or_default().to_string();
        let second_path = second["path"].as_str().unwrap_or_default().to_string();
        let removed = delete_in(&root, &id, "a.txt").expect("删除第一份");
        assert_eq!(removed["removed"], true);
        assert!(!Path::new(&first_path).exists());
        assert!(Path::new(&second_path).is_file());
        assert!(object.is_file(), "还有别的名字挂着，对象要留着");
        let again = delete_in(&root, &id, "a.txt").expect("重复删除");
        assert_eq!(again["removed"], false);
        delete_in(&root, &id, "b.txt").expect("删除第二份");
        assert!(!object.exists(), "名字摘完了，对象也要删");
        assert!(delete_in(&root, "../../etc/passwd", "x").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    /// 文件名去路径与非法字符；空字节被拒。
    #[test]
    fn names_are_sanitized() {
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("a:b?.txt"), "a_b_.txt");
        assert_eq!(safe_name("   "), "file");
        assert!(save_in(&std::env::temp_dir(), "x", &[]).is_err());
    }
}

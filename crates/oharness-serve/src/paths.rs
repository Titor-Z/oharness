//! 路径规范化。
//!
//! `fs::canonicalize` 在 Windows 上返回带 `\\?\` 前缀的 verbatim 路径（`\\?\C:\work`）。
//! 这个前缀只对系统调用有意义：一旦回给前端、写进登记表，或与用户手输的 `C:\work`
//! 按组件比较，就会对不上——症状是「路径显示成 `\\?C:\`」与「已登记工作区却判为不在其中」。
//! 因此出口统一走 `shown`，比较统一走 `within`。

use std::path::Path;
use std::path::PathBuf;

/// 去掉 Windows 的 verbatim 前缀；其它形态原样返回。
///
/// * `\\?\UNC\server\share` → `\\server\share`（网络路径）
/// * `\\?\C:\work` → `C:\work`
pub fn strip_verbatim(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix("\\\\?\\UNC\\") {
        return PathBuf::from(format!("\\\\{rest}"));
    }
    match text.strip_prefix("\\\\?\\") {
        Some(rest) => PathBuf::from(rest),
        None => path.to_path_buf(),
    }
}

/// 回给前端、写进配置的路径文本（已去 verbatim）。
pub fn shown(path: &Path) -> String {
    strip_verbatim(path).display().to_string()
}

/// 是不是只写了盘符（`C:`）。
fn is_bare_drive(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// 把用户输入的路径归一成可解析形态；空串原样返回，缺省层由调用方决定。
///
/// * `C:` → `C:\`（Windows 上只写盘符是「当前目录」语义，界面上要的是盘符根）
/// * `\\?\C:\x` → `C:\x`
/// * 其余原样，正斜杠与 UNC 都交给 `PathBuf`
pub fn normalize_input(text: &str) -> String {
    let trimmed = shown(Path::new(text.trim()));
    match cfg!(windows) && is_bare_drive(&trimmed) {
        true => format!("{trimmed}\\"),
        false => trimmed,
    }
}

/// 本机存在的盘符根；非 Windows 返回空。
pub fn drives() -> Vec<DriveRoot> {
    if !cfg!(windows) {
        return Vec::new();
    }
    (b'A'..=b'Z')
        .filter_map(|byte| {
            let letter = byte as char;
            let path = format!("{letter}:\\");
            Path::new(&path).is_dir().then(|| DriveRoot {
                letter,
                path,
                kind: drive_kind(letter),
            })
        })
        .collect()
}

/// 目录浏览的缺省层：当前用户的主目录（任何系统一致）。
///
/// 主目录取不到时才回落第一个盘符根（Windows）/ `/`（非 Windows）。
pub fn default_root() -> PathBuf {
    let fallback = drives()
        .into_iter()
        .next()
        .map(|item| PathBuf::from(item.path));
    pick_default_root(oharness_core::config::home_directory(), fallback)
}

/// 缺省层的纯逻辑：主目录优先，其次兜底目录，都没有时用平台根。
fn pick_default_root(home: Option<PathBuf>, fallback: Option<PathBuf>) -> PathBuf {
    home.or(fallback).unwrap_or_else(|| match cfg!(windows) {
        true => PathBuf::from("C:\\"),
        false => PathBuf::from("/"),
    })
}

/// 主目录读不通时的备用缺省层：第一个盘符根（Windows）；非 Windows 用 `/`。
pub fn backup_root() -> PathBuf {
    drives()
        .into_iter()
        .next()
        .map(|item| PathBuf::from(item.path))
        .unwrap_or_else(platform_root)
}

/// 平台根目录：Windows `C:\`，其它 `/`。
fn platform_root() -> PathBuf {
    match cfg!(windows) {
        true => PathBuf::from("C:\\"),
        false => PathBuf::from("/"),
    }
}

/// 盘符类型，由 `GetDriveTypeW` 的返回值映射而来。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DriveKind {
    /// 系统盘（`%SystemDrive%`）。
    System,
    /// 本地固定盘。
    Fixed,
    /// 可移动盘（U 盘、移动硬盘）。
    Removable,
    /// 网络映射盘。
    Network,
    /// 光驱。
    Optical,
    /// 其它（内存盘、未知类型）。
    Other,
}

impl DriveKind {
    /// 传给前端、写进 JSON 的短名。
    pub fn as_str(self) -> &'static str {
        match self {
            DriveKind::System => "system",
            DriveKind::Fixed => "fixed",
            DriveKind::Removable => "removable",
            DriveKind::Network => "network",
            DriveKind::Optical => "optical",
            DriveKind::Other => "other",
        }
    }
}

/// 一个存在的盘符根。
pub struct DriveRoot {
    /// 盘符字母，大写。
    pub letter: char,
    /// 根路径文本，形如 `C:\`。
    pub path: String,
    /// 类型。
    pub kind: DriveKind,
}

/// 左栏盘符项的文案：系统盘标「系统」，可移动盘标「可移动」，其余按类型取名。
pub fn drive_label(letter: char, kind: DriveKind) -> String {
    let prefix = match kind {
        DriveKind::System => "系统",
        DriveKind::Fixed => "本地磁盘",
        DriveKind::Removable => "可移动",
        DriveKind::Network => "网络",
        DriveKind::Optical => "光盘",
        DriveKind::Other => "磁盘",
    };
    format!("{prefix} ({letter}:)")
}

/// 盘符类型：先认系统盘，其余问操作系统。
#[cfg(windows)]
fn drive_kind(letter: char) -> DriveKind {
    windows_drive_kind(letter)
}

/// 非 Windows 上不会枚举盘符，保留固定盘以解编译。
#[cfg(not(windows))]
fn drive_kind(_letter: char) -> DriveKind {
    DriveKind::Fixed
}

/// Windows 上先比 `%SystemDrive%`，再取 `GetDriveTypeW` 的返回值。
#[cfg(windows)]
fn windows_drive_kind(letter: char) -> DriveKind {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_REMOTE: u32 = 4;
    const DRIVE_CDROM: u32 = 5;
    const DRIVE_RAMDISK: u32 = 6;

    if system_drive() == Some(letter) {
        return DriveKind::System;
    }
    let root: Vec<u16> = OsStr::new(&format!("{letter}:\\"))
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let kind = unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(root.as_ptr()) };
    match kind {
        DRIVE_REMOVABLE => DriveKind::Removable,
        DRIVE_FIXED => DriveKind::Fixed,
        DRIVE_REMOTE => DriveKind::Network,
        DRIVE_CDROM => DriveKind::Optical,
        DRIVE_RAMDISK => DriveKind::Other,
        _ => DriveKind::Other,
    }
}

/// 系统盘字母，取自 `%SystemDrive%`（通常 `C:`）。
#[cfg(windows)]
fn system_drive() -> Option<char> {
    let value = std::env::var("SystemDrive").ok()?;
    value
        .trim_end_matches([':', '\\'])
        .chars()
        .next()
        .map(|letter| letter.to_ascii_uppercase())
}

/// 比较用的文本形态：去 verbatim、分隔符统一成 `/`、去掉尾部 `/`；
/// Windows 上再转小写，因为那边的路径本来就大小写不敏感。
fn comparable(path: &Path) -> String {
    let text = strip_verbatim(path).to_string_lossy().replace('\\', "/");
    let trimmed = text.trim_end_matches('/').to_string();
    match cfg!(windows) {
        true => trimmed.to_lowercase(),
        false => trimmed,
    }
}

/// `path` 是否等于 `root` 或落在它之下。
///
/// 按文本比较而不是 `Path::starts_with`：后者依赖主机系统的分隔符，
/// 同一段 Windows 路径在 macOS 上会被当成一个整段（测试与跨平台诊断都要一致）。
pub fn within(root: &Path, path: &Path) -> bool {
    let root = comparable(root);
    let path = comparable(path);
    path == root || path.starts_with(&format!("{root}/")) || root.is_empty()
}

#[cfg(test)]
mod tests {
    use super::shown;
    use super::within;
    use std::path::Path;

    /// 三种 verbatim 形态都还原成普通路径。
    #[test]
    fn strips_verbatim_prefix() {
        assert_eq!(shown(Path::new(r"\\?\C:\work")), r"C:\work");
        assert_eq!(shown(Path::new(r"\\?\UNC\nas\share\a")), r"\\nas\share\a");
        assert_eq!(shown(Path::new("/Users/x/work")), "/Users/x/work");
    }

    /// 只写盘符的输入按盘符根处理（`is_bare_drive` 本身跨平台可测）。
    #[test]
    fn bare_drive_detection() {
        assert!(super::is_bare_drive("C:"));
        assert!(!super::is_bare_drive("C:\\"));
        assert!(!super::is_bare_drive("CC:"));
        assert!(!super::is_bare_drive("C:x"));
    }

    /// 归一化去掉 verbatim；盘符补斜杠只在 Windows 上发生。
    #[test]
    fn normalize_strips_verbatim() {
        assert_eq!(super::normalize_input("\\\\?\\C:\\x"), "C:\\x");
        assert_eq!(super::normalize_input("  \\Users\\x  "), "\\Users\\x");
        assert_eq!(super::normalize_input("/Users/x"), "/Users/x");
    }

    /// 缺省层取主目录，主目录缺失时才用兜底目录。
    #[test]
    fn default_root_prefers_home() {
        let home = std::path::PathBuf::from("/Users/x");
        let root = std::path::PathBuf::from("/");
        assert_eq!(
            super::pick_default_root(Some(home.clone()), Some(root)),
            home
        );
        assert_eq!(
            super::pick_default_root(None, Some(std::path::PathBuf::from("/"))),
            std::path::PathBuf::from("/")
        );
        assert_eq!(
            super::pick_default_root(None, None),
            std::path::PathBuf::from(match cfg!(windows) {
                true => "C:\\",
                false => "/",
            })
        );
    }

    /// 左栏盘符文案按类型出。
    #[test]
    fn drive_labels_name_the_kind() {
        use super::DriveKind;
        assert_eq!(super::drive_label('C', DriveKind::System), "系统 (C:)");
        assert_eq!(super::drive_label('D', DriveKind::Fixed), "本地磁盘 (D:)");
        assert_eq!(super::drive_label('E', DriveKind::Removable), "可移动 (E:)");
        assert_eq!(super::drive_label('Z', DriveKind::Network), "网络 (Z:)");
    }

    /// 非 Windows 上没有盘符，缺省层落在主目录。
    #[cfg(not(windows))]
    #[test]
    fn default_root_is_home_off_windows() {
        assert!(super::drives().is_empty());
        let home = oharness_core::config::home_directory();
        assert_eq!(
            super::default_root(),
            home.unwrap_or_else(|| std::path::PathBuf::from("/"))
        );
    }

    /// 一侧带 verbatim、一侧不带时仍判为同一棵树。
    #[test]
    fn within_ignores_verbatim_on_either_side() {
        assert!(within(Path::new(r"C:\work"), Path::new(r"\\?\C:\work\src")));
        assert!(within(Path::new(r"\\?\C:\work"), Path::new(r"C:\work")));
        assert!(!within(Path::new(r"\\?\C:\work"), Path::new(r"C:\work-2")));
    }
}

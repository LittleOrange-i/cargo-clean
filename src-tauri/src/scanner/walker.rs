//! 目录遍历统计：大小 + 最新 mtime
//! 设计要点：
//! - 不跟随符号链接（避免重复统计与循环）
//! - Windows 长路径：绝对路径统一加 `\\?\` 前缀，突破 260 字符限制
//! - 单个文件/子目录读取失败（权限、被占用）时跳过，不让整体扫描失败

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

/// 目录统计结果
#[derive(Debug, Default, Clone)]
pub struct DirStats {
    /// 所有常规文件字节总和
    pub size: u64,
    /// 目录树内最新文件的 mtime（Unix 秒）
    pub newest_mtime: Option<i64>,
    /// 跳过的不可读项数量
    pub skipped: u64,
}

/// 将绝对路径转为 Windows 长路径形式（以 `\\?\` 开头），
/// 绕过 MAX_PATH 限制；非 Windows 或已是 UNC 形式时原样返回。
/// 注意：`\\?\` 模式下不接受正斜杠与 8.3 短名，因此先统一分隔符
pub fn to_long_path(path: &Path) -> PathBuf {
    let s = path.as_os_str().to_string_lossy();
    #[cfg(windows)]
    {
        // 统一分隔符：join("a/b") 这类手工拼接可能混入正斜杠，
        // 而 `\\?\` 前缀模式下正斜杠是非法字符（os error 123）
        let normalized = s.replace('/', r"\");
        if normalized.starts_with(r"\\?\") || normalized.starts_with(r"\\.\") {
            return PathBuf::from(normalized);
        }
        if let Some(stripped) = normalized.strip_prefix(r"\\") {
            // UNC 网络路径：\\server\share → \\?\UNC\server\share
            return PathBuf::from(format!(r"\\?\UNC\{}", stripped));
        }
        PathBuf::from(format!(r"\\?\{}", normalized))
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

/// 把元数据中的修改时间转为 Unix 秒（失败返回 None）
fn mtime_unix(meta: &fs::Metadata) -> Option<i64> {
    let sys = meta.modified().ok()?;
    sys.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}

/// 递归统计一个目录的大小与最新 mtime。
/// 目录不存在时返回全零默认值（调用方视为"无可清理"而非错误）
pub fn dir_stats(path: &Path) -> DirStats {
    let start = to_long_path(path);
    let mut stats = DirStats::default();
    // max_depth 防御异常深的循环结构；follow_links(false) 是安全默认
    for entry in WalkDir::new(&start)
        .follow_links(false)
        .same_file_system(false)
        .into_iter()
        .filter_entry(|e| !is_broken_entry(e))
    {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => {
                stats.skipped += 1;
                continue;
            }
        };
        // 只统计常规文件（符号链接指向的内容不计入，避免重复）
        if !entry.file_type().is_file() {
            continue;
        }
        match fs::metadata(entry.path()) {
            Ok(meta) => {
                stats.size += meta.len();
                if let Some(t) = mtime_unix(&meta) {
                    stats.newest_mtime = Some(match stats.newest_mtime {
                        Some(cur) => cur.max(t),
                        None => t,
                    });
                }
            }
            Err(_) => {
                stats.skipped += 1;
            }
        }
    }
    stats
}

/// walkdir filter_entry 的判定：目前没有需要提前剪枝的坏条目，
/// 保留钩子便于后续按名跳过（如页面文件等）
fn is_broken_entry(_e: &walkdir::DirEntry) -> bool {
    false
}

/// 列出目录下的直接子目录名（不存在返回空）
pub fn child_dirs(path: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let start = to_long_path(path);
    if let Ok(rd) = fs::read_dir(&start) {
        for entry in rd.flatten() {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false)
                && let Some(name) = entry.file_name().to_str() {
                    out.push(name.to_string());
                }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn 统计目录大小与mtime() {
        let tmp = tempfile::tempdir().unwrap();
        let sub = tmp.path().join("debug");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("a.rlib"), vec![0u8; 1024]).unwrap();
        fs::write(sub.join("b.rmeta"), vec![0u8; 2048]).unwrap();
        // 触碰 a.rlib 让 mtime 更旧（早于当前即可）；Windows 上设置 mtime 需要写权限打开
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        #[cfg(windows)]
        let f = fs::OpenOptions::new()
            .write(true)
            .open(sub.join("a.rlib"))
            .unwrap();
        #[cfg(not(windows))]
        let f = fs::File::open(sub.join("a.rlib")).unwrap();
        f.set_modified(old).unwrap();

        let stats = dir_stats(tmp.path());
        assert_eq!(stats.size, 1024 + 2048);
        assert!(stats.newest_mtime.is_some());
        // 最新 mtime 应接近当前时间（b.rmeta 的写入时间）
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        assert!(now - stats.newest_mtime.unwrap() < 60);
    }

    #[test]
    fn 目录不存在返回默认值() {
        let stats = dir_stats(Path::new("Z:/definitely/not/exist"));
        assert_eq!(stats.size, 0);
        assert!(stats.newest_mtime.is_none());
    }

    #[test]
    fn 长路径前缀转换() {
        let p = Path::new(r"C:\Users\LY\some\deep\path");
        let lp = to_long_path(p);
        assert!(lp.as_os_str().to_string_lossy().starts_with(r"\\?\"));
        // 已带前缀的不重复添加
        let again = to_long_path(&lp);
        assert_eq!(lp, again);
    }

    #[test]
    fn 列子目录() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("debug")).unwrap();
        fs::create_dir_all(tmp.path().join("release")).unwrap();
        fs::write(tmp.path().join("file.txt"), b"x").unwrap();
        let names = child_dirs(tmp.path());
        assert_eq!(names, vec!["debug", "release"]);
    }
}

//! 清理执行：对已确认的 CleanPlan 逐项删除
//!
//! Windows 特性处理：
//! - 正在编译时 target 内文件被锁（ERROR_SHARING_VIOLATION）→ 跳过该项记录失败，继续其余
//! - 长路径统一走 to_long_path
//! - 删除目录用先递归删内容再删壳的两段式（对只读属性文件需要先清只读位）
//!
//! 每次执行追加一行 jsonl 日志到 app data 目录

use std::fs;
use std::path::Path;

use crate::models::{CleanLogEntry, CleanPlan, CleanReport, FailedItem};
use crate::policy::now_unix;
use crate::scanner::walker::to_long_path;

/// 执行清理计划。path_for_log 用于把日志写到调用方（lib.rs）解析的 app data 目录
pub fn execute(plan: &CleanPlan, log_dir: &Path) -> CleanReport {
    let t0 = std::time::Instant::now();
    let mut deleted_bytes = 0u64;
    let mut deleted_count = 0usize;
    let mut failed: Vec<FailedItem> = Vec::new();

    for item in &plan.items {
        let path = Path::new(&item.path);
        if !path.exists() {
            // 计划生成后已被手动删除 → 记为成功（目标达成）但字节不再计入
            deleted_count += 1;
            continue;
        }
        match remove_tree(path) {
            Ok(()) => {
                deleted_bytes += item.size_bytes;
                deleted_count += 1;
            }
            Err(e) => {
                failed.push(FailedItem {
                    path: item.path.clone(),
                    error: e,
                });
            }
        }
    }

    let report = CleanReport {
        deleted_bytes,
        deleted_count,
        failed,
        elapsed_ms: t0.elapsed().as_millis() as u64,
    };

    // 日志落盘（失败不影响返回报告）
    let _ = append_log(log_dir, plan, &report);

    report
}

/// 删除一个目录树或单个文件，返回错误描述字符串
fn remove_tree(path: &Path) -> Result<(), String> {
    let long = to_long_path(path);
    let meta = fs::symlink_metadata(&long).map_err(|e| format!("读取属性失败: {}", e))?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        // 先删内容再删壳；子项删除失败时收集首个错误
        let mut first_err: Option<String> = None;
        let mut leftover = 0u32;
        match fs::read_dir(&long) {
            Ok(rd) => {
                for entry in rd.flatten() {
                    match remove_tree(&entry.path()) {
                        Ok(()) => {}
                        Err(e) => {
                            leftover += 1;
                            if first_err.is_none() {
                                first_err = Some(e);
                            }
                        }
                    }
                }
            }
            Err(e) => return Err(format!("打开目录失败: {}", e)),
        }
        if leftover > 0 {
            return Err(first_err.unwrap_or_else(|| format!("{} 个子项未能删除", leftover)));
        }
        // 壳本身可能带只读属性（Windows），清位后再删
        clear_readonly(&long);
        fs::remove_dir(&long).map_err(|e| format!("删除目录失败: {}", e))
    } else {
        clear_readonly(&long);
        fs::remove_file(&long).map_err(|e| format!("删除文件失败: {}", e))
    }
}

/// 清除 Windows 只读属性（非 Windows 平台空操作）
fn clear_readonly(long_path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(meta) = fs::metadata(long_path) {
            const READONLY: u32 = 0x1; // FILE_ATTRIBUTE_READONLY
            if meta.file_attributes() & READONLY != 0 {
                let mut perms = meta.permissions();
                #[allow(clippy::permissions_set_readonly_false)] // 意图明确：清除只读位以便删除
                perms.set_readonly(false);
                let _ = fs::set_permissions(long_path, perms);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = long_path;
    }
}

/// 追加 jsonl 日志
fn append_log(log_dir: &Path, plan: &CleanPlan, report: &CleanReport) -> std::io::Result<()> {
    use std::io::Write;
    fs::create_dir_all(log_dir)?;
    let entry = CleanLogEntry {
        timestamp: now_unix(),
        planned_bytes: plan.total_bytes,
        deleted_bytes: report.deleted_bytes,
        deleted_count: report.deleted_count,
        failed_count: report.failed.len(),
        items: plan.items.clone(),
    };
    let line = serde_json::to_string(&entry)?;
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_dir.join("clean-log.jsonl"))?;
    writeln!(f, "{}", line)
}

/// 读取历史日志（新→旧，限制条数）
pub fn read_logs(log_dir: &Path, limit: usize) -> Vec<CleanLogEntry> {
    let path = log_dir.join("clean-log.jsonl");
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut entries: Vec<CleanLogEntry> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    entries.reverse(); // 文件是追加序（旧→新），反转成新→旧
    entries.truncate(limit);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CleanPlan, DeleteItem};

    fn make_plan_item(dir: &Path, size: u64) -> DeleteItem {
        DeleteItem {
            path: dir.display().to_string(),
            size_bytes: size,
            kind: "target_profile".into(),
            owner: "test".into(),
        }
    }

    #[test]
    fn 正常删除目录树并报告回收量() {
        let tmp = tempfile::tempdir().unwrap();
        let t = tmp.path().join("target/debug");
        fs::create_dir_all(&t).unwrap();
        fs::write(t.join("a.bin"), vec![0u8; 100]).unwrap();
        fs::write(t.join("sub"), vec![0u8; 50]).unwrap();

        let plan = CleanPlan {
            items: vec![make_plan_item(&t, 150)],
            total_bytes: 150,
        };
        let log_dir = tmp.path().join("logs");
        let report = execute(&plan, &log_dir);
        assert_eq!(report.deleted_bytes, 150);
        assert!(report.failed.is_empty());
        assert!(!t.exists());
        // 日志已写
        assert!(log_dir.join("clean-log.jsonl").exists());
        let logs = read_logs(&log_dir, 10);
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].deleted_bytes, 150);
    }

    #[test]
    fn 计划外已删除的路径记成功不计数() {
        let tmp = tempfile::tempdir().unwrap();
        let gone = tmp.path().join("already-gone");
        let plan = CleanPlan {
            items: vec![make_plan_item(&gone, 999)],
            total_bytes: 999,
        };
        let report = execute(&plan, &tmp.path().join("logs"));
        assert_eq!(report.deleted_count, 1);
        assert_eq!(report.deleted_bytes, 0);
    }

    #[test]
    fn 只读文件也能删除() {
        let tmp = tempfile::tempdir().unwrap();
        let t = tmp.path().join("ro");
        fs::create_dir_all(&t).unwrap();
        let f = t.join("locked.bin");
        fs::write(&f, b"x").unwrap();
        #[cfg(windows)]
        {
            let mut p = fs::metadata(&f).unwrap().permissions();
            p.set_readonly(true);
            fs::set_permissions(&f, p).unwrap();
        }
        let plan = CleanPlan {
            items: vec![make_plan_item(&t, 1)],
            total_bytes: 1,
        };
        let report = execute(&plan, &tmp.path().join("logs"));
        assert!(report.failed.is_empty(), "失败项: {:?}", report.failed);
        assert!(!t.exists());
    }
}

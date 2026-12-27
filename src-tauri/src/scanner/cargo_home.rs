//! CARGO_HOME 缓存扫描：registry / git 分类统计
//!
//! 官方文档确认的布局（https://doc.rust-lang.org/cargo/guide/cargo-home.html）：
//! - registry/index   sparse 索引（可重建）
//! - registry/cache   .crate 压缩包缓存（可重建）
//! - registry/src     解压后的依赖源码（可重建，通常是大头）
//! - git/db           git 依赖的裸仓库（可重建）
//! - git/checkouts    git 依赖的工作副本（可重建）
//! - bin              已安装的工具链二进制（绝不清理）
//!   根下的 config.toml / credentials / .crates* 恒不动，也不展示为可清理项

use std::path::PathBuf;

use crate::models::{CacheEntry, CargoHomeInfo};
use crate::scanner::walker::dir_stats;

/// 解析 CARGO_HOME：环境变量优先，否则用户目录下 .cargo
pub fn cargo_home_path() -> PathBuf {
    if let Some(home) = std::env::var_os("CARGO_HOME")
        && !home.is_empty() {
            return PathBuf::from(home);
        }
    let user_home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    user_home.join(".cargo")
}

/// 扫描 CARGO_HOME 各缓存分类
pub fn scan_cargo_home() -> CargoHomeInfo {
    let home = cargo_home_path();
    // (子路径, key, 中文标签, 可重建, 说明)
    const SPEC: &[(&str, &str, &str, bool, &str)] = &[
        (
            "registry/src",
            "registry_src",
            "依赖源码（已解压）",
            true,
            "下次构建自动重新解压，通常占用最大",
        ),
        (
            "registry/cache",
            "registry_cache",
            "crate 压缩包缓存",
            true,
            "删除后下次构建重新从 crates.io 下载",
        ),
        (
            "registry/index",
            "registry_index",
            "注册表索引",
            true,
            "sparse 索引，删除后自动重建",
        ),
        (
            "git/db",
            "git_db",
            "git 依赖裸仓库",
            true,
            "git 依赖的裸克隆，删除后重新拉取",
        ),
        (
            "git/checkouts",
            "git_checkouts",
            "git 依赖工作副本",
            true,
            "从 git/db 检出的源码，删除后重新检出",
        ),
        (
            "bin",
            "bin",
            "已安装的工具",
            false,
            "cargo install 的产物与 rustup 代理，不建议清理",
        ),
    ];

    use rayon::prelude::*;
    let entries: Vec<CacheEntry> = SPEC
        .par_iter()
        .map(|(sub, key, label, rebuildable, note)| {
            let path = home.join(sub);
            let st = dir_stats(&path);
            CacheEntry {
                key: key.to_string(),
                label: label.to_string(),
                path: dunce::simplified(&path).display().to_string(),
                size_bytes: st.size,
                last_modified: st.newest_mtime,
                rebuildable: *rebuildable,
                note: note.to_string(),
            }
        })
        .filter(|e| e.size_bytes > 0)
        .collect();

    CargoHomeInfo {
        home_path: dunce::simplified(&home).display().to_string(),
        entries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 分类条目齐全() {
        let info = scan_cargo_home();
        // 本机存在真实 .cargo；但测试不强依赖环境，只验证结构合法
        for e in &info.entries {
            assert!(!e.label.is_empty());
            assert!(!e.note.is_empty());
        }
        // bin 恒为不可重建
        if let Some(bin) = info.entries.iter().find(|e| e.key == "bin") {
            assert!(!bin.rebuildable);
        }
        // 可重建条目的 key 集合校验
        let rebuildable_keys: Vec<&str> = info
            .entries
            .iter()
            .filter(|e| e.rebuildable)
            .map(|e| e.key.as_str())
            .collect();
        for k in ["registry_src", "registry_cache", "registry_index", "git_db", "git_checkouts"] {
            if info.entries.iter().any(|e| e.key == k) {
                assert!(rebuildable_keys.contains(&k));
            }
        }
    }
}

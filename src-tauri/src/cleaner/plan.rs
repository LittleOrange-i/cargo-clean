//! 清理计划生成（dry-run）：由策略或用户勾选生成待删清单
//!
//! 两种来源：
//! 1. 策略生成：apply_policy —— 按 PolicyConfig 对全部扫描结果套规则
//! 2. 手动勾选：from_paths —— 前端传来勾选的 profile 路径 / target 根 / 缓存条目 key，
//!    后端基于最近一次扫描缓存查大小（不信任前端报数，避免误报回收量）

use std::collections::HashMap;
use std::path::PathBuf;

use crate::models::{CleanPlan, DeleteItem, ScanResult};
use crate::policy::{is_stale, now_unix};

/// 策略套用：对扫描结果生成清理计划
pub fn apply_policy(scan: &ScanResult, policy: &crate::models::PolicyConfig) -> CleanPlan {
    let now = now_unix();
    let mut items: Vec<DeleteItem> = Vec::new();

    for proj in &scan.projects {
        if proj.target_size == 0 {
            continue;
        }
        if !is_stale(proj.last_build, policy.stale_days, now) {
            continue; // 项目还在活跃期，跳过
        }
        if policy.include_release {
            // 整个 target 一起清
            items.push(DeleteItem {
                path: proj.target_path.clone(),
                size_bytes: proj.target_size,
                kind: "target_all".into(),
                owner: proj.name.clone(),
            });
        } else {
            // 只清 debug（大小写防御：Cargo 在 Windows 上是 "debug"，Linux/macOS 同名）
            for p in &proj.profiles {
                if p.name.eq_ignore_ascii_case("debug") && p.size_bytes > 0 {
                    items.push(DeleteItem {
                        path: p.path.clone(),
                        size_bytes: p.size_bytes,
                        kind: "target_profile".into(),
                        owner: proj.name.clone(),
                    });
                }
            }
        }
    }

    // registry / git 缓存清理
    if policy.clean_registry {
        for e in &scan.cargo_home.entries {
            if !e.rebuildable {
                continue; // bin 等不可重建项永不进入计划
            }
            if is_stale(e.last_modified, policy.registry_stale_days, now) {
                items.push(DeleteItem {
                    path: e.path.clone(),
                    size_bytes: e.size_bytes,
                    kind: "cargo_home".into(),
                    owner: e.label.clone(),
                });
            }
        }
    }

    finalize(items)
}

/// 手动勾选：paths 是前端传来的绝对路径列表（指向扫描结果中的 target 根 / profile / 缓存目录）
/// 大小一律从扫描缓存反查，缓存里没有的路径直接拒绝（防止传入任意路径删库）
pub fn from_paths(scan: &ScanResult, paths: &[String]) -> CleanPlan {
    let index = legal_index(scan);
    let mut items: Vec<DeleteItem> = Vec::new();
    for p in paths {
        if let Some(item) = index.get(p) {
            items.push(item.clone());
        }
        // 未命中合法索引的路径静默忽略 —— 安全边界
    }

    // 去重 + 粗粒度优先（勾了 target_all 就去掉其下 profile）
    dedup_coarse(items)
}

/// 建立合法路径 → DeleteItem 的索引：target 根 / 各 profile / 可重建缓存条目
/// 手动勾选与执行前校验共用同一份白名单
pub fn legal_index(scan: &ScanResult) -> HashMap<String, DeleteItem> {
    let mut index: HashMap<String, DeleteItem> = HashMap::new();
    for proj in &scan.projects {
        if proj.target_size == 0 {
            continue;
        }
        index.insert(
            proj.target_path.clone(),
            DeleteItem {
                path: proj.target_path.clone(),
                size_bytes: proj.target_size,
                kind: "target_all".into(),
                owner: proj.name.clone(),
            },
        );
        for p in &proj.profiles {
            if p.size_bytes == 0 {
                continue;
            }
            index.insert(
                p.path.clone(),
                DeleteItem {
                    path: p.path.clone(),
                    size_bytes: p.size_bytes,
                    kind: "target_profile".into(),
                    owner: proj.name.clone(),
                },
            );
        }
    }
    for e in &scan.cargo_home.entries {
        if e.rebuildable && e.size_bytes > 0 {
            index.insert(
                e.path.clone(),
                DeleteItem {
                    path: e.path.clone(),
                    size_bytes: e.size_bytes,
                    kind: "cargo_home".into(),
                    owner: e.label.clone(),
                },
            );
        }
    }
    index
}

/// 执行前校验：计划里的每条路径都必须命中最近扫描的合法索引，
/// 过滤掉前端回传中被篡改/过期的条目（大小也按扫描结果重算）
pub fn sanitize(scan: &ScanResult, plan: &crate::models::CleanPlan) -> CleanPlan {
    let index = legal_index(scan);
    let items: Vec<DeleteItem> = plan
        .items
        .iter()
        .filter_map(|i| index.get(&i.path).cloned())
        .collect();
    finalize(items)
}

/// 收尾：排序与合计
fn finalize(mut items: Vec<DeleteItem>) -> CleanPlan {
    items.sort_by_key(|i| std::cmp::Reverse(i.size_bytes)); // 降序：大项在前
    let total_bytes = items.iter().map(|i| i.size_bytes).sum();
    CleanPlan { items, total_bytes }
}

/// 去重并应用"粗粒度吸收细粒度"规则：
/// 同一 target 下如果整个 target 在清单里，去掉它的 profile 条目
fn dedup_coarse(items: Vec<DeleteItem>) -> CleanPlan {
    let mut all: Vec<DeleteItem> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for i in items {
        if seen.insert(i.path.to_lowercase()) {
            all.push(i);
        }
    }
    let roots: Vec<PathBuf> = all
        .iter()
        .filter(|i| i.kind == "target_all")
        .map(|i| PathBuf::from(&i.path))
        .collect();
    let absorbed: Vec<DeleteItem> = all
        .into_iter()
        .filter(|i| {
            if i.kind != "target_profile" {
                return true;
            }
            let p = PathBuf::from(&i.path);
            // profile 路径的父目录是 target 根；被 target_all 吸收则丢弃
            !roots.iter().any(|r| p.parent() == Some(r.as_path()))
        })
        .collect();
    finalize(absorbed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CargoHomeInfo, ProfileInfo, ProjectInfo};

    /// 造一份扫描结果 fixture
    fn fixture(last_build: Option<i64>, debug_size: u64, release_size: u64) -> ScanResult {
        let target = "/tmp/x/target";
        let mut profiles = vec![ProfileInfo {
            name: "debug".into(),
            path: format!("{}/debug", target),
            size_bytes: debug_size,
            last_modified: last_build,
        }];
        if release_size > 0 {
            profiles.push(ProfileInfo {
                name: "release".into(),
                path: format!("{}/release", target),
                size_bytes: release_size,
                last_modified: last_build,
            });
        }
        ScanResult {
            projects: vec![ProjectInfo {
                root: "/tmp/x".into(),
                name: "x".into(),
                target_path: target.into(),
                target_size: debug_size + release_size,
                profiles,
                last_build,
                is_workspace: false,
                member_count: 1,
            }],
            cargo_home: CargoHomeInfo {
                home_path: "/tmp/.cargo".into(),
                entries: vec![crate::models::CacheEntry {
                    key: "registry_src".into(),
                    label: "依赖源码".into(),
                    path: "/tmp/.cargo/registry/src".into(),
                    size_bytes: 999,
                    last_modified: Some(0), // 1970 年 → 必然过期
                    rebuildable: true,
                    note: String::new(),
                }],
            },
            scanned_roots: vec!["/tmp".into()],
            elapsed_ms: 1,
        }
    }

    #[test]
    fn 保守档只清过期项目debug() {
        let old = Some(now_unix() - 40 * 86_400);
        let scan = fixture(old, 100, 200);
        let plan = apply_policy(&scan, &crate::policy::preset("conservative"));
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].kind, "target_profile");
        assert!(plan.items[0].path.ends_with("debug"));
        assert_eq!(plan.total_bytes, 100);
    }

    #[test]
    fn 活跃项目不进计划() {
        let scan = fixture(Some(now_unix()), 100, 200);
        for name in ["conservative", "balanced"] {
            let plan = apply_policy(&scan, &crate::policy::preset(name));
            assert!(plan.items.iter().all(|i| i.kind != "target_all" && i.kind != "target_profile"),
                "{} 档不应清理活跃项目", name);
        }
    }

    #[test]
    fn 均衡档包含过期缓存() {
        let old = Some(now_unix() - 40 * 86_400);
        let scan = fixture(old, 100, 200);
        let plan = apply_policy(&scan, &crate::policy::preset("balanced"));
        // target_all + registry_src
        assert_eq!(plan.items.len(), 2);
        assert_eq!(plan.total_bytes, 300 + 999);
    }

    #[test]
    fn 手动勾选拒绝非法路径并吸收细粒度() {
        let scan = fixture(Some(now_unix()), 100, 200);
        // 传入：profile 路径 + target 根 + 一个不存在的路径
        let paths = vec![
            "/tmp/x/target/debug".to_string(),
            "/tmp/x/target".to_string(),
            "/etc/passwd".to_string(),
        ];
        let plan = from_paths(&scan, &paths);
        // 非法路径被忽略；debug 被 target_all 吸收
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].kind, "target_all");
        assert_eq!(plan.total_bytes, 300);
        // 不可重建的 bin 不在索引里
        let mut scan2 = scan.clone();
        scan2.cargo_home.entries.push(crate::models::CacheEntry {
            key: "bin".into(),
            label: "工具".into(),
            path: "/tmp/.cargo/bin".into(),
            size_bytes: 50,
            last_modified: None,
            rebuildable: false,
            note: String::new(),
        });
        let plan2 = from_paths(&scan2, &["/tmp/.cargo/bin".to_string()]);
        assert!(plan2.items.is_empty());
    }

    #[test]
    fn 执行前校验过滤非法条目并重算大小() {
        let scan = fixture(Some(now_unix()), 100, 200);
        let mut plan = from_paths(&scan, &["/tmp/x/target".to_string()]);
        // 模拟前端回传被篡改：塞入任意路径 + 篡改大小
        plan.items.push(DeleteItem {
            path: "C:/Windows/System32".into(),
            size_bytes: 999_999,
            kind: "target_all".into(),
            owner: "evil".into(),
        });
        plan.items[0].size_bytes = 1; // 声称只有 1 字节
        plan.total_bytes = 1_000_000;
        let clean = sanitize(&scan, &plan);
        assert_eq!(clean.items.len(), 1);
        assert_eq!(clean.items[0].path, "/tmp/x/target");
        // 大小以扫描结果为准
        assert_eq!(clean.items[0].size_bytes, 300);
        assert_eq!(clean.total_bytes, 300);
    }
}

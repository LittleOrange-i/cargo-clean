//! 清理策略：三档预设的参数化定义
//!
//! - 保守：只动 30 天未构建项目的 debug（release 不碰、缓存不碰）
//! - 均衡：30 天未构建项目的整个 target + 60 天未用的 registry 源码缓存
//! - 激进：所有项目的 debug（不看时间）+ 30 天未用的 registry 缓存

use crate::models::PolicyConfig;

/// 按预设名生成策略参数（未知名字回退到均衡档）
pub fn preset(name: &str) -> PolicyConfig {
    match name {
        "conservative" => PolicyConfig {
            name: "conservative".into(),
            stale_days: 30,
            include_release: false,
            clean_registry: false,
            registry_stale_days: 60,
        },
        "aggressive" => PolicyConfig {
            name: "aggressive".into(),
            stale_days: 0, // 0 天 = 不看时间，所有项目都算"过期"
            include_release: true,
            clean_registry: true,
            registry_stale_days: 30,
        },
        // balanced 为默认档
        _ => PolicyConfig {
            name: "balanced".into(),
            stale_days: 30,
            include_release: true,
            clean_registry: true,
            registry_stale_days: 60,
        },
    }
}

/// 预设名列表（前端下拉用）；#[allow] 避免 lib 未直接引用时的死代码告警
#[allow(dead_code)]
pub const PRESET_NAMES: &[&str] = &["conservative", "balanced", "aggressive"];

/// 当前 Unix 秒
pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 判断项目是否过期（stale_days = 0 恒为真；从未构建过的项目视为过期）
pub fn is_stale(last_build: Option<i64>, stale_days: u64, now: i64) -> bool {
    if stale_days == 0 {
        return true;
    }
    match last_build {
        None => true,
        Some(t) => (now - t) as u64 >= stale_days * 86_400,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 三档预设参数合法() {
        let c = preset("conservative");
        assert!(!c.include_release && !c.clean_registry && c.stale_days == 30);
        let b = preset("balanced");
        assert!(b.include_release && b.clean_registry);
        let a = preset("aggressive");
        assert_eq!(a.stale_days, 0);
        // 未知名字回退均衡
        assert_eq!(preset("whatever").name, "balanced");
    }

    #[test]
    fn 过期判定() {
        let now = 1_800_000_000;
        // 30 天前构建 → 保守档过期
        let t30 = now - 30 * 86_400 - 10;
        assert!(is_stale(Some(t30), 30, now));
        // 刚构建 → 未过期
        assert!(!is_stale(Some(now), 30, now));
        // 激进档 0 天 → 恒过期
        assert!(is_stale(Some(now), 0, now));
        // 从未构建 → 过期
        assert!(is_stale(None, 30, now));
    }
}

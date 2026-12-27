//! 应用设置：扫描根目录列表 + 策略参数，JSON 持久化到 app data 目录

use std::path::Path;

use crate::models::AppSettings;
use crate::policy::preset;

/// 默认设置：自动探测本机常见的代码存放目录作为扫描根
pub fn default_settings() -> AppSettings {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));

    // 候选根目录（存在才加入），覆盖常见开发位置
    let candidates = [
        "Desktop/Github",
        "Desktop",
        "Documents/GitHub",
        "Documents",
        "dev",
        "code",
        "projects",
        "source",
        "repos",
        "IdeaProjects",
        "go/src",
    ];
    let mut roots: Vec<String> = Vec::new();
    for c in candidates {
        let p = home.join(c);
        if p.is_dir() {
            let s = dunce::simplified(&p).display().to_string();
            if !roots.contains(&s) {
                roots.push(s);
            }
        }
    }
    if roots.is_empty() {
        // 兜底：home 本身（用户可再改）
        roots.push(dunce::simplified(&home).display().to_string());
    }

    AppSettings {
        scan_roots: roots,
        policy: preset("balanced"),
    }
}

/// 从 data_dir/settings.json 读取；文件不存在或损坏时写回默认值
pub fn load(data_dir: &Path) -> AppSettings {
    let file = data_dir.join("settings.json");
    match std::fs::read_to_string(&file) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| {
            let def = default_settings();
            let _ = save(data_dir, &def);
            def
        }),
        Err(_) => {
            let def = default_settings();
            let _ = save(data_dir, &def);
            def
        }
    }
}

/// 保存设置（原子写：先 tmp 再替换，避免写一半损坏）
pub fn save(data_dir: &Path, s: &AppSettings) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let file = data_dir.join("settings.json");
    let tmp = data_dir.join("settings.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(s)?)?;
    std::fs::rename(&tmp, &file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 读写往返() {
        let tmp = tempfile::tempdir().unwrap();
        // 首次 load 生成默认并落盘
        let s1 = load(tmp.path());
        assert!(!s1.scan_roots.is_empty());
        assert_eq!(s1.policy.name, "balanced");
        assert!(tmp.path().join("settings.json").exists());

        // 改后保存再读，保持一致
        let mut s2 = s1.clone();
        s2.scan_roots.push("Z:/custom".into());
        s2.policy = preset("aggressive");
        save(tmp.path(), &s2).unwrap();
        let s3 = load(tmp.path());
        assert!(s3.scan_roots.contains(&"Z:/custom".to_string()));
        assert_eq!(s3.policy.name, "aggressive");
    }

    #[test]
    fn 损坏文件回退默认() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("settings.json"), "{invalid json").unwrap();
        let s = load(tmp.path());
        assert_eq!(s.policy.name, "balanced");
    }
}

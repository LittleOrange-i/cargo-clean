//! 真实环境集成验证（手动执行：cargo test --test real_scan -- --ignored --nocapture）
//! 对本机真实项目与 CARGO_HOME 跑完整扫描，核对与资源管理器统计的一致性

use cargo_clean_app_lib::scanner::{cargo_home, projects};

#[test]
#[ignore = "依赖本机真实数据，仅手动核对用"]
fn 真实扫描统计与基准一致() {
    let roots = vec![std::path::PathBuf::from(r"C:\Users\LY\Desktop\Github")];
    let list = projects::scan_projects(&roots, &|| {});

    println!("发现 {} 个 Rust 项目：", list.len());
    for p in &list {
        println!(
            "  {} | target={} 字节 | ws={} members={} | last_build={:?}",
            p.root, p.target_size, p.is_workspace, p.member_count, p.last_build
        );
    }

    // 核对已知基准（2026-12-27 PowerShell 实测）：
    //   PanSync\target          = 15,833,572,413 字节
    //   HGhub-1\src-tauri\target = 24,096,819,611 字节
    let pansync = list.iter().find(|p| p.name == "PanSync");
    if let Some(p) = pansync {
        // 基准值允许 ±1% 波动（扫描期间可能有文件变动）
        let base = 15_833_572_413u64;
        let delta = (p.target_size as i64 - base as i64).unsigned_abs();
        assert!(
            delta < base / 100,
            "PanSync 偏差过大: {} vs 基准 {}",
            p.target_size,
            base
        );
        // workspace 归并：PanSync 根 + src-tauri 应合并为一个项目
        assert!(p.is_workspace, "PanSync 应被识别为 workspace（根+src-tauri 双 manifest）");
    }

    let hg = list.iter().find(|p| p.name == "src-tauri" && p.root.contains("HGhub-1"));
    if let Some(p) = hg {
        let base = 24_096_819_611u64;
        let delta = (p.target_size as i64 - base as i64).unsigned_abs();
        assert!(
            delta < base / 100,
            "HGhub-1 偏差过大: {} vs 基准 {}",
            p.target_size,
            base
        );
    }

    // CARGO_HOME 核对：registry 总量应接近 1.5 GB 量级（src 1.2G + cache 214M + index 54M）
    let home = cargo_home::scan_cargo_home();
    println!("CARGO_HOME = {}", home.home_path);
    let mut total = 0u64;
    for e in &home.entries {
        println!("  {} [{}] = {} 字节", e.label, e.key, e.size_bytes);
        total += e.size_bytes;
    }
    assert!(total > 500_000_000, "CARGO_HOME 总量异常偏小: {}", total);
    // bin 必须存在且不可清理
    let bin = home.entries.iter().find(|e| e.key == "bin");
    assert!(bin.is_some(), "bin 条目缺失");
    assert!(!bin.unwrap().rebuildable);
}

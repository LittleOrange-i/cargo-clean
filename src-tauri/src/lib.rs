//! Cargo 磁盘管家 —— Tauri command 层
//!
//! 前后端交互一览（前端经 @tauri-apps/api/core 的 invoke 调用）：
//! - scan_app(channel)          全量扫描（异步阻塞线程执行），进度经 Channel 推送，结果缓存在内存
//! - get_settings / save_settings
//! - build_plan_from_policy     按策略对最近一次扫描结果生成 dry-run 计划
//! - build_plan_manual(paths)   按前端勾选生成 dry-run 计划
//! - execute_plan(plan)         执行已确认计划（执行前按扫描缓存二次校验路径合法性）
//! - get_logs(limit)            读取清理历史

use std::sync::{Mutex, OnceLock};

use tauri::ipc::Channel;
use tauri::Manager;

// 公开核心模块：集成测试（tests/real_scan.rs）需要直接调用扫描逻辑
pub mod cleaner;
pub mod models;
pub mod policy;
pub mod scanner;
pub mod settings;

use models::{AppSettings, CleanPlan, CleanReport, PolicyConfig, ScanProgress, ScanResult};

/// 最近一次扫描结果的进程内缓存（plan 生成与执行校验都依赖它）
fn last_scan() -> &'static Mutex<Option<ScanResult>> {
    static CELL: OnceLock<Mutex<Option<ScanResult>>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(None))
}

/// app data 目录（设置与日志所在）
fn data_dir(app: &tauri::AppHandle) -> std::path::PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("cargo-clean"))
}

/// 全量扫描：项目 + CARGO_HOME，进度经 channel 推送
#[tauri::command]
async fn scan_app(app: tauri::AppHandle, on_event: Channel<ScanProgress>) -> Result<ScanResult, String> {
    let settings = settings::load(&data_dir(&app));
    let roots: Vec<std::path::PathBuf> = settings
        .scan_roots
        .iter()
        .map(std::path::PathBuf::from)
        .collect();

    // 扫描是重 IO，放阻塞线程池执行，避免卡住 async 运行时
    let res = tauri::async_runtime::spawn_blocking(move || {
        let t0 = std::time::Instant::now();
        // 进度推送：发现 manifest 与逐项目统计时节流通知
        let found = std::sync::atomic::AtomicUsize::new(0);
        let progress = || {
            use std::sync::atomic::Ordering;
            let n = found.fetch_add(1, Ordering::Relaxed) + 1;
            if n % 5 == 1 {
                // 前 4/5、9/10 …… 每 5 个发一次，避免事件风暴
                let _ = on_event.send(ScanProgress::Scanning {
                    current_path: String::new(),
                    found_projects: n,
                });
            }
        };
        let projects = scanner::projects::scan_projects(&roots, &progress);
        let _ = on_event.send(ScanProgress::Measuring {
            project: "CARGO_HOME".into(),
        });
        let cargo_home = scanner::cargo_home::scan_cargo_home();
        ScanResult {
            projects,
            cargo_home,
            scanned_roots: settings.scan_roots.clone(),
            elapsed_ms: t0.elapsed().as_millis() as u64,
        }
    })
    .await
    .map_err(|e| format!("扫描任务失败: {}", e))?;

    *last_scan().lock().unwrap() = Some(res.clone());
    Ok(res)
}

/// 读取设置
#[tauri::command]
fn get_settings(app: tauri::AppHandle) -> AppSettings {
    settings::load(&data_dir(&app))
}

/// 保存设置
#[tauri::command]
fn save_settings(app: tauri::AppHandle, new_settings: AppSettings) -> Result<(), String> {
    // 扫描根至少要有一个且都存在或可创建的合法路径（这里只做非空校验）
    if new_settings.scan_roots.is_empty() {
        return Err("扫描根目录列表不能为空".into());
    }
    settings::save(&data_dir(&app), &new_settings).map_err(|e| format!("保存失败: {}", e))
}

/// 按策略生成清理计划（dry-run，不删任何东西）
#[tauri::command]
fn build_plan_from_policy(policy: PolicyConfig) -> Result<CleanPlan, String> {
    let guard = last_scan().lock().unwrap();
    let scan = guard.as_ref().ok_or("尚未扫描，请先执行一次扫描")?;
    Ok(cleaner::plan::apply_policy(scan, &policy))
}

/// 按前端勾选路径生成清理计划（dry-run）
#[tauri::command]
fn build_plan_manual(paths: Vec<String>) -> Result<CleanPlan, String> {
    let guard = last_scan().lock().unwrap();
    let scan = guard.as_ref().ok_or("尚未扫描，请先执行一次扫描")?;
    Ok(cleaner::plan::from_paths(scan, &paths))
}

/// 执行清理计划（执行前按最近扫描缓存二次校验，杜绝回传被篡改的路径）
#[tauri::command]
async fn execute_plan(app: tauri::AppHandle, plan: CleanPlan) -> Result<CleanReport, String> {
    let sanitized = {
        let guard = last_scan().lock().unwrap();
        let scan = guard.as_ref().ok_or("尚未扫描，请先执行一次扫描")?;
        cleaner::plan::sanitize(scan, &plan)
    };
    if sanitized.items.is_empty() {
        return Err("计划中没有可清理的合法条目（可能扫描结果已过期，请重新扫描）".to_string());
    }
    let log_dir = data_dir(&app);
    tauri::async_runtime::spawn_blocking(move || cleaner::executor::execute(&sanitized, &log_dir))
        .await
        .map_err(|e| format!("执行失败: {}", e))
}

/// 读取清理历史日志
#[tauri::command]
fn get_logs(app: tauri::AppHandle, limit: Option<usize>) -> Vec<models::CleanLogEntry> {
    cleaner::executor::read_logs(&data_dir(&app), limit.unwrap_or(50))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            scan_app,
            get_settings,
            save_settings,
            build_plan_from_policy,
            build_plan_manual,
            execute_plan,
            get_logs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

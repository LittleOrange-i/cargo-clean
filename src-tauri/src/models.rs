//! 数据模型：扫描结果、清理计划、执行报告
//! 所有结构体均实现 Serialize，直接作为 Tauri command 的返回值传给前端

use serde::{Deserialize, Serialize};

/// 单个构建 profile 的统计（debug / release / 自定义 target 三元组等）
#[derive(Debug, Clone, Serialize)]
pub struct ProfileInfo {
    /// profile 名，即 target/ 下的子目录名（debug、release、wasm32-unknown-unknown 等）
    pub name: String,
    /// 该 profile 目录的绝对路径
    pub path: String,
    /// 占用字节数
    pub size_bytes: u64,
    /// profile 内最新文件的 mtime（Unix 秒），近似最后一次构建时间
    pub last_modified: Option<i64>,
}

/// 一个 Rust 项目（workspace 归并后的根）
#[derive(Debug, Clone, Serialize)]
pub struct ProjectInfo {
    /// workspace 根目录（或单包项目根目录）
    pub root: String,
    /// 项目名（根目录名）
    pub name: String,
    /// target 目录绝对路径
    pub target_path: String,
    /// target 总占用（含散文件）
    pub target_size: u64,
    /// 按 profile 拆分的明细
    pub profiles: Vec<ProfileInfo>,
    /// 最近一次构建时间（target 内最新 mtime），target 不存在则为 None
    pub last_build: Option<i64>,
    /// 是否为 workspace 根
    pub is_workspace: bool,
    /// workspace 成员数（非 workspace 为 1）
    pub member_count: usize,
}

/// CARGO_HOME 下的缓存分类条目
#[derive(Debug, Clone, Serialize)]
pub struct CacheEntry {
    /// 稳定标识，前端用它做勾选与清理（registry_index / registry_cache / registry_src / git_db / git_checkouts / bin）
    pub key: String,
    /// 中文显示名
    pub label: String,
    /// 绝对路径
    pub path: String,
    /// 占用字节数
    pub size_bytes: u64,
    /// 最新 mtime（Unix 秒）
    pub last_modified: Option<i64>,
    /// 是否可安全删除并在下次构建时自动重建（bin/ 与配置文件恒为 false）
    pub rebuildable: bool,
    /// 补充说明（前端展示用）
    pub note: String,
}

/// CARGO_HOME 整体信息
#[derive(Debug, Clone, Serialize)]
pub struct CargoHomeInfo {
    /// CARGO_HOME 绝对路径
    pub home_path: String,
    /// 分类条目列表
    pub entries: Vec<CacheEntry>,
}

/// 一次完整扫描的结果
#[derive(Debug, Clone, Serialize)]
pub struct ScanResult {
    /// 发现的 Rust 项目（按 target_size 降序）
    pub projects: Vec<ProjectInfo>,
    /// CARGO_HOME 缓存信息
    pub cargo_home: CargoHomeInfo,
    /// 本次扫描的根目录列表
    pub scanned_roots: Vec<String>,
    /// 扫描耗时（毫秒）
    pub elapsed_ms: u64,
}

/// 待删除条目（dry-run 计划的最小单元）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteItem {
    /// 要删除的目录绝对路径
    pub path: String,
    /// 预估可回收字节数
    pub size_bytes: u64,
    /// 类别：target_profile（单个 profile）/ target_all（整个 target）/ cargo_home（缓存条目）
    pub kind: String,
    /// 归属（项目名或缓存条目标识），仅用于展示
    pub owner: String,
}

/// 清理计划（dry-run 产物，需用户确认后才执行）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanPlan {
    pub items: Vec<DeleteItem>,
    /// 预估总回收字节数
    pub total_bytes: u64,
}

/// 单个删除失败项
#[derive(Debug, Clone, Serialize)]
pub struct FailedItem {
    pub path: String,
    /// 失败原因（文件被占用 / 权限不足等）
    pub error: String,
}

/// 清理执行报告
#[derive(Debug, Clone, Serialize)]
pub struct CleanReport {
    /// 实际回收字节数
    pub deleted_bytes: u64,
    /// 成功删除的条目数
    pub deleted_count: usize,
    /// 失败（被跳过）的条目
    pub failed: Vec<FailedItem>,
    /// 总耗时（毫秒）
    pub elapsed_ms: u64,
}

/// 扫描进度事件（经 tauri::ipc::Channel 有序推送给前端）
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum ScanProgress {
    /// 正在扫描某个路径
    #[serde(rename = "scanning")]
    Scanning {
        current_path: String,
        /// 目前已发现的项目数
        found_projects: usize,
    },
    /// 项目明细统计中（walkdir 大小计算阶段）
    #[serde(rename = "measuring")]
    Measuring { project: String },
}

/// 清理策略配置（三档预设的参数化表达）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyConfig {
    /// 预设名：conservative / balanced / aggressive
    pub name: String,
    /// 项目多少天未构建视为过期
    pub stale_days: u64,
    /// 过期项目是否连 release 一起清（false 时只清 debug）
    pub include_release: bool,
    /// 是否清理 CARGO_HOME 缓存
    pub clean_registry: bool,
    /// registry 缓存多少天未使用视为过期
    pub registry_stale_days: u64,
}

/// 应用设置（持久化到 app data 目录）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// 扫描根目录列表
    pub scan_roots: Vec<String>,
    /// 当前策略参数
    pub policy: PolicyConfig,
}

/// 清理历史日志条目（jsonl 每行一条）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanLogEntry {
    /// 时间（Unix 秒）
    pub timestamp: i64,
    /// 计划总字节数
    pub planned_bytes: u64,
    /// 实际回收字节数
    pub deleted_bytes: u64,
    /// 成功条目数
    pub deleted_count: usize,
    /// 跳过条目数
    pub failed_count: usize,
    /// 删除明细（路径 + 是否成功）
    pub items: Vec<DeleteItem>,
}

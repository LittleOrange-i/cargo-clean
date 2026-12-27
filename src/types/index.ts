/**
 * 与后端 src-tauri/src/models.rs 一一对应的前端类型定义
 * 字段命名保持 snake_case（serde 默认序列化形式）
 */

/** 单个构建 profile 的统计 */
export interface ProfileInfo {
  name: string
  path: string
  size_bytes: number
  last_modified: number | null
}

/** 一个 Rust 项目（workspace 归并后的根） */
export interface ProjectInfo {
  root: string
  name: string
  target_path: string
  target_size: number
  profiles: ProfileInfo[]
  last_build: number | null
  is_workspace: boolean
  member_count: number
}

/** CARGO_HOME 下的缓存分类条目 */
export interface CacheEntry {
  key: string
  label: string
  path: string
  size_bytes: number
  last_modified: number | null
  rebuildable: boolean
  note: string
}

/** CARGO_HOME 整体信息 */
export interface CargoHomeInfo {
  home_path: string
  entries: CacheEntry[]
}

/** 一次完整扫描的结果 */
export interface ScanResult {
  projects: ProjectInfo[]
  cargo_home: CargoHomeInfo
  scanned_roots: string[]
  elapsed_ms: number
}

/** 待删除条目 */
export interface DeleteItem {
  path: string
  size_bytes: number
  kind: 'target_profile' | 'target_all' | 'cargo_home' | string
  owner: string
}

/** 清理计划（dry-run 产物） */
export interface CleanPlan {
  items: DeleteItem[]
  total_bytes: number
}

/** 单个失败项 */
export interface FailedItem {
  path: string
  error: string
}

/** 清理执行报告 */
export interface CleanReport {
  deleted_bytes: number
  deleted_count: number
  failed: FailedItem[]
  elapsed_ms: number
}

/** 扫描进度事件（Channel 推送） */
export type ScanProgress =
  | { type: 'scanning'; current_path: string; found_projects: number }
  | { type: 'measuring'; project: string }

/** 清理策略配置 */
export interface PolicyConfig {
  name: string
  stale_days: number
  include_release: boolean
  clean_registry: boolean
  registry_stale_days: number
}

/** 应用设置 */
export interface AppSettings {
  scan_roots: string[]
  policy: PolicyConfig
}

/** 清理历史日志条目 */
export interface CleanLogEntry {
  timestamp: number
  planned_bytes: number
  deleted_bytes: number
  deleted_count: number
  failed_count: number
  items: DeleteItem[]
}

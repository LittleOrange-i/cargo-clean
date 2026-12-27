/**
 * 后端 command 桥接层：统一封装 invoke 调用与 Channel 进度订阅
 * 所有视图只经由此文件与 Rust 后端通信
 */
import { invoke } from '@tauri-apps/api/core'
import { Channel } from '@tauri-apps/api/core'
import type {
  AppSettings,
  CleanLogEntry,
  CleanPlan,
  CleanReport,
  PolicyConfig,
  ScanProgress,
  ScanResult,
} from '../types'

/** 触发全量扫描；onProgress 持续接收进度事件，返回最终扫描结果 */
export async function scanApp(
  onProgress: (p: ScanProgress) => void,
): Promise<ScanResult> {
  const channel = new Channel<ScanProgress>()
  channel.onmessage = onProgress
  return invoke<ScanResult>('scan_app', { onEvent: channel })
}

/** 读取应用设置 */
export function getSettings(): Promise<AppSettings> {
  return invoke('get_settings')
}

/** 保存应用设置 */
export function saveSettings(settings: AppSettings): Promise<void> {
  return invoke('save_settings', { newSettings: settings })
}

/** 按策略生成清理计划（dry-run） */
export function buildPlanFromPolicy(policy: PolicyConfig): Promise<CleanPlan> {
  return invoke('build_plan_from_policy', { policy })
}

/** 按勾选路径生成清理计划（dry-run） */
export function buildPlanManual(paths: string[]): Promise<CleanPlan> {
  return invoke('build_plan_manual', { paths })
}

/** 执行清理计划（执行前后端会做路径合法性二次校验） */
export function executePlan(plan: CleanPlan): Promise<CleanReport> {
  return invoke('execute_plan', { plan })
}

/** 读取清理历史 */
export function getLogs(limit?: number): Promise<CleanLogEntry[]> {
  return invoke('get_logs', { limit: limit ?? 50 })
}

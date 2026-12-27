/**
 * 全局状态：扫描结果、扫描进度、设置、清理计划
 * 视图组件从这里读状态，经 bridge 触发动作
 */
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import type {
  AppSettings,
  CleanPlan,
  CleanReport,
  PolicyConfig,
  ScanProgress,
  ScanResult,
} from '../types'
import * as bridge from '../api/bridge'

export const useScanStore = defineStore('scan', () => {
  // ---------- 状态 ----------
  /** 最近一次扫描结果（null = 尚未扫描） */
  const result = ref<ScanResult | null>(null)
  /** 是否正在扫描 */
  const scanning = ref(false)
  /** 扫描进度事件（最新一条） */
  const progress = ref<ScanProgress | null>(null)
  /** 扫描错误信息 */
  const error = ref<string | null>(null)
  /** 应用设置 */
  const settings = ref<AppSettings | null>(null)
  /** 当前待确认的清理计划（dry-run 结果，预览对话框展示用） */
  const pendingPlan = ref<CleanPlan | null>(null)
  /** 预览对话框可见性 */
  const planVisible = ref(false)
  /** 最近一次执行报告 */
  const lastReport = ref<CleanReport | null>(null)

  // ---------- 派生 ----------
  /** 所有项目 target 占用合计 */
  const totalTargetBytes = computed(() =>
    (result.value?.projects ?? []).reduce((s, p) => s + p.target_size, 0),
  )
  /** CARGO_HOME 可重建缓存合计 */
  const totalCacheBytes = computed(() =>
    (result.value?.cargo_home.entries ?? [])
      .filter((e) => e.rebuildable)
      .reduce((s, e) => s + e.size_bytes, 0),
  )
  /** debug profile 合计（环形图用） */
  const totalDebugBytes = computed(() =>
    (result.value?.projects ?? []).reduce(
      (s, p) => s + (p.profiles.find((x) => x.name === 'debug')?.size_bytes ?? 0),
      0,
    ),
  )
  /** release profile 合计（环形图用） */
  const totalReleaseBytes = computed(() =>
    (result.value?.projects ?? []).reduce(
      (s, p) => s + (p.profiles.find((x) => x.name === 'release')?.size_bytes ?? 0),
      0,
    ),
  )

  // ---------- 动作 ----------
  /** 触发全量扫描 */
  async function rescan() {
    if (scanning.value) return
    scanning.value = true
    error.value = null
    progress.value = null
    try {
      result.value = await bridge.scanApp((p) => {
        progress.value = p
      })
    } catch (e) {
      error.value = String(e)
    } finally {
      scanning.value = false
    }
  }

  /** 加载设置（应用启动时调用一次） */
  async function loadSettings() {
    settings.value = await bridge.getSettings()
  }

  /** 保存设置 */
  async function persistSettings(s: AppSettings) {
    await bridge.saveSettings(s)
    settings.value = s
  }

  /** 按当前设置中的策略生成计划并打开预览 */
  async function previewByPolicy(policy: PolicyConfig) {
    pendingPlan.value = await bridge.buildPlanFromPolicy(policy)
    planVisible.value = true
  }

  /** 按勾选路径生成计划并打开预览 */
  async function previewManual(paths: string[]) {
    if (paths.length === 0) return
    pendingPlan.value = await bridge.buildPlanManual(paths)
    planVisible.value = true
  }

  /** 确认执行当前计划（预览对话框的"确认清理"调用） */
  async function confirmPlan(): Promise<CleanReport | null> {
    if (!pendingPlan.value) return null
    const report = await bridge.executePlan(pendingPlan.value)
    lastReport.value = report
    // 关闭预览；清理后重新扫描刷新数据
    planVisible.value = false
    pendingPlan.value = null
    await rescan()
    return report
  }

  /** 关闭预览（放弃计划） */
  function dismissPlan() {
    planVisible.value = false
    pendingPlan.value = null
  }

  return {
    result,
    scanning,
    progress,
    error,
    settings,
    pendingPlan,
    planVisible,
    lastReport,
    totalTargetBytes,
    totalCacheBytes,
    totalDebugBytes,
    totalReleaseBytes,
    rescan,
    loadSettings,
    persistSettings,
    previewByPolicy,
    previewManual,
    confirmPlan,
    dismissPlan,
  }
})

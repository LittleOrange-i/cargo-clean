<script setup lang="ts">
/**
 * 总览页：统计卡 + 环形图 + treemap + 策略快捷清理
 */
import { computed } from 'vue'
import { useScanStore } from '../stores/scan'
import DiskDonut from '../components/DiskDonut.vue'
import TargetTreemap from '../components/TargetTreemap.vue'
import { formatBytes } from '../utils/format'

const store = useScanStore()

// 策略三档（与后端 policy.rs 对应）
const presets = [
  { name: 'conservative', label: '保守', desc: '仅 30 天未构建项目的 debug' },
  { name: 'balanced', label: '均衡', desc: '30 天未构建的整个 target + 60 天过期缓存' },
  { name: 'aggressive', label: '激进', desc: '所有项目 debug + 30 天过期缓存' },
] as const

const busy = computed(() => store.scanning)

/** 总占用 = target + 可重建缓存 */
const grandTotal = computed(() => store.totalTargetBytes + store.totalCacheBytes)

/** 有实际占用的项目数（零占用项目不计入统计口径） */
const projectCount = computed(
  () => (store.result?.projects ?? []).filter((p) => p.target_size > 0).length,
)
</script>

<template>
  <div class="page">
    <!-- 统计卡行 -->
    <div class="stat-row">
      <div class="card stat">
        <div class="stat-icon">💾</div>
        <div>
          <div class="card-title">总占用</div>
          <div class="stat-value">{{ formatBytes(grandTotal) }}</div>
        </div>
      </div>
      <div class="card stat">
        <div class="stat-icon">📦</div>
        <div>
          <div class="card-title">项目 target</div>
          <div class="stat-value accent">{{ formatBytes(store.totalTargetBytes) }}</div>
          <div class="stat-sub">{{ projectCount }} 个项目</div>
        </div>
      </div>
      <div class="card stat">
        <div class="stat-icon">♻️</div>
        <div>
          <div class="card-title">可重建缓存</div>
          <div class="stat-value ok">{{ formatBytes(store.totalCacheBytes) }}</div>
          <div class="stat-sub" :title="store.result?.cargo_home.home_path ?? ''">
            {{ store.result?.cargo_home.home_path ?? '' }}
          </div>
        </div>
      </div>
      <div class="card stat">
        <div class="stat-icon">🌗</div>
        <div>
          <div class="card-title">debug / release</div>
          <div class="stat-value small">
            {{ formatBytes(store.totalDebugBytes) }} / {{ formatBytes(store.totalReleaseBytes) }}
          </div>
        </div>
      </div>
    </div>

    <!-- 图表行 -->
    <div class="chart-row">
      <DiskDonut class="donut" />
      <TargetTreemap class="treemap" />
    </div>

    <!-- 策略快捷区 -->
    <div class="card policy-bar">
      <div class="card-title">按策略一键清理（先预览再确认，不会直接删除）</div>
      <div class="policy-actions">
        <div v-for="p in presets" :key="p.name" class="policy-item">
          <div class="policy-text">
            <b>{{ p.label }}</b>
            <span class="policy-desc">{{ p.desc }}</span>
          </div>
          <button :disabled="busy" @click="store.previewByPolicy({ name: p.name, stale_days: 30, include_release: p.name !== 'conservative', clean_registry: p.name !== 'conservative', registry_stale_days: p.name === 'aggressive' ? 30 : 60 })">
            生成计划
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.page {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.stat-row {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 16px;
}

.stat {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  transition: border-color 0.15s;
}

.stat:hover {
  border-color: var(--accent-dim);
}

.stat-icon {
  font-size: 22px;
  line-height: 1;
  padding-top: 2px;
}

.stat > div:last-child {
  min-width: 0;
}

.stat-value {
  font-size: 26px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.stat-value.small {
  font-size: 18px;
  line-height: 2.2;
}

.stat-value.accent {
  color: var(--accent);
}

.stat-value.ok {
  color: var(--ok);
}

.stat-sub {
  font-size: 12px;
  color: var(--text-dim);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chart-row {
  display: grid;
  grid-template-columns: 5fr 7fr;
  gap: 16px;
  min-height: 320px;
}

.donut,
.treemap {
  min-height: 320px;
}

.policy-bar {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.policy-actions {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
}

.policy-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 12px;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 8px;
}

.policy-text {
  display: flex;
  flex-direction: column;
}

.policy-desc {
  font-size: 11px;
  color: var(--text-dim);
}
</style>

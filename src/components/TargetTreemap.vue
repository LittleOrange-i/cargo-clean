<script setup lang="ts">
/**
 * 项目占用 treemap：面积 = target 大小，层级 项目 → profile
 * 点击色块跳转项目页（经路由查询参数定位）
 */
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import VChart from 'vue-echarts'
import { use } from 'echarts/core'
import { TreemapChart } from 'echarts/charts'
import { TooltipComponent } from 'echarts/components'
import { CanvasRenderer } from 'echarts/renderers'
import { useScanStore } from '../stores/scan'
import { formatBytes } from '../utils/format'

use([TreemapChart, TooltipComponent, CanvasRenderer])

const store = useScanStore()
const router = useRouter()

const option = computed(() => {
  // 只展示有占用的项目；节点两层：项目 → profile
  const data = (store.result?.projects ?? [])
    .filter((p) => p.target_size > 0)
    .map((p) => ({
      name: p.name,
      value: p.target_size,
      path: p.root,
      children:
        p.profiles.length > 0
          ? p.profiles.map((f) => ({ name: f.name, value: f.size_bytes }))
          : // 无 profile 明细时给一个自叶子，保证 treemap 能渲染
            [{ name: p.name, value: p.target_size }],
    }))

  return {
    tooltip: {
      formatter: (info: { name: string; value: number }) =>
        `${info.name}<br/>${formatBytes(info.value)}`,
    },
    series: [
      {
        type: 'treemap',
        roam: false, // 禁掉缩放拖拽，桌面工具不需要
        nodeClick: false,
        breadcrumb: { show: false },
        itemStyle: { borderColor: '#20242c', borderWidth: 2, gapWidth: 2 },
        upperLabel: { show: true, height: 22, color: '#e8eaed' },
        label: {
          color: '#e8eaed',
          fontSize: 12,
          formatter: (p: { name: string; value: number }) =>
            `${p.name}\n${formatBytes(p.value)}`,
        },
        levels: [
          { itemStyle: { color: '#2a2f39' } }, // 项目层背景
          { colorSaturation: [0.32, 0.48] }, // profile 层自动取色
        ],
        data,
      },
    ],
  }
})

// 点击项目层色块 → 项目页（ECharts 事件参数宽松处理）
function onChartClick(params: unknown) {
  const data = (params as { data?: { path?: string } }).data
  if (data?.path) {
    router.push({ path: '/projects', query: { focus: data.path } })
  }
}

const empty = computed(() => (store.result?.projects ?? []).every((p) => p.target_size === 0))
</script>

<template>
  <div class="card chart-card">
    <div class="card-title">项目占用分布（面积 = target 大小）</div>
    <VChart
      v-if="!empty"
      :option="option"
      autoresize
      class="chart"
      @click="onChartClick"
    />
    <div v-else class="placeholder">没有发现任何 target 占用</div>
  </div>
</template>

<style scoped>
.chart-card {
  display: flex;
  flex-direction: column;
}

.chart {
  flex: 1;
  min-height: 280px;
}

.placeholder {
  flex: 1;
  min-height: 280px;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--text-dim);
}
</style>

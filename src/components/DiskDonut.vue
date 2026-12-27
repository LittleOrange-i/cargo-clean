<script setup lang="ts">
/**
 * 占比环形图：debug / release / 其它 target / 可重建缓存
 * ECharts 按需引入（pie 组件），自动随数据刷新
 */
import { computed } from 'vue'
import VChart from 'vue-echarts'
import { use } from 'echarts/core'
import { PieChart } from 'echarts/charts'
import { TooltipComponent, LegendComponent } from 'echarts/components'
import { CanvasRenderer } from 'echarts/renderers'
import { useScanStore } from '../stores/scan'
import { formatBytes } from '../utils/format'

// 按需注册，控制打包体积
use([PieChart, TooltipComponent, LegendComponent, CanvasRenderer])

const store = useScanStore()

const PALETTE = ['#4da3ff', '#5dd39e', '#ffb84d', '#b58cff', '#ff8fa3']

const option = computed(() => {
  const totalTarget = store.totalTargetBytes
  const debug = store.totalDebugBytes
  const release = store.totalReleaseBytes
  const otherTarget = Math.max(0, totalTarget - debug - release)
  const cache = store.totalCacheBytes

  const data = [
    { name: 'debug', value: debug },
    { name: 'release', value: release },
    { name: '其它 target', value: otherTarget },
    { name: '缓存（可重建）', value: cache },
  ].filter((d) => d.value > 0)

  return {
    tooltip: {
      trigger: 'item',
      formatter: (p: { name: string; value: number; percent: number }) =>
        `${p.name}<br/>${formatBytes(p.value)}（${p.percent}%）`,
    },
    legend: { bottom: 0, textStyle: { color: '#9aa3b2', fontSize: 12 } },
    series: [
      {
        type: 'pie',
        radius: ['52%', '76%'],
        center: ['50%', '44%'],
        label: {
          color: '#e8eaed',
          formatter: (p: { name: string; percent: number }) => `${p.name} ${p.percent}%`,
        },
        labelLine: { lineStyle: { color: '#323844' } },
        itemStyle: { borderColor: '#20242c', borderWidth: 2 },
        data: data.map((d, i) => ({ ...d, itemStyle: { color: PALETTE[i % PALETTE.length] } })),
      },
    ],
  }
})

// 空数据时保持占位（模板层处理）
const empty = computed(
  () => store.result === null || store.totalTargetBytes + store.totalCacheBytes === 0,
)
</script>

<template>
  <div class="card chart-card">
    <div class="card-title">磁盘占用构成</div>
    <VChart v-if="!empty" :option="option" autoresize class="chart" />
    <div v-else class="placeholder">暂无数据，先执行一次扫描</div>
  </div>
</template>

<style scoped>
.chart-card {
  display: flex;
  flex-direction: column;
}

.chart {
  flex: 1;
  min-height: 240px;
}

.placeholder {
  flex: 1;
  min-height: 240px;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--text-dim);
}
</style>

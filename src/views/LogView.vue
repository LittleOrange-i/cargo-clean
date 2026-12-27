<script setup lang="ts">
/**
 * 清理历史页：每次执行的日志（时间 / 计划量 / 实际回收 / 明细）
 */
import { onMounted, ref } from 'vue'
import { getLogs } from '../api/bridge'
import type { CleanLogEntry } from '../types'
import { formatBytes, formatDate } from '../utils/format'

const logs = ref<CleanLogEntry[]>([])
const loading = ref(false)
const error = ref<string | null>(null)
// 展开明细的条目（timestamp 为 key）
const expanded = ref(new Set<number>())

async function refresh() {
  loading.value = true
  error.value = null
  try {
    logs.value = await getLogs(50)
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }
}

onMounted(refresh)

function toggle(t: number) {
  const s = new Set(expanded.value)
  if (s.has(t)) {
    s.delete(t)
  } else {
    s.add(t)
  }
  expanded.value = s
}
</script>

<template>
  <div class="page">
    <div class="card head">
      <div class="card-title">清理历史（最近 50 条）</div>
      <button :disabled="loading" @click="refresh">{{ loading ? '加载中…' : '刷新' }}</button>
    </div>
    <div v-if="error" class="card err">{{ error }}</div>
    <div v-if="!loading && logs.length === 0" class="card empty">还没有清理记录</div>

    <div v-for="log in logs" :key="log.timestamp" class="card log">
      <div class="log-head" @click="toggle(log.timestamp)">
        <span class="time">{{ formatDate(log.timestamp) }}</span>
        <span class="nums">
          计划 <b>{{ formatBytes(log.planned_bytes) }}</b>
          · 回收 <b class="ok">{{ formatBytes(log.deleted_bytes) }}</b>
          · {{ log.deleted_count }} 项
          <span v-if="log.failed_count > 0" class="warn">· {{ log.failed_count }} 项跳过</span>
        </span>
        <span class="chevron">{{ expanded.has(log.timestamp) ? '▾' : '▸' }}</span>
      </div>
      <table v-if="expanded.has(log.timestamp)" class="data">
        <thead>
          <tr>
            <th>归属</th>
            <th>路径</th>
            <th style="text-align: right">大小</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(item, i) in log.items" :key="i">
            <td>{{ item.owner }}</td>
            <td class="dim path" :title="item.path">{{ item.path }}</td>
            <td style="text-align: right">{{ formatBytes(item.size_bytes) }}</td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<style scoped>
.page {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.head {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.err {
  color: var(--danger);
}

.empty {
  text-align: center;
  color: var(--text-dim);
  padding: 30px;
}

.log-head {
  display: flex;
  gap: 16px;
  align-items: center;
  cursor: pointer;
  user-select: none;
}

.time {
  color: var(--text-dim);
  font-size: 13px;
}

.nums {
  font-size: 13px;
}

.nums b {
  font-variant-numeric: tabular-nums;
}

.ok {
  color: var(--ok);
}

.warn {
  color: var(--warn);
}

.chevron {
  margin-left: auto;
  color: var(--text-dim);
}

.log table {
  margin-top: 10px;
}

.dim {
  color: var(--text-dim);
  font-size: 12px;
}

.path {
  max-width: 480px;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>

<script setup lang="ts">
/**
 * Cargo 缓存页：registry / git 分类卡片，可重建项支持勾选清理
 * bin 与配置文件只展示，不提供清理入口
 */
import { computed, ref } from 'vue'
import { useScanStore } from '../stores/scan'
import { formatBytes, formatRelative } from '../utils/format'

const store = useScanStore()

const entries = computed(() => store.result?.cargo_home.entries ?? [])
const homePath = computed(() => store.result?.cargo_home.home_path ?? '')

const selected = ref(new Set<string>())

function toggle(path: string) {
  const s = new Set(selected.value)
  if (s.has(path)) {
    s.delete(path)
  } else {
    s.add(path)
  }
  selected.value = s
}

const selectedBytes = computed(() => {
  let total = 0
  for (const e of entries.value) {
    if (selected.value.has(e.path)) total += e.size_bytes
  }
  return total
})

async function cleanSelected() {
  await store.previewManual([...selected.value])
}
</script>

<template>
  <div class="page">
    <div class="card head">
      <div>
        <div class="card-title">CARGO_HOME</div>
        <div class="home-path">{{ homePath }}</div>
      </div>
      <div class="actions">
        <span class="sel-info">已选 {{ selected.size }} 项 · {{ formatBytes(selectedBytes) }}</span>
        <button class="danger" :disabled="selected.size === 0" @click="cleanSelected">
          清理所选
        </button>
      </div>
    </div>

    <div class="grid">
      <div v-for="e in entries" :key="e.key" class="card entry" :class="{ disabled: !e.rebuildable }">
        <div class="entry-head">
          <input
            v-if="e.rebuildable"
            type="checkbox"
            :checked="selected.has(e.path)"
            @change="toggle(e.path)"
          />
          <span v-else class="tag">不可清理</span>
          <b>{{ e.label }}</b>
          <span class="size">{{ formatBytes(e.size_bytes) }}</span>
        </div>
        <div class="entry-meta">
          <span class="dim">{{ e.note }}</span>
          <span class="dim">· 最近使用 {{ formatRelative(e.last_modified) }}</span>
        </div>
        <div class="entry-path" :title="e.path">{{ e.path }}</div>
      </div>
      <div v-if="entries.length === 0" class="card empty">未发现缓存目录</div>
    </div>
  </div>
</template>

<style scoped>
.page {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.head {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.home-path {
  font-size: 15px;
  font-weight: 600;
}

.actions {
  display: flex;
  gap: 12px;
  align-items: center;
}

.sel-info {
  font-size: 13px;
  color: var(--accent);
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
  gap: 14px;
}

.entry.disabled {
  opacity: 0.65;
}

.entry-head {
  display: flex;
  align-items: center;
  gap: 10px;
}

.size {
  margin-left: auto;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  color: var(--accent);
}

.entry-meta {
  margin-top: 6px;
  font-size: 12px;
}

.entry-path {
  margin-top: 6px;
  font-size: 11px;
  color: var(--text-dim);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.dim {
  color: var(--text-dim);
}

.empty {
  text-align: center;
  color: var(--text-dim);
  padding: 30px;
}
</style>

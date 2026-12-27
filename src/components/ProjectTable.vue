<script setup lang="ts">
/**
 * 项目表格（重构版）：
 * - 大小列带相对条形图，占比一目了然
 * - 项目列双行显示：显示名 + 标签行，悬停显示完整路径
 * - 粘性表头、选中整行高亮、展开 profile 明细
 * - 默认隐藏零占用的项目，减少噪音
 */
import { computed, ref } from 'vue'
import { useScanStore } from '../stores/scan'
import type { ProjectInfo } from '../types'
import { daysSince, formatBytes, formatRelative } from '../utils/format'

const store = useScanStore()

// ---------- 筛选 ----------
const minSizeMB = ref(0)
const minAgeDays = ref(0)
/** 是否显示零占用的项目（默认关，保持列表干净） */
const showEmpty = ref(false)

const filtered = computed(() => {
  let list = store.result?.projects ?? []
  if (!showEmpty.value) {
    list = list.filter((p) => p.target_size > 0)
  }
  if (minSizeMB.value > 0) {
    list = list.filter((p) => p.target_size >= minSizeMB.value * 1024 * 1024)
  }
  if (minAgeDays.value > 0) {
    list = list.filter((p) => daysSince(p.last_build) >= minAgeDays.value)
  }
  return list
})

/** 最大项目占用（条形图基准） */
const maxSize = computed(() =>
  Math.max(1, ...filtered.value.map((p) => p.target_size)),
)

// ---------- 排序 ----------
type SortKey = 'target_size' | 'last_build' | 'name'
const sortKey = ref<SortKey>('target_size')
const sortAsc = ref(false)

function toggleSort(key: SortKey) {
  if (sortKey.value === key) {
    sortAsc.value = !sortAsc.value
  } else {
    sortKey.value = key
    sortAsc.value = key === 'name' // 名称默认升序，其余默认降序
  }
}

const sorted = computed(() => {
  const list = [...filtered.value]
  const dir = sortAsc.value ? 1 : -1
  list.sort((a, b) => {
    if (sortKey.value === 'name') return a.name.localeCompare(b.name) * dir
    if (sortKey.value === 'last_build') {
      // 从未构建（null）排在最旧
      const av = a.last_build ?? 0
      const bv = b.last_build ?? 0
      return (av - bv) * dir
    }
    return (a.target_size - b.target_size) * dir
  })
  return list
})

// ---------- 勾选 ----------
/** 勾选的路径集合（target 根或 profile 目录的绝对路径） */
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

/** 展开 profile 明细的项目（root 集合） */
const expanded = ref(new Set<string>())

function toggleExpand(root: string) {
  const s = new Set(expanded.value)
  if (s.has(root)) {
    s.delete(root)
  } else {
    s.add(root)
  }
  expanded.value = s
}

/** 全选当前筛选结果 */
const allChecked = computed(
  () =>
    sorted.value.length > 0 &&
    sorted.value.every((p) => selected.value.has(p.target_path)),
)

function toggleAll() {
  const s = new Set(selected.value)
  if (allChecked.value) {
    for (const p of sorted.value) s.delete(p.target_path)
  } else {
    for (const p of sorted.value) {
      if (p.target_size > 0) s.add(p.target_path)
    }
  }
  selected.value = s
}

// ---------- 清理 ----------
const selectedBytes = computed(() => {
  let total = 0
  for (const p of store.result?.projects ?? []) {
    if (selected.value.has(p.target_path)) {
      total += p.target_size
    } else {
      for (const f of p.profiles) {
        if (selected.value.has(f.path)) total += f.size_bytes
      }
    }
  }
  return total
})

async function cleanSelected() {
  await store.previewManual([...selected.value])
}

const props = defineProps<{ focus?: string }>()

function rowClass(p: ProjectInfo) {
  return {
    focused: p.root === props.focus,
    selected: selected.value.has(p.target_path),
    stale: daysSince(p.last_build) >= 30,
  }
}

/** 条形图宽度百分比 */
function barWidth(size: number): string {
  return `${Math.max(2, (size / maxSize.value) * 100)}%`
}

/** 头部排序 class 绑定 */
function sortClass(key: SortKey) {
  return {
    'sorted-asc': sortKey.value === key && sortAsc.value,
    'sorted-desc': sortKey.value === key && !sortAsc.value,
  }
}
</script>

<template>
  <div class="card table-card">
    <div class="toolbar">
      <div class="filters">
        <label class="filter">
          最小
          <input v-model.number="minSizeMB" type="number" min="0" step="100" />
          MB
        </label>
        <label class="filter">
          超过
          <input v-model.number="minAgeDays" type="number" min="0" step="10" />
          天未构建
        </label>
        <label class="filter check">
          <input v-model="showEmpty" type="checkbox" />
          显示空项目
        </label>
      </div>
      <div class="batch">
        <span class="sel-info">
          已选 <b>{{ selected.size }}</b> 项 · <b>{{ formatBytes(selectedBytes) }}</b>
        </span>
        <button class="danger" :disabled="selected.size === 0" @click="cleanSelected">
          清理所选
        </button>
      </div>
    </div>

    <div class="table-wrap">
      <table class="data projects">
        <thead>
          <tr>
            <th class="col-check">
              <input type="checkbox" :checked="allChecked" @change="toggleAll" />
            </th>
            <th class="col-name" :class="sortClass('name')" @click="toggleSort('name')">项目</th>
            <th class="col-size" :class="sortClass('target_size')" @click="toggleSort('target_size')">
              target 占用
            </th>
            <th class="col-time" :class="sortClass('last_build')" @click="toggleSort('last_build')">
              最近构建
            </th>
          </tr>
        </thead>
        <tbody>
          <template v-for="p in sorted" :key="p.root">
            <tr :class="rowClass(p)">
              <td class="col-check">
                <input
                  v-if="p.target_size > 0"
                  type="checkbox"
                  :checked="selected.has(p.target_path)"
                  @change="toggle(p.target_path)"
                />
              </td>
              <td class="col-name" @click="toggleExpand(p.root)">
                <div class="name-line">
                  <span class="caret" :class="{ open: expanded.has(p.root), ghost: p.profiles.length === 0 }">
                    ▸
                  </span>
                  <span class="pname">{{ p.name }}</span>
                  <span v-if="p.is_workspace" class="tag ws">ws·{{ p.member_count }}</span>
                  <span v-if="daysSince(p.last_build) >= 30" class="tag warn">闲置</span>
                </div>
                <div class="sub-line" :title="p.root">{{ p.root }}</div>
              </td>
              <td class="col-size">
                <div class="size-cell">
                  <div class="size-bar-track">
                    <div class="size-bar" :style="{ width: barWidth(p.target_size) }"></div>
                  </div>
                  <span class="size-num">{{ formatBytes(p.target_size) }}</span>
                </div>
              </td>
              <td class="col-time">{{ formatRelative(p.last_build) }}</td>
            </tr>
            <!-- 展开：profile 明细行 -->
            <template v-if="expanded.has(p.root)">
              <tr v-for="f in p.profiles" :key="f.path" class="profile-row">
                <td class="col-check">
                  <input
                    type="checkbox"
                    :checked="selected.has(f.path)"
                    @change="toggle(f.path)"
                  />
                </td>
                <td class="col-name">
                  <div class="name-line profile">
                    <span class="caret ghost">└</span>
                    <span class="profile-name">{{ f.name }}</span>
                  </div>
                </td>
                <td class="col-size">
                  <div class="size-cell">
                    <div class="size-bar-track slim">
                      <div
                        class="size-bar dim"
                        :style="{ width: barWidth(f.size_bytes) }"
                      ></div>
                    </div>
                    <span class="size-num sub">{{ formatBytes(f.size_bytes) }}</span>
                  </div>
                </td>
                <td class="col-time sub">{{ formatRelative(f.last_modified) }}</td>
              </tr>
            </template>
          </template>
          <tr v-if="sorted.length === 0">
            <td colspan="4" class="empty-cell">没有符合条件的项目</td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<style scoped>
.table-card {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
}

.filters {
  display: flex;
  gap: 18px;
  font-size: 13px;
  color: var(--text-dim);
  align-items: center;
}

.filter {
  display: flex;
  align-items: center;
  gap: 6px;
}

.filter input[type='number'] {
  width: 76px;
}

.batch {
  display: flex;
  gap: 12px;
  align-items: center;
}

.sel-info {
  font-size: 13px;
  color: var(--text-dim);
}

.sel-info b {
  color: var(--accent);
  font-weight: 600;
}

/* ---------- 表格 ---------- */
.table-wrap {
  border: 1px solid var(--border);
  border-radius: 10px;
  overflow: auto;
  max-height: calc(100vh - 220px);
}

table.projects {
  border-collapse: separate;
  border-spacing: 0;
  min-width: 720px;
}

table.projects thead th {
  position: sticky;
  top: 0;
  z-index: 2;
  background: var(--bg-side);
  border-bottom: 1px solid var(--border);
  padding: 10px 14px;
}

.col-check {
  width: 40px;
  text-align: center;
}

.col-name {
  width: 42%;
  cursor: pointer;
}

.col-size {
  width: 30%;
}

.col-time {
  width: 14%;
  color: var(--text-dim);
}

tbody tr {
  transition: background 0.12s;
}

tbody tr:hover {
  background: var(--bg-hover);
}

/* 选中整行高亮 */
tbody tr.selected {
  background: rgba(77, 163, 255, 0.10);
}

tbody tr.selected .pname {
  color: var(--accent);
}

/* treemap 跳转定位高亮 */
tbody tr.focused {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}

/* 闲置项目名偏暖色 */
tbody tr.stale .pname {
  color: var(--warn);
}

.name-line {
  display: flex;
  align-items: center;
  gap: 8px;
}

.caret {
  color: var(--text-dim);
  font-size: 11px;
  width: 12px;
  flex-shrink: 0;
  transition: transform 0.15s;
}

.caret.open {
  transform: rotate(90deg);
}

.caret.ghost {
  opacity: 0.25;
}

.pname {
  font-weight: 600;
  word-break: break-all;
}

.sub-line {
  font-size: 11px;
  color: var(--text-dim);
  margin-top: 2px;
  padding-left: 20px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* ---------- 大小条形图 ---------- */
.size-cell {
  display: flex;
  align-items: center;
  gap: 10px;
}

.size-bar-track {
  flex: 1;
  height: 14px;
  background: rgba(255, 255, 255, 0.05);
  border-radius: 4px;
  overflow: hidden;
  min-width: 60px;
}

.size-bar-track.slim {
  height: 8px;
}

.size-bar {
  height: 100%;
  border-radius: 4px;
  background: linear-gradient(90deg, var(--accent-dim), var(--accent));
}

.size-bar.dim {
  background: linear-gradient(90deg, #3a4556, #4d5a70);
}

.size-num {
  font-variant-numeric: tabular-nums;
  font-weight: 600;
  min-width: 76px;
  text-align: right;
}

.size-num.sub {
  font-weight: 400;
  color: var(--text-dim);
}

/* ---------- profile 明细行 ---------- */
.profile-row {
  background: rgba(0, 0, 0, 0.22);
}

.profile-name {
  color: var(--text-dim);
  font-family: Consolas, 'Cascadia Mono', monospace;
  font-size: 12.5px;
}

.col-time.sub {
  font-size: 12px;
}

.empty-cell {
  text-align: center;
  padding: 40px;
  color: var(--text-dim);
}
</style>

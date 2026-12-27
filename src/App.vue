<script setup lang="ts">
/**
 * 主布局：左侧导航 + 右侧内容区，顶部扫描状态条
 * 全局挂载清理预览对话框（各页面触发的计划都在这里确认）
 */
import { computed, onMounted } from 'vue'
import { useRoute } from 'vue-router'
import { useScanStore } from './stores/scan'
import CleanPreview from './components/CleanPreview.vue'
import { formatBytes } from './utils/format'

const store = useScanStore()
const route = useRoute()

// 首次进入自动加载设置并触发一次扫描
onMounted(async () => {
  await store.loadSettings()
  if (!store.result && !store.scanning) {
    store.rescan()
  }
})

const navs = [
  { to: '/', label: '总览' },
  { to: '/projects', label: '项目' },
  { to: '/cargo-home', label: 'Cargo 缓存' },
  { to: '/logs', label: '清理历史' },
  { to: '/settings', label: '设置' },
]

// 顶部摘要：项目占用 + 缓存占用
const summary = computed(() => {
  if (!store.result) return null
  return `${store.result.projects.length} 个项目 · target ${formatBytes(store.totalTargetBytes)} · 缓存 ${formatBytes(store.totalCacheBytes)}`
})
</script>

<template>
  <div class="shell">
    <aside class="side">
      <div class="brand">
        <span class="brand-icon">🧹</span>
        <div>
          <div class="brand-name">Cargo 磁盘管家</div>
          <div class="brand-sub">target & 缓存可视化清理</div>
        </div>
      </div>

      <nav class="nav">
        <RouterLink
          v-for="n in navs"
          :key="n.to"
          :to="n.to"
          class="nav-item"
          :class="{ active: route.path === n.to }"
        >
          {{ n.label }}
        </RouterLink>
      </nav>

      <div class="side-footer">
        <button class="primary block" :disabled="store.scanning" @click="store.rescan()">
          {{ store.scanning ? '扫描中…' : '重新扫描' }}
        </button>
      </div>
    </aside>

    <main class="main">
      <header class="topbar">
        <div class="summary">{{ summary ?? '尚未扫描' }}</div>
        <div v-if="store.scanning" class="progress-hint">
          {{ store.progress?.type === 'scanning' ? `发现 ${store.progress.found_projects} 个 manifest…` : `统计 ${store.progress?.project ?? ''}` }}
        </div>
        <div v-else-if="store.error" class="error">{{ store.error }}</div>
        <div v-else-if="store.result" class="elapsed">耗时 {{ store.result.elapsed_ms }} ms</div>
      </header>

      <div class="content">
        <RouterView />
      </div>
    </main>

    <!-- 全局清理预览对话框 -->
    <CleanPreview />
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  height: 100%;
}

/* ---------- 侧边栏 ---------- */
.side {
  width: 210px;
  flex-shrink: 0;
  background: var(--bg-side);
  border-right: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  padding: 16px 12px;
}

.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 8px 18px;
}

.brand-icon {
  font-size: 26px;
}

.brand-name {
  font-weight: 600;
  font-size: 15px;
}

.brand-sub {
  font-size: 11px;
  color: var(--text-dim);
}

.nav {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.nav-item {
  color: var(--text-dim);
  text-decoration: none;
  padding: 8px 12px;
  border-radius: 6px;
  transition: background 0.15s, color 0.15s;
}

.nav-item:hover {
  background: var(--bg-hover);
  color: var(--text);
}

.nav-item.active {
  background: var(--bg-hover);
  color: var(--accent);
}

.side-footer {
  padding-top: 12px;
}

.block {
  width: 100%;
}

/* ---------- 主区 ---------- */
.main {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.topbar {
  height: 44px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 20px;
  padding: 0 20px;
  border-bottom: 1px solid var(--border);
  font-size: 13px;
  color: var(--text-dim);
}

.summary {
  color: var(--text);
}

.progress-hint {
  color: var(--accent);
}

.elapsed {
  margin-left: auto;
}

.error {
  color: var(--danger);
}

.content {
  flex: 1;
  overflow-y: auto;
  padding: 20px;
}
</style>

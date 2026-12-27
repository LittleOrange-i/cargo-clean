<script setup lang="ts">
/**
 * 设置页：扫描根目录管理 + 策略参数调整
 */
import { computed, ref } from 'vue'
import { useScanStore } from '../stores/scan'
import type { PolicyConfig } from '../types'

const store = useScanStore()

// ---------- 扫描根目录 ----------
const newRoot = ref('')
const roots = computed(() => store.settings?.scan_roots ?? [])

function removeRoot(r: string) {
  if (!store.settings || roots.value.length <= 1) return // 至少保留一个
  store.persistSettings({
    ...store.settings,
    scan_roots: roots.value.filter((x) => x !== r),
  })
}

async function addRoot() {
  const r = newRoot.value.trim()
  if (!r || !store.settings || roots.value.includes(r)) return
  await store.persistSettings({
    ...store.settings,
    scan_roots: [...roots.value, r],
  })
  newRoot.value = ''
}

// ---------- 策略参数 ----------
const policy = computed<PolicyConfig>(
  () =>
    store.settings?.policy ?? {
      name: 'balanced',
      stale_days: 30,
      include_release: true,
      clean_registry: true,
      registry_stale_days: 60,
    },
)

function patchPolicy(patch: Partial<PolicyConfig>) {
  if (!store.settings) return
  store.persistSettings({
    ...store.settings,
    policy: { ...policy.value, ...patch },
  })
}

const presetOptions = [
  { value: 'conservative', label: '保守' },
  { value: 'balanced', label: '均衡' },
  { value: 'aggressive', label: '激进' },
]
</script>

<template>
  <div class="page">
    <!-- 扫描根目录 -->
    <div class="card">
      <div class="card-title">扫描根目录（递归查找 Cargo.toml 的起点）</div>
      <div class="root-list">
        <div v-for="r in roots" :key="r" class="root-item">
          <span class="root-path" :title="r">{{ r }}</span>
          <button
            :disabled="roots.length <= 1"
            title="移除"
            @click="removeRoot(r)"
          >
            ✕
          </button>
        </div>
      </div>
      <div class="add-row">
        <input
          v-model="newRoot"
          type="text"
          style="flex: 1"
          placeholder="例如 C:\Users\LY\Desktop\Github"
          @keyup.enter="addRoot"
        />
        <button class="primary" @click="addRoot">添加</button>
      </div>
      <div class="hint">修改后点击左侧「重新扫描」生效</div>
    </div>

    <!-- 策略参数 -->
    <div class="card">
      <div class="card-title">默认策略（应用到总览页的一键清理）</div>
      <div class="policy-grid">
        <label class="field">
          <span>预设</span>
          <select
            :value="policy.name"
            @change="
              patchPolicy({
                name: ($event.target as HTMLSelectElement).value,
                include_release: ($event.target as HTMLSelectElement).value !== 'conservative',
                clean_registry: ($event.target as HTMLSelectElement).value !== 'conservative',
              })
            "
          >
            <option v-for="o in presetOptions" :key="o.value" :value="o.value">{{ o.label }}</option>
          </select>
        </label>
        <label class="field">
          <span>项目闲置天数阈值</span>
          <input
            type="number"
            min="0"
            :value="policy.stale_days"
            @change="patchPolicy({ stale_days: Number(($event.target as HTMLInputElement).value) })"
          />
        </label>
        <label class="field">
          <span>缓存过期天数</span>
          <input
            type="number"
            min="0"
            :value="policy.registry_stale_days"
            @change="
              patchPolicy({ registry_stale_days: Number(($event.target as HTMLInputElement).value) })
            "
          />
        </label>
        <label class="field check">
          <input
            type="checkbox"
            :checked="policy.include_release"
            @change="patchPolicy({ include_release: ($event.target as HTMLInputElement).checked })"
          />
          <span>过期项目连 release 一起清理</span>
        </label>
      </div>
    </div>

    <!-- 数据与安全说明 -->
    <div class="card">
      <div class="card-title">安全边界</div>
      <ul class="safety">
        <li>所有清理先预览、再输入 CONFIRM 确认，两段式防误触</li>
        <li>执行前后端会按最近扫描结果二次校验路径，只删扫描时见过的目录</li>
        <li>CARGO_HOME 的 bin / 配置 / 凭证永不进入清理计划</li>
        <li>正在编译中被锁定的文件自动跳过，不会打断进行中的构建</li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.page {
  display: flex;
  flex-direction: column;
  gap: 16px;
  max-width: 760px;
}

.root-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-bottom: 12px;
}

.root-item {
  display: flex;
  align-items: center;
  gap: 10px;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 6px;
  padding: 6px 10px;
}

.root-path {
  flex: 1;
  font-size: 13px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.add-row {
  display: flex;
  gap: 10px;
}

.hint {
  margin-top: 8px;
  font-size: 12px;
  color: var(--text-dim);
}

.policy-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 14px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
  color: var(--text-dim);
}

.field.check {
  flex-direction: row;
  align-items: center;
  gap: 8px;
  color: var(--text);
}

.safety {
  padding-left: 18px;
  font-size: 13px;
  color: var(--text-dim);
  display: flex;
  flex-direction: column;
  gap: 6px;
}
</style>

<script setup lang="ts">
/**
 * 清理预览对话框：展示 dry-run 计划明细，两段式确认（预览 → 输入 CONFIRM 执行）
 * 执行后展示报告（回收量 / 跳过项），关闭后自动重扫
 */
import { computed, ref, watch } from 'vue'
import { useScanStore } from '../stores/scan'
import { formatBytes } from '../utils/format'

const store = useScanStore()
const visible = computed(() => store.planVisible)

// 第二段确认：需要手动输入 CONFIRM 才允许执行（防手滑）
const stage = ref<'preview' | 'confirm' | 'done'>('preview')
const confirmText = ref('')
const executing = ref(false)
const execError = ref<string | null>(null)

// 计划变化时重置到预览段
watch(
  () => store.pendingPlan,
  () => {
    stage.value = 'preview'
    confirmText.value = ''
    execError.value = null
  },
)

const kindLabel: Record<string, string> = {
  target_all: '整个 target',
  target_profile: 'profile',
  cargo_home: '缓存',
}

async function doExecute() {
  executing.value = true
  execError.value = null
  try {
    await store.confirmPlan()
    stage.value = 'done'
  } catch (e) {
    execError.value = String(e)
    // 执行失败回到确认段，允许重试
    stage.value = 'confirm'
  } finally {
    executing.value = false
  }
}

function close() {
  if (stage.value === 'done') {
    store.dismissPlan()
    stage.value = 'preview'
  } else {
    store.dismissPlan()
  }
}
</script>

<template>
  <Teleport to="body">
    <div v-if="visible" class="overlay">
      <div class="dialog">
        <!-- 标题 -->
        <div class="dialog-head">
          <span>清理预览</span>
          <span class="reclaim">预估回收 {{ formatBytes(store.pendingPlan?.total_bytes ?? 0) }}</span>
        </div>

        <!-- 计划明细表 -->
        <div class="items">
          <table class="data">
            <thead>
              <tr>
                <th>归属</th>
                <th>类别</th>
                <th>路径</th>
                <th style="text-align: right">大小</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(item, i) in store.pendingPlan?.items ?? []" :key="i">
                <td>{{ item.owner }}</td>
                <td>
                  <span class="tag">{{ kindLabel[item.kind] ?? item.kind }}</span>
                </td>
                <td class="path" :title="item.path">{{ item.path }}</td>
                <td style="text-align: right">{{ formatBytes(item.size_bytes) }}</td>
              </tr>
            </tbody>
          </table>
        </div>

        <!-- 预览段：进入二次确认 -->
        <div v-if="stage === 'preview'" class="dialog-foot">
          <span class="hint">
            删除后项目下次构建会自动重新编译；registry / git 缓存会自动重新下载。
            正在编译中的文件会被跳过。
          </span>
          <div class="actions">
            <button @click="store.dismissPlan()">取消</button>
            <button
              class="danger"
              :disabled="(store.pendingPlan?.items.length ?? 0) === 0"
              @click="stage = 'confirm'"
            >
              下一步
            </button>
          </div>
        </div>

        <!-- 确认段：输入 CONFIRM -->
        <div v-else-if="stage === 'confirm'" class="dialog-foot">
          <span class="hint danger-text">
            即将删除 {{ store.pendingPlan?.items.length }} 项，输入 CONFIRM 以确认执行
          </span>
          <div class="actions">
            <input
              v-model="confirmText"
              type="text"
              placeholder="CONFIRM"
              @keyup.enter="confirmText === 'CONFIRM' && doExecute()"
            />
            <button @click="stage = 'preview'">返回</button>
            <button
              class="danger"
              :disabled="confirmText !== 'CONFIRM' || executing"
              @click="doExecute"
            >
              {{ executing ? '执行中…' : '确认清理' }}
            </button>
          </div>
          <div v-if="execError" class="error">{{ execError }}</div>
        </div>

        <!-- 完成段：执行报告 -->
        <div v-else class="dialog-foot">
          <div v-if="store.lastReport" class="report">
            ✅ 已回收 <b>{{ formatBytes(store.lastReport.deleted_bytes) }}</b>
            （{{ store.lastReport.deleted_count }} 项，耗时 {{ store.lastReport.elapsed_ms }} ms）
            <span v-if="store.lastReport.failed.length > 0" class="warn">
              · {{ store.lastReport.failed.length }} 项被跳过（文件被占用或权限不足）
            </span>
          </div>
          <div class="actions">
            <button class="primary" @click="close">完成</button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
}

.dialog {
  width: 720px;
  max-width: 92vw;
  max-height: 80vh;
  background: var(--bg-card);
  border: 1px solid var(--border);
  border-radius: 12px;
  display: flex;
  flex-direction: column;
  padding: 18px;
}

.dialog-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: 16px;
  font-weight: 600;
  margin-bottom: 12px;
}

.reclaim {
  color: var(--ok);
  font-size: 14px;
}

.items {
  flex: 1;
  overflow-y: auto;
  border: 1px solid var(--border);
  border-radius: 8px;
}

.path {
  max-width: 340px;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--text-dim);
  font-size: 12px;
}

.dialog-foot {
  margin-top: 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.hint {
  font-size: 12px;
  color: var(--text-dim);
}

.danger-text {
  color: var(--warn);
}

.actions {
  display: flex;
  gap: 10px;
  justify-content: flex-end;
  align-items: center;
}

.error {
  color: var(--danger);
  font-size: 12px;
  text-align: right;
}

.report {
  font-size: 14px;
}

.report b {
  color: var(--ok);
}

.warn {
  color: var(--warn);
}
</style>

<script setup lang="ts">
/**
 * 项目页：表格主体（排序 / 筛选 / 勾选 / 清理），支持从 treemap 跳转定位
 */
import { useRoute } from 'vue-router'
import ProjectTable from '../components/ProjectTable.vue'

const route = useRoute()
// treemap 点击跳转携带 focus = 项目根路径
const focus = route.query.focus as string | undefined
</script>

<template>
  <div class="page">
    <ProjectTable :focus="focus" />
  </div>
</template>

<style scoped>
.page {
  display: flex;
  flex-direction: column;
  gap: 16px;
}
</style>

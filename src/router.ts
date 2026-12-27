/**
 * 路由：五个主页面
 */
import { createRouter, createWebHistory } from 'vue-router'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', name: 'dashboard', component: () => import('./views/DashboardView.vue') },
    { path: '/projects', name: 'projects', component: () => import('./views/ProjectsView.vue') },
    { path: '/cargo-home', name: 'cargo-home', component: () => import('./views/CargoHomeView.vue') },
    { path: '/logs', name: 'logs', component: () => import('./views/LogView.vue') },
    { path: '/settings', name: 'settings', component: () => import('./views/SettingsView.vue') },
  ],
})

export default router

/**
 * 展示层格式化工具：字节大小、相对时间、百分比
 */

/** 字节数 → 人类可读（1.5 GB / 234 MB / 512 KB / 89 B），一位小数 */
export function formatBytes(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let v = n
  let i = 0
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024
    i++
  }
  // B 取整，其余保留一位小数
  return i === 0 ? `${Math.round(v)} B` : `${v.toFixed(1)} ${units[i]}`
}

/** Unix 秒 → 相对现在的人性化描述（刚刚 / 3 天前 / 2 个月前） */
export function formatRelative(unix: number | null): string {
  if (unix == null) return '从未构建'
  const diffSec = Math.floor(Date.now() / 1000) - unix
  if (diffSec < 60) return '刚刚'
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)} 分钟前`
  if (diffSec < 86400) return `${Math.floor(diffSec / 3600)} 小时前`
  const days = Math.floor(diffSec / 86400)
  if (days < 30) return `${days} 天前`
  if (days < 365) return `${Math.floor(days / 30)} 个月前`
  return `${(days / 365).toFixed(1)} 年前`
}

/** Unix 秒 → 本地日期字符串（用于日志页） */
export function formatDate(unix: number): string {
  return new Date(unix * 1000).toLocaleString('zh-CN', { hour12: false })
}

/** 距给定 Unix 秒已过去的天数（不足一天记 0） */
export function daysSince(unix: number | null): number {
  if (unix == null) return Number.POSITIVE_INFINITY
  return Math.floor((Date.now() / 1000 - unix) / 86400)
}

/** 占比百分比文本（分母为零返回 '—'） */
export function pct(part: number, total: number): string {
  if (total <= 0) return '—'
  return `${((part / total) * 100).toFixed(1)}%`
}

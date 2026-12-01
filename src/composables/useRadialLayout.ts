import { computed, type Ref } from 'vue'
import type { ExpandMode } from '../types'

export interface RadialPoint {
  angle: number
  x: number
  y: number
}

/**
 * 极坐标 → 屏幕直角坐标（y 轴向下：0° 指向右，90° 指向下）。
 */
export function polar(angleDeg: number, radius: number): { x: number; y: number } {
  const rad = (angleDeg * Math.PI) / 180
  return { x: Math.cos(rad) * radius, y: Math.sin(rad) * radius }
}

/**
 * 单个节点的角度。
 * - 全圆：θᵢ = start + 360·i/N（起始角 -90°，即屏幕正上方）
 * - 半圆 / 扇形：θᵢ = start + (end-start)·(i+0.5)/N（首尾各留半格空白，视觉更稳）
 */
export function ringAngle(
  mode: ExpandMode,
  startDeg: number,
  endDeg: number,
  count: number,
  index: number,
): number {
  if (count <= 0) return startDeg
  if (mode === 'full') return startDeg + (360 * index) / count
  return startDeg + ((endDeg - startDeg) * (index + 0.5)) / count
}

/** 批量计算当前页所有节点相对锚点的偏移 */
export function ringPoints(
  mode: ExpandMode,
  startDeg: number,
  endDeg: number,
  count: number,
  radius: number,
): RadialPoint[] {
  const out: RadialPoint[] = []
  for (let i = 0; i < count; i += 1) {
    const angle = ringAngle(mode, startDeg, endDeg, count, i)
    const { x, y } = polar(angle, radius)
    out.push({ angle, x, y })
  }
  return out
}

export interface RingLayoutOptions {
  mode: Ref<ExpandMode>
  startDeg: Ref<number>
  endDeg: Ref<number>
  maxItems: Ref<number>
  radius: Ref<number>
  total: Ref<number>
  page: Ref<number>
}

/**
 * 圆环布局 + 分页状态。
 * 返回当前页的槽位数、全局偏移量与每个槽位的坐标。
 */
export function useRadialLayout(opt: RingLayoutOptions) {
  const pageSize = computed(() => Math.max(1, Math.floor(opt.maxItems.value)))

  /** 总页数（至少 1 页） */
  const pageCount = computed(() =>
    Math.max(1, Math.ceil(opt.total.value / pageSize.value)),
  )

  /** 当前页在总列表中的起始下标 */
  const offset = computed(() => {
    const safePage = Math.min(Math.max(0, opt.page.value), pageCount.value - 1)
    return safePage * pageSize.value
  })

  /** 当前页真实渲染的节点数（末页可能不满） */
  const slotCount = computed(() =>
    Math.max(0, Math.min(pageSize.value, opt.total.value - offset.value)),
  )

  /** 当前页每个槽位的极坐标偏移 */
  const points = computed<RadialPoint[]>(() =>
    ringPoints(
      opt.mode.value,
      opt.startDeg.value,
      opt.endDeg.value,
      slotCount.value,
      opt.radius.value,
    ),
  )

  return { pageSize, pageCount, offset, slotCount, points }
}

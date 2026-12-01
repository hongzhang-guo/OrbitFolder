<script setup lang="ts">
import { computed, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ICONS } from '../utils/icons'

type OrbMode = 'logo' | 'root' | 'inside'

const props = withDefaults(
  defineProps<{
    left: number
    top: number
    mode: OrbMode
    label?: string
    idle?: boolean
    hidden?: boolean
    draggable?: boolean
    highlight?: boolean
  }>(),
  {
    label: '',
    idle: false,
    hidden: false,
    draggable: true,
    highlight: false,
  },
)

const emit = defineEmits<{
  (e: 'activate'): void
  (e: 'context'): void
  (e: 'dragstart'): void
  (e: 'dragend'): void
}>()

/** 位移阈值：小于 5px 判定为点击，达到即交给系统原生拖拽 */
const DRAG_THRESHOLD = 5

const pressed = ref(false)
const dragging = ref(false)

let startX = 0
let startY = 0
let moved = false
let resetTimer: number | undefined

const style = computed(() => ({
  left: `${props.left}px`,
  top: `${props.top}px`,
}))

const glyph = computed(() => {
  if (props.mode === 'logo') return ICONS.orbit
  if (props.mode === 'root') return ICONS.grid
  return ICONS.back
})

/** 球体只有 48px，中心名最多占 8 个半角单位（4 个汉字或 8 个 ASCII） */
const CJK = /[\u2E80-\u9FFF\uF900-\uFAFF\uFF00-\uFF60\u3000-\u303F]/

const shortLabel = computed(() => {
  const text = props.label ?? ''
  let units = 0
  let out = ''
  for (const ch of text) {
    const w = CJK.test(ch) ? 2 : 1
    if (units + w > 8) return `${out}…`
    units += w
    out += ch
  }
  return out
})

function clearResetTimer() {
  if (resetTimer !== undefined) {
    window.clearTimeout(resetTimer)
    resetTimer = undefined
  }
}

function onPointerDown(event: PointerEvent) {
  if (event.button !== 0 || props.hidden) return
  clearResetTimer()
  pressed.value = true
  dragging.value = false
  moved = false
  startX = event.clientX
  startY = event.clientY
  ;(event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId)
  event.preventDefault()
}

function onPointerMove(event: PointerEvent) {
  if (!pressed.value || dragging.value) return
  const dx = event.clientX - startX
  const dy = event.clientY - startY
  if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return

  moved = true
  if (!props.draggable) return

  // 标记为拖拽后再交给系统：原生拖拽会接管指针事件
  dragging.value = true
  emit('dragstart')
  void getCurrentWindow()
    .startDragging()
    .catch(() => {
      dragging.value = false
      emit('dragend')
    })
  // 系统拖拽结束时通常收不到 pointerup，兜底复位
  clearResetTimer()
  resetTimer = window.setTimeout(() => {
    dragging.value = false
    pressed.value = false
  }, 1200)
}

function onPointerUp() {
  if (!pressed.value) return
  pressed.value = false
  if (dragging.value) {
    dragging.value = false
    emit('dragend')
    return
  }
  if (!moved) emit('activate')
  moved = false
}
</script>

<template>
  <div
    class="orb"
    :class="{
      'is-idle': props.idle && !dragging,
      'is-pressed': pressed,
      'is-dragging': dragging,
      'is-hidden': props.hidden,
      'is-inside': props.mode === 'inside',
      'is-drop': props.highlight,
    }"
    :style="style"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerUp"
    @contextmenu.prevent.stop="emit('context')"
  >
    <div class="orb__halo" aria-hidden="true" />
    <div class="orb__body">
      <template v-if="props.mode === 'inside'">
        <svg
          class="orb__chev"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2.2"
          stroke-linecap="round"
          stroke-linejoin="round"
          v-html="glyph"
        />
        <span class="orb__name">{{ shortLabel }}</span>
      </template>
      <svg
        v-else
        class="orb__glyph"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-linejoin="round"
        v-html="glyph"
      />
    </div>
  </div>
</template>

<style scoped>
.orb {
  position: absolute;
  width: var(--orb-size);
  height: var(--orb-size);
  transform: translate(-50%, -50%);
  border-radius: 50%;
  z-index: 40;
  cursor: grab;
  touch-action: none;
  transition:
    opacity 180ms var(--ease-out),
    transform 260ms var(--spring);
  will-change: transform, opacity;
}

.orb__halo {
  position: absolute;
  inset: -7px;
  border-radius: 50%;
  background: var(--orb-glow);
  pointer-events: none;
  transition:
    transform 260ms var(--spring),
    opacity 260ms var(--ease-out);
}

.orb__body {
  position: relative;
  width: 100%;
  height: 100%;
  border-radius: 50%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1px;
  color: var(--text-primary);
  background: var(--orb-bg);
  border: 1px solid rgba(255, 255, 255, 0.72);
  box-shadow: var(--orb-shadow);
  -webkit-backdrop-filter: blur(18px) saturate(180%);
  backdrop-filter: blur(18px) saturate(180%);
  transition:
    transform 240ms var(--spring),
    box-shadow 240ms var(--ease-out),
    background 240ms var(--ease-out);
}

.orb__glyph {
  width: 24px;
  height: 24px;
  opacity: 0.92;
}

.orb__chev {
  width: 13px;
  height: 13px;
  opacity: 0.75;
  flex: none;
}

.orb__name {
  font-size: 10px;
  line-height: 1.08;
  font-weight: 600;
  letter-spacing: 0;
  max-width: 44px;
  text-align: center;
  color: var(--text-label);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* —— 状态 —— */
.orb.is-idle {
  opacity: 0.48;
}

.orb.is-idle:hover,
.orb:hover {
  opacity: 1;
}

.orb:hover .orb__halo {
  transform: scale(1.05);
}

.orb:hover .orb__body {
  transform: scale(1.05);
}

.orb__body {
  transform: scale(1);
}

.orb.is-pressed .orb__body {
  transform: scale(0.94);
  transition-duration: 90ms;
}

.orb.is-dragging {
  cursor: grabbing;
}

.orb.is-dragging .orb__body {
  transform: scale(1.08);
  box-shadow:
    0 0 0 3px rgba(63, 108, 255, 0.14),
    var(--orb-shadow);
}

.orb.is-dragging .orb__halo {
  transform: scale(1.12);
}

.orb.is-hidden {
  opacity: 0 !important;
  pointer-events: none;
  transition: none;
}

/* 拖入文件夹到悬浮球时的接收反馈 */
.orb.is-drop {
  opacity: 1;
}

.orb.is-drop .orb__body {
  transform: scale(1.12);
  box-shadow:
    0 0 0 3px var(--accent-soft),
    var(--orb-shadow);
}

.orb.is-drop .orb__halo {
  transform: scale(1.16);
}
</style>

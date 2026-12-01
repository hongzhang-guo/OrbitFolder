<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { MenuItemModel } from '../types'
import { ICONS } from '../utils/icons'

const props = defineProps<{
  item: MenuItemModel
  x: number
  y: number
  angle: number
  index: number
  delay: number
  /** in = 绽放，out = 收拢（翻页瞬间） */
  phase: 'in' | 'out'
}>()

const emit = defineEmits<{
  (e: 'select', item: MenuItemModel): void
  (e: 'context', payload: { item: MenuItemModel; x: number; y: number }): void
  (e: 'dragout', item: MenuItemModel): void
}>()

const wrapperStyle = computed(() => ({
  '--dx': `${props.x}px`,
  '--dy': `${props.y}px`,
  '--delay': `${props.delay}ms`,
}))

const glyph = computed(() => ICONS[props.item.icon])

/** 原生图标加载失败（协议不可用 / 无权限）时回退到内置 SVG */
const nativeFailed = ref(false)
watch(
  () => props.item.iconUrl,
  () => {
    nativeFailed.value = false
  },
)
const useNativeIcon = computed(() => Boolean(props.item.iconUrl) && !nativeFailed.value)

/**
 * 圆托的有效宽度只有中间一条弦，按"半角单位"截断才稳：
 * 中日韩字符记 2 个单位、ASCII 记 1 个单位，默认上限 10 个单位。
 */
const CJK = /[\u2E80-\u9FFF\uF900-\uFAFF\uFF00-\uFF60\u3000-\u303F]/

function clampLabel(raw: string, maxUnits = 10): string {
  let units = 0
  let out = ''
  for (const ch of raw) {
    const w = CJK.test(ch) ? 2 : 1
    if (units + w > maxUnits) return `${out}…`
    units += w
    out += ch
  }
  return out
}

/** 标签按显示宽度截断，避免长英文名把圆托撑破 */
const label = computed(() => clampLabel(props.item.label))

/** 节点位于锚点下方时把完整名胶囊放到上方，避免越出窗口 */
const capsuleBelow = computed(() => Math.sin((props.angle * Math.PI) / 180) < 0.25)

function onContext(event: MouseEvent) {
  emit('context', { item: props.item, x: event.clientX, y: event.clientY })
}

/* —— 向外拖拽文件 ——
   只有文件节点可拖出；位移超过阈值才触发，避免与点击 / 右键冲突。
   一旦交给系统 OLE 拖拽，WebView 就收不到 pointerup，所以用 suppressClick
   吞掉拖拽结束后可能补发的那一次 click。 */
const DRAG_OUT_THRESHOLD = 6

let pressX = 0
let pressY = 0
let pressed = false
let dragging = false
let suppressClick = false

function onPointerDown(event: PointerEvent) {
  if (event.button !== 0 || props.item.kind !== 'file') return
  pressed = true
  dragging = false
  pressX = event.clientX
  pressY = event.clientY
}

function onPointerMove(event: PointerEvent) {
  if (!pressed || dragging) return
  if (Math.hypot(event.clientX - pressX, event.clientY - pressY) < DRAG_OUT_THRESHOLD) return
  dragging = true
  suppressClick = true
  emit('dragout', props.item)
}

function endPress() {
  pressed = false
  dragging = false
}

/** 指针移出节点只打断"按下"状态；已交给系统的拖拽不能在这里复位 */
function onPointerLeave() {
  if (!dragging) pressed = false
}

function onSelect() {
  if (suppressClick) {
    suppressClick = false
    return
  }
  emit('select', props.item)
}
</script>

<template>
  <div
    class="node"
    :class="[`is-${props.phase}`, { 'is-action': props.item.kind === 'action' }]"
    :style="wrapperStyle"
    data-node
    draggable="false"
    @click.stop="onSelect"
    @contextmenu.stop.prevent="onContext"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="endPress"
    @pointercancel="endPress"
    @pointerleave="onPointerLeave"
    @dragstart.prevent
  >
    <div class="node__tile">
      <img
        v-if="useNativeIcon"
        class="node__img"
        :src="props.item.iconUrl"
        alt=""
        draggable="false"
        @error="nativeFailed = true"
      />
      <svg
        v-else
        class="node__icon"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-linejoin="round"
        v-html="glyph"
      />
      <span class="node__label">{{ label }}</span>
    </div>
    <div class="node__capsule" :class="{ 'is-below': capsuleBelow }">
      {{ props.item.label }}
    </div>
  </div>
</template>

<style scoped>
.node {
  position: absolute;
  left: 0;
  top: 0;
  width: var(--node-size);
  height: var(--node-size);
  transform: translate(-50%, -50%) translate(var(--dx), var(--dy));
  z-index: 20;
}

.node__tile {
  position: relative;
  width: 100%;
  height: 100%;
  border-radius: 50%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  color: var(--text-primary);
  background: var(--glass-bg);
  border: 1px solid var(--glass-border);
  box-shadow: var(--glass-shadow);
  -webkit-backdrop-filter: blur(20px) saturate(180%);
  backdrop-filter: blur(20px) saturate(180%);
  cursor: pointer;
  transform-origin: center;
  will-change: transform, opacity;
  transition:
    transform 220ms var(--spring),
    box-shadow 220ms var(--ease-out),
    background 220ms var(--ease-out),
    opacity 180ms var(--ease-out);
}

.node__icon {
  width: var(--node-icon);
  height: var(--node-icon);
  opacity: 0.92;
  flex: none;
}

.node__img {
  width: var(--node-icon);
  height: var(--node-icon);
  object-fit: contain;
  flex: none;
  image-rendering: -webkit-optimize-contrast;
  pointer-events: none;
}

.node__label {
  font-size: 10.5px;
  font-weight: 600;
  line-height: 1.15;
  letter-spacing: 0;
  max-width: 58px;
  padding: 0 2px;
  text-align: center;
  color: var(--text-label);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* —— 阶梯绽放 / 收拢 —— */
.node.is-in .node__tile {
  animation: tile-bloom 420ms var(--spring) both;
  animation-delay: var(--delay);
}

.node.is-out .node__tile {
  transform: scale(0.55);
  opacity: 0;
  transition:
    transform 130ms var(--ease-out),
    opacity 120ms var(--ease-out);
  transition-delay: var(--delay);
}

@keyframes tile-bloom {
  0% {
    transform: scale(0.35);
    opacity: 0;
  }
  60% {
    opacity: 1;
  }
  100% {
    transform: scale(1);
    opacity: 1;
  }
}

/* —— 悬停 —— */
.node:hover {
  z-index: 30;
}

.node:hover .node__tile {
  transform: scale(1.12);
  box-shadow: var(--glass-shadow-hover);
  background: var(--glass-bg-hover);
}

.node:hover .node__capsule {
  opacity: 1;
  transform: translate(-50%, 0) scale(1);
}

.node:active .node__tile {
  transform: scale(1.02);
  transition-duration: 90ms;
}

/* —— 完整名胶囊 —— */
.node__capsule {
  position: absolute;
  left: 50%;
  bottom: calc(100% + 8px);
  transform: translate(-50%, 4px) scale(0.94);
  max-width: 210px;
  padding: 6px 11px;
  border-radius: 999px;
  font-size: 11.5px;
  font-weight: 600;
  line-height: 1;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--text-label);
  background: var(--pill-bg);
  border: 1px solid var(--pill-border);
  box-shadow: var(--pill-shadow);
  opacity: 0;
  pointer-events: none;
  transition:
    opacity 160ms var(--ease-out),
    transform 200ms var(--spring);
  z-index: 3;
}

.node__capsule.is-below {
  bottom: auto;
  top: calc(100% + 8px);
  transform: translate(-50%, -4px) scale(0.94);
}

.node:hover .node__capsule.is-below {
  transform: translate(-50%, 0) scale(1);
}

/* —— 特殊动作节点（添加目录） —— */
.node.is-action .node__tile {
  color: var(--accent);
  background: var(--glass-bg);
  border-style: dashed;
  border-color: var(--accent-soft);
}

.node.is-action .node__label {
  color: var(--accent);
}
</style>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import RadialNode from './RadialNode.vue'
import { polar, useRadialLayout } from '../composables/useRadialLayout'
import type { ExpandMode, MenuItemModel } from '../types'

const props = defineProps<{
  items: MenuItemModel[]
  anchorX: number
  anchorY: number
  mode: ExpandMode
  startDeg: number
  endDeg: number
  maxItems: number
  radius: number
  loading: boolean
  hint: string
  closing: boolean
}>()

const emit = defineEmits<{
  (e: 'select', item: MenuItemModel): void
  (e: 'context', payload: { item: MenuItemModel; x: number; y: number }): void
  (e: 'dragout', item: MenuItemModel): void
  (e: 'close'): void
}>()

const page = ref(0)
/** 翻页瞬间的收拢相位，与父级收起动画互不干扰 */
const localPhase = ref<'in' | 'out'>('in')
const phase = computed<'in' | 'out'>(() => (props.closing ? 'out' : localPhase.value))

const total = computed(() => props.items.length)
const modeRef = computed(() => props.mode)
const startRef = computed(() => props.startDeg)
const endRef = computed(() => props.endDeg)
const maxRef = computed(() => props.maxItems)
const radiusRef = computed(() => props.radius)
const pageRef = computed(() => page.value)

const { pageCount, offset, slotCount, points } = useRadialLayout({
  mode: modeRef,
  startDeg: startRef,
  endDeg: endRef,
  maxItems: maxRef,
  radius: radiusRef,
  total,
  page: pageRef,
})

const visibleItems = computed(() =>
  props.items.slice(offset.value, offset.value + slotCount.value),
)

/** 提示胶囊以锚点为中心，但必须整体留在 460 画布内 */
const hintLeft = computed(() => {
  const half = 152
  return Math.min(Math.max(props.anchorX, half + 8), 460 - half - 8)
})

/** 弧形页码指示点：贴在圆环外侧 */
const dotPoints = computed(() => {
  const count = pageCount.value
  if (count <= 1) return []
  const base = props.mode === 'full' ? 90 : (props.startDeg + props.endDeg) / 2
  const dotRadius = props.radius + 46
  const step = 9
  const first = base - ((count - 1) * step) / 2
  return Array.from({ length: count }, (_, i) => polar(first + i * step, dotRadius))
})

// —— 滚轮翻页 ——
let wheelLocked = false

function wait(ms: number) {
  return new Promise<void>((resolve) => window.setTimeout(resolve, ms))
}

async function flip(next: number) {
  if (wheelLocked) return
  wheelLocked = true
  localPhase.value = 'out'
  await wait(140)
  page.value = next
  await nextTick()
  localPhase.value = 'in'
  await wait(320)
  wheelLocked = false
}

function onWheel(event: WheelEvent) {
  if (pageCount.value <= 1) return
  event.preventDefault()
  if (wheelLocked) return
  const dir = event.deltaY > 0 ? 1 : -1
  const next = page.value + dir
  if (next < 0 || next >= pageCount.value) return
  void flip(next)
}

// 切换目录后回到第一页，并让新一圈节点重新绽放
watch(
  () => props.items,
  () => {
    page.value = 0
    localPhase.value = 'in'
  },
)

watch(pageCount, (count) => {
  if (page.value > count - 1) page.value = Math.max(0, count - 1)
})

onMounted(() => {
  window.addEventListener('wheel', onWheel, { passive: false })
})

onBeforeUnmount(() => {
  window.removeEventListener('wheel', onWheel)
})
</script>

<template>
  <div
    class="menu"
    :class="{ 'is-closing': props.closing }"
    @pointerdown.self="emit('close')"
    @contextmenu.self.prevent="emit('close')"
  >
    <div class="ring" :style="{ left: `${props.anchorX}px`, top: `${props.anchorY}px` }">
      <RadialNode
        v-for="(item, index) in visibleItems"
        :key="item.id"
        :item="item"
        :x="points[index]?.x ?? 0"
        :y="points[index]?.y ?? 0"
        :angle="points[index]?.angle ?? 0"
        :index="index"
        :delay="index * 18"
        :phase="phase"
        @select="emit('select', $event)"
        @context="emit('context', $event)"
        @dragout="emit('dragout', $event)"
      />

      <div v-if="pageCount > 1" class="pager">
        <span
          v-for="(dot, i) in dotPoints"
          :key="i"
          class="pager__dot"
          :class="{ 'is-active': i === page }"
          :style="{ transform: `translate(-50%, -50%) translate(${dot.x}px, ${dot.y}px)` }"
        />
      </div>
    </div>

    <div
      v-if="props.loading"
      class="spinner"
      :style="{ left: `${props.anchorX}px`, top: `${props.anchorY}px` }"
    >
      <span class="spinner__arc" />
    </div>

    <div
      v-else-if="props.hint"
      class="hint"
      :style="{ left: `${hintLeft}px`, top: `${props.anchorY + 46}px` }"
    >
      {{ props.hint }}
    </div>
  </div>
</template>

<style scoped>
.menu {
  position: absolute;
  inset: 0;
  z-index: 10;
  transition: opacity 200ms var(--ease-out);
}

.ring {
  position: absolute;
  width: 0;
  height: 0;
}

/* —— 加载指示 —— */
.spinner {
  position: absolute;
  width: 58px;
  height: 58px;
  transform: translate(-50%, -50%);
  pointer-events: none;
}

.spinner__arc {
  display: block;
  width: 100%;
  height: 100%;
  border-radius: 50%;
  border: 2px solid var(--accent-soft);
  border-top-color: var(--accent);
  animation: spin 760ms linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

/* —— 空目录 / 错误提示 —— */
.hint {
  position: absolute;
  transform: translate(-50%, 0);
  padding: 7px 14px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
  line-height: 1.25;
  max-width: 300px;
  text-align: center;
  color: var(--text-label);
  background: var(--pill-bg);
  border: 1px solid var(--pill-border);
  box-shadow: var(--pill-shadow);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  pointer-events: none;
  animation: hint-in 240ms var(--spring) both;
}

@keyframes hint-in {
  from {
    opacity: 0;
    transform: translate(-50%, -6px);
  }
  to {
    opacity: 1;
    transform: translate(-50%, 0);
  }
}

/* —— 弧形页码点 —— */
.pager__dot {
  position: absolute;
  left: 0;
  top: 0;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--text-tertiary);
  opacity: 0.42;
  pointer-events: none;
  transition:
    opacity 200ms var(--ease-out),
    background 200ms var(--ease-out),
    width 200ms var(--spring),
    height 200ms var(--spring);
}

.pager__dot.is-active {
  width: 5px;
  height: 5px;
  background: var(--accent);
  opacity: 1;
}
</style>

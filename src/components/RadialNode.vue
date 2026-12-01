<script setup lang="ts">
import { computed } from 'vue'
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
}>()

const wrapperStyle = computed(() => ({
  '--dx': `${props.x}px`,
  '--dy': `${props.y}px`,
  '--delay': `${props.delay}ms`,
}))

const glyph = computed(() => ICONS[props.item.icon])

/** 最多 6~8 个字符，超出截断 */
const label = computed(() => {
  const raw = props.item.label
  return raw.length > 7 ? `${raw.slice(0, 7)}…` : raw
})

/** 节点位于锚点下方时把完整名胶囊放到上方，避免越出窗口 */
const capsuleBelow = computed(() => Math.sin((props.angle * Math.PI) / 180) < 0.25)

function onContext(event: MouseEvent) {
  emit('context', { item: props.item, x: event.clientX, y: event.clientY })
}
</script>

<template>
  <div
    class="node"
    :class="[`is-${props.phase}`, { 'is-action': props.item.kind === 'action' }]"
    :style="wrapperStyle"
    data-node
    @click.stop="emit('select', props.item)"
    @contextmenu.stop.prevent="onContext"
  >
    <div class="node__tile">
      <svg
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
  gap: 2px;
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
  opacity: 0.9;
  flex: none;
}

.node__label {
  font-size: 9.5px;
  font-weight: 500;
  line-height: 1.1;
  max-width: 54px;
  padding: 0 4px;
  text-align: center;
  color: var(--text-secondary);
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
  max-width: 190px;
  padding: 5px 10px;
  border-radius: 999px;
  font-size: 10.5px;
  font-weight: 500;
  line-height: 1;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--text-primary);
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

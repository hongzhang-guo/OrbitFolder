<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted } from 'vue'
import type { PillAction, PillActionId } from '../types'

const props = defineProps<{
  x: number
  y: number
  title: string
  actions: PillAction[]
}>()

const emit = defineEmits<{
  (e: 'select', id: PillActionId): void
  (e: 'close'): void
}>()

const WIDTH = 172
const ROW = 32
const PAD = 12

/** 贴近窗口边缘时向内钳制，保证胶囊完整可见 */
const style = computed(() => {
  const height = props.actions.length * ROW + PAD
  const left = Math.max(6, Math.min(props.x + 6, window.innerWidth - WIDTH - 6))
  const top = Math.max(6, Math.min(props.y + 6, window.innerHeight - height - 6))
  return { left: `${left}px`, top: `${top}px`, width: `${WIDTH}px` }
})

function onWindowPointerDown(event: PointerEvent) {
  const el = event.target as HTMLElement | null
  if (el?.closest('.pill')) return
  emit('close')
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') emit('close')
}

let timer: number | undefined

onMounted(() => {
  timer = window.setTimeout(() => {
    window.addEventListener('pointerdown', onWindowPointerDown, true)
  }, 0)
  window.addEventListener('keydown', onKeydown)
})

onBeforeUnmount(() => {
  if (timer !== undefined) window.clearTimeout(timer)
  window.removeEventListener('pointerdown', onWindowPointerDown, true)
  window.removeEventListener('keydown', onKeydown)
})
</script>

<template>
  <div class="pill" :style="style" @contextmenu.prevent>
    <div class="pill__title">{{ props.title }}</div>
    <div class="pill__rows">
      <button
        v-for="action in props.actions"
        :key="action.id"
        class="pill__row"
        :class="{ 'is-danger': action.danger }"
        type="button"
        @click.stop="emit('select', action.id)"
      >
        {{ action.label }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.pill {
  position: absolute;
  z-index: 60;
  padding: 6px;
  border-radius: 14px;
  background: var(--pill-bg);
  border: 1px solid var(--pill-border);
  box-shadow: var(--pill-shadow);
  -webkit-backdrop-filter: blur(22px) saturate(180%);
  backdrop-filter: blur(22px) saturate(180%);
  animation: pill-in 180ms var(--spring) both;
  transform-origin: top left;
}

.pill__title {
  padding: 4px 9px 6px;
  font-size: 10.5px;
  font-weight: 600;
  letter-spacing: 0.03em;
  color: var(--text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.pill__rows {
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.pill__row {
  height: 30px;
  padding: 0 10px;
  border-radius: 8px;
  text-align: left;
  font-size: 12.5px;
  font-weight: 500;
  color: var(--text-label);
  transition: background 120ms var(--ease-out);
}

.pill__row:hover {
  background: var(--accent-soft);
}

.pill__row.is-danger {
  color: var(--danger);
}

.pill__row.is-danger:hover {
  background: var(--danger-soft);
}

@keyframes pill-in {
  from {
    opacity: 0;
    transform: scale(0.92) translateY(-2px);
  }
  to {
    opacity: 1;
    transform: scale(1) translateY(0);
  }
}
</style>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { open as openDialog } from '@tauri-apps/plugin-dialog'

import FloatingOrb from './components/FloatingOrb.vue'
import RadialMenu from './components/RadialMenu.vue'
import ContextPill from './components/ContextPill.vue'
import { useDirectoryNav } from './composables/useDirectoryNav'
import { iconFor } from './utils/icons'
import type {
  AppConfig,
  DockState,
  ExpandLayoutMeta,
  ExpandMode,
  MenuItemModel,
  PillAction,
  PillActionId,
} from './types'

/* ────────────────────────────── 常量 ────────────────────────────── */

/** 收起态窗口 64x64 → 球心在 (32, 32) */
const COLLAPSED_CENTER = 32
/** 收拢动画时长，必须与 CSS --dur-collapse 对齐 */
const COLLAPSE_ANIM_MS = 220
/** 展开后的失焦保护窗口 */
const BLUR_GUARD_MS = 250

const ADD_ACTION: MenuItemModel = {
  id: '__add__',
  kind: 'action',
  label: '添加目录',
  path: '',
  isDir: false,
  ext: '',
  icon: 'plus',
}

/* ────────────────────────────── 状态 ────────────────────────────── */

type Phase = 'collapsed' | 'expanded'

const phase = ref<Phase>('collapsed')
const meta = shallowRef<ExpandLayoutMeta | null>(null)
const resizing = ref(false)
const collapsing = ref(false)
const idle = ref(false)
const dragHover = ref(false)

const toast = ref('')
const pill = shallowRef<{ x: number; y: number; title: string; actions: PillAction[]; item: MenuItemModel } | null>(null)

function emptyConfig(): AppConfig {
  return {
    orb: { x: 0, y: 0, auto_dock_edge: true, idle_opacity: 0.48 },
    layout: { radius: 150, show_hidden_files: false },
    pinned_dirs: [],
  }
}

const config = ref<AppConfig>(emptyConfig())
const pinnedDirs = computed(() => config.value.pinned_dirs)
const showHidden = computed(() => config.value.layout.show_hidden_files)
const radius = computed(() => config.value.layout.radius || 150)

const nav = useDirectoryNav(pinnedDirs, showHidden)
const { entries, loading, error, current: currentLevel, refreshRoot, enter, back, resetToRoot, invalidate } = nav

/* ────────────────────────────── 派生 ────────────────────────────── */

const sector = computed(() => {
  const m = meta.value
  return {
    mode: (m?.mode ?? 'full') as ExpandMode,
    start_deg: m?.start_deg ?? -90,
    end_deg: m?.end_deg ?? 270,
    max_items: m?.max_items ?? 8,
  }
})

const anchorX = computed(() =>
  phase.value === 'expanded' && meta.value ? meta.value.anchor_x : COLLAPSED_CENTER,
)
const anchorY = computed(() =>
  phase.value === 'expanded' && meta.value ? meta.value.anchor_y : COLLAPSED_CENTER,
)

const orbMode = computed<'logo' | 'root' | 'inside'>(() => {
  if (phase.value === 'collapsed') return 'logo'
  return currentLevel.value.isRoot ? 'root' : 'inside'
})

/** 根环 = 收藏目录 + 末尾的「+ 添加目录」 */
const menuItems = computed<MenuItemModel[]>(() => {
  const list: MenuItemModel[] = entries.value.map((entry, index) => ({
    id: `${entry.path}#${index}`,
    kind: entry.is_dir ? 'dir' : 'file',
    label: entry.name,
    path: entry.path,
    isDir: entry.is_dir,
    ext: entry.ext,
    icon: iconFor(entry.ext, entry.is_dir),
    // 文件走系统原生图标；文件夹保留统一风格的 SVG，避免整圈五颜六色
    iconUrl: entry.is_dir ? undefined : sysiconUrl(entry.path),
  }))
  if (currentLevel.value.isRoot) list.push(ADD_ACTION)
  return list
})

/**
 * sysicon 协议地址：Windows 下 Tauri 把自定义 scheme 映射成
 * `http://<scheme>.localhost`，取不到时返回 404，前端自动回退 SVG。
 */
function sysiconUrl(path: string) {
  return `http://sysicon.localhost/?path=${encodeURIComponent(path)}`
}

const hint = computed(() => {
  if (loading.value) return ''
  if (error.value) return error.value
  if (currentLevel.value.isRoot) {
    return entries.value.length === 0 ? '还没有收藏目录，点「+」添加一个' : ''
  }
  return entries.value.length === 0 ? '这个文件夹是空的' : ''
})

/* ────────────────────────────── 工具 ────────────────────────────── */

function wait(ms: number) {
  return new Promise<void>((resolve) => window.setTimeout(resolve, ms))
}

function errText(err: unknown): string {
  if (typeof err === 'string') return err
  if (err instanceof Error) return err.message
  return String(err)
}

let toastTimer: number | undefined
function pushToast(text: string) {
  toast.value = text
  if (toastTimer !== undefined) window.clearTimeout(toastTimer)
  toastTimer = window.setTimeout(() => {
    toast.value = ''
  }, 2200)
}

/* ────────────────────────────── 空闲休眠 ────────────────────────────── */

let idleTimer: number | undefined
let lastBump = 0

function bumpActivity() {
  const now = Date.now()
  if (now - lastBump < 120) return
  lastBump = now
  if (idle.value) idle.value = false
  if (idleTimer !== undefined) window.clearTimeout(idleTimer)
  idleTimer = window.setTimeout(() => {
    if (phase.value === 'collapsed') idle.value = true
  }, 3000)
}

/* ────────────────────────────── 展开 / 收起 ────────────────────────────── */

let blurGuardUntil = 0
let transitioning = false

async function expand() {
  if (phase.value === 'expanded' || transitioning) return
  transitioning = true
  // 窗口重排的瞬间隐藏球体，避免它在旧坐标系里闪一帧
  resizing.value = true
  try {
    // 窗口在保持球心不动的前提下扩容，并回传真实锚点与扇区
    const layout = await invoke<ExpandLayoutMeta>('expand_orb_window')
    meta.value = layout
    // 相位与可见性在同一次渲染里落地：球体直接出现在锚点上，零位移
    phase.value = 'expanded'
    resizing.value = false
    blurGuardUntil = Date.now() + BLUR_GUARD_MS
    bumpActivity()
  } catch (err) {
    resizing.value = false
    pushToast(`展开失败：${errText(err)}`)
  } finally {
    transitioning = false
  }
}

async function collapse() {
  if (phase.value === 'collapsed' || collapsing.value) return
  collapsing.value = true
  pill.value = null
  // 先让圆环与球体收拢，再缩窗口，避免瞬间"空窗"
  await wait(COLLAPSE_ANIM_MS)
  resizing.value = true
  try {
    await invoke('collapse_orb_window')
    phase.value = 'collapsed'
    meta.value = null
    resizing.value = false
  } catch (err) {
    resizing.value = false
    pushToast(`收起失败：${errText(err)}`)
  } finally {
    collapsing.value = false
    bumpActivity()
  }
}

function onOrbActivate() {
  if (phase.value === 'collapsed') {
    void expand()
    return
  }
  void goBack()
}

/** 全局快捷键 / 托盘「呼出」：已展开则收起，未展开则就地展开 */
function onSummon() {
  bumpActivity()
  if (phase.value === 'expanded') {
    void collapse()
    return
  }
  void expand()
}

async function goBack() {
  const popped = await back()
  if (!popped) await collapse()
}

function onOrbContext() {
  if (phase.value === 'expanded') void collapse()
}

/* ────────────────────────────── 收藏管理 ────────────────────────────── */

let dialogOpen = false

async function pickFolders() {
  if (dialogOpen) return
  dialogOpen = true
  try {
    const picked = await openDialog({
      directory: true,
      multiple: true,
      title: '选择要收藏的文件夹',
    })
    if (!picked) return
    const paths = Array.isArray(picked) ? picked : [picked]
    await pinPaths(paths)
  } catch (err) {
    pushToast(`选择目录失败：${errText(err)}`)
  } finally {
    dialogOpen = false
    blurGuardUntil = Date.now() + 400
    bumpActivity()
  }
}

async function pinPaths(paths: string[]) {
  if (!paths.length) return
  try {
    const next = await invoke<AppConfig>('add_pinned_dirs', { paths })
    config.value = next
    invalidate()
    if (currentLevel.value.isRoot) refreshRoot()
    pushToast(paths.length > 1 ? `已加入 ${paths.length} 个目录` : '已加入收藏')
  } catch (err) {
    pushToast(`加入收藏失败：${errText(err)}`)
  }
}

async function unpin(path: string) {
  const next: AppConfig = {
    ...config.value,
    pinned_dirs: config.value.pinned_dirs.filter((dir) => dir.path !== path),
  }
  try {
    await invoke('save_config', { config: next })
    config.value = next
    invalidate()
    if (currentLevel.value.path === path) resetToRoot()
    else if (currentLevel.value.isRoot) refreshRoot()
    pushToast('已移出收藏')
  } catch (err) {
    pushToast(`移出收藏失败：${errText(err)}`)
  }
}

/* ────────────────────────────── 节点交互 ────────────────────────────── */

async function onSelect(item: MenuItemModel) {
  if (item.kind === 'action') {
    await pickFolders()
    return
  }
  if (item.isDir) {
    await enter({
      name: item.label,
      path: item.path,
      is_dir: true,
      ext: '',
      size: 0,
      modified: 0,
    })
    return
  }
  try {
    await invoke('open_path', { path: item.path })
  } catch (err) {
    pushToast(errText(err))
  }
}

/** 把文件节点拖出到资源管理器 / 其他程序（原生 OLE 拖拽） */
async function onNodeDragOut(item: MenuItemModel) {
  if (item.kind !== 'file') return
  try {
    await invoke('start_file_drag', { paths: [item.path] })
  } catch (err) {
    pushToast(`拖出失败：${errText(err)}`)
  }
}

function onNodeContext(payload: { item: MenuItemModel; x: number; y: number }) {
  const { item } = payload
  const actions: PillAction[] = []
  if (item.kind === 'dir') {
    actions.push({ id: 'open', label: '打开文件夹' })
    actions.push({ id: 'reveal', label: '在资源管理器中定位' })
    actions.push({ id: 'copy-path', label: '复制路径' })
    if (currentLevel.value.isRoot) {
      actions.push({ id: 'unpin', label: '移出收藏', danger: true })
    }
  } else if (item.kind === 'file') {
    actions.push({ id: 'open', label: '打开' })
    actions.push({ id: 'reveal', label: '在资源管理器中定位' })
    actions.push({ id: 'copy-path', label: '复制路径' })
  }
  if (!actions.length) return
  pill.value = { x: payload.x, y: payload.y, title: item.label, actions, item }
}

function closePill() {
  pill.value = null
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    return true
  } catch {
    // 剪贴板 API 不可用时退回旧方案
    const area = document.createElement('textarea')
    area.value = text
    area.style.position = 'fixed'
    area.style.opacity = '0'
    document.body.appendChild(area)
    area.select()
    const ok = document.execCommand('copy')
    document.body.removeChild(area)
    return ok
  }
}

async function onPillSelect(id: PillActionId) {
  const ctx = pill.value
  pill.value = null
  if (!ctx) return
  const { item } = ctx
  try {
    if (id === 'open') await invoke('open_path', { path: item.path })
    else if (id === 'reveal') await invoke('reveal_in_explorer', { path: item.path })
    else if (id === 'copy-path') {
      const ok = await copyText(item.path)
      pushToast(ok ? '路径已复制' : '复制失败，请手动选取')
    } else if (id === 'unpin') await unpin(item.path)
  } catch (err) {
    pushToast(errText(err))
  }
}

/* ────────────────────────────── 系统事件 ────────────────────────────── */

const unlisteners: UnlistenFn[] = []
let dockTimer: number | undefined

function scheduleDock() {
  if (dockTimer !== undefined) window.clearTimeout(dockTimer)
  dockTimer = window.setTimeout(() => {
    if (phase.value !== 'collapsed' || resizing.value) return
    void invoke<DockState>('dock_orb_if_needed')
      .then((state) => {
        config.value = {
          ...config.value,
          orb: { ...config.value.orb, x: state.x, y: state.y },
        }
      })
      .catch(() => {
        /* 吸附失败不影响使用 */
      })
  }, 250)
}

function onBlur() {
  if (Date.now() < blurGuardUntil) return
  if (dialogOpen) return
  if (pill.value) {
    pill.value = null
    return
  }
  if (phase.value === 'expanded') void collapse()
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && phase.value === 'expanded') void collapse()
}

async function onDragDrop(payload: { paths?: string[] }) {
  dragHover.value = false
  const paths = payload?.paths ?? []
  if (!paths.length) return
  await pinPaths(paths)
  blurGuardUntil = Date.now() + 400
}

onMounted(async () => {
  try {
    const loaded = await invoke<AppConfig>('get_config')
    config.value = { ...emptyConfig(), ...loaded }
  } catch (err) {
    pushToast(`读取配置失败：${errText(err)}`)
  }
  refreshRoot()
  bumpActivity()

  try {
    unlisteners.push(await listen('orb-blur', onBlur))
    unlisteners.push(await listen('tray-add-folder', () => void pickFolders()))
    unlisteners.push(await listen('orb-reset', () => bumpActivity()))
    unlisteners.push(await listen('orb-summon', () => onSummon()))
    unlisteners.push(
      await listen<{ paths?: string[] }>('tauri://drag-drop', (event) => void onDragDrop(event.payload)),
    )
    unlisteners.push(await listen('tauri://drag-enter', () => { dragHover.value = true }))
    unlisteners.push(await listen('tauri://drag-leave', () => { dragHover.value = false }))
    const window_ = getCurrentWindow()
    unlisteners.push(await window_.onMoved(() => scheduleDock()))
  } catch (err) {
    pushToast(`事件监听失败：${errText(err)}`)
  }

  window.addEventListener('keydown', onKeydown)
})

onBeforeUnmount(() => {
  unlisteners.forEach((off) => off())
  unlisteners.length = 0
  window.removeEventListener('keydown', onKeydown)
  if (idleTimer !== undefined) window.clearTimeout(idleTimer)
  if (toastTimer !== undefined) window.clearTimeout(toastTimer)
  if (dockTimer !== undefined) window.clearTimeout(dockTimer)
})
</script>

<template>
  <div class="stage" @pointermove="bumpActivity" @pointerdown="bumpActivity">
    <RadialMenu
      v-if="phase === 'expanded'"
      :items="menuItems"
      :anchor-x="anchorX"
      :anchor-y="anchorY"
      :mode="sector.mode"
      :start-deg="sector.start_deg"
      :end-deg="sector.end_deg"
      :max-items="sector.max_items"
      :radius="radius"
      :loading="loading"
      :hint="hint"
      :closing="collapsing"
      @select="onSelect"
      @context="onNodeContext"
      @dragout="onNodeDragOut"
      @close="collapse"
    />

    <FloatingOrb
      :left="anchorX"
      :top="anchorY"
      :mode="orbMode"
      :label="currentLevel.name"
      :idle="idle"
      :hidden="resizing"
      :draggable="phase === 'collapsed'"
      :highlight="dragHover"
      @activate="onOrbActivate"
      @context="onOrbContext"
    />

    <ContextPill
      v-if="pill"
      :x="pill.x"
      :y="pill.y"
      :title="pill.title"
      :actions="pill.actions"
      @select="onPillSelect"
      @close="closePill"
    />

    <Transition name="toast">
      <div v-if="toast" class="toast">{{ toast }}</div>
    </Transition>
  </div>
</template>

<style scoped>
.stage {
  position: fixed;
  inset: 0;
  overflow: hidden;
  background: transparent;
}

.toast {
  position: absolute;
  left: 50%;
  bottom: 10px;
  transform: translateX(-50%);
  max-width: 92%;
  padding: 7px 14px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
  line-height: 1.3;
  color: var(--text-label);
  background: var(--pill-bg);
  border: 1px solid var(--pill-border);
  box-shadow: var(--pill-shadow);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  z-index: 80;
  pointer-events: none;
}

.toast-enter-active,
.toast-leave-active {
  transition:
    opacity 180ms var(--ease-out),
    transform 240ms var(--spring);
}

.toast-enter-from,
.toast-leave-to {
  opacity: 0;
  transform: translateX(-50%) translateY(6px) scale(0.96);
}
</style>

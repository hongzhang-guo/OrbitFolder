import { computed, ref, shallowRef, type Ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { FileEntry, PinnedDir } from '../types'

export interface NavLevel {
  name: string
  path: string | null
  isRoot: boolean
}

/**
 * 目录导航栈：根环（收藏）→ 逐级下钻，退栈时优先命中缓存，
 * 避免来回切换时反复扫盘。
 */
export function useDirectoryNav(
  pinnedDirs: Ref<PinnedDir[]>,
  showHidden: Ref<boolean>,
) {
  const stack = shallowRef<NavLevel[]>([{ name: '收藏', path: null, isRoot: true }])
  const entries = shallowRef<FileEntry[]>([])
  const loading = ref(false)
  const error = ref('')

  const cache = new Map<string, FileEntry[]>()

  const current = computed(() => stack.value[stack.value.length - 1])
  const canGoBack = computed(() => stack.value.length > 1)
  const depth = computed(() => stack.value.length - 1)

  /** 根环内容直接由收藏列表派生，不落盘读取 */
  function pinnedEntries(): FileEntry[] {
    return pinnedDirs.value.map((dir) => ({
      name: dir.name,
      path: dir.path,
      is_dir: true,
      ext: '',
      size: 0,
      modified: 0,
    }))
  }

  function refreshRoot() {
    entries.value = pinnedEntries()
    error.value = ''
  }

  async function load(path: string, force = false) {
    if (!force && cache.has(path)) {
      entries.value = cache.get(path) as FileEntry[]
      return
    }
    loading.value = true
    error.value = ''
    try {
      const list = await invoke<FileEntry[]>('list_directory', {
        path,
        showHidden: showHidden.value,
      })
      cache.set(path, list)
      entries.value = list
    } catch (err) {
      error.value = typeof err === 'string' ? err : String(err)
      entries.value = []
    } finally {
      loading.value = false
    }
  }

  /** 进入子目录：压栈后加载 */
  async function enter(entry: FileEntry) {
    if (!entry.is_dir) return
    stack.value = [...stack.value, { name: entry.name, path: entry.path, isRoot: false }]
    // 先清空，避免深一层时闪现上一级的节点
    if (!cache.has(entry.path)) entries.value = []
    await load(entry.path)
  }

  /** 退栈：返回是否真的退了一层（false 表示已在根环） */
  async function back(): Promise<boolean> {
    if (!canGoBack.value) return false
    stack.value = stack.value.slice(0, -1)
    const level = current.value
    if (level.isRoot || !level.path) refreshRoot()
    else await load(level.path)
    return true
  }

  /** 回到根环并丢弃旧栈 */
  function resetToRoot() {
    stack.value = stack.value.slice(0, 1)
    refreshRoot()
  }

  /** 收藏变更 / 目录内容变化后失效缓存 */
  function invalidate(path?: string) {
    if (path) cache.delete(path)
    else cache.clear()
  }

  return {
    stack,
    entries,
    loading,
    error,
    current,
    canGoBack,
    depth,
    refreshRoot,
    load,
    enter,
    back,
    resetToRoot,
    invalidate,
  }
}

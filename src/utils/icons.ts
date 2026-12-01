import type { IconKey } from '../types'

/**
 * Phase 1 图标系统：一套风格统一的内联 SVG（24 网格、1.6 描边、圆头圆角）。
 * 图形极度克制，只保留结构性的关键线条，保证在 62px 圆托里清晰可辨。
 */
export const ICONS: Record<IconKey, string> = {
  orbit: `
    <circle cx="12" cy="12" r="3.1" />
    <ellipse cx="12" cy="12" rx="8.9" ry="4.4" transform="rotate(-28 12 12)" />
    <circle cx="17.7" cy="6.9" r="1.5" fill="currentColor" stroke="none" />
  `,
  folder: `
    <path d="M3.2 8.4a2 2 0 0 1 2-2h3.1c.54 0 1.05.21 1.43.59l.98.98c.38.38.89.59 1.43.59h5.66a2 2 0 0 1 2 2v6.3a2 2 0 0 1-2 2H5.2a2 2 0 0 1-2-2V8.4Z" />
  `,
  code: `
    <path d="M9.4 8.4 5.6 12l3.8 3.6" />
    <path d="M14.6 8.4 18.4 12l-3.8 3.6" />
  `,
  pdf: `
    <path d="M7.2 3.6h6.1L17.6 8v12.4H7.2z" />
    <path d="M13.2 3.7V8h4.3" />
    <path d="M9.9 12.2h4.6M9.9 15.4h3" />
  `,
  word: `
    <path d="M7.2 3.6h6.1L17.6 8v12.4H7.2z" />
    <path d="M13.2 3.7V8h4.3" />
    <path d="m9.6 12.2 1 4.4 1.4-3 1.4 3 1-4.4" />
  `,
  excel: `
    <path d="M7.2 3.6h6.1L17.6 8v12.4H7.2z" />
    <path d="M13.2 3.7V8h4.3" />
    <path d="m10 12.4 3.4 4.2M13.4 12.4 10 16.6" />
  `,
  ppt: `
    <path d="M7.2 3.6h6.1L17.6 8v12.4H7.2z" />
    <path d="M13.2 3.7V8h4.3" />
    <path d="M10 16.4v-4.2h1.9a1.3 1.3 0 0 1 0 2.6H10" />
  `,
  image: `
    <rect x="3.6" y="5.4" width="16.8" height="13.2" rx="2.6" />
    <circle cx="8.5" cy="10" r="1.35" />
    <path d="m4.6 17.4 4.4-4.4 2.9 2.9 2.5-2.5 4.4 4.1" />
  `,
  video: `
    <rect x="3.4" y="6.6" width="12.2" height="10.8" rx="2.6" />
    <path d="m15.9 10.8 4.5-2.5v7.4l-4.5-2.5" />
  `,
  audio: `
    <path d="M10.6 17.4V7.6l7.6-1.5v9.6" />
    <circle cx="8.3" cy="17.6" r="2.3" />
    <circle cx="15.9" cy="16.1" r="2.3" />
  `,
  archive: `
    <rect x="3.8" y="7.9" width="16.4" height="11.2" rx="2.2" />
    <path d="M3.8 7.9 5.7 4.9h12.6l1.9 3" />
    <path d="M12 10.6v2.2" />
  `,
  app: `
    <rect x="3.6" y="5" width="16.8" height="14" rx="2.8" />
    <path d="M3.6 9.2h16.8" />
    <circle cx="6.7" cy="7.1" r=".85" fill="currentColor" stroke="none" />
  `,
  file: `
    <path d="M7.2 3.6h6.1L17.6 8v12.4H7.2z" />
    <path d="M13.2 3.7V8h4.3" />
  `,
  plus: `
    <path d="M12 6.2v11.6M6.2 12h11.6" />
  `,
  back: `
    <path d="M14.2 6.6 8.9 12l5.3 5.4" />
  `,
  grid: `
    <rect x="4.2" y="4.2" width="6.2" height="6.2" rx="2" />
    <rect x="13.6" y="4.2" width="6.2" height="6.2" rx="2" />
    <rect x="4.2" y="13.6" width="6.2" height="6.2" rx="2" />
    <rect x="13.6" y="13.6" width="6.2" height="6.2" rx="2" />
  `,
}

const EXT_MAP: Record<string, IconKey> = {
  // 代码
  ts: 'code', tsx: 'code', js: 'code', jsx: 'code', vue: 'code', py: 'code', rs: 'code',
  go: 'code', java: 'code', c: 'code', h: 'code', cpp: 'code', hpp: 'code', cs: 'code',
  json: 'code', yaml: 'code', yml: 'code', toml: 'code', html: 'code', css: 'code',
  scss: 'code', sql: 'code', sh: 'code', bat: 'code', ps1: 'code',
  // 文档
  pdf: 'pdf',
  doc: 'word', docx: 'word', rtf: 'word', odt: 'word',
  xls: 'excel', xlsx: 'excel', csv: 'excel', ods: 'excel',
  ppt: 'ppt', pptx: 'ppt', odp: 'ppt',
  md: 'file', markdown: 'file', txt: 'file', log: 'file',
  // 媒体
  png: 'image', jpg: 'image', jpeg: 'image', gif: 'image', webp: 'image', bmp: 'image',
  svg: 'image', ico: 'image', tif: 'image', tiff: 'image', heic: 'image', avif: 'image',
  mp4: 'video', mkv: 'video', avi: 'video', mov: 'video', wmv: 'video', webm: 'video', flv: 'video',
  mp3: 'audio', wav: 'audio', flac: 'audio', aac: 'audio', ogg: 'audio', m4a: 'audio',
  // 压缩包
  zip: 'archive', rar: 'archive', '7z': 'archive', tar: 'archive', gz: 'archive', bz2: 'archive', xz: 'archive',
  // 可执行
  exe: 'app', msi: 'app', lnk: 'app', appx: 'app', dll: 'app',
}

/** 依据目录标志与扩展名挑选图标 */
export function iconFor(ext: string, isDir: boolean): IconKey {
  if (isDir) return 'folder'
  const key = ext.toLowerCase().replace(/^\./, '')
  return EXT_MAP[key] ?? 'file'
}

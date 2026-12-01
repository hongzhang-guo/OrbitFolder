import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// Tauri 期望一个固定端口的开发服务器，且不能清屏吞掉 Rust 侧日志
export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: '127.0.0.1',
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  build: {
    target: 'chrome110',
    minify: 'esbuild',
    sourcemap: false,
    chunkSizeWarningLimit: 800,
  },
})

/// <reference types="vitest/config" />
import { defineConfig } from 'vite'
import type { ViteDevServer } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'

function printDevUrlPlugin() {
  return {
    name: 'print-dev-url',
    configureServer(server: ViteDevServer) {
      server.httpServer?.once('listening', () => {
        setTimeout(() => {
          console.log('\n\x1b[43m\x1b[30m==============================================================\x1b[0m')
          console.log('\x1b[43m\x1b[30m  Colophon 全栈热更新开发环境已就绪:                          \x1b[0m')
          console.log('\x1b[43m\x1b[30m  👉 管理后台 (Vite HMR 热更新): http://127.0.0.1:5173/admin   \x1b[0m')
          console.log('\x1b[43m\x1b[30m  👉 博客前台 (主题模板热重载):  http://127.0.0.1:2000         \x1b[0m')
          console.log('\x1b[43m\x1b[30m  👉 API 文档 (Swagger UI):     http://127.0.0.1:2000/api/docs \x1b[0m')
          console.log('\x1b[43m\x1b[30m==============================================================\x1b[0m\n')
        }, 100)
      })
    }
  }
}

// 生成构建版本号，用于静态资源缓存破坏
const BUILD_VERSION = Date.now().toString(36);

/** 将 HTML 中的 __BUILD_VERSION__ 占位符替换为实际构建版本号 */
function injectBuildVersionPlugin() {
  return {
    name: 'inject-build-version',
    transformIndexHtml(html: string) {
      return html.replace(/__BUILD_VERSION__/g, BUILD_VERSION);
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), printDevUrlPlugin(), injectBuildVersionPlugin()],
  base: '/admin',
  define: {
    __BUILD_VERSION__: JSON.stringify(BUILD_VERSION),
  },
  build: {
    outDir: '../dist',
    emptyOutDir: true,
    rollupOptions: {
      output: {
        manualChunks(id: string) {
          if (id.includes('node_modules/react/') || id.includes('node_modules/react-dom/') || id.includes('node_modules/react-router-dom/')) {
            return 'vendor-react';
          }
          if (id.includes('node_modules/@tanstack/react-query')) {
            return 'vendor-query';
          }
          if (id.includes('node_modules/@tiptap/')) {
            return 'vendor-tiptap';
          }
          if (id.includes('node_modules/tiptap-markdown')) {
            return 'vendor-tiptap';
          }
          if (id.includes('node_modules/@codemirror/')) {
            return 'vendor-codemirror';
          }
          if (id.includes('node_modules/lucide-react')) {
            return 'vendor-icons';
          }
        },
      },
    },
  },
  server: {
    host: '127.0.0.1',
    proxy: {
      '/api': 'http://127.0.0.1:2000',
      '/ws': { target: 'ws://127.0.0.1:2000', ws: true },
      '/uploads': 'http://127.0.0.1:2000',
      '/static': 'http://127.0.0.1:2000',
    }
  },
  test: {
    globals: true,
    environment: 'jsdom',
    setupFiles: './src/test/setup.ts',
  }
})

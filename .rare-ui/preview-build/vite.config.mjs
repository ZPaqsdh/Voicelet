import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { fileURLToPath } from 'node:url'

const here = fileURLToPath(new URL('.', import.meta.url))

// 单文件 IIFE 产物：供 app/ui/preview.html 在 WebView2（with_html）中内联加载，不依赖外部资源路径。
export default defineConfig({
    root: here,
    plugins: [react(), tailwindcss()],
    resolve: {
        alias: {
            '@': `${here}vendor`,
        },
    },
    // lib 模式默认保留 process.env.NODE_ENV；WebView 里没有 process，直接在构建期定死为 production
    define: {
        'process.env.NODE_ENV': JSON.stringify('production'),
    },
    build: {
        outDir: 'dist',
        emptyOutDir: true,
        target: 'es2020',
        cssCodeSplit: false,
        lib: {
            entry: `${here}src/main.tsx`,
            name: 'PVStreamBundle',
            formats: ['iife'],
            fileName: () => 'pv-stream.bundle.js',
            cssFileName: 'pv-stream.bundle',
        },
        rollupOptions: {
            output: {
                inlineDynamicImports: true,
            },
        },
    },
})

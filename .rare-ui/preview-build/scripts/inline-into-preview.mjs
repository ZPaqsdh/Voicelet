// 把 vite 产物内联进 app/ui/preview.html 的标记区（<!-- PV-STREAM:START --> ... <!-- PV-STREAM:END -->）。
// preview.html 由 Rust 读盘后用 wry with_html 注入，不能依赖相对路径的外部资源，所以 JS/CSS 全部内联。
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import path from 'node:path'

const here = path.dirname(fileURLToPath(import.meta.url))
const buildDir = path.resolve(here, '..')
const htmlPath = path.resolve(buildDir, '../../app/ui/preview.html')

const js = readFileSync(path.join(buildDir, 'dist/pv-stream.bundle.js'), 'utf8')
const css = readFileSync(path.join(buildDir, 'dist/pv-stream.bundle.css'), 'utf8')

const safeJs = js.replace(/<\/script/gi, '<\\/script')
const safeCss = css.replace(/<\/style/gi, '<\\/style')

const block = [
    '<!-- PV-STREAM:START（由 .rare-ui/preview-build 的 npm run build 生成并内联，勿手改） -->',
    `<style data-pv-stream>${safeCss}</style>`,
    `<script data-pv-stream>${safeJs}</script>`,
    '<!-- PV-STREAM:END -->',
].join('\n')

const html = readFileSync(htmlPath, 'utf8')
const start = html.indexOf('<!-- PV-STREAM:START')
const end = html.indexOf('<!-- PV-STREAM:END -->')
if (start < 0) {
    // 首次接入：插在主脚本之前
    const anchor = '<script>\n\'use strict\';'
    const at = html.indexOf(anchor)
    if (at < 0) {
        throw new Error('preview.html: 找不到主脚本起点，无法插入内联产物')
    }
    const next = html.slice(0, at) + block + '\n' + html.slice(at)
    writeFileSync(htmlPath, next, 'utf8')
} else {
    if (end < 0) throw new Error('preview.html: 只有 START 标记没有 END 标记')
    const next = html.slice(0, start) + block + html.slice(end + '<!-- PV-STREAM:END -->'.length)
    writeFileSync(htmlPath, next, 'utf8')
}
console.log(`inlined js=${js.length}B css=${css.length}B -> ${htmlPath}`)

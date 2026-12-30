// 빌드 단계가 있는 앱을 `apps/bundled/<id>/` 로 낸다: 화면은 Vite 로 묶어 `ui/` 에, manifest 와 문구는 그대로 옮긴다.
// 앱 서버는 `apps/bundled/` 만 읽는다. 빌드가 없는 앱(calculator 등)은 그 폴더에 바로 둔다.
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { cpSync, existsSync, readdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { build } from 'vite'

const here = fileURLToPath(new URL('.', import.meta.url))
const out = fileURLToPath(new URL('../../../bundled/', import.meta.url))
const apps = readdirSync(here, { withFileTypes: true }).filter((d) => d.isDirectory() && existsSync(join(here, d.name, 'plugin.json')))

for (const { name } of apps) {
  const src = join(here, name)
  const dst = join(out, name)
  rmSync(dst, { recursive: true, force: true })
  await build({
    configFile: false,
    root: src,
    // 앱은 자기 출처의 뿌리에서 뜬다. 묶인 파일은 화면 파일 옆에서 찾는다
    base: './',
    plugins: [react(), tailwindcss()],
    logLevel: 'warn',
    // 화면 파일마다 진입점이다 (앱 화면 index.html, 위젯 화면 widget.html)
    build: { outDir: join(dst, 'ui'), emptyOutDir: true, target: 'safari16', chunkSizeWarningLimit: 2000, rollupOptions: { input: readdirSync(src).filter((f) => f.endsWith('.html')).map((f) => join(src, f)) } },
  })
  cpSync(join(src, 'plugin.json'), join(dst, 'plugin.json'))
  if (existsSync(join(src, 'locales'))) cpSync(join(src, 'locales'), join(dst, 'locales'), { recursive: true })
  console.log(`built ${name}`)
}

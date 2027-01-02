// 스킬 묶음(catalog/<분야>/<스킬>/)을 apps/skills/role-skills/<스킬>/ 로 가져온다. 묶음에서 빠진 스킬은 지운다.
//   node scripts/role-skills.mjs <묶음 폴더>
// 모델이 스킬을 고를 때 읽는 description 은 영어로 이 레포에 두고, 다시 가져와도 그대로 남긴다.
// common 은 역할 스킬이 아니라 이름이 같은 app-sessions/<스킬>/ 의 references · scripts 로 넣는다. 그 SKILL.md 는 이 레포에서 고친다.
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const SKIP = new Set(['evals', '__pycache__', 'node_modules', '.DS_Store'])
const source = process.argv[2]
if (!source || !existsSync(join(source, 'catalog'))) {
  console.error('usage: node scripts/role-skills.mjs <folder with catalog/>')
  process.exit(1)
}

const target = fileURLToPath(new URL('../skills/role-skills', import.meta.url))
const shared = fileURLToPath(new URL('../skills/app-sessions', import.meta.url))
const COMMON = 'common'
// 묶음 안에서 스킬끼리 함께 쓰는 파일은 링크다. 앱에는 폴더마다 실제 파일로 넣는다
const copy = (from, to) => cpSync(from, to, { recursive: true, dereference: true, filter: (p) => !SKIP.has(basename(p)) })
const dirs = (d) => readdirSync(d).filter((n) => !n.startsWith('.') && statSync(join(d, n)).isDirectory())
const found = new Map()
const common = new Map()
for (const category of dirs(join(source, 'catalog'))) {
  for (const name of dirs(join(source, 'catalog', category))) {
    const dir = join(source, 'catalog', category, name)
    if (existsSync(join(dir, 'SKILL.md'))) (category === COMMON ? common : found).set(name, dir)
  }
}

function split(text) {
  const m = /^---\n([\s\S]*?)\n---\n?/.exec(text)
  return { head: m?.[1] ?? '', body: m ? text.slice(m[0].length) : text }
}
// 묶음의 `skills <분야> <스킬>` 명령은 앱에 없으니 스킬 이름만 남긴다
const plain = (text) => text.replace(/`skills ([a-z-]+) ([a-z0-9-]+)`/g, (whole, category, name) => (existsSync(join(source, 'catalog', category, name, 'SKILL.md')) ? `\`${name}\`` : whole))
const plainAll = (dir) => {
  for (const file of readdirSync(dir, { recursive: true })) {
    if (!file.endsWith('.md')) continue
    const path = join(dir, file)
    const text = readFileSync(path, 'utf8')
    if (plain(text) !== text) writeFileSync(path, plain(text))
  }
}
const description = (file) =>
  existsSync(file) ? /^description:\s*(.+)$/m.exec(split(readFileSync(file, 'utf8')).head)?.[1] : undefined

mkdirSync(target, { recursive: true })
const missing = []
for (const [name, dir] of found) {
  const dest = join(target, name)
  const kept = description(join(dest, 'SKILL.md'))
  rmSync(dest, { recursive: true, force: true })
  copy(dir, dest)
  plainAll(dest)
  const { body } = split(readFileSync(join(dest, 'SKILL.md'), 'utf8'))
  writeFileSync(join(dest, 'SKILL.md'), `---\nname: ${name}\ndescription: ${kept ?? 'TODO'}\n---\n${body}`)
  if (!kept) missing.push(name)
}
for (const name of dirs(target)) if (!found.has(name)) rmSync(join(target, name), { recursive: true })

const homeless = [...common.keys()].filter((name) => !existsSync(join(shared, name, 'SKILL.md')))
for (const [name, dir] of common) {
  if (homeless.includes(name)) continue
  for (const part of ['references', 'scripts']) if (existsSync(join(dir, part))) copy(join(dir, part), join(shared, name, part))
}

console.log(`${found.size} skills -> ${target}`)
console.log(`${common.size - homeless.length} common -> ${shared}`)
if (homeless.length) {
  console.error(`no app-sessions skill to put these in: ${homeless.join(', ')}`)
  process.exit(1)
}
if (missing.length) {
  console.error(`write an English description for: ${missing.join(', ')}`)
  process.exit(1)
}

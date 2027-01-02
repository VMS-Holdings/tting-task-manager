// publish-release.sh 를 가짜 gh 로 돌린다. 릴리스는 폴더 하나이고, GitHub 가 내는 실패는 파일에 적은 차례대로 낸다.
//   node --test scripts/publish-release.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { delimiter, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const SCRIPT = fileURLToPath(new URL('publish-release.sh', import.meta.url))
const TAG = 'app-v0.1.9'
const MAC = 'tting-task-manager_0.1.9_aarch64.app.tar.gz'
const WINDOWS = 'tting-task-manager_0.1.9_x64-setup.exe'
const LINUX = 'tting-task-manager_0.1.9_amd64.AppImage'

// faults/<파일> 의 첫 줄을 꺼내 그대로 실패한다.
//   delete  지우기가 500 을 냈지만 실제로는 지워졌고, 새 파일은 올라가지 않았다 (0.1.181 에서 있었던 일)
//   upload  지운 뒤 올리기가 500 을 냈다
//   late    500 을 냈지만 실제로는 올라갔다
//   lost    성공이라고 답했지만 파일이 없다
const FAKE_GH = `#!/usr/bin/env bash
set -euo pipefail
fault() {
  [ -s "$FAKE/faults/$1" ] || return 0
  head -1 "$FAKE/faults/$1"
  tail -n +2 "$FAKE/faults/$1" > "$FAKE/rest" && mv "$FAKE/rest" "$FAKE/faults/$1"
}
http500() { echo "HTTP 500 (https://api.github.com/fake)" >&2; exit 1; }
[ "$1" = release ] && [ "$3" = ${TAG} ] || { echo "unexpected: gh $*" >&2; exit 2; }
case "$2" in
  view) echo 2027-01-01T05:05:51Z ;;
  download)
    [ -z "$(fault download)" ] || http500
    [ "$4" = --pattern ]
    found=0
    for f in "$FAKE"/assets/$5; do
      [ -e "$f" ] || continue
      found=1
      case "$6" in --dir) cp "$f" "$7/" ;; --output) cat "$f" ;; esac
    done
    [ "$found" = 1 ] || { echo "no assets match the file pattern" >&2; exit 1; } ;;
  upload)
    [ "$5" = --clobber ]
    name="$(basename "$4")"
    echo "$name" >> "$FAKE/uploads"
    why="$(fault "$name")"
    rm -f "$FAKE/assets/$name"
    case "$why" in delete | upload) http500 ;; lost) exit 0 ;; esac
    cp "$4" "$FAKE/assets/$name"
    [ "$why" != late ] || http500 ;;
esac
`

const url = (file) => `https://github.com/o/r/releases/download/${TAG}/${file}`
const macEntry = { signature: 'mac-sig', url: url(MAC) }

/** 맥 판만 올라간 릴리스와, 이번에 올릴 Windows · Linux 판. */
function rig(t) {
  const root = mkdtempSync(join(tmpdir(), 'publish-release-'))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  for (const d of ['bin', 'assets', 'faults', 'out']) mkdirSync(join(root, d))
  writeFileSync(join(root, 'bin/gh'), FAKE_GH)
  chmodSync(join(root, 'bin/gh'), 0o755)
  const asset = (name) => join(root, 'assets', name)
  writeFileSync(asset(MAC), 'mac')
  writeFileSync(asset(`${MAC}.sig`), 'mac-sig')
  writeFileSync(
    asset('latest.json'),
    JSON.stringify({ version: '0.1.9', notes: 'n', pub_date: '2027-01-01T05:05:29Z', platforms: { 'darwin-aarch64': macEntry } }),
  )
  for (const [file, sig] of [
    [WINDOWS, 'windows-sig\n'],
    [LINUX, 'linux-sig'],
    ['tting-task-manager_0.1.9_amd64.deb', 'deb-sig'],
  ]) {
    writeFileSync(join(root, 'out', file), file)
    writeFileSync(join(root, 'out', `${file}.sig`), sig)
  }
  return {
    asset,
    latest: () => JSON.parse(readFileSync(asset('latest.json'), 'utf8')),
    fail: (what, ...how) => writeFileSync(join(root, 'faults', what), how.map((h) => `${h}\n`).join('')),
    uploads: (name) => readFileSync(join(root, 'uploads'), 'utf8').split('\n').filter((l) => l === name).length,
    run: () =>
      spawnSync('bash', [SCRIPT, join(root, 'out')], {
        encoding: 'utf8',
        env: { ...process.env, PATH: join(root, 'bin') + delimiter + process.env.PATH, FAKE: root, GH_REPO: 'o/r', TAG, RETRY_SECONDS: '0' },
      }),
  }
}

const COMPLETE = {
  version: '0.1.9',
  notes: 'tting-task-manager 0.1.9',
  pub_date: '2027-01-01T05:05:51Z',
  platforms: {
    'darwin-aarch64': macEntry,
    'linux-x86_64': { signature: 'linux-sig', url: url(LINUX) },
    'windows-x86_64': { signature: 'windows-sig', url: url(WINDOWS) },
  },
}

test('세 OS 를 모두 싣는다', (t) => {
  const r = rig(t)
  const p = r.run()
  assert.equal(p.status, 0, p.stderr)
  assert.deepEqual(r.latest(), COMPLETE)
  assert.equal(readFileSync(r.asset(WINDOWS), 'utf8'), WINDOWS)
  assert.equal(r.uploads('latest.json'), 1)
})

test('GitHub 가 몇 번 실패해도 올라갈 때까지 다시 한다', (t) => {
  const r = rig(t)
  r.fail(WINDOWS, 'upload', 'delete')
  r.fail('download', 'x')
  r.fail('latest.json', 'delete', 'upload', 'upload', 'lost')
  const p = r.run()
  assert.equal(p.status, 0, p.stderr)
  assert.deepEqual(r.latest(), COMPLETE)
  assert.equal(readFileSync(r.asset(WINDOWS), 'utf8'), WINDOWS)
  assert.equal(r.uploads('latest.json'), 5)
})

test('오류를 냈어도 실제로 올라갔으면 다시 지우지 않는다', (t) => {
  const r = rig(t)
  r.fail('latest.json', 'late')
  const p = r.run()
  assert.equal(p.status, 0, p.stderr)
  assert.deepEqual(r.latest(), COMPLETE)
  assert.equal(r.uploads('latest.json'), 1)
})

test('latest.json 이 지워진 채 끝났어도 다시 돌리면 맥 항목까지 돌아온다', (t) => {
  const r = rig(t)
  r.fail('latest.json', 'delete', 'upload', 'upload', 'upload', 'upload')
  const p = r.run()
  assert.equal(p.status, 1)
  assert.match(p.stderr, /run this job again/i)
  assert.equal(existsSync(r.asset('latest.json')), false)

  const again = r.run()
  assert.equal(again.status, 0, again.stderr)
  assert.deepEqual(r.latest(), COMPLETE)
})

test('이미 올라가 있으면 latest.json 을 건드리지 않는다', (t) => {
  const r = rig(t)
  assert.equal(r.run().status, 0)
  const p = r.run()
  assert.equal(p.status, 0, p.stderr)
  assert.deepEqual(r.latest(), COMPLETE)
  assert.equal(r.uploads('latest.json'), 1)
})

test('맥 서명이 없으면 있던 latest.json 을 두고 실패한다', (t) => {
  const r = rig(t)
  const before = r.latest()
  rmSync(r.asset(`${MAC}.sig`))
  const p = r.run()
  assert.equal(p.status, 1)
  assert.match(p.stderr, new RegExp(`has no ${MAC}\\.sig`))
  assert.deepEqual(r.latest(), before)
  assert.equal(r.uploads('latest.json'), 0)
})

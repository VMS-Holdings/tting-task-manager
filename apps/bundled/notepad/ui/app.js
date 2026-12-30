// 메모장: 공유한 폴더의 글 파일을 그대로 고친다. 파일 연결로 열리거나, 기본 폴더의 목록에서 고른다.
// 읽기 · 저장 · 저장하지 않은 글 남기기는 SDK 의 `tting.files` 가 한다.
const EXTS = ['txt', 'log', 'json', 'yml', 'yaml', 'toml', 'ini']
const NEW_EXT = '.txt'
const SAVED_MS = 1500

const $ = (id) => document.getElementById(id)
const title = $('title')
const state = $('state')
const listButton = $('list')
const saveButton = $('save')
const revertButton = $('revert')
const notice = $('notice')
const note = $('note')
const home = $('home')
const files = $('files')
const text = $('text')

/** 연 파일 (`tting.files.open` 이 준 것) */
let open = null
/** 파일을 열 때마다 하나씩 는다. 늦게 온 답이 그사이 연 다른 파일을 덮지 않는다 */
let turn = 0
let saving = false
let noRoom = false
let flash

const isMine = (name) => EXTS.includes(name.slice(name.lastIndexOf('.') + 1).toLowerCase())
const dirty = () => open !== null && tting.files.dirty(open, text.value)
const nameOf = (path) => path.split('/').pop()

function fail(e) {
  note.textContent = e?.message ?? String(e)
  note.hidden = false
}

function draw() {
  const editing = open !== null
  title.textContent = editing ? nameOf(open.path) : tting.t('name')
  state.hidden = !editing || !dirty()
  state.className = ''
  listButton.hidden = !editing
  saveButton.hidden = !editing
  saveButton.disabled = !dirty()
  revertButton.hidden = !dirty()
  const say = !editing ? null : noRoom ? 'no_room' : open.modified_ms === null ? 'gone' : tting.files.stale(open, text.value) ? 'stale' : null
  notice.hidden = say === null
  notice.textContent = say ? tting.t(say) : ''
  home.hidden = editing
  text.hidden = !editing
}

async function desktop() {
  const roots = await tting.call('disk.roots')
  return roots.items.find((r) => r.builtin)
}

/** 목록의 한 줄. `where` 는 기본 폴더 밖의 파일일 때 보이는 자리 */
function line(file, where) {
  const li = document.createElement('li')
  const b = document.createElement('button')
  b.type = 'button'
  b.textContent = nameOf(file.path)
  if (where) {
    const small = document.createElement('small')
    small.textContent = where
    b.append(small)
  }
  b.addEventListener('click', () => void load(file))
  li.append(b)
  return li
}

async function showHome() {
  const mine = ++turn
  open = null
  note.hidden = true
  const unsaved = tting.files.unsaved()
  $('drafts').hidden = !unsaved.length
  $('draft-files').replaceChildren(...unsaved.map((f) => line(f, `${f.root}/${f.path}`)))
  draw()
  try {
    const desk = await desktop()
    const items = desk ? (await tting.call('disk.list', { root: desk.path })).items : []
    if (mine !== turn) return
    files.replaceChildren(...items.filter((e) => e.kind === 'file' && isMine(e.name)).map((e) => line({ root: desk.path, path: e.name })))
  } catch (e) {
    if (mine === turn) fail(e)
  }
}

async function load(file) {
  const mine = ++turn
  note.hidden = true
  try {
    const doc = await tting.files.open(file)
    if (mine !== turn) return
    open = doc
    text.value = doc.now
    keep()
    draw()
    text.focus()
  } catch (e) {
    if (mine === turn) fail(e)
  }
}

async function save() {
  if (!dirty() || saving) return
  const mine = turn
  saving = true
  note.hidden = true
  try {
    const doc = await tting.files.save(open, text.value)
    if (mine !== turn) return
    open = doc
    keep()
    draw()
    if (dirty()) return
    state.textContent = tting.t('saved')
    state.className = 'saved'
    state.hidden = false
    clearTimeout(flash)
    flash = setTimeout(() => {
      state.textContent = tting.t('unsaved')
      draw()
    }, SAVED_MS)
  } catch (e) {
    if (mine === turn) fail(e)
  } finally {
    saving = false
  }
}

async function create() {
  note.hidden = true
  try {
    const desk = await desktop()
    if (!desk) return
    const taken = new Set((await tting.call('disk.list', { root: desk.path })).items.map((e) => e.name))
    const stem = tting.t('untitled')
    let name = stem + NEW_EXT
    for (let n = 2; taken.has(name); n++) name = `${stem} ${n}${NEW_EXT}`
    await tting.call('disk.create', { root: desk.path, name, kind: 'file' })
    // 같은 이름의 파일에 남아 있던 글을 새 파일에 이어 쓰지 않는다
    tting.files.forget({ root: desk.path, path: name })
    await load({ root: desk.path, path: name })
  } catch (e) {
    fail(e)
  }
}

function keep() {
  noRoom = !tting.files.keep(open, text.value)
}

function edited() {
  clearTimeout(flash)
  state.textContent = tting.t('unsaved')
  keep()
  draw()
}

text.addEventListener('input', edited)
revertButton.addEventListener('click', () => {
  if (open.modified_ms === null) {
    tting.files.forget(open)
    return void showHome()
  }
  text.value = open.text
  edited()
})
saveButton.addEventListener('click', () => void save())
listButton.addEventListener('click', () => void showHome())
$('new').addEventListener('click', () => void create())
window.addEventListener('keydown', (e) => {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') {
    e.preventDefault()
    void save()
  }
})

tting.ready(() => {
  state.textContent = tting.t('unsaved')
  listButton.textContent = tting.t('files')
  saveButton.textContent = tting.t('save')
  revertButton.textContent = tting.t('revert')
  $('drafts-title').textContent = tting.t('drafts')
  $('new').textContent = tting.t('new_file')
  $('home-desc').textContent = tting.t('home_desc')
  text.setAttribute('aria-label', tting.t('name'))
  tting.onFile((file) => {
    if (file) void load(file)
    else if (!open) void showHome()
  })
})

// TSV 뷰어: 파일 연결로 열린 파일을 `disk.read` 로 읽어 표로 그린다. 읽기만 한다.
const MAX_ROWS = 2000
const name = document.getElementById('name')
const size = document.getElementById('size')
const body = document.getElementById('body')

let opened = null
/** 표 대신 보일 글의 키. 언어가 바뀌면 다시 쓴다 */
let note = 'home_desc'
let rows = null

function say(text) {
  const p = document.createElement('p')
  p.textContent = text
  body.replaceChildren(p)
}

function label() {
  name.textContent = opened ? opened.path.split('/').pop() : tting.t('name')
  if (note) say(tting.t(note))
  const n = Math.min(rows ?? 0, MAX_ROWS)
  size.textContent = rows === null ? '' : tting.t(rows > MAX_ROWS ? 'rows_of' : 'rows', { n, total: rows })
}

function draw(text) {
  const lines = text.split('\n').filter((line) => line.length).map((line) => line.split('\t'))
  note = lines.length ? null : 'empty_file'
  rows = lines.length ? lines.length - 1 : null
  const table = document.createElement('table')
  lines.slice(0, MAX_ROWS + 1).forEach((cells, i) => {
    const tr = table.insertRow()
    for (const cell of cells) {
      const el = document.createElement(i === 0 ? 'th' : 'td')
      el.textContent = cell
      tr.append(el)
    }
  })
  body.replaceChildren(table)
  label()
}

let turn = 0
tting.onFile((file) => {
  if (!file) return
  const mine = ++turn
  opened = file
  note = 'loading'
  rows = null
  tting.files.open(file).then(
    (doc) => mine === turn && draw(doc.text),
    (e) => {
      if (mine !== turn) return
      note = null
      say(e.message)
    },
  )
})
// 언어가 바뀔 때도 온다
tting.onRoute(label)

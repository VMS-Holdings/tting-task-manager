#!/bin/bash
# 점검하고 영상으로 뽑은 뒤, 음량을 -14 LUFS 로 맞추고 결과를 그림으로 펼친다. bash render.sh <폴더>
set -euo pipefail
[ $# = 1 ] || { echo "쓰는 법: bash render.sh <폴더>"; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
export HYPERFRAMES_NO_TELEMETRY=1
cd "$1"
mkdir -p renders
npx -y hyperframes check --json 2>/dev/null > renders/check.json || true
python3 - <<'PY'
import json, sys
text = open("renders/check.json", encoding="utf-8").read()
seen, errors = {}, 0
def walk(node):
    global errors
    if isinstance(node, dict):
        level = node.get("severity")
        if level in ("error", "warning"):
            errors += level == "error"
            hint = node.get("fixHint") or node.get("fix") or ""
            where = node.get("text") or node.get("selector") or node.get("elementId") or ""
            group = seen.setdefault((level, node.get("code") or node.get("rule") or ""), [0, node.get("message", ""), hint, []])
            group[0] += 1
            if where and where not in group[3]:
                group[3].append(where)
        for value in node.values():
            walk(value)
    elif isinstance(node, list):
        for value in node:
            walk(value)
walk(json.loads(text[text.index("{"):]))
for (level, code), (count, message, hint, where) in sorted(seen.items()):
    print(f"{'오류' if level == 'error' else '주의'} {code} {count}건: {str(message)[:200]}")
    if where:
        print("    어디:", " | ".join(str(w)[:40] for w in where[:8]), "…" if len(where) > 8 else "")
    if hint:
        print("    고치기:", str(hint)[:240])
if errors:
    sys.exit("오류를 고치고 다시 돌린다")
PY
npx -y hyperframes render -o renders/raw.mp4 --quality high > renders/render.log 2>&1 || { tail -20 renders/render.log; exit 1; }
ffmpeg -v error -y -i renders/raw.mp4 -c:v copy -af "loudnorm=I=-14:TP=-1.5:LRA=11" -ar 48000 -c:a aac -b:a 192k -movflags +faststart final.mp4
rm renders/raw.mp4
uv run -q "$here/watch.py" final.mp4 --out renders/look --words ko
echo "완성: $PWD/final.mp4"

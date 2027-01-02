#!/bin/bash
# 세로 영상 프로젝트를 만든다. bash start.sh <폴더>
set -euo pipefail
[ $# = 1 ] || { echo "쓰는 법: bash start.sh <폴더>"; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
export HYPERFRAMES_NO_TELEMETRY=1
npx -y hyperframes init "$1" --skip-skills --non-interactive >/dev/null
cd "$1"
rm -f index.html CLAUDE.md AGENTS.md   # 가로 1920x1080 빈 화면과, 설치하지 않은 스킬을 부르라는 안내
mkdir -p assets/fonts compositions
for weight in Black Bold; do
  curl -fsSL -o "assets/fonts/Pretendard-$weight.woff2" \
    "https://cdn.jsdelivr.net/npm/pretendard@1.3.9/dist/web/static/woff2/Pretendard-$weight.woff2"
done
echo "만들었다: $PWD"
echo "다음: 이 폴더에 script.json 을 쓰고, 이 폴더에서 uv run $here/voice.py script.json"

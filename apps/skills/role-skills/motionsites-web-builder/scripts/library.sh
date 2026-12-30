#!/usr/bin/env bash
# 디자인 예시(examples)와 배경 영상 목록(media)을 원본에서 받아 두고, 그 폴더를 출력한다.
# 둘은 저작권이 MotionSites 에 있고 모음으로 다시 나눠 줄 수 없어 이 레포에 넣지 않는다 (LICENSE 2번).
# UPSTREAM 에 적힌 커밋을 받으므로 update.sh 로 갱신하면 예시도 같은 판으로 바뀐다.
set -euo pipefail

skill="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
repo="$(sed -n 's/^repo=//p' "$skill/UPSTREAM")"
commit="$(sed -n 's/^commit=//p' "$skill/UPSTREAM")"
from="$(sed -n 's/^take=\(.*\)\/SKILL\.md .*/\1/p' "$skill/UPSTREAM")"
library="${XDG_CACHE_HOME:-$HOME/.cache}/drakejin-skills/motionsites-web-builder/$commit"

if [ ! -d "$library" ]; then
  mkdir -p "$(dirname "$library")"
  tmp="$(mktemp -d "$library.XXXXXX")"
  trap 'rm -rf "$tmp"' EXIT
  git clone -q --filter=blob:none --no-checkout "$repo" "$tmp/src"
  git -C "$tmp/src" checkout -q "$commit" -- "$from/examples" "$from/media"
  # 다 받은 뒤에 한 번에 옮긴다. 중간에 끊겨도 반쪽짜리가 남지 않는다.
  mv "$tmp/src/$from" "$library"
fi
echo "$library"

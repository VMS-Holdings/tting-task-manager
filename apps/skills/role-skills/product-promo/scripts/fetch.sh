#!/usr/bin/env bash
# 샷 카드, 데모 소스, 템플릿을 받는다. 사용법: scripts/fetch.sh <받을 폴더>   (UPSTREAM 에 적힌 커밋을 받는다)
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
to="${1:?받을 폴더를 적는다}"
if [ -e "$to" ]; then echo "이미 있다: $to" >&2; exit 1; fi
repo="$(sed -n 's/^repo=//p' "$here/UPSTREAM")"
commit="$(sed -n 's/^commit=//p' "$here/UPSTREAM")"
git clone -q --filter=blob:none --no-checkout "$repo" "$to"
git -C "$to" sparse-checkout set assets/lib assets/scripts assets/audio demos references template workbench gallery/api
git -C "$to" -c advice.detachedHead=false checkout -q "$commit"
cp "$here"/references/*.md "$to/references/"
echo "받았다: $to  ($(git -C "$to" rev-parse --short HEAD), $(du -sh "$to" | cut -f1))"

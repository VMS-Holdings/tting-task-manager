#!/usr/bin/env bash
# <dir> 의 Windows · Linux 판을 릴리스 $TAG 에 올리고, 릴리스에 있는 .sig 로 latest.json 을 다시 만들어 바꾼다.
#   GH_REPO=<owner/repo> TAG=app-v0.1.N bash apps/scripts/publish-release.sh <dir>
# 맥 판은 release.sh 가 먼저 올려 둔다. 릴리스의 latest.json 은 읽지 않으므로 그것이 없어진 릴리스도 다시 돌리면 채워진다.
set -euo pipefail
dir="${1:?usage: publish-release.sh <dir>}"
: "${GH_REPO:?}" "${TAG:?}"
ver="${TAG#app-v}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

retry() {
  local i
  for i in 1 2 3 4 5; do
    "$@" && return 0
    [ "$i" = 5 ] || sleep "$((i * ${RETRY_SECONDS:-3}))"
  done
  return 1
}

read_release() {
  rm -rf "$tmp/sigs" && mkdir "$tmp/sigs" \
    && gh release download "$TAG" --pattern '*.sig' --dir "$tmp/sigs" \
    && gh release view "$TAG" --json publishedAt --jq '.publishedAt // error("release is a draft")' > "$tmp/published"
}

# 셋 가운데 하나라도 서명이 없으면 그 OS 의 업데이트가 끊기므로 latest.json 을 바꾸지 않고 멈춘다
build_manifest() {
  local key file
  while read -r key file; do
    [ -s "$tmp/sigs/$file.sig" ] || { echo "release $TAG has no $file.sig; latest.json was not changed" >&2; exit 1; }
    jq -n --arg key "$key" --arg sig "$(cat "$tmp/sigs/$file.sig")" \
      --arg url "https://github.com/$GH_REPO/releases/download/$TAG/$file" '{($key): {signature: $sig, url: $url}}'
  done > "$tmp/platforms" <<EOF
darwin-aarch64 tting-task-manager_${ver}_aarch64.app.tar.gz
linux-x86_64 tting-task-manager_${ver}_amd64.AppImage
windows-x86_64 tting-task-manager_${ver}_x64-setup.exe
EOF
  jq -s --arg v "$ver" --arg date "$(cat "$tmp/published")" \
    '{version: $v, notes: "tting-task-manager \($v)", pub_date: $date, platforms: add}' "$tmp/platforms" > "$tmp/latest.json"
}

published() { gh release download "$TAG" --pattern latest.json --output - | cmp -s - "$tmp/latest.json"; }

# --clobber 는 지우고 나서 올린다. 지우기가 500 을 내고도 실제로는 지워질 수 있어, 명령의 결과 대신 다시 읽은 내용으로 판단한다
publish_manifest() {
  published && return 0
  gh release upload "$TAG" "$tmp/latest.json" --clobber || true
  published
}

# latest.json 은 맨 나중에 바꾼다 (업데이터가 없는 파일을 가리키지 않게)
for f in "$dir"/*; do
  retry gh release upload "$TAG" "$f" --clobber
done
retry read_release
build_manifest
retry publish_manifest || {
  echo "could not publish latest.json of $TAG. Installs and updates may be down: run this job again, it rebuilds the file from the .sig assets" >&2
  exit 1
}
jq '.platforms | keys' "$tmp/latest.json"

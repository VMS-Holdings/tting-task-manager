---
name: clip-edit
description: Works on an existing video or audio file in one command with ffmpeg-skill: cut a range, join files, turn to vertical 9:16, shrink the size, convert to mp4, gif or mp3, burn in captions or make a caption file, level the sound, add background music, cover a part, speed up or slow down. Use it when the change is already decided, such as cutting the first ten seconds, getting under 10 MB, or adding captions. Not for making a new video (html-video), or choosing spoken mistakes in a recording, getting them approved and adding graphics (talking-head-edit).
---

# 있는 영상 손보기

`npx -y ffmpeg-skill` 이 ffmpeg 를 대신 부른다. 시킨 것을 모두 담아 **한 번에** 부른다. 결과에 크기와 길이, 검사 결과가 함께 나오므로 앞뒤로 따로 재지 않는다. ffmpeg 와 Node.js 가 있어야 한다.

```bash
npx -y ffmpeg-skill edit talk.mp4 -o out.mp4 --from 0:10 --to 0:40 --frame 9:16 --captions auto --lufs -14
npx -y ffmpeg-skill make short talk.mp4 --for shorts --title "제목"   # 말하는 영상을 쇼츠 하나로
npx -y ffmpeg-skill look IN            # 열두 순간을 그림 한 장으로
```

옵션과 다른 명령은 `references/guide.md` 에 있다. 거기 없는 것은 `npx -y ffmpeg-skill edit --help` 로 찾는다.

- 원본은 그대로 두고 새 파일로 낸다. `--overwrite` 는 사용자가 덮어쓰라고 할 때만 쓴다.
- `--captions auto`, `--no-ums` 는 말을 알아듣는 모델이 있어야 한다. 처음 한 번 `ffmpeg-skill setup speech` 로 내려받으므로 그 전에 알린다. 한국어 자막은 이름과 숫자를 눈으로 고친 뒤 `--captions 고친파일.srt` 로 다시 넣는다.
- 결과에 `!` 나 `warning` 이 붙은 줄은 사용자에게 그대로 전한다.
- ffmpeg 명령을 직접 쓰는 것은 위 명령으로 안 될 때만이다. 부르기 전에 `ffmpeg-skill prove "ffmpeg ..."` 로 무엇이 나올지 확인한다.
- 화면을 세로로 자르면 옆이 잘린다. 따로 적지 않으면 얼굴을 따라간다. `look` 으로 한 번 보고, 글자나 얼굴이 잘렸으면 `--focus left`(또는 `30%`, 좌표 `350,360`)로 자리를 정하거나 `--bars` 로 전체를 남겨 다시 낸다.

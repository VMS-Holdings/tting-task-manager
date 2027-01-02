// 셸의 배경: 번지는 색 몇 덩이. 사이드바와 heading 이 반투명하게 얹혀 이 색이 비친다. 본문이 나머지를 덮으므로 색은 왼쪽 줄과 맨 윗줄에 모은다.
// blur 필터로 번지게 하면 WebKit 이 배율 3배부터 이 위의 화면을 그리지 않는다.
const BLOB = 'absolute bg-radial-[closest-side] from-15% to-transparent'

export function Wallpaper() {
  return (
    <div aria-hidden data-wallpaper className="absolute inset-0 -z-10 overflow-hidden bg-linear-to-br from-wall-1 via-wall-0 to-wall-2">
      <div className={`${BLOB} -top-64 -left-64 size-160 from-wall-2 opacity-70`} />
      <div className={`${BLOB} -top-40 left-1/4 h-80 w-1/2 from-wall-1 opacity-80`} />
      <div className={`${BLOB} -top-40 -right-32 h-80 w-1/2 from-wall-2 opacity-80`} />
      <div className={`${BLOB} -bottom-56 -left-56 size-160 from-wall-3`} />
      <div className={`${BLOB} -bottom-72 -left-72 size-144 from-wall-4 opacity-80`} />
    </div>
  )
}

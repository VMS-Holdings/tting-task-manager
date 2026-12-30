#!/usr/bin/env python3
"""영상에서 잰 스프링을 CSS 와 코드 값으로 바꾼다.

  python3 spring.py --peak 0.23 --over 1.09

peak  움직이기 시작해서 가장 크게 넘어갈 때까지의 초
over  가장 컸을 때의 값. 0 에서 1 로 가다가 1.09 까지 넘어갔으면 1.09
"""
import argparse
import math

p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("--peak", type=float, required=True)
p.add_argument("--over", type=float, required=True)
a = p.parse_args()
if not 1 < a.over < 2 or a.peak <= 0:
    p.error("over 는 1 과 2 사이, peak 는 0 보다 커야 한다. 넘어가지 않으면 스프링이 아니라 ease-out 이다")

log = math.log(a.over - 1)
damping = -log / math.hypot(math.pi, log)          # 감쇠비
speed = math.pi / (a.peak * math.sqrt(1 - damping ** 2))
turn = speed * math.sqrt(1 - damping ** 2)


def at(t):
    return 1 - math.exp(-damping * speed * t) * (math.cos(turn * t) + damping * speed / turn * math.sin(turn * t))


settle = -math.log(0.005) / (damping * speed)      # 0.5% 안에 들어와 멈추는 때
steps = 28
points = ", ".join(f"{at(settle * i / steps):.3f}".rstrip("0").rstrip(".") for i in range(steps)) + ", 1"
print(f"감쇠비 {damping:.3f}, 멈추기까지 {settle:.2f}초")
print(f"CSS      transition-duration: {settle * 1000:.0f}ms; transition-timing-function: linear({points});")
print(f"질량 1   stiffness {speed ** 2:.0f}, damping {2 * damping * speed:.1f}   (SwiftUI interpolatingSpring, Framer Motion)")
print(f"SwiftUI  .spring(duration: {2 * math.pi / speed:.2f}, bounce: {1 - damping:.2f})")
